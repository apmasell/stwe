use crate::client::action::Action;
use crate::configuration::Tiling;
use crate::gui::menu::Menu;
use crate::gui::{InterfaceAction, UserAction};
use eframe::egui::Ui;
use eframe::{Frame, egui};
use egui_ratatui::RataguiBackend;
use ratatui::Terminal;
use soft_ratatui::EmbeddedGraphics;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;
use tokio::sync::mpsc::error::TryRecvError;

pub struct App {
    pub(super) user_events: mpsc::Sender<UserAction>,
    pub(super) terminal: Arc<Mutex<Terminal<RataguiBackend<EmbeddedGraphics>>>>,
    pub(super) remote_menus: Arc<Mutex<(bool, Vec<Menu>)>>,
    pub(super) interface_events: mpsc::Receiver<InterfaceAction>,
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut Frame) {
        egui::Panel::top("top_panel").show_inside(ui, |ui| {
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
                            output = Some(Action::Tiling(tiling));
                        }
                    }
                    if guard.0 {
                        if ui.button("Swap").clicked() {
                            output = Some(Action::Swap);
                        }
                    }
                });
                if let Some(action) = output {
                    if self
                        .user_events
                        .blocking_send(UserAction::Action(action))
                        .is_err()
                    {
                        ui.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            });
        });
        egui::CentralPanel::default().show_inside(ui, |ui| {
            ui.add(
                self.terminal
                    .lock()
                    .expect("Failed to get terminal")
                    .backend_mut(),
            );
            let size = ui.available_size();
            ui.input(|i| {
                if self
                    .user_events
                    .blocking_send(UserAction::Events(i.events.clone(), size))
                    .is_err()
                {
                    ui.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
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
