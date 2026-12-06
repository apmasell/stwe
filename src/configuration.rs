use crate::client::remote_shell::Remote;
use crate::paths::get_path;
use serde::Deserialize;
use std::fmt::{Display, Formatter, Write};
use std::iter::once;
use std::path::PathBuf;

#[derive(Clone, Deserialize)]
#[serde(rename_all = "kebab-case", untagged)]
pub enum RemoteAccess {
    Socket {
        socket: PathBuf,
        #[serde(default)]
        connect_on_start: bool,
    },
    Ssh {
        host: String,
        #[serde(default)]
        port: Option<u16>,
        #[serde(default)]
        user: Option<String>,
        #[serde(default)]
        connect_on_start: bool,
    },
}
#[derive(Copy, Clone, Eq, PartialEq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Tiling {
    Single,
    Vertical,
    Horizontal,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub struct Configuration {
    #[serde(default)]
    pub font_size: Option<u32>,
    #[serde(default)]
    pub remote: Vec<RemoteAccess>,
    #[serde(default)]
    pub tiling: Tiling,
}
impl Configuration {
    pub fn into_remotes_and_tiling(self, skip_auto_connect: bool) -> (Vec<Remote>, Tiling) {
        let remote_count = self.remote.len() + 1;
        (
            once(RemoteAccess::Socket {
                socket: get_path(),
                connect_on_start: true,
            })
            .chain(self.remote.into_iter())
            .enumerate()
            .map(|(index, access)| Remote::new(index, access, skip_auto_connect, remote_count))
            .collect(),
            self.tiling,
        )
    }
}
impl Display for RemoteAccess {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            RemoteAccess::Socket { socket, .. } => {
                if socket.components().count() > 4
                    && let Some(filename) = socket.file_name()
                {
                    filename.display().fmt(f)
                } else {
                    socket.display().fmt(f)
                }
            }
            RemoteAccess::Ssh {
                host, port, user, ..
            } => {
                if let Some(user) = user {
                    user.fmt(f)?;
                    f.write_char('@')?;
                }
                host.fmt(f)?;
                if let Some(port) = port.clone().filter(|&port| port != 22) {
                    f.write_char(':')?;
                    Display::fmt(&port, f)?;
                }
                Ok(())
            }
        }
    }
}
impl Tiling {
    pub fn name(&self) -> &'static str {
        match self {
            Tiling::Single => "Single",
            Tiling::Vertical => "Vertical",
            Tiling::Horizontal => "Horizontal",
        }
    }
    pub fn can_swap(&self) -> bool {
        self != &Tiling::Single
    }
}
impl Default for Tiling {
    fn default() -> Self {
        Tiling::Single
    }
}
