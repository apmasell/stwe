use crate::packet;
use crate::paths::get_path_for_uid;
use crate::protocol::agent_protocol::{AgentRequest, AgentResponse};
use crate::server::agent::AgentResponseSender;
use crate::tui::remote_shell::connection_state::ConnectionState;
use crate::tui::remote_shell::connection_state::stream_for_reader;
use russh::client::AuthResult;
use russh::keys::agent::AgentIdentity;
use russh::keys::agent::client::AgentClient;
use russh::keys::key::parse_public_key;
use russh::keys::ssh_encoding::{Decode, Encode};
use russh::keys::{Algorithm, Certificate, HashAlg, PublicKeyOrCertificate, check_known_hosts};
use russh::{AgentAuthError, ChannelMsg, MethodKind, MethodSet, Preferred, Signer, client, keys};
use std::borrow::Cow;
use std::error::Error;
use std::sync::Arc;
use tokio::sync::{mpsc, oneshot};

struct Client {
    host: String,
    port: u16,
}

impl client::Handler for Client {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        server_public_key: &PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        match server_public_key {
            PublicKeyOrCertificate::PublicKey { key, .. } => {
                Ok(check_known_hosts(&self.host, self.port, key)?)
            }
            PublicKeyOrCertificate::Certificate(_) => Ok(false),
        }
    }
}

pub enum SshAuthenticationRequest {
    Agent(usize, AgentRequest, AgentResponseSender),
    Password(String, oneshot::Sender<String>),
}

