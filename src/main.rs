#![feature(io_error_input_output_error)]
#![feature(char_to_u32)]

pub mod configuration;
pub mod packet;
pub mod paths;
pub mod protocol;
pub mod server;
pub mod tui;

use crate::configuration::Configuration;
use clap::Parser;
use project_dirs::Directory;
use std::error::Error;
use std::io::ErrorKind;
use tokio::fs;

#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
struct Args {
    /// Start as a server
    #[arg(short, long)]
    server: bool,
    /// Do not connect to any servers marked for automatic connection on startup, including the local server
    #[arg(long)]
    skip_auto_connect: bool,
    /// Print the path to the configuration file and exit
    #[arg(long)]
    show_config_path: bool,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let args = Args::parse();
    if args.server {
        server::start().await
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
            match fs::read(config).await {
                Ok(data) => toml::from_slice(&data)?,
                Err(e) if e.kind() == ErrorKind::NotFound => Configuration::default(),
                Err(e) => return Err(e.into()),
            }
        } else {
            Configuration::default()
        };
        tui::start(configuration, args.skip_auto_connect).await
    }
}
