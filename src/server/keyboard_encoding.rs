use crossterm::event::{KeyCode, KeyModifiers};

fn unicode_key(ch: char, modifier: KeyModifiers) -> String {
    if ch != '\x1B' && modifier.is_empty() {
        format!("{}", ch)
    } else {
        format!("\x1B[{};{}u", ch.to_u32(), modifier.bits() + 1)
    }
}

fn special_key(number: u32, modifier: KeyModifiers) -> String {
    if modifier.is_empty() {
        format!("\x1B[{}~", number)
    } else {
        format!("\x1B[{};{}~", number, modifier.bits() + 1)
    }
}

fn application_special_key(
    ch: char,
    application_cursor_keys: bool,
    modifier: KeyModifiers,
) -> String {
    let initiator = if application_cursor_keys { "O" } else { "[" };
    if modifier.is_empty() {
        format!("\x1B{}{}", initiator, ch)
    } else {
        format!("\x1B{}{};{}", initiator, modifier.bits() + 1, ch)
    }
}

pub fn encode_key_press(
    key: KeyCode,
    modifier: u8,
    application_cursor_keys: bool,
) -> Option<Vec<u8>> {
    let mut output = Vec::new();
    let mut modifier = KeyModifiers::from_bits_truncate(modifier);
    modifier.remove(KeyModifiers::SUPER);
    modifier.remove(KeyModifiers::HYPER);

    if let KeyCode::Char(c) = key
        && c.is_ascii()
    {
        if !application_cursor_keys && modifier.contains(KeyModifiers::ALT) {
            modifier.remove(KeyModifiers::ALT);
            output.extend(b"\x1b")
        }
        if modifier.is_empty() || modifier == KeyModifiers::SHIFT {
            let mut buf = [0; 4];
            output.extend(c.encode_utf8(&mut buf).as_bytes());
        } else if modifier == KeyModifiers::CONTROL {
            output.extend(&[(c.to_u32() & 0x1f) as u8]);
        }
    } else {
        output.extend(
            match key {
                KeyCode::Backspace => unicode_key(0x7f as char, modifier),
                KeyCode::Enter => unicode_key('\r', modifier),
                KeyCode::Up => application_special_key('A', application_cursor_keys, modifier),
                KeyCode::Down => application_special_key('B', application_cursor_keys, modifier),
                KeyCode::Right => application_special_key('C', application_cursor_keys, modifier),
                KeyCode::Left => application_special_key('D', application_cursor_keys, modifier),
                KeyCode::Home => application_special_key('H', application_cursor_keys, modifier),
                KeyCode::End => application_special_key('F', application_cursor_keys, modifier),
                KeyCode::PageUp => special_key(5, modifier),
                KeyCode::PageDown => special_key(6, modifier),
                KeyCode::Tab => {
                    if modifier.is_empty() {
                        "\t".to_string()
                    } else if modifier == KeyModifiers::SHIFT {
                        "\x1bZ".to_string()
                    } else if modifier.contains(KeyModifiers::SHIFT) {
                        modifier.remove(KeyModifiers::SHIFT);
                        format!("\x1b9;{}Z", modifier.bits() + 1)
                    } else {
                        format!("\x1b9;{}u", modifier.bits() + 1)
                    }
                }
                KeyCode::BackTab => {
                    modifier.remove(KeyModifiers::SHIFT);
                    if modifier.is_empty() {
                        "\x1bZ".to_string()
                    } else {
                        format!("\x1b9;{}Z", modifier.bits() + 1)
                    }
                }
                KeyCode::Delete => special_key(3, modifier),
                KeyCode::Insert => special_key(2, modifier),
                KeyCode::F(n @ 1..=4) => {
                    if modifier.is_empty() {
                        format!("\x1BO{}", n)
                    } else {
                        format!("\x1BO{};{}", n, modifier.bits() + 1)
                    }
                }
                KeyCode::F(n) if n <= 12 => special_key(10 + (n as u32), modifier),
                KeyCode::Char(' ') if modifier == KeyModifiers::CONTROL => "\0".to_string(),
                KeyCode::Char(c) => unicode_key(c, modifier),
                KeyCode::Null => "\0".to_string(),
                KeyCode::Esc => unicode_key(0x1b as char, modifier),
                KeyCode::CapsLock
                | KeyCode::ScrollLock
                | KeyCode::NumLock
                | KeyCode::PrintScreen
                | KeyCode::Pause
                | KeyCode::Menu
                | KeyCode::KeypadBegin
                | KeyCode::Media(_)
                | KeyCode::Modifier(_)
                | KeyCode::F(_) => return None,
            }
            .into_bytes(),
        );
    }
    Some(output)
}
