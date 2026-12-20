use crossterm::event::{
    KeyCode, KeyModifiers, MediaKeyCode, ModifierKeyCode, MouseButton, MouseEventKind,
};
use eframe::egui::{Key, Modifiers, PointerButton, Vec2};

pub fn translate_modifiers(input: Modifiers) -> KeyModifiers {
    let mut output = KeyModifiers::empty();
    if input.alt {
        output.insert(KeyModifiers::ALT);
    }
    if input.ctrl {
        output.insert(KeyModifiers::CONTROL);
    }
    if input.shift {
        output.insert(KeyModifiers::SHIFT);
    }
    output
}

pub fn translate_button(input: PointerButton) -> Option<MouseButton> {
    match input {
        PointerButton::Primary => Some(MouseButton::Left),
        PointerButton::Secondary => Some(MouseButton::Right),
        PointerButton::Middle => Some(MouseButton::Middle),
        PointerButton::Extra1 => None,
        PointerButton::Extra2 => None,
    }
}

pub fn translate_delta(input: Vec2) -> Option<MouseEventKind> {
    if input.y < 0.0 {
        Some(MouseEventKind::ScrollDown)
    } else if input.y > 0.0 {
        Some(MouseEventKind::ScrollUp)
    } else if input.x < 0.0 {
        Some(MouseEventKind::ScrollLeft)
    } else if input.x > 0.0 {
        Some(MouseEventKind::ScrollRight)
    } else {
        None
    }
}

