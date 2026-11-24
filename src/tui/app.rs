use crate::configuration::Tiling;
use crate::packet;
use crate::packet::{PacketReader, PacketWriter};
use crate::protocol::agent_protocol::{AgentRequest, AgentResponse};
use crate::protocol::style_protocol::Size;
use crate::tui::action::Action;
use crate::tui::notifications::{StatusKind, StatusLine};
use crate::tui::remote_shell::{Remote, RemoteEvent};
use crate::tui::tiling::TilingState;
use crate::tui::widget;
use crossterm::ExecutableCommand;
use crossterm::clipboard::CopyToClipboard;
use crossterm::cursor::SetCursorStyle;
use crossterm::event::{
    Event, EventStream, KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers,
};
use crossterm::style::Print;
use futures::StreamExt;
use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::prelude::{StatefulWidget, Style, Stylize, Widget};
use ratatui::symbols::DOT;
use ratatui::widgets::{Block, Clear, Padding, Paragraph};
use ratatui::{DefaultTerminal, Frame};
use std::collections::VecDeque;
use std::error::Error;
use std::iter::repeat;
use std::time::Duration;
use tokio::net::UnixStream;
use tokio::sync::oneshot;
use tokio::time::sleep;
use tui_input::Input;
use tui_input::backend::crossterm::EventHandler;
use tui_menu::{Menu, MenuEvent, MenuItem, MenuState};

pub struct App {
    running: bool,
    tiling_state: TilingState,
    menu_state: Option<MenuState<Action>>,
    tiling: Tiling,
    cursor_position: Option<(u16, u16)>,
    status_line: StatusLine,
    local_agent: Option<(PacketWriter<AgentRequest>, PacketReader<AgentResponse>)>,
    password_prompts: VecDeque<(String, Input, oneshot::Sender<String>, Position)>,
}

impl App {
    pub async fn new(remotes: Vec<Remote>, tiling: Tiling) -> Result<Self, Box<dyn Error>> {
        let local_agent = match std::env::var("SSH_AUTH_SOCK") {
            Ok(socket) => Some(packet::split(UnixStream::connect(socket).await?)),
            Err(_) => None,
        };
        Ok(Self {
            tiling_state: TilingState::new(remotes),
            menu_state: None,
            running: true,
            tiling,
            status_line: Default::default(),
            cursor_position: None,
            local_agent,
            password_prompts: Default::default(),
        })
    }

    fn show_menu(&mut self) {
        let file_menus = MenuItem::group(
            "Remotes",
            self.tiling_state
                .remotes
                .iter()
                .map(|remote| remote.menu())
                .chain([
                    MenuItem::item("Send F12", Action::SendF12),
                    MenuItem::item("Quit", Action::Quit),
                ])
                .collect(),
        );
        let window_menus = MenuItem::group(
            "Window",
            [Tiling::Single, Tiling::Horizontal, Tiling::Vertical]
                .into_iter()
                .map(|tiling| MenuItem::item(tiling.name(), Action::Tiling(tiling)))
                .chain(if self.tiling.can_swap() {
                    Some(MenuItem::item("Swap", Action::Swap))
                } else {
                    None
                })
                .collect(),
        );
        self.menu_state = Some(MenuState::new(vec![file_menus, window_menus]));
    }

