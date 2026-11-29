pub mod connection_state;
pub mod ssh_connection;

use crate::client::MenuBuilder;
use crate::client::action::Action;
use crate::client::remote_shell::ssh_connection::SshAuthenticationRequest;
use crate::configuration::RemoteAccess;
use crate::packet;
use crate::packet::MessagePack;
use crate::protocol::agent_protocol::{AgentRequest, AgentResponse};
use crate::protocol::screen_protocol::{Patch, ScreenState};
use crate::protocol::shell_protocol::{ShellRequest, ShellResponse};
use crate::protocol::style_protocol::{Cursor, Size};
use crate::protocol::{Request, Response};
use crate::server::agent::AgentResponseSender;
use connection_state::ConnectionState;
use crossterm::clipboard::ClipboardSelection;
use crossterm::event::{KeyEvent, MouseEvent};
use futures::stream::SelectAll;
use futures::{FutureExt, StreamExt};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::prelude::{StatefulWidget, Style};
use ratatui::widgets::{Block, BorderType, Widget};
use std::collections::BTreeMap;
use std::error::Error;
use std::mem::swap;
use std::pin::Pin;
use std::str::FromStr;
use std::task::{Context, Poll};
use std::time::{Duration, SystemTime};
use tokio::net::UnixStream;
use tokio::sync::{mpsc, oneshot};
use tokio_stream::Stream;
use tokio_stream::wrappers::ReceiverStream;

pub struct Remote {
    pub id: usize,
    pub configuration: RemoteAccess,
    connection_state: ConnectionState,
    shells: BTreeMap<u16, RemoteShell>,
    authentication_requests: SelectAll<ReceiverStream<SshAuthenticationRequest>>,
    outstanding_agent_requests: BTreeMap<u32, AgentResponseSender>,
}

pub enum RemoteEvent {
    AgentOnServer(usize, AgentRequest, AgentResponseSender),
    Agent(usize, u32, AgentRequest),
    ClipboardWrite(ClipboardSelection, String),
    Disconnect,
    ErrorMessage(String),
    Notification(String),
    PromptPassword(String, oneshot::Sender<String>),
    Remove(u16),
    Spawn(u16),
}

pub struct RemoteShell {
    title: String,
    state: ScreenState,
    beep: bool,
    last_beep_time: SystemTime,
    size: (Option<Size>, Size),
}

impl Remote {
    pub fn new(
        id: usize,
        configuration: RemoteAccess,
        skip_auto_connect: bool,
        client_count: usize,
    ) -> Self {
        let mut state = Self {
            id,
            configuration,
            connection_state: ConnectionState::Disconnected,
            shells: Default::default(),
            authentication_requests: SelectAll::new(),
            outstanding_agent_requests: BTreeMap::new(),
        };
        if !skip_auto_connect
            && match &state.configuration {
                RemoteAccess::Socket {
                    connect_on_start, ..
                } => *connect_on_start,
                RemoteAccess::Ssh {
                    connect_on_start, ..
                } => *connect_on_start,
            }
        {
            state.connect(client_count);
        }
        state
    }

    pub fn connect(&mut self, client_count: usize) {
        let configuration = self.configuration.clone();
        let connecting = match configuration {
            RemoteAccess::Socket { socket, .. } => async move {
                let (tx, rx) = packet::split(UnixStream::connect(socket).await?);
                Ok(ConnectionState::Connected(
                    connection_state::stream_for_reader(rx),
                    tx,
                ))
            }
            .boxed(),
            RemoteAccess::Ssh {
                host, port, user, ..
            } => {
                let (tx, rx) = mpsc::channel(5);
                self.authentication_requests.push(ReceiverStream::new(rx));

                let id = self.id;
                async move {
                    ssh_connection::connect_ssh(
                        host,
                        port.unwrap_or(22),
                        user.unwrap_or(whoami::username()?),
                        tx,
                        id,
                        client_count,
                    )
                    .await
                }
                .boxed()
            }
        };
        self.connection_state = ConnectionState::Connecting(connecting);
    }

