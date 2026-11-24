use crate::configuration::{Configuration, RemoteAccess};
use crate::paths::get_path;
use crate::tui::remote_shell::Remote;
use app::App;
use crossterm::ExecutableCommand;
use crossterm::event::{
    DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
};
use std::error::Error;
use std::iter::once;

pub mod action;
pub mod app;
pub mod notifications;
pub mod remote_shell;
pub mod tiling;
pub mod widget;

pub async fn start(
    configuration: Configuration,
    skip_auto_connect: bool,
) -> Result<(), Box<dyn Error>> {
    let remote_count = configuration.remote.len() + 1;
    let mut app = App::new(
        once(RemoteAccess::Socket {
            socket: get_path(),
            connect_on_start: true,
        })
        .chain(configuration.remote.into_iter())
        .enumerate()
        .map(|(index, access)| Remote::new(index, access, skip_auto_connect, remote_count))
        .collect(),
        configuration.tiling,
    )
    .await?;

    let mut terminal = ratatui::init();
    terminal
        .backend_mut()
        .execute(EnableMouseCapture)?
        .execute(EnableBracketedPaste)?;
    let result = app.run(&mut terminal).await;
    terminal
        .backend_mut()
        .execute(DisableMouseCapture)?
        .execute(DisableBracketedPaste)?;
    ratatui::restore();
    result
}
