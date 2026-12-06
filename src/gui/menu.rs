use crate::client::MenuBuilder;
use crate::client::action::Action;
use crate::gui::UserAction;
use eframe::egui::Ui;
use std::borrow::Cow;

pub enum Menu {
    Item(Cow<'static, str>, Action),
    SubMenu(Cow<'static, str>, Vec<Menu>),
}

impl Menu {
    pub(super) fn show_menu(&self, ui: &mut Ui, output: &mut Option<UserAction>) {
        match self {
            Menu::Item(name, action) => {
                if ui.button(name.as_ref()).clicked() {
                    *output = Some(UserAction::Action(*action));
                    ui.close();
                }
            }
            Menu::SubMenu(name, children) => {
                ui.menu_button(name.as_ref(), |ui| {
                    for child in children {
                        child.show_menu(ui, output)
                    }
                });
            }
        }
    }
}

impl MenuBuilder for Menu {
    fn single(name: Cow<'static, str>, action: Action) -> Self {
        Menu::Item(name, action)
    }

    fn submenu(name: Cow<'static, str>, items: Vec<Self>) -> Self {
        Menu::SubMenu(name, items)
    }
}