    async fn handle_event(&mut self, event: Event, size: Size) {
        let mut hide_menu = false;
        match event {
            Event::Key(key) => {
                if let Some(menu_state) = self.menu_state.as_mut() {
                    match key.code {
                        KeyCode::Esc | KeyCode::F(12) => hide_menu = true,
                        KeyCode::Down => menu_state.down(),
                        KeyCode::Up => menu_state.up(),
                        KeyCode::Left => menu_state.left(),
                        KeyCode::Right => menu_state.right(),
                        KeyCode::Enter => menu_state.select(),
                        _ => (),
                    }
                } else if !self.password_prompts.is_empty() {
                    match key.code {
                        KeyCode::Esc => {
                            self.password_prompts.pop_front();
                        }
                        KeyCode::Enter => {
                            if let Some((_, state, output, _)) = self.password_prompts.pop_front() {
                                let _ = output.send(state.to_string());
                            }
                        }
                        _ => {
                            if let Some((_, state, _, _)) = self.password_prompts.front_mut() {
                                state.handle_event(&Event::Key(key));
                            }
                        }
                    }
                } else if key.code == KeyCode::F(12) && key.modifiers.is_empty() {
                    self.show_menu()
                } else {
                    if let Err(e) = self.tiling_state.handle_key_event(key).await {
                        self.status_line.push(e.to_string(), StatusKind::LocalError);
                    }
                }
            }
            Event::Mouse(mouse) => {
                if mouse.row == 1 {
                    if self.menu_state.is_none() {
                        self.show_menu();
                    }
                } else {
                    self.menu_state = None;
                    if let Some((mouse, size)) = widget::trim_coordinates(mouse, size) {
                        if let Err(e) = self
                            .tiling_state
                            .handle_mouse_event(mouse, size, self.tiling)
                            .await
                        {
                            self.status_line.push(e.to_string(), StatusKind::LocalError)
                        }
                    }
                }
            }
            Event::Paste(paste) => {
                self.menu_state = None;
                if let Err(e) = self.tiling_state.handle_paste(paste).await {
                    self.status_line.push(e.to_string(), StatusKind::LocalError)
                }
            }
            _ => (),
        }
        if hide_menu {
            self.menu_state = None;
        }
    }
    async fn handle_message(
        &mut self,
        id: usize,
        events: Vec<RemoteEvent>,
        terminal: &mut DefaultTerminal,
    ) -> Result<(), Box<dyn Error>> {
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
                    terminal.backend_mut().execute(CopyToClipboard {
                        content,
                        destination,
                    })?;
                }
                RemoteEvent::Disconnect => {
                    self.tiling_state.remove(id);
                }
                RemoteEvent::ErrorMessage(e) => self.status_line.push(e, StatusKind::RemoteError),
                RemoteEvent::Notification(text) => {
                    self.status_line.push(text, StatusKind::Notification)
                }
                RemoteEvent::PromptPassword(prompt, output) => {
                    self.password_prompts.push_back((
                        prompt,
                        Input::default(),
                        output,
                        Position::ORIGIN,
                    ));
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
    async fn handle_menu(&mut self, events: Vec<MenuEvent<Action>>) {
        if !events.is_empty() {
            self.menu_state = None;
        }
        for event in events {
            match event {
                MenuEvent::Selected(Action::Connect(id)) => {
                    let client_count = self.tiling_state.remotes.len();
                    if let Some(remote) = self.tiling_state.remotes.get_mut(id) {
                        remote.connect(client_count);
                    }
                }
                MenuEvent::Selected(Action::Disconnect(id)) => {
                    if let Some(remote) = self.tiling_state.remotes.get_mut(id) {
                        remote.disconnect();
                    }
                }
                MenuEvent::Selected(Action::Quit) => {
                    self.running = false;
                }
                MenuEvent::Selected(Action::Show(remote_id, window_id)) => {
                    self.tiling_state
                        .windows
                        .retain(|&x| x != (remote_id, window_id));
                    self.tiling_state.windows.push_front((remote_id, window_id))
                }
                MenuEvent::Selected(Action::Spawn(id)) => {
                    if let Some(remote) = self.tiling_state.remotes.get_mut(id) {
                        if let Err(e) = remote.spawn().await {
                            self.status_line.push(e.to_string(), StatusKind::LocalError);
                        }
                    }
                }
                MenuEvent::Selected(Action::Tiling(tiling)) => {
                    self.tiling = tiling;
                }
                MenuEvent::Selected(Action::SendF12) => {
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
                MenuEvent::Selected(Action::Swap) => {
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
    }
    fn draw(&mut self, frame: &mut Frame) {
        if let Some((_, _, _, position)) = self.password_prompts.front() {
            frame.set_cursor_position(*position);
        } else if let Some((x, y)) = self.cursor_position
            && self.menu_state.is_none()
        {
            frame.set_cursor_position((x, y + 1))
        }
        frame.render_widget(self, frame.area());
    }
    pub async fn run(&mut self, terminal: &mut DefaultTerminal) -> Result<(), Box<dyn Error>> {
        let mut events = EventStream::new();

        while self.running {
            terminal.draw(|frame| self.draw(frame))?.count;
            let mut beep = false;
            for remote in &mut self.tiling_state.remotes {
                match remote.check_and_beep().await {
                    Err(e) => self.status_line.push(e.to_string(), StatusKind::LocalError),
                    Ok(b) => beep |= b,
                }
            }
            if beep {
                terminal.backend_mut().execute(Print("\x07"))?;
            }

            match self
                .tiling_state
                .get_cursor(terminal.get_frame().area().as_size().into(), self.tiling)
            {
                None => self.cursor_position = None,
                Some((cursor, x, y)) => {
                    self.cursor_position = Some((x, y));
                    terminal
                        .backend_mut()
                        .execute(SetCursorStyle::from(cursor))?;
                }
            }

            let wait = sleep(Duration::from_millis(10));
            tokio::select! {
                biased;
                Some((id, events)) = self.tiling_state.next() => self.handle_message(id, events, terminal).await?,
                Some(event) = events.next() => self.handle_event(event?, terminal.get_frame().area().as_size().into()).await,
                _ = wait => (),
            }

            let menu_events: Vec<_> = self
                .menu_state
                .as_mut()
                .into_iter()
                .flat_map(|ms| ms.drain_events())
                .collect();
            self.handle_menu(menu_events).await;
        }
        Ok(())
    }
}

impl Widget for &mut App {
    fn render(self, area: Rect, buf: &mut Buffer)
    where
        Self: Sized,
    {
        let [menu_area, body_area, status_area] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Fill(1),
            Constraint::Length(1),
        ])
        .areas(area);
        "stwe"
            .bold()
            .into_centered_line()
            .blue()
            .on_gray()
            .render(menu_area, buf);
        self.tiling.render(body_area, buf, &mut self.tiling_state);
        self.status_line.render(status_area, buf);
        if let Some((prompt, state, _, position)) = self.password_prompts.front_mut() {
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
            *position = Position::new(
                popup.x + (state.visual_cursor().max(scroll) - scroll + 2) as u16,
                popup.y + 2,
            );
        }
        if let Some(menu_state) = self.menu_state.as_mut() {
            Menu::new()
                .default_style(Style::new().blue().on_gray())
                .render(menu_area, buf, menu_state);
        }
    }
}