pub fn translate_key(key: Key, shift: bool) -> Option<KeyCode> {
    match key {
        Key::ArrowDown => Some(KeyCode::Down),
        Key::ArrowLeft => Some(KeyCode::Left),
        Key::ArrowRight => Some(KeyCode::Right),
        Key::ArrowUp => Some(KeyCode::Up),
        Key::Escape => Some(KeyCode::Esc),
        Key::Tab => Some(KeyCode::Tab),
        Key::Backspace => Some(KeyCode::Backspace),
        Key::Enter => Some(KeyCode::Enter),
        Key::Space => Some(KeyCode::Char(' ')),
        Key::Insert => Some(KeyCode::Insert),
        Key::Delete => Some(KeyCode::Delete),
        Key::Home => Some(KeyCode::Home),
        Key::End => Some(KeyCode::End),
        Key::PageUp => Some(KeyCode::PageUp),
        Key::PageDown => Some(KeyCode::PageDown),
        Key::Copy => None,
        Key::Cut => None,
        Key::Paste => None,
        Key::Colon => Some(KeyCode::Char(':')),
        Key::Comma => Some(KeyCode::Char(if shift { '<' } else { ',' })),
        Key::Backslash => Some(KeyCode::Char('\\')),
        Key::Slash => Some(KeyCode::Char('/')),
        Key::Pipe => Some(KeyCode::Char('|')),
        Key::Questionmark => Some(KeyCode::Char('?')),
        Key::Exclamationmark => Some(KeyCode::Char('!')),
        Key::OpenBracket => Some(KeyCode::Char('[')),
        Key::CloseBracket => Some(KeyCode::Char(']')),
        Key::OpenCurlyBracket => Some(KeyCode::Char('{')),
        Key::CloseCurlyBracket => Some(KeyCode::Char('}')),
        Key::Backtick => Some(KeyCode::Char(if shift { '~' } else { '`' })),
        Key::Minus => Some(KeyCode::Char(if shift { '_' } else { '-' })),
        Key::Period => Some(KeyCode::Char(if shift { '>' } else { '.' })),
        Key::Plus => Some(KeyCode::Char('+')),
        Key::Equals => Some(KeyCode::Char('=')),
        Key::Semicolon => Some(KeyCode::Char(';')),
        Key::Quote => Some(KeyCode::Char('"')),
        Key::Num0 => Some(KeyCode::Char(if shift { ')' } else { '0' })),
        Key::Num1 => Some(KeyCode::Char(if shift { '!' } else { '1' })),
        Key::Num2 => Some(KeyCode::Char(if shift { '@' } else { '2' })),
        Key::Num3 => Some(KeyCode::Char(if shift { '#' } else { '3' })),
        Key::Num4 => Some(KeyCode::Char(if shift { '$' } else { '4' })),
        Key::Num5 => Some(KeyCode::Char(if shift { '%' } else { '5' })),
        Key::Num6 => Some(KeyCode::Char(if shift { '^' } else { '6' })),
        Key::Num7 => Some(KeyCode::Char(if shift { '&' } else { '7' })),
        Key::Num8 => Some(KeyCode::Char(if shift { '*' } else { '8' })),
        Key::Num9 => Some(KeyCode::Char(if shift { '(' } else { '9' })),
        Key::A => Some(KeyCode::Char(if shift { 'A' } else { 'a' })),
        Key::B => Some(KeyCode::Char(if shift { 'B' } else { 'b' })),
        Key::C => Some(KeyCode::Char(if shift { 'C' } else { 'c' })),
        Key::D => Some(KeyCode::Char(if shift { 'D' } else { 'd' })),
        Key::E => Some(KeyCode::Char(if shift { 'E' } else { 'e' })),
        Key::F => Some(KeyCode::Char(if shift { 'F' } else { 'f' })),
        Key::G => Some(KeyCode::Char(if shift { 'G' } else { 'g' })),
        Key::H => Some(KeyCode::Char(if shift { 'H' } else { 'h' })),
        Key::I => Some(KeyCode::Char(if shift { 'I' } else { 'i' })),
        Key::J => Some(KeyCode::Char(if shift { 'J' } else { 'j' })),
        Key::K => Some(KeyCode::Char(if shift { 'K' } else { 'k' })),
        Key::L => Some(KeyCode::Char(if shift { 'L' } else { 'l' })),
        Key::M => Some(KeyCode::Char(if shift { 'M' } else { 'm' })),
        Key::N => Some(KeyCode::Char(if shift { 'N' } else { 'n' })),
        Key::O => Some(KeyCode::Char(if shift { 'O' } else { 'o' })),
        Key::P => Some(KeyCode::Char(if shift { 'P' } else { 'p' })),
        Key::Q => Some(KeyCode::Char(if shift { 'Q' } else { 'q' })),
        Key::R => Some(KeyCode::Char(if shift { 'R' } else { 'r' })),
        Key::S => Some(KeyCode::Char(if shift { 'S' } else { 's' })),
        Key::T => Some(KeyCode::Char(if shift { 'T' } else { 't' })),
        Key::U => Some(KeyCode::Char(if shift { 'U' } else { 'u' })),
        Key::V => Some(KeyCode::Char(if shift { 'V' } else { 'v' })),
        Key::W => Some(KeyCode::Char(if shift { 'W' } else { 'w' })),
        Key::X => Some(KeyCode::Char(if shift { 'X' } else { 'x' })),
        Key::Y => Some(KeyCode::Char(if shift { 'Y' } else { 'y' })),
        Key::Z => Some(KeyCode::Char(if shift { 'Z' } else { 'z' })),
        Key::F1 => Some(KeyCode::F(1)),
        Key::F2 => Some(KeyCode::F(2)),
        Key::F3 => Some(KeyCode::F(3)),
        Key::F4 => Some(KeyCode::F(4)),
        Key::F5 => Some(KeyCode::F(5)),
        Key::F6 => Some(KeyCode::F(6)),
        Key::F7 => Some(KeyCode::F(7)),
        Key::F8 => Some(KeyCode::F(8)),
        Key::F9 => Some(KeyCode::F(9)),
        Key::F10 => Some(KeyCode::F(10)),
        Key::F11 => Some(KeyCode::F(11)),
        Key::F12 => Some(KeyCode::F(12)),
        Key::F13 => Some(KeyCode::F(13)),
        Key::F14 => Some(KeyCode::F(14)),
        Key::F15 => Some(KeyCode::F(15)),
        Key::F16 => Some(KeyCode::F(16)),
        Key::F17 => Some(KeyCode::F(17)),
        Key::F18 => Some(KeyCode::F(18)),
        Key::F19 => Some(KeyCode::F(19)),
        Key::F20 => Some(KeyCode::F(20)),
        Key::F21 => Some(KeyCode::F(21)),
        Key::F22 => Some(KeyCode::F(22)),
        Key::F23 => Some(KeyCode::F(23)),
        Key::F24 => Some(KeyCode::F(24)),
        Key::F25 => Some(KeyCode::F(25)),
        Key::F26 => Some(KeyCode::F(26)),
        Key::F27 => Some(KeyCode::F(27)),
        Key::F28 => Some(KeyCode::F(28)),
        Key::F29 => Some(KeyCode::F(29)),
        Key::F30 => Some(KeyCode::F(30)),
        Key::F31 => Some(KeyCode::F(31)),
        Key::F32 => Some(KeyCode::F(32)),
        Key::F33 => Some(KeyCode::F(33)),
        Key::F34 => Some(KeyCode::F(34)),
        Key::F35 => Some(KeyCode::F(35)),
        Key::BrowserBack => None,
        Key::BrowserForward => None,
        Key::BrowserRefresh => None,
        Key::BrowserSearch => None,
        Key::BrowserHome => None,
        Key::BrowserFavorites => None,
        Key::BrowserStop => None,
        Key::MediaPlayPause => Some(KeyCode::Media(MediaKeyCode::PlayPause)),
        Key::MediaTrackNext => Some(KeyCode::Media(MediaKeyCode::TrackNext)),
        Key::MediaTrackPrevious => Some(KeyCode::Media(MediaKeyCode::TrackPrevious)),
        Key::MediaStop => Some(KeyCode::Media(MediaKeyCode::Stop)),
        Key::AudioVolumeMute => Some(KeyCode::Media(MediaKeyCode::MuteVolume)),
        Key::AudioVolumeDown => Some(KeyCode::Media(MediaKeyCode::LowerVolume)),
        Key::AudioVolumeUp => Some(KeyCode::Media(MediaKeyCode::RaiseVolume)),
        Key::LaunchMail => None,
        Key::LaunchApp1 => None,
        Key::LaunchApp2 => None,
        Key::ShiftLeft => Some(KeyCode::Modifier(ModifierKeyCode::LeftShift)),
        Key::ShiftRight => Some(KeyCode::Modifier(ModifierKeyCode::RightShift)),
        Key::ControlLeft => Some(KeyCode::Modifier(ModifierKeyCode::LeftControl)),
        Key::ControlRight => Some(KeyCode::Modifier(ModifierKeyCode::RightControl)),
        Key::AltLeft => Some(KeyCode::Modifier(ModifierKeyCode::LeftAlt)),
        Key::AltRight => Some(KeyCode::Modifier(ModifierKeyCode::RightAlt)),
        Key::SuperLeft => Some(KeyCode::Modifier(ModifierKeyCode::LeftSuper)),
        Key::SuperRight => Some(KeyCode::Modifier(ModifierKeyCode::RightSuper)),
        Key::IntlBackslash => None,
        Key::CapsLock => Some(KeyCode::CapsLock),
        Key::NumLock => Some(KeyCode::NumLock),
        Key::ScrollLock => Some(KeyCode::ScrollLock),
        Key::PrintScreen => Some(KeyCode::PrintScreen),
        Key::Pause => Some(KeyCode::Pause),
        Key::Menu => Some(KeyCode::Menu),
        Key::Fn => None,
        Key::Eject => None,
        Key::Help => None,
        Key::Power => None,
        Key::Sleep => None,
        Key::Clear => None,
    }
}