    pub fn disconnect(&mut self) {
        self.connection_state = ConnectionState::Disconnected;
        self.shells.clear();
    }
    pub fn get_shell(&mut self, window_id: u16) -> Option<&mut RemoteShell> {
        self.shells.get_mut(&window_id)
    }
    pub fn menu<M: MenuBuilder>(&self) -> M {
        match &self.connection_state {
            ConnectionState::Disconnected => M::single(
                format!("Connect {}", self.configuration).into(),
                Action::Connect(self.id),
            ),
            ConnectionState::Connecting(_) => M::single(
                format!("Stop connecting {}", self.configuration).into(),
                Action::Disconnect(self.id),
            ),
            ConnectionState::Connected(_, _) => {
                let mut children = Vec::new();
                children.push(M::single("New Shell".into(), Action::Spawn(self.id)));
                children.extend(self.shells.iter().map(|(id, shell)| {
                    M::single(shell.title.clone().into(), Action::Show(self.id, *id))
                }));
                children.push(M::single("Disconnect".into(), Action::Disconnect(self.id)));
                M::submenu(self.configuration.to_string().into(), children)
            }
        }
    }
    pub async fn check_and_beep(&mut self) -> Result<bool, Box<dyn Error + Send + Sync>> {
        let mut beep = false;
        if let ConnectionState::Connected(_, output) = &mut self.connection_state {
            for (id, shell) in &mut self.shells {
                let mut new_size = None;
                swap(&mut new_size, &mut shell.size.0);
                if let Some(new_size) = new_size {
                    output
                        .write_response(&MessagePack(Request::Shell(
                            *id,
                            ShellRequest::Size(new_size),
                        )))
                        .await?;
                }
                if shell.beep && shell.last_beep_time.elapsed()? > Duration::from_secs(1) {
                    shell.last_beep_time = SystemTime::now();
                    shell.beep = false;
                    beep = true;
                }
            }
        }
        Ok(beep)
    }
    pub async fn spawn(&mut self) -> Result<(), Box<dyn Error + Send + Sync>> {
        if let ConnectionState::Connected(_, output) = &mut self.connection_state {
            output.write_response(&MessagePack(Request::Spawn)).await
        } else {
            Ok(())
        }
    }

    pub async fn send_key(
        &mut self,
        window: u16,
        key: KeyEvent,
    ) -> Result<(), Box<dyn Error + Send + Sync>> {
        if let ConnectionState::Connected(_, output) = &mut self.connection_state
            && !key.is_release()
        {
            output
                .write_response(&MessagePack(Request::Shell(
                    window,
                    ShellRequest::Key(key.code, key.modifiers.bits()),
                )))
                .await
        } else {
            Ok(())
        }
    }
    pub async fn send_mouse(
        &mut self,
        window: u16,
        mouse: MouseEvent,
    ) -> Result<(), Box<dyn Error + Send + Sync>> {
        if let ConnectionState::Connected(_, output) = &mut self.connection_state {
            output
                .write_response(&MessagePack(Request::Shell(
                    window,
                    ShellRequest::Mouse {
                        kind: mouse.kind,
                        column: mouse.column,
                        row: mouse.row,
                        modifiers: mouse.modifiers.bits(),
                    },
                )))
                .await
        } else {
            Ok(())
        }
    }
    pub async fn send_paste(
        &mut self,
        window: u16,
        paste: String,
    ) -> Result<(), Box<dyn Error + Send + Sync>> {
        if let ConnectionState::Connected(_, output) = &mut self.connection_state {
            output
                .write_response(&MessagePack(Request::Shell(
                    window,
                    ShellRequest::PasteText(paste),
                )))
                .await
        } else {
            Ok(())
        }
    }

    pub async fn send_agent(
        &mut self,
        id: u32,
        response: AgentResponse,
    ) -> Result<(), Box<dyn Error + Send + Sync>> {
        if let ConnectionState::Connected(_, output) = &mut self.connection_state {
            output
                .write_response(&MessagePack(Request::Agent(id, response)))
                .await
        } else {
            Ok(())
        }
    }

    pub async fn send_agent_on_server(
        &mut self,
        request: AgentRequest,
        response_sender: AgentResponseSender,
    ) -> Result<(), Box<dyn Error + Send + Sync>> {
        if let ConnectionState::Connected(_, output) = &mut self.connection_state {
            let mut id = 0;
            while self.outstanding_agent_requests.contains_key(&id) {
                id += 1;
            }
            output
                .write_response(&MessagePack(Request::AgentOnServer(id, request)))
                .await?;
            self.outstanding_agent_requests.insert(id, response_sender);
        }
        Ok(())
    }
}

