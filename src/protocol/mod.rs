pub mod agent_protocol;
pub mod screen_protocol;
pub mod shell_protocol;
pub mod style_protocol;

use crate::protocol::agent_protocol::{AgentRequest, AgentResponse};
use serde::{Deserialize, Serialize};
use shell_protocol::{ShellRequest, ShellResponse};

#[derive(Serialize, Deserialize)]
pub enum Request {
    Agent(u32, AgentResponse),
    AgentOnServer(u32, AgentRequest),
    Shell(u16, ShellRequest),
    Spawn,
    Quit,
}

#[derive(Debug, Serialize, Deserialize, Eq, PartialEq)]
pub enum Response {
    Agent(u32, AgentRequest),
    AgentOnServer(u32, AgentResponse),
    Error(String),
    Shell(u16, Vec<ShellResponse>),
    Spawn(u16),
}
