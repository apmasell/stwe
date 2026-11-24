use crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use std::fmt::Write;
use termpane::{MouseProtocolEncoding, MouseProtocolMode};

pub fn handle_mouse(
    mode: MouseProtocolMode,
    encoding: MouseProtocolEncoding,
    event: MouseEvent,
) -> Option<String> {
    match (mode, event.kind) {
        (MouseProtocolMode::None, _) => None,
        (_, MouseEventKind::Down(button)) => mouse_down(encoding, button, event, false),
        (
            MouseProtocolMode::PressRelease
            | MouseProtocolMode::ButtonMotion
            | MouseProtocolMode::AnyMotion
            | MouseProtocolMode::AnyEvent,
            MouseEventKind::Drag(button),
        ) => mouse_down(encoding, button, event, true),
        (MouseProtocolMode::Press, _) => None,
        (_, MouseEventKind::Up(button)) => mouse_up(encoding, Some(button), event),
        (MouseProtocolMode::AnyEvent | MouseProtocolMode::AnyMotion, MouseEventKind::Moved) => {
            mouse_up(encoding, None, event)
        }
        (_, MouseEventKind::ScrollUp) => mouse_scroll(encoding, 64, event),
        (_, MouseEventKind::ScrollDown) => mouse_scroll(encoding, 65, event),
        (_, MouseEventKind::ScrollLeft) => mouse_scroll(encoding, 66, event),
        (_, MouseEventKind::ScrollRight) => mouse_scroll(encoding, 67, event),
        _ => None,
    }
}

trait EncodeCoordinate {
    fn encode(coordinate: u16, buffer: &mut String) -> Option<()>;
}

struct X10Coordinate;

struct Utf8Coordinate;

impl EncodeCoordinate for X10Coordinate {
    fn encode(coordinate: u16, buffer: &mut String) -> Option<()> {
        if coordinate > 223 {
            None
        } else {
            write!(buffer, "{:02}", coordinate + 33).unwrap();
            Some(())
        }
    }
}

impl EncodeCoordinate for Utf8Coordinate {
    fn encode(coordinate: u16, buffer: &mut String) -> Option<()> {
        if coordinate >= 0x800 {
            None
        } else {
            write!(buffer, "{}", char::from_u32(coordinate as u32 + 33)?).unwrap();
            Some(())
        }
    }
}

fn encode_normal_click<T: EncodeCoordinate>(mode: u8, event: MouseEvent) -> Option<String> {
    let mut buffer = format!("\x1B[M{}", (mode + 32) as char);
    T::encode(event.column, &mut buffer);
    T::encode(event.row, &mut buffer);
    Some(buffer)
}

fn mouse_mode(button: MouseButton, modifiers: KeyModifiers) -> u8 {
    (match button {
        MouseButton::Left => 0,
        MouseButton::Right => 2,
        MouseButton::Middle => 1,
    }) + modifiers.bits()
        << 2
}

fn mouse_down(
    encoding: MouseProtocolEncoding,
    button: MouseButton,
    event: MouseEvent,
    drag: bool,
) -> Option<String> {
    let mode = mouse_mode(button, event.modifiers);
    match encoding {
        MouseProtocolEncoding::Default => encode_normal_click::<X10Coordinate>(mode, event),
        MouseProtocolEncoding::Sgr => Some(format!(
            "\x1b[<{};{};{}M",
            mode | if drag { 32 } else { 0 },
            event.column + 1,
            event.row + 1
        )),
        MouseProtocolEncoding::Urxvt => {
            if drag {
                None
            } else {
                Some(format!(
                    "\x1b[{};{};{}M",
                    mode + 32,
                    event.column + 1,
                    event.row + 1
                ))
            }
        }
        MouseProtocolEncoding::Utf8 => encode_normal_click::<Utf8Coordinate>(mode, event),
    }
}

fn mouse_up(
    encoding: MouseProtocolEncoding,
    button: Option<MouseButton>,
    event: MouseEvent,
) -> Option<String> {
    {
        match encoding {
            MouseProtocolEncoding::Default => {
                encode_normal_click::<X10Coordinate>(3 | event.modifiers.bits() << 2, event)
            }
            MouseProtocolEncoding::Sgr => Some(format!(
                "\x1b[<{};{};{}m",
                match button {
                    Some(button) => mouse_mode(button, event.modifiers),
                    None => 32 | event.modifiers.bits() << 4,
                },
                event.column + 1,
                event.row + 1
            )),
            MouseProtocolEncoding::Urxvt => None,
            MouseProtocolEncoding::Utf8 => {
                encode_normal_click::<Utf8Coordinate>(3 | event.modifiers.bits() << 2, event)
            }
        }
    }
}

fn mouse_scroll(encoding: MouseProtocolEncoding, button: u8, event: MouseEvent) -> Option<String> {
    let mode = button | event.modifiers.bits() << 4;
    match encoding {
        MouseProtocolEncoding::Default => encode_normal_click::<X10Coordinate>(mode, event),
        MouseProtocolEncoding::Sgr => Some(format!(
            "\x1b[<{};{};{}M",
            mode,
            event.column + 1,
            event.row + 1
        )),
        MouseProtocolEncoding::Urxvt => None,
        MouseProtocolEncoding::Utf8 => encode_normal_click::<Utf8Coordinate>(mode, event),
    }
}
