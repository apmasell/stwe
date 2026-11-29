use crate::packet::{MessagePack, PacketWriter, split};
use crate::paths;
use crate::paths::get_agent_sock_path;
use crate::protocol::agent_protocol::{AgentRequest, AgentResponse};
use crate::protocol::{Request, Response};
use crate::server::agent::AgentResponsesSender;
use crate::server::local_shell::Local;
use futures::stream::SelectAll;
use futures::{FutureExt, stream, stream::StreamExt};
use std::collections::BTreeMap;
use std::error::Error;
use std::{fs, io};
use tokio::net::{UnixListener, UnixStream};
use tokio::select;
use tokio::signal::ctrl_c;
use tokio_stream::wrappers::UnixListenerStream;

pub mod agent;
pub mod keyboard_encoding;
mod local_shell;
pub mod mouse_encoding;

enum Event {
    Agent(AgentRequest, AgentResponsesSender),
    Disconnect(u16),
    Local(Response),
    Client(u16, Request),
    Connect(io::Result<UnixStream>),
    Quit,
}

pub async fn start() -> Result<(), Box<dyn Error + Send + Sync>> {
    let mut local = Local::new().await?;
    let path = paths::get_path();
    if fs::exists(&path)? {
        if UnixStream::connect(&path).await.is_ok() {
            return Err(format!("An server is already active on {}", path.display()).into());
        }
        fs::remove_file(&path)?;
    }
    let mut incoming = UnixListenerStream::new(UnixListener::bind(&path)?);
    eprintln!("Socket {} opened", path.display());
    let mut rx_clients = SelectAll::new();
    let mut tx_clients = BTreeMap::<u16, PacketWriter<MessagePack<Response>>>::new();
    let mut next_client_id = 0_u16;
    let mut agent_server = agent::spawn().await?;
    let mut next_agent_request_id = 0_u32;
    let mut agent_requests = BTreeMap::new();
    'main: loop {
        let event: Event = select! {
            biased;
            Some(l) = local.next() => Event::Local(l),
            Some(c) = rx_clients.next() => c,
            Some(i) = incoming.next() => Event::Connect(i),
            Some((r, a)) = agent_server.recv() => Event::Agent(r, a),
            Ok(_) = ctrl_c() => Event::Quit,
        };
        match event {
            Event::Agent(request, sender) => {
                if tx_clients.is_empty() {
                    let _ = sender.send(vec![]);
                } else {
                    let mut outstanding = 0_usize;
                    let response = MessagePack(Response::Agent(next_agent_request_id, request));
                    for (id, client) in &mut tx_clients {
                        if let Err(e) = client.write_response(&response).await {
                            eprintln!("Failed to notify client {}: {}", id, e);
                        } else {
                            outstanding += 1;
                        }
                    }
                    agent_requests.insert(next_agent_request_id, (outstanding, Vec::new(), sender));
                    next_agent_request_id += 1;
                }
            }
            Event::Disconnect(id) => {
                tx_clients.remove(&id);
            }
            Event::Local(response) => {
                let response = MessagePack(response);
                for (id, client) in &mut tx_clients {
                    if let Err(e) = client.write_response(&response).await {
                        eprintln!("Failed to notify client {}: {}", id, e);
                    }
                }
            }
            Event::Client(id, request) => match request {
                Request::Agent(id, response) => {
                    if let Some((outstanding, responses, _)) = agent_requests.get_mut(&id) {
                        *outstanding -= 1;
                        responses.push(response);
                    }
                    for (_, (_, responses, sender)) in
                        agent_requests.extract_if(.., |_, (outstanding, _, _)| *outstanding == 0)
                    {
                        let _ = sender.send(responses);
                    }
                }
                Request::AgentOnServer(request_id, AgentRequest::Raw(_)) => {
                    if let Some(client) = tx_clients.get_mut(&id) {
                        if let Err(e) = client
                            .write_response(&MessagePack(Response::AgentOnServer(
                                request_id,
                                AgentResponse::Failure,
                            )))
                            .await
                        {
                            eprintln!(
                                "Failed to respond to bad SSH agent request for client {}: {}",
                                id, e
                            );
                        }
                    }
                }
                Request::AgentOnServer(request_id, request) => {
                    let (mut tx, mut rx) =
                        split(UnixStream::connect(std::env::var("SSH_AUTH_SOCK")?).await?);

                    let response = match tx.write_response(&request).await {
                        Ok(()) => match rx.read_request().await {
                            Ok(Some(response)) => response,
                            Ok(None) => AgentResponse::Failure,
                            Err(e) => {
                                eprintln!(
                                    "Failed to read from SSH agent request for client {}: {}",
                                    id, e
                                );
                                AgentResponse::Failure
                            }
                        },
                        Err(e) => {
                            eprintln!(
                                "Failed to write to SSH agent request for client {}: {}",
                                id, e
                            );
                            AgentResponse::Failure
                        }
                    };
                    if let Some(client) = tx_clients.get_mut(&id) {
                        if let Err(e) = client
                            .write_response(&MessagePack(Response::AgentOnServer(
                                request_id, response,
                            )))
                            .await
                        {
                            eprintln!(
                                "Failed to respond to SSH agent request for client {}: {}",
                                id, e
                            );
                        }
                    }
                }
                Request::Shell(shell, request) => match local.dispatch(shell, id, request) {
                    Ok(None) => (),
                    Ok(Some(response)) => {
                        let response = MessagePack(Response::Shell(shell, vec![response]));
                        for (client_id, client) in tx_clients.iter_mut() {
                            if let Err(e) = client.write_response(&response).await {
                                eprintln!("Error on client {}: {}", client_id, e);
                                break;
                            }
                        }
                    }
                    Err(e) => eprintln!(
                        "Failed to dispatch command from {} to shell {}: {}",
                        id, shell, e
                    ),
                },
                Request::Spawn => {
                    eprintln!("Spawning new shell for client {}", id);
                    match local.spawn().await {
                        Err(e) => eprintln!("Failed to spawn new shell: {}", e),
                        Ok(responses) => {
                            let responses: Vec<_> =
                                responses.into_iter().map(|r| MessagePack(r)).collect();
                            for (client_id, client) in tx_clients.iter_mut() {
                                eprintln!("Sharing shell {} with {}", id, client_id);
                                for response in &responses {
                                    if let Err(e) = client.write_response(response).await {
                                        eprintln!("Error on new shell: {}", e);
                                        break;
                                    }
                                }
                            }
                        }
                    }
                }
                Request::Quit => {
                    eprintln!("Disconnected client {}", id);
                    tx_clients.remove(&id);
                    local.disconnect(id).await;
                }
            },
            Event::Connect(Ok(connection)) => {
                let (mut tx, rx) = split(connection);
                let mut client_id = next_client_id;
                while tx_clients.contains_key(&client_id) {
                    client_id = client_id.wrapping_add(1);
                }
                next_client_id = client_id.wrapping_add(1);
                if let Err(e) = local.spawn_if_empty().await {
                    eprintln!("Failed to spawn shell on connection: {}", e);
                }
                eprintln!("Connected client {}", client_id);
                for (id, shell) in local.iter_mut() {
                    eprintln!("Sharing shell {} with {}", id, client_id);
                    if let Err(e) = tx.write_response(&MessagePack(Response::Spawn(id))).await {
                        eprintln!("Error on new connection: {}", e);
                        continue 'main;
                    }
                    if let Err(e) = tx
                        .write_response(&MessagePack(Response::Shell(id, shell.start_new_client())))
                        .await
                    {
                        eprintln!("Error on new connection: {}", e);
                        continue 'main;
                    }
                }
                tx_clients.insert(client_id, tx);
                rx_clients.push(stream::unfold(Some(rx), move |rx| {
                    async move {
                        if let Some(mut rx) = rx {
                            match rx.read_request().await {
                                Ok(Some(MessagePack(value))) => {
                                    Some((Event::Client(client_id, value), Some(rx)))
                                }
                                Ok(None) => {
                                    eprintln!("Client {} disconnected", client_id);
                                    Some((Event::Disconnect(client_id), None))
                                }
                                Err(e) => {
                                    eprintln!("Error on client {}: {}", client_id, e);
                                    Some((Event::Client(client_id, Request::Quit), None))
                                }
                            }
                        } else {
                            None
                        }
                    }
                    .boxed()
                }));
            }
            Event::Connect(Err(e)) => {
                eprintln!("Failed incoming connection: {}", e)
            }
            Event::Quit => break,
        }
    }
    drop(incoming);
    fs::remove_file(&path)?;
    fs::remove_file(&get_agent_sock_path())?;
    Ok(())
}
