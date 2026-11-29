#![feature(io_error_input_output_error)]
#![feature(char_to_u32)]

pub mod client;
pub mod configuration;
pub mod gui;
pub mod packet;
pub mod paths;
pub mod protocol;
pub mod server;
pub mod tui;

use crate::configuration::Configuration;
use clap::Parser;
use project_dirs::Directory;
use std::error::Error;
use std::fs;
use std::io::ErrorKind;

#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
struct Args {
    /// Start as a server
    #[arg(short, long)]
    server: bool,
    /// Start as a GUI client
    #[arg(long)]
    gui: bool,
    /// Do not connect to any servers marked for automatic connection on startup, including the local server
    #[arg(long)]
    skip_auto_connect: bool,
    /// Print the path to the configuration file and exit
    #[arg(long)]
    show_config_path: bool,
}

fn main() -> Result<(), Box<dyn Error + Send + Sync>> {
    let args = Args::parse();
    if args.server {
        tokio::runtime::Runtime::new()?.block_on(server::start())
    } else {
        let config_path = project_dirs::Project::new("name", "apmasell", "stwe")
            .project_dirs()
            .user
            .get(&Directory::Config)
            .cloned()
            .map(|mut path| {
                path.push("config.toml");
                path
            });
        if args.show_config_path {
            println!(
                "{}",
                config_path
                    .expect("Unable to determine configuration path")
                    .display()
            );
            return Ok(());
        }
        let configuration = if let Some(config) = config_path {
            match fs::read(config) {
                Ok(data) => toml::from_slice(&data)?,
                Err(e) if e.kind() == ErrorKind::NotFound => Configuration::default(),
                Err(e) => return Err(e.into()),
            }
        } else {
            Configuration::default()
        };
        if args.gui {
            gui::start(configuration, args.skip_auto_connect)
        } else {
            tokio::runtime::Runtime::new()?
                .block_on(tui::start(configuration, args.skip_auto_connect))
        }
    }
}
