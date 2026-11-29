use crate::client::action::Action;
use crate::client::notifications::{StatusKind, StatusLine};
use crate::client::remote_shell::{Remote, RemoteEvent};
use crate::client::tiling::TilingState;
use crate::configuration::Tiling;
use crate::packet;
use crate::packet::{PacketReader, PacketWriter};
use crate::protocol::agent_protocol::{AgentRequest, AgentResponse};
use crate::protocol::style_protocol::{Cursor, Size};
use crossterm::ExecutableCommand;
use crossterm::clipboard::{ClipboardSelection, CopyToClipboard};
use crossterm::event::{
    Event, KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers, MouseEvent,
};
use futures::{Stream, StreamExt};
use ratatui::DefaultTerminal;
use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::prelude::{StatefulWidget, Style, Widget};
use ratatui::symbols::DOT;
use ratatui::widgets::{Block, Clear, Padding, Paragraph};
use std::borrow::Cow;
use std::collections::VecDeque;
use std::error::Error;
use std::iter::repeat;
use std::pin::Pin;
use std::task::{Context, Poll};
use tokio::net::UnixStream;
use tokio::sync::oneshot;
use tui_input::Input;
use tui_input::backend::crossterm::EventHandler;
use tui_menu::MenuItem;

pub mod action;
pub mod notifications;
pub mod remote_shell;
pub mod tiling;
pub mod widget;

pub struct Client {
    running: bool,
    tiling_state: TilingState,
    tiling: Tiling,
    cursor_position: Option<(Position, Cursor)>,
    status_line: StatusLine,
    local_agent: Option<(PacketWriter<AgentRequest>, PacketReader<AgentResponse>)>,
    password_prompts: VecDeque<(String, Input, oneshot::Sender<String>)>,
}

pub trait ClipboardWriter {
    fn copy_contents<'a>(
        &'a mut self,
        destination: ClipboardSelection,
        content: String,
    ) -> impl Future<Output = Result<(), Box<dyn Error + Send + Sync>>> + Send + 'a;
}

pub trait MenuBuilder: Sized {
    fn single(name: Cow<'static, str>, action: Action) -> Self;
    fn submenu(name: Cow<'static, str>, items: Vec<Self>) -> Self;
}

impl Client {
    pub async fn new(
        remotes: Vec<Remote>,
        tiling: Tiling,
        blank_line: &'static str,
    ) -> Result<Self, Box<dyn Error + Send + Sync>> {
        let local_agent = match std::env::var("SSH_AUTH_SOCK") {
            Ok(socket) => Some(packet::split(UnixStream::connect(socket).await?)),
            Err(_) => None,
        };
        Ok(Self {
            tiling_state: TilingState::new(remotes),
            running: true,
            tiling,
            status_line: StatusLine::new(blank_line),
            cursor_position: None,
            local_agent,
            password_prompts: Default::default(),
        })
    }

    pub async fn handle_key(&mut self, key: KeyEvent) {
        if !self.password_prompts.is_empty() {
            match key.code {
                KeyCode::Esc => {
                    self.password_prompts.pop_front();
                }
                KeyCode::Enter => {
                    if let Some((_, state, output)) = self.password_prompts.pop_front() {
                        let _ = output.send(state.to_string());
                    }
                }
                _ => {
                    if let Some((_, state, _)) = self.password_prompts.front_mut() {
                        state.handle_event(&Event::Key(key));
                    }
                }
            }
        } else {
            if let Err(e) = self.tiling_state.handle_key_event(key).await {
                self.status_line.push(e.to_string(), StatusKind::LocalError);
            }
        }
    }
    pub async fn handle_mouse(&mut self, mouse: MouseEvent, size: Size) {
        if let Some((mouse, size)) = widget::trim_coordinates(mouse, size, Padding::symmetric(0, 1))
        {
            if let Err(e) = self
                .tiling_state
                .handle_mouse_event(mouse, size, self.tiling)
                .await
            {
                self.status_line.push(e.to_string(), StatusKind::LocalError)
            }
        }
    }
    pub async fn handle_paste(&mut self, paste: String) {
        if let Err(e) = self.tiling_state.handle_paste(paste).await {
            self.status_line.push(e.to_string(), StatusKind::LocalError)
        }
    }
    pub async fn handle_message(
        &mut self,
        id: usize,
        events: Vec<RemoteEvent>,
        clipboard: &mut impl ClipboardWriter,
    ) -> Result<(), Box<dyn Error + Send + Sync>> {
        for event in events {
            match event {
                RemoteEvent::Agent(client_id, request_id, agent_request) => {
                    let response = match self.local_agent.as_mut() {
                        Some((tx, rx)) => match tx.write_response(&agent_request).await {
                            Ok(()) => match rx.read_request().await {
                                Ok(None) => AgentResponse::Failure,
                                Ok(Some(response)) => response,
                                Err(e) => {
                                    self.status_line.push(
                                        format!("Agent error: {}", e),
                                        StatusKind::LocalError,
                                    );
                                    AgentResponse::Failure
                                }
                            },
                            Err(e) => {
                                self.status_line
                                    .push(format!("Agent error: {}", e), StatusKind::LocalError);
                                AgentResponse::Failure
                            }
                        },
                        None => AgentResponse::Failure,
                    };
                    if let Some(remote) = self.tiling_state.remotes.get_mut(client_id) {
                        remote.send_agent(request_id, response).await?;
                    }
                }
                RemoteEvent::AgentOnServer(remote_id, request, response_sender) => {
                    if let Some(remote) = self.tiling_state.remotes.get_mut(remote_id) {
                        remote
                            .send_agent_on_server(request, response_sender)
                            .await?;
                    }
                }
                RemoteEvent::ClipboardWrite(destination, content) => {
                    clipboard.copy_contents(destination, content).await?;
                }
                RemoteEvent::Disconnect => {
                    self.tiling_state.remove(id);
                }
                RemoteEvent::ErrorMessage(e) => self.status_line.push(e, StatusKind::RemoteError),
                RemoteEvent::Notification(text) => {
                    self.status_line.push(text, StatusKind::Notification)
                }
                RemoteEvent::PromptPassword(prompt, output) => {
                    self.password_prompts
                        .push_back((prompt, Input::default(), output));
                }
                RemoteEvent::Remove(window_id) => {
                    self.tiling_state.remove((id, window_id));
                }
                RemoteEvent::Spawn(window_id) => {
                    self.tiling_state.windows.push_front((id, window_id));
                }
            }
        }
        Ok(())
    }
    pub async fn handle_menu(&mut self, menu: Action) {
        match menu {
            Action::Connect(id) => {
                let client_count = self.tiling_state.remotes.len();
                if let Some(remote) = self.tiling_state.remotes.get_mut(id) {
                    remote.connect(client_count);
                }
            }
            Action::Disconnect(id) => {
                if let Some(remote) = self.tiling_state.remotes.get_mut(id) {
                    remote.disconnect();
                }
            }
            Action::Quit => {
                self.running = false;
            }
            Action::Show(remote_id, window_id) => {
                self.tiling_state
                    .windows
                    .retain(|&x| x != (remote_id, window_id));
                self.tiling_state.windows.push_front((remote_id, window_id))
            }
            Action::Spawn(id) => {
                if let Some(remote) = self.tiling_state.remotes.get_mut(id) {
                    if let Err(e) = remote.spawn().await {
                        self.status_line.push(e.to_string(), StatusKind::LocalError);
                    }
                }
            }
            Action::Tiling(tiling) => {
                self.tiling = tiling;
            }
            Action::SendF12 => {
                if let Err(e) = self
                    .tiling_state
                    .handle_key_event(KeyEvent {
                        code: KeyCode::F(12),
                        modifiers: KeyModifiers::empty(),
                        kind: KeyEventKind::Press,
                        state: KeyEventState::empty(),
                    })
                    .await
                {
                    self.status_line.push(e.to_string(), StatusKind::LocalError);
                }
            }
            Action::Swap => {
                let a = self.tiling_state.windows.pop_front();
                let b = self.tiling_state.windows.pop_front();
                if let Some(b) = b {
                    self.tiling_state.windows.push_front(b);
                }
                if let Some(a) = a {
                    self.tiling_state.windows.push_front(a);
                }
            }
        }
    }
    pub fn cursor(&mut self) -> Option<(Position, Cursor)> {
        self.cursor_position
    }
    pub fn running(&self) -> bool {
        self.running
    }
    pub async fn should_beep(&mut self) -> bool {
        let mut beep = false;
        for remote in &mut self.tiling_state.remotes {
            match remote.check_and_beep().await {
                Err(e) => self.status_line.push(e.to_string(), StatusKind::LocalError),
                Ok(b) => beep |= b,
            }
        }
        beep
    }
    pub fn remotes_menu<'a, M: MenuBuilder>(&'a self) -> impl Iterator<Item = M> + 'a {
        self.tiling_state.remotes.iter().map(|remote| remote.menu())
    }
    pub fn can_swap_tiling(&self) -> bool {
        self.tiling.can_swap()
    }
}