pub async fn connect_ssh(
    host: String,
    port: u16,
    user: String,
    authentication_requests: mpsc::Sender<SshAuthenticationRequest>,
    id: usize,
    client_count: usize,
) -> Result<ConnectionState, Box<dyn Error>> {
    let mut agent = AgentClient::connect_env().await?;

    let config = client::Config {
        preferred: Preferred {
            kex: Cow::Owned(vec![
                russh::kex::CURVE25519_PRE_RFC_8731,
                russh::kex::EXTENSION_SUPPORT_AS_CLIENT,
            ]),
            ..Default::default()
        },
        ..<_>::default()
    };

    let config = Arc::new(config);

    let mut session = client::connect(
        config,
        (host.clone(), port),
        Client {
            host: host.clone(),
            port,
        },
    )
    .await?;
    let mut success = false;
    let mut available_methods = MethodSet::client_supported();
    let identities = agent.request_identities().await?;
    if identities.is_empty() {
        return Err("No public keys or certificates are available in SSH agent".into());
    }
    let mut identity_count = identities.len();

    let hash_alg = session
        .best_supported_rsa_hash()
        .await?
        .unwrap_or(Some(HashAlg::Sha512));
    for identity in identities {
        if !available_methods.contains(&MethodKind::PublicKey) {
            break;
        }
        let result = match identity {
            AgentIdentity::PublicKey { key, .. } => {
                session
                    .authenticate_publickey_with(user.clone(), key, hash_alg, &mut agent)
                    .await?
            }
            AgentIdentity::Certificate { certificate, .. } => {
                session
                    .authenticate_certificate_with(user.clone(), certificate, hash_alg, &mut agent)
                    .await?
            }
        };

        match result {
            AuthResult::Success => {
                success = true;
                break;
            }
            AuthResult::Failure {
                remaining_methods, ..
            } => {
                available_methods = remaining_methods;
            }
        }
    }
    if !success {
        'all: for client in 0..client_count {
            if !available_methods.contains(&MethodKind::PublicKey) {
                break;
            }
            if client == id {
                continue;
            }
            let (tx, rx) = oneshot::channel();
            if authentication_requests
                .send(SshAuthenticationRequest::Agent(
                    client,
                    AgentRequest::Identities,
                    tx,
                ))
                .await
                .is_err()
            {
                continue;
            }
            for identity in match rx.await {
                Ok(AgentResponse::Identities(identities)) => identities,
                _ => continue,
            } {
                struct RemoteAgent<'a>(usize, &'a mpsc::Sender<SshAuthenticationRequest>);
                impl<'a> Signer for RemoteAgent<'a> {
                    type Error = AgentAuthError;

                    async fn auth_sign(
                        &mut self,
                        key: &AgentIdentity,
                        hash_alg: Option<HashAlg>,
                        to_sign: Vec<u8>,
                    ) -> Result<Vec<u8>, Self::Error> {
                        let (key, algorithm) = match key {
                            AgentIdentity::PublicKey { key, .. } => (
                                key.key_data().encode_vec().map_err(|e| {
                                    AgentAuthError::Key(keys::Error::SshEncoding(e))
                                })?,
                                key.algorithm(),
                            ),
                            AgentIdentity::Certificate { certificate, .. } => (
                                certificate
                                    .to_bytes()
                                    .map_err(|e| AgentAuthError::Key(keys::Error::SshKey(e)))?,
                                certificate.algorithm(),
                            ),
                        };
                        let (tx, rx) = oneshot::channel();
                        self.1
                            .send(SshAuthenticationRequest::Agent(
                                self.0,
                                AgentRequest::Sign {
                                    key,
                                    data: to_sign,
                                    flags: match algorithm {
                                        Algorithm::Rsa { .. } => match hash_alg {
                                            Some(HashAlg::Sha256) => 2,
                                            Some(HashAlg::Sha512) => 4,
                                            _ => 0,
                                        },
                                        _ => 0,
                                    },
                                },
                                tx,
                            ))
                            .await
                            .map_err(|_| AgentAuthError::Key(keys::Error::AgentFailure))?;
                        match rx.await.unwrap_or(AgentResponse::Failure) {
                            AgentResponse::Sign(data) => Ok(data),
                            _ => Err(AgentAuthError::Key(keys::Error::AgentFailure)),
                        }
                    }
                }
                let mut remote_agent = RemoteAgent(client, &authentication_requests);
                let result = if let Ok(key) = parse_public_key(&identity.key) {
                    session
                        .authenticate_publickey_with(user.clone(), key, hash_alg, &mut remote_agent)
                        .await?
                } else if let Ok(certificate) = Certificate::decode(&mut identity.key.as_slice()) {
                    session
                        .authenticate_certificate_with(
                            user.clone(),
                            certificate,
                            hash_alg,
                            &mut remote_agent,
                        )
                        .await?
                } else {
                    continue;
                };
                identity_count += 1;

                match result {
                    AuthResult::Success => {
                        success = true;
                        break 'all;
                    }
                    AuthResult::Failure {
                        remaining_methods, ..
                    } => {
                        available_methods = remaining_methods;
                    }
                }
            }
        }
    }
    while !success && available_methods.contains(&MethodKind::Password) {
        let (tx, rx) = oneshot::channel();
        if authentication_requests
            .send(SshAuthenticationRequest::Password(
                format!("Password for {}@{}:{}", user, host, port),
                tx,
            ))
            .await
            .is_ok()
        {
            let Ok(password) = rx.await else {
                return Err("No password supplied".into());
            };
            let result = session.authenticate_password(&user, password).await?;

            match result {
                AuthResult::Success => {
                    success = true;
                }
                AuthResult::Failure {
                    remaining_methods, ..
                } => {
                    available_methods = remaining_methods;
                }
            }
        }
    }

    if !success {
        return Err(format!(
            "None of the {} identities provided by the agent were successful",
            identity_count
        )
        .into());
    }
    let mut command = session.channel_open_session().await?;
    command.exec(true, "id -u").await?;
    let mut uid = Vec::new();
    while let Some(msg) = command.wait().await {
        match msg {
            ChannelMsg::Data { data } => {
                uid.extend(data.slice(..));
            }
            ChannelMsg::ExitStatus { exit_status } => {
                if exit_status != 0 {
                    return Err("Could not get remote user ID".into());
                }
            }
            _ => {}
        }
    }
    let uid = str::from_utf8(&uid)?.trim();
    if uid.is_empty() {
        return Err("No UID received".into());
    }
    let channel = session
        .channel_open_direct_streamlocal(get_path_for_uid(uid))
        .await?;
    let (tx, rx) = packet::split_channel(channel, session);
    Ok(ConnectionState::Connected(stream_for_reader(rx), tx))
}