impl Stream for Remote {
    type Item = Vec<RemoteEvent>;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let Remote {
            id,
            connection_state,
            shells,
            authentication_requests: agent_requests,
            outstanding_agent_requests,
            ..
        } = self.get_mut();
        let mut refresh = false;
        loop {
            if let Poll::Ready(Some(request)) = agent_requests.poll_next_unpin(cx) {
                let request = match request {
                    SshAuthenticationRequest::Agent(client_id, request, response) => {
                        RemoteEvent::AgentOnServer(client_id, request, response)
                    }
                    SshAuthenticationRequest::Password(prompt, output) => {
                        RemoteEvent::PromptPassword(prompt, output)
                    }
                };
                return Poll::Ready(Some(vec![request]));
            }
            let Poll::Ready(response) = connection_state.poll_next_unpin(cx) else {
                return if refresh {
                    Poll::Ready(Some(vec![]))
                } else {
                    Poll::Pending
                };
            };
            return match response {
                None => {
                    shells.clear();
                    Poll::Ready(Some(vec![RemoteEvent::Disconnect]))
                }
                Some(Response::Agent(request_id, request)) => {
                    Poll::Ready(Some(vec![RemoteEvent::Agent(*id, request_id, request)]))
                }
                Some(Response::AgentOnServer(request_id, response)) => {
                    if let Some(sender) = outstanding_agent_requests.remove(&request_id) {
                        let _ = sender.send(response);
                    }
                    continue;
                }
                Some(Response::Error(msg)) => {
                    shells.clear();
                    Poll::Ready(Some(vec![RemoteEvent::ErrorMessage(msg)]))
                }
                Some(Response::Spawn(id)) => {
                    let now = SystemTime::now();
                    shells.insert(
                        id,
                        RemoteShell {
                            title: "Unknown".to_string(),
                            beep: false,
                            last_beep_time: now,
                            state: ScreenState {
                                rows: 0,
                                cols: 0,
                                cursor: None,
                                cells: vec![],
                            },
                            size: (None, Size { rows: 0, cols: 0 }),
                        },
                    );
                    Poll::Ready(Some(vec![RemoteEvent::Spawn(id)]))
                }
                Some(Response::Shell(id, events)) => {
                    let Some(shell) = shells.get_mut(&id) else {
                        continue;
                    };
                    let mut remove = false;
                    let output: Vec<_> = events
                        .into_iter()
                        .flat_map(|event| match event {
                            ShellResponse::ClipboardWrite(destination, content) => {
                                match ClipboardSelection::from_str(&destination) {
                                    Ok(destination) => {
                                        Some(RemoteEvent::ClipboardWrite(destination, content))
                                    }
                                    Err(_) => None,
                                }
                            }
                            ShellResponse::Error(e) => Some(RemoteEvent::ErrorMessage(e)),
                            ShellResponse::Bell => {
                                shell.beep = true;
                                shell.last_beep_time = SystemTime::now();
                                None
                            }
                            ShellResponse::Notification(text) => {
                                Some(RemoteEvent::Notification(text))
                            }
                            ShellResponse::Patch(patches, cursor) => {
                                shell.state.cursor = cursor;
                                for Patch(row, start_col, cells) in patches {
                                    let position = (start_col + row * shell.state.cols) as usize;
                                    let Some(outputs) =
                                        shell.state.cells.get_mut(position..position + cells.len())
                                    else {
                                        continue;
                                    };
                                    for (input, output) in cells.into_iter().zip(outputs) {
                                        *output = input;
                                    }
                                }
                                None
                            }
                            ShellResponse::Title(title) => {
                                shell.title = title;
                                None
                            }
                            ShellResponse::Refresh(state) => {
                                shell.state = state;
                                None
                            }
                            ShellResponse::Quit => {
                                remove = true;
                                Some(RemoteEvent::Remove(id))
                            }
                        })
                        .collect();
                    if remove {
                        shells.remove(&id);
                    }
                    if output.is_empty() {
                        refresh = true;
                        continue;
                    }
                    Poll::Ready(Some(output))
                }
            };
        }
    }
}

impl RemoteShell {
    pub fn get_cursor(&self) -> Option<(Cursor, u16, u16)> {
        self.state.cursor
    }

    pub fn render(&mut self, active: bool, area: Rect, buf: &mut Buffer)
    where
        Self: Sized,
    {
        let base_style = if active {
            Style::new().white()
        } else {
            Style::new().gray()
        };
        let block = Block::bordered()
            .title(self.title.clone())
            .border_type(BorderType::Rounded)
            .style(
                if self.last_beep_time.elapsed().unwrap_or(Duration::MAX) < Duration::from_secs(1) {
                    base_style.on_red()
                } else {
                    base_style.on_blue()
                },
            );
        let inner_area = block.inner(area);
        block.render(area, buf);
        self.state.render(inner_area, buf, &mut self.size);
    }
}
