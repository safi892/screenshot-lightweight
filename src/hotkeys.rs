use global_hotkey::hotkey::{Code, HotKey, Modifiers};

pub fn parse_ctrl_shift_hotkey(value: &str) -> Option<HotKey> {
    let parts: Vec<_> = value.split('+').map(str::trim).collect();
    if parts.len() != 3
        || !parts[0].eq_ignore_ascii_case("ctrl")
        || !parts[1].eq_ignore_ascii_case("shift")
    {
        return None;
    }

    let mut chars = parts[2].chars();
    let key = chars.next()?.to_ascii_uppercase();
    if chars.next().is_some() {
        return None;
    }

    let code = match key {
        'A' => Code::KeyA,
        'B' => Code::KeyB,
        'C' => Code::KeyC,
        'D' => Code::KeyD,
        'E' => Code::KeyE,
        'F' => Code::KeyF,
        'G' => Code::KeyG,
        'H' => Code::KeyH,
        'I' => Code::KeyI,
        'J' => Code::KeyJ,
        'K' => Code::KeyK,
        'L' => Code::KeyL,
        'M' => Code::KeyM,
        'N' => Code::KeyN,
        'O' => Code::KeyO,
        'P' => Code::KeyP,
        'Q' => Code::KeyQ,
        'R' => Code::KeyR,
        'S' => Code::KeyS,
        'T' => Code::KeyT,
        'U' => Code::KeyU,
        'V' => Code::KeyV,
        'W' => Code::KeyW,
        'X' => Code::KeyX,
        'Y' => Code::KeyY,
        'Z' => Code::KeyZ,
        '0' => Code::Digit0,
        '1' => Code::Digit1,
        '2' => Code::Digit2,
        '3' => Code::Digit3,
        '4' => Code::Digit4,
        '5' => Code::Digit5,
        '6' => Code::Digit6,
        '7' => Code::Digit7,
        '8' => Code::Digit8,
        '9' => Code::Digit9,
        _ => return None,
    };

    Some(HotKey::new(
        Some(Modifiers::CONTROL | Modifiers::SHIFT),
        code,
    ))
}

#[cfg(test)]
mod tests {
    use super::parse_ctrl_shift_hotkey;

    #[test]
    fn parses_default_shortcuts_case_insensitively() {
        assert!(parse_ctrl_shift_hotkey("Ctrl+Shift+X").is_some());
        assert!(parse_ctrl_shift_hotkey("ctrl + shift + f").is_some());
    }

    #[test]
    fn rejects_unsupported_shortcut_syntax() {
        assert!(parse_ctrl_shift_hotkey("Alt+X").is_none());
        assert!(parse_ctrl_shift_hotkey("Ctrl+Shift+F12").is_none());
    }
}
