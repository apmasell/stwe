use crate::client::action::Action;
use crate::configuration::Tiling;
use crate::gui::menu::Menu;
use crate::gui::ratagui_backend::RataguiBackend;
use crate::gui::{FontSize, InterfaceAction, UserAction};
use eframe::egui::Ui;
use eframe::{Frame, egui};
use ratatui::Terminal;
use soft_ratatui::EmbeddedTTF;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;
use tokio::sync::mpsc::error::TryRecvError;

pub struct App {
    pub(super) user_events: mpsc::Sender<UserAction>,
    pub(super) terminal: Arc<Mutex<Terminal<RataguiBackend<EmbeddedTTF>>>>,
    pub(super) remote_menus: Arc<Mutex<(bool, Vec<Menu>)>>,
    pub(super) interface_events: mpsc::Receiver<InterfaceAction>,
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut Frame) {
        egui::Panel::top("top_panel").show(ui, |ui| {
            egui::containers::menu::MenuBar::new().ui(ui, |ui| {
                let mut output = None;
                let guard = self
                    .remote_menus
                    .lock()
                    .expect("Failed to get remote menus");
                ui.menu_button("Remotes", |ui| {
                    for menu in &guard.1 {
                        menu.show_menu(ui, &mut output);
                    }
                    if ui.button("Quit").clicked() {
                        ui.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
                ui.menu_button("Window", |ui| {
                    for tiling in [Tiling::Single, Tiling::Horizontal, Tiling::Vertical] {
                        if ui.button(tiling.name()).clicked() {
                            output = Some(UserAction::Action(Action::Tiling(tiling)));
                        }
                    }
                    if guard.0 {
                        if ui.button("Swap").clicked() {
                            output = Some(UserAction::Action(Action::Swap));
                        }
                    }
                    if ui.button("Increase Font Size").clicked() {
                        output = Some(UserAction::Font(FontSize::Increase));
                    }
                    if ui.button("Decrease Font Size").clicked() {
                        output = Some(UserAction::Font(FontSize::Decrease));
                    }
                    if ui.button("Reset Font Size").clicked() {
                        output = Some(UserAction::Font(FontSize::Reset));
                    }
                });
                if let Some(action) = output {
                    if self.user_events.blocking_send(action).is_err() {
                        ui.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            });
        });
        egui::CentralPanel::default().show(ui, |ui| {
            ui.add(
                self.terminal
                    .lock()
                    .expect("Failed to get terminal")
                    .backend_mut(),
            );
            let size = ui.available_size();
            if !ui.egui_wants_keyboard_input() {
                ui.input(|i| {
                    if self
                        .user_events
                        .blocking_send(UserAction::Events(i.events.clone(), size))
                        .is_err()
                    {
                        ui.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
            }
        });
        match self.interface_events.try_recv() {
            Ok(InterfaceAction::ClipboardWrite(contents)) => ui.copy_text(contents),
            Err(TryRecvError::Empty) => (),
            Err(TryRecvError::Disconnected) => {
                ui.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
}
