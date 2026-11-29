use crate::client::action::Action;
use crate::client::remote_shell::Remote;
use crate::client::{Client, widget};
use crate::configuration::Tiling;
use crate::protocol::style_protocol::Size;
use crossterm::ExecutableCommand;
use crossterm::cursor::SetCursorStyle;
use crossterm::event::{Event, EventStream, KeyCode};
use crossterm::style::Print;
use futures::StreamExt;
use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::prelude::{StatefulWidget, Style, Stylize, Widget};
use ratatui::widgets::Padding;
use ratatui::{DefaultTerminal, Frame};
use std::error::Error;
use tui_menu::{Menu, MenuEvent, MenuItem, MenuState};

pub struct App {
    client: Client,
    menu_state: Option<MenuState<Action>>,
}

impl App {
    pub async fn new(
        remotes: Vec<Remote>,
        tiling: Tiling,
    ) -> Result<Self, Box<dyn Error + Send + Sync>> {
        Ok(Self {
            client: Client::new(remotes, tiling, " Press F12 for menu ").await?,
            menu_state: None,
        })
    }

    fn show_menu(&mut self) {
        let file_menus = MenuItem::group(
            "Remotes",
            self.client
                .remotes_menu()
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
                .chain(if self.client.can_swap_tiling() {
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
                } else if key.code == KeyCode::F(12) && key.modifiers.is_empty() {
                    self.show_menu()
                } else {
                    self.client.handle_key(key).await
                }
            }
            Event::Mouse(mouse) => {
                if mouse.row == 0 {
                    if self.menu_state.is_none() {
                        self.show_menu();
                    }
                } else {
                    self.menu_state = None;
                    if let Some((mouse, size)) =
                        widget::trim_coordinates(mouse, size, Padding::top(1))
                    {
                        self.client.handle_mouse(mouse, size).await;
                    }
                }
            }
            Event::Paste(paste) => {
                self.menu_state = None;
                self.client.handle_paste(paste).await;
            }
            _ => (),
        }
        if hide_menu {
            self.menu_state = None;
        }
    }

    async fn handle_menu(&mut self, events: Vec<MenuEvent<Action>>) {
        if !events.is_empty() {
            self.menu_state = None;
        }
        for event in events {
            match event {
                MenuEvent::Selected(action) => {
                    self.client.handle_menu(action).await;
                }
            }
        }
    }
    fn draw(&mut self, frame: &mut Frame) {
        frame.render_widget(&mut *self, frame.area());
        if let Some((position, _)) = self.client.cursor()
            && self.menu_state.is_none()
        {
            frame.set_cursor_position(position)
        }
    }
    pub async fn run(
        &mut self,
        terminal: &mut DefaultTerminal,
    ) -> Result<(), Box<dyn Error + Send + Sync>> {
        let mut events = EventStream::new();

        while self.client.running() {
            terminal.draw(|frame| self.draw(frame))?;
            if self.client.should_beep().await {
                terminal.backend_mut().execute(Print("\x07"))?;
            }
            if let Some((_, cursor)) = self.client.cursor() {
                terminal
                    .backend_mut()
                    .execute(SetCursorStyle::from(cursor))?;
            }

            tokio::select! {
                Some((id, events)) = self.client.next() => self.client.handle_message(id, events, terminal).await?,
                Some(event) = events.next() => self.handle_event(event?, terminal.get_frame().area().as_size().into()).await,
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
        let [menu_area, client_area] =
            Layout::vertical([Constraint::Length(1), Constraint::Fill(1)]).areas(area);
        "stwe"
            .bold()
            .into_centered_line()
            .blue()
            .on_gray()
            .render(menu_area, buf);
        self.client.render(client_area, buf);
        if let Some(menu_state) = self.menu_state.as_mut() {
            Menu::new()
                .default_style(Style::new().blue().on_gray())
                .render(menu_area, buf, menu_state);
        }
    }
}
