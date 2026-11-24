use rustix::process::getuid;
use std::fmt::Display;
use std::path::PathBuf;

pub fn get_path_for_uid(uid: impl Display) -> String {
    format!("/run/user/{}/stwe.sock", uid)
}

pub fn get_path() -> PathBuf {
    PathBuf::from(get_path_for_uid(getuid()))
}
pub fn get_agent_sock_path() -> String {
    format!("/run/user/{}/stwe-ssh-agent.sock", getuid())
}