impl Widget for &mut Client {
    fn render(self, area: Rect, buf: &mut Buffer)
    where
        Self: Sized,
    {
        let [body_area, status_area] =
            Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(area);
        self.tiling.render(body_area, buf, &mut self.tiling_state);
        self.status_line.render(status_area, buf);
        self.cursor_position = if let Some((prompt, state, _)) = self.password_prompts.front_mut() {
            let popup = area.centered(Constraint::Percentage(60), Constraint::Length(5));
            Clear.render(popup, buf);
            let width = popup.width.max(3) - 3;
            let scroll = state.visual_scroll(width as usize);
            Paragraph::new(repeat(DOT).take(state.value().len()).collect::<String>())
                .style(Style::default().white().on_blue())
                .scroll((0, scroll as u16))
                .block(
                    Block::bordered()
                        .title(prompt.as_str())
                        .padding(Padding::symmetric(1, 1)),
                )
                .render(popup, buf);
            Some((
                Position::new(
                    popup.x + (state.visual_cursor().max(scroll) - scroll + 2) as u16,
                    popup.y + 2,
                ),
                Cursor::Block,
            ))
        } else {
            self.tiling_state.get_cursor(body_area, self.tiling)
        }
    }
}

impl Stream for Client {
    type Item = (usize, Vec<RemoteEvent>);

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.get_mut().tiling_state.poll_next_unpin(cx)
    }
}
impl ClipboardWriter for DefaultTerminal {
    async fn copy_contents(
        &mut self,
        destination: ClipboardSelection,
        content: String,
    ) -> Result<(), Box<dyn Error + Send + Sync>> {
        self.backend_mut().execute(CopyToClipboard {
            content,
            destination,
        })?;
        Ok(())
    }
}

impl MenuBuilder for MenuItem<Action> {
    fn single(name: Cow<'static, str>, action: Action) -> Self {
        MenuItem::item(name, action)
    }

    fn submenu(name: Cow<'static, str>, items: Vec<Self>) -> Self {
        MenuItem::group(name, items)
    }
}
