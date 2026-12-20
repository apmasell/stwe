pub mod app;
pub mod menu;
pub mod ratagui_backend;
pub mod translators;

use crate::client::action::Action;
use crate::client::remote_shell::RemoteEvent;
use crate::client::{Client, ClipboardWriter};
use crate::configuration::Configuration;
use crate::gui::ratagui_backend::RataguiBackend;
use crate::protocol::style_protocol::Cursor;
use app::App;
use crossterm::clipboard::ClipboardSelection;
use crossterm::event::{
    KeyEvent, KeyEventKind, KeyEventState, KeyModifiers, MouseEvent, MouseEventKind,
};
use eframe::egui;
use eframe::egui::{Context, Event, Vec2};
use futures::StreamExt;
use ratatui::Terminal;
use ratatui::layout::Position;
use soft_ratatui::rusttype::Font;
use soft_ratatui::{CursorStyle, EmbeddedTTF, SoftBackend};
use std::error::Error;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

enum UserAction {
    Action(Action),
    Events(Vec<Event>, Vec2),
    Font(FontSize),
}
enum InterfaceAction {
    ClipboardWrite(String),
}
enum FontSize {
    Increase,
    Decrease,
    Reset,
}

pub fn start(
    configuration: Configuration,
    skip_auto_connect: bool,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("stwe")
            .with_app_id("name.masella.Stwe")
            .with_maximized(true),
        clipboard_shortcuts: false,
        ..Default::default()
    };

    let default_font_size = configuration.font_size.unwrap_or(10).max(6);
    let font_regular =
        Font::try_from_bytes(include_bytes!("../../fonts/LiberationMono-Regular.ttf")).unwrap();
    let font_italic =
        Font::try_from_bytes(include_bytes!("../../fonts/LiberationMono-Italic.ttf")).unwrap();
    let font_bold =
        Font::try_from_bytes(include_bytes!("../../fonts/LiberationMono-Bold.ttf")).unwrap();
    let soft_backend = SoftBackend::<EmbeddedTTF>::new(
        100,
        50,
        10,
        font_regular,
        Some(font_bold),
        Some(font_italic),
    );
    let backend = RataguiBackend::new("soft_rat", soft_backend);
    let terminal = Arc::new(Mutex::new(Terminal::new(backend)?));
    let (remotes, tiling) = configuration.into_remotes_and_tiling(skip_auto_connect);
    let remote_menus = Arc::new(Mutex::new((false, Vec::new())));

    let runtime = tokio::runtime::Runtime::new()?;
    let (context_tx, context_rx) = tokio::sync::oneshot::channel::<Context>();
    let (interface_events, user_events) = {
        let (mut interface_tx, interface_rx) = mpsc::channel(50);
        let (user_tx, mut user_rx) = mpsc::channel(50);
        let terminal = terminal.clone();
        let remote_menus = remote_menus.clone();
        runtime.spawn(async move {
            let context = context_rx.await.expect("Failed to receive context");
            let mut client = Client::new(remotes, tiling, "")
                .await
                .expect("Failed to create client");
            let mut last_mouse_position = Position::ORIGIN;
            let mut last_mouse_button = None;
            let mut font_size_change = Some(FontSize::Reset);
            while client.running() {
                enum Input {
                    User(UserAction),
                    Server(usize, Vec<RemoteEvent>),
                }
                let size = {
                    let mut terminal = terminal.lock().expect("Failed to lock terminal");
                    if let Some(change) = font_size_change {
                        let font_size = (match change {
                            FontSize::Increase => {
                                terminal.backend_mut().soft_backend.raster_backend.font_size as f32
                                    + context.pixels_per_point()
                            }
                            FontSize::Decrease => {
                                terminal.backend_mut().soft_backend.raster_backend.font_size as f32
                                    - context.pixels_per_point()
                            }
                            FontSize::Reset => {
                                default_font_size as f32 * context.pixels_per_point()
                            }
                        } as u32)
                            .max(6);
                        terminal.backend_mut().soft_backend.set_font_size(font_size);
                    }
                    font_size_change = None;

                    let size = terminal
                        .draw(|frame| {
                            frame.render_widget(&mut client, frame.area());
                            if let Some((position, _)) = client.cursor() {
                                frame.set_cursor_position(position);
                            }
                        })
                        .expect("Failed to draw")
                        .area
                        .as_size();
                    if let Some((_, style)) = client.cursor() {
                        terminal.backend_mut().soft_backend.cursor_config.style = match style {
                            Cursor::Block | Cursor::BlinkingBlock => CursorStyle::Outline,
                            Cursor::BlinkingUnderline | Cursor::Underline => CursorStyle::Underline,
                            Cursor::BlinkingBeam | Cursor::Beam => CursorStyle::Japanese,
                        };
                        terminal.backend_mut().soft_backend.cursor_config.blink = match style {
                            Cursor::BlinkingBlock
                            | Cursor::BlinkingUnderline
                            | Cursor::BlinkingBeam => true,
                            Cursor::Block | Cursor::Underline | Cursor::Beam => false,
                        };
                    }
                    size
                };
                context.request_repaint();

                if client.should_beep().await {
                    tokio::task::spawn_blocking(|| {
                        let _ = actually_beep::beep_with_hz_and_millis(440, 200);
                    });
                }

                let event = tokio::select! {
                    Some((id, events)) = client.next() => Input::Server(id, events),
                    Some(user_action) = user_rx.recv() => Input::User(user_action),
                };
                match event {
                    Input::Server(id, events) => {
                        client
                            .handle_message(id, events, &mut interface_tx)
                            .await
                            .expect("Failed to handle message");
                    }
                    Input::User(UserAction::Action(action)) => client.handle_menu(action).await,
                    Input::User(UserAction::Events(events, pixel_size)) => {
                        for event in events {
                            match event {
                                Event::Copy => {}
                                Event::Cut => {}
                                Event::Paste(text) => client.handle_paste(text).await,
                                Event::Text(_) => {}
                                Event::Key {
                                    key,
                                    modifiers,
                                    pressed,
                                    repeat,
                                    ..
                                } => {
                                    let Some(code) =
                                        translators::translate_key(key, modifiers.shift)
                                    else {
                                        continue;
                                    };
                                    client
                                        .handle_key(KeyEvent {
                                            code,
                                            modifiers: translators::translate_modifiers(modifiers),
                                            kind: if repeat {
                                                KeyEventKind::Repeat
                                            } else if pressed {
                                                KeyEventKind::Press
                                            } else {
                                                KeyEventKind::Release
                                            },
                                            state: KeyEventState::empty(),
                                        })
                                        .await;
                                }
                                Event::PointerMoved(pos) => {
                                    last_mouse_position = Position::new(
                                        (pos.x / pixel_size.x * size.width as f32) as u16,
                                        (pos.y / pixel_size.y * size.height as f32) as u16,
                                    );
                                    client
                                        .handle_mouse(
                                            MouseEvent {
                                                kind: last_mouse_button
                                                    .map(|b| MouseEventKind::Drag(b))
                                                    .unwrap_or(MouseEventKind::Moved),
                                                column: last_mouse_position.x,
                                                row: last_mouse_position.y,
                                                modifiers: KeyModifiers::empty(),
                                            },
                                            size.into(),
                                        )
                                        .await;
                                }
                                Event::MouseMoved(_) => {}
                                Event::PointerButton {
                                    pos,
                                    button,
                                    pressed,
                                    modifiers,
                                } => {
                                    if let Some(button) = translators::translate_button(button) {
                                        last_mouse_button =
                                            if pressed { Some(button) } else { None };
                                        client
                                            .handle_mouse(
                                                MouseEvent {
                                                    kind: if pressed {
                                                        MouseEventKind::Down(button)
                                                    } else {
                                                        MouseEventKind::Up(button)
                                                    },
                                                    column: (pos.x / pixel_size.x
                                                        * size.width as f32)
                                                        as u16,
                                                    row: (pos.y / pixel_size.y * size.height as f32)
                                                        as u16,
                                                    modifiers: translators::translate_modifiers(
                                                        modifiers,
                                                    ),
                                                },
                                                size.into(),
                                            )
                                            .await;
                                    }
                                }
                                Event::PointerGone => {
                                    if let Some(button) = last_mouse_button {
                                        client
                                            .handle_mouse(
                                                MouseEvent {
                                                    kind: MouseEventKind::Up(button),
                                                    column: last_mouse_position.x,
                                                    row: last_mouse_position.y,
                                                    modifiers: KeyModifiers::empty(),
                                                },
                                                size.into(),
                                            )
                                            .await;
                                        last_mouse_button = None;
                                    }
                                }
                                Event::Zoom(_) => {}
                                Event::Rotate(_) => {}
                                Event::Ime(_) => {}
                                Event::Touch { .. } => {}
                                Event::MouseWheel {
                                    delta, modifiers, ..
                                } => {
                                    if let Some(kind) = translators::translate_delta(delta) {
                                        client
                                            .handle_mouse(
                                                MouseEvent {
                                                    kind,
                                                    column: last_mouse_position.x,
                                                    row: last_mouse_position.y,
                                                    modifiers: translators::translate_modifiers(
                                                        modifiers,
                                                    ),
                                                },
                                                size.into(),
                                            )
                                            .await;
                                    }
                                }
                                Event::WindowFocused(_) => {}
                                Event::AccessKitActionRequest(_) => {}
                                Event::PasteImage(_) => {}
                                Event::MiddleClickPaste { .. } => {}
                                Event::ModifiersChanged(_) => {}
                            }
                        }
                    }
                    Input::User(UserAction::Font(size)) => {
                        font_size_change = Some(size);
                    }
                }
                let mut guard = remote_menus.lock().expect("Failed to lock menu");
                *guard = (client.can_swap_tiling(), client.remotes_menu().collect());
            }
        });
        (interface_rx, user_tx)
    };
    eframe::run_native(
        "stwe",
        options,
        Box::new(|cc| {
            context_tx
                .send(cc.egui_ctx.clone())
                .map_err(|_| "Failed to synchronize context")?;
            Ok(Box::new(App {
                interface_events,
                remote_menus,
                user_events,
                terminal,
            }))
        }),
    )?;
    Ok(())
}

impl ClipboardWriter for mpsc::Sender<InterfaceAction> {
    async fn copy_contents(
        &mut self,
        _destination: ClipboardSelection,
        content: String,
    ) -> Result<(), Box<dyn Error + Send + Sync>> {
        self.send(InterfaceAction::ClipboardWrite(content)).await?;
        Ok(())
    }
}
