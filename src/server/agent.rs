use crate::packet;
use crate::packet::{PacketReader, PacketWriter};
use crate::paths::get_agent_sock_path;
use crate::protocol::agent_protocol::{AgentRequest, AgentResponse};
use futures::StreamExt;
use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::iter::once;
use std::sync::Arc;
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::mpsc::{Receiver, Sender};
use tokio::sync::oneshot::Sender as OneShotSender;
use tokio::sync::{Mutex, mpsc, oneshot};
use tokio_stream::wrappers::UnixListenerStream;

pub type AgentResponseSender = OneShotSender<AgentResponse>;
pub type AgentResponsesSender = OneShotSender<Vec<AgentResponse>>;
struct AgentState {
    local_agent: Mutex<(PacketWriter<AgentRequest>, PacketReader<AgentResponse>)>,
    main_sender: Sender<(AgentRequest, AgentResponsesSender)>,
}
struct AgentServer {
    state: Arc<AgentState>,
    input: PacketReader<AgentRequest>,
    output: PacketWriter<AgentResponse>,
}

impl AgentState {
    async fn make_local_request(
        &self,
        request: &AgentRequest,
    ) -> Result<AgentResponse, Box<dyn Error + Send + Sync>> {
        let mut guard = self.local_agent.lock().await;
        guard.0.write_response(&request).await?;
        Ok(guard
            .1
            .read_request()
            .await?
            .unwrap_or(AgentResponse::Failure))
    }
}

impl AgentServer {
    async fn run(mut self) {
        match self.run_inner().await {
            Ok(()) => (),
            Err(e) => {
                eprintln!("SSH agent error: {}", e)
            }
        }
    }
    async fn run_inner(&mut self) -> Result<(), Box<dyn Error + Send + Sync>> {
        loop {
            let Some(request) = self.input.read_request().await? else {
                return Ok(());
            };
            let response = match request {
                AgentRequest::Sign { key, data, flags } => {
                    let request = AgentRequest::Sign { key, data, flags };
                    let response = self.state.make_local_request(&request).await?;
                    if response == AgentResponse::Failure {
                        let (tx, rx) = oneshot::channel();
                        if self.state.main_sender.send((request, tx)).await.is_ok() {
                            match rx.await {
                                Ok(responses) => responses
                                    .into_iter()
                                    .filter(|r| r != &AgentResponse::Failure)
                                    .next()
                                    .unwrap_or(AgentResponse::Failure),
                                Err(_) => AgentResponse::Failure,
                            }
                        } else {
                            AgentResponse::Failure
                        }
                    } else {
                        response
                    }
                }
                AgentRequest::Identities => {
                    let (tx, rx) = oneshot::channel();
                    let _ = self.state.main_sender.send((request, tx)).await;
                    let others = rx.await.ok();

                    AgentResponse::Identities(
                        once(
                            self.state
                                .make_local_request(&AgentRequest::Identities)
                                .await?,
                        )
                        .chain(others.into_iter().flatten())
                        .flat_map(|response| {
                            if let AgentResponse::Identities(identities) = response {
                                identities
                            } else {
                                BTreeSet::new()
                            }
                        })
                        .collect(),
                    )
                }
                r => self.state.make_local_request(&r).await?,
            };

            self.output.write_response(&response).await?;
        }
    }
}
pub async fn spawn()
-> Result<Receiver<(AgentRequest, AgentResponsesSender)>, Box<dyn Error + Send + Sync>> {
    let path = get_agent_sock_path();
    if fs::exists(&path)? {
        if UnixStream::connect(&path).await.is_ok() {
            return Err(format!("An SSH agent is already active on {}", path).into());
        }
        fs::remove_file(&path)?;
    }

    let (main_sender, rx) = mpsc::channel(100);
    let local_agent = Mutex::new(packet::split(
        UnixStream::connect(std::env::var("SSH_AUTH_SOCK")?).await?,
    ));
    let state = Arc::new(AgentState {
        local_agent,
        main_sender,
    });
    tokio::spawn(
        UnixListenerStream::new(UnixListener::bind(&path)?).for_each(move |socket| {
            let state = state.clone();
            async move {
                match socket {
                    Ok(socket) => {
                        let (output, input) = packet::split(socket);
                        tokio::spawn(
                            AgentServer {
                                state,
                                input,
                                output,
                            }
                            .run(),
                        );
                    }
                    Err(e) => {
                        eprintln!("Failed to accept SSH agent connection: {}", e);
                    }
                }
            }
        }),
    );

    Ok(rx)
}
