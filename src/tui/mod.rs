use crate::configuration::Configuration;
use app::App;
use crossterm::ExecutableCommand;
use crossterm::event::{
    DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
};
use std::error::Error;

pub mod app;

pub async fn start(
    configuration: Configuration,
    skip_auto_connect: bool,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    let (remotes, tiling) = configuration.into_remotes_and_tiling(skip_auto_connect);
    let mut app = App::new(remotes, tiling).await?;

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
