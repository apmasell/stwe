use crate::configuration::Tiling;

#[derive(Copy, Clone, Eq, PartialEq)]
pub enum Action {
    Connect(usize),
    Disconnect(usize),
    Quit,
    Show(usize, u16),
    Spawn(usize),
    Tiling(Tiling),
    SendF12,
    Swap,
}
