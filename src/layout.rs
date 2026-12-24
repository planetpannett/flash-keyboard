//! The AK820 Pro as it really looks: `(key, label, x, y, width)` in key widths.
//! Based on ak820-rs (MIT), corrected from a photo of the keyboard.

/// Size of the whole drawing.
pub const SIZE: (f32, f32) = (16.45, 6.45);
/// Middle of the volume dial, and its radius.
pub const DIAL: (f32, f32, f32) = (15.9, 0.47, 0.55);
/// Top left of the little screen.
pub const SCREEN: (f32, f32) = (15.4, 4.4);

pub const LAYOUT: &[(&str, &str, f32, f32, f32)] = &[
    ("esc", "Esc", 0.0, 0.0, 1.0),
    ("f1", "F1", 1.25, 0.0, 1.0),
    ("f2", "F2", 2.25, 0.0, 1.0),
    ("f3", "F3", 3.25, 0.0, 1.0),
    ("f4", "F4", 4.25, 0.0, 1.0),
    ("f5", "F5", 5.5, 0.0, 1.0),
    ("f6", "F6", 6.5, 0.0, 1.0),
    ("f7", "F7", 7.5, 0.0, 1.0),
    ("f8", "F8", 8.5, 0.0, 1.0),
    ("f9", "F9", 9.75, 0.0, 1.0),
    ("f10", "F10", 10.75, 0.0, 1.0),
    ("f11", "F11", 11.75, 0.0, 1.0),
    ("f12", "F12", 12.75, 0.0, 1.0),
    ("delete", "Del", 14.0, 0.0, 1.0),
    ("grave", "`", 0.0, 1.25, 1.0),
    ("1", "1", 1.0, 1.25, 1.0),
    ("2", "2", 2.0, 1.25, 1.0),
    ("3", "3", 3.0, 1.25, 1.0),
    ("4", "4", 4.0, 1.25, 1.0),
    ("5", "5", 5.0, 1.25, 1.0),
    ("6", "6", 6.0, 1.25, 1.0),
    ("7", "7", 7.0, 1.25, 1.0),
    ("8", "8", 8.0, 1.25, 1.0),
    ("9", "9", 9.0, 1.25, 1.0),
    ("0", "0", 10.0, 1.25, 1.0),
    ("minus", "-", 11.0, 1.25, 1.0),
    ("equal", "=", 12.0, 1.25, 1.0),
    ("backspace", "Backspace", 13.0, 1.25, 2.0),
    ("home", "Home", 15.4, 1.25, 1.0),
    ("tab", "Tab", 0.0, 2.25, 1.5),
    ("q", "Q", 1.5, 2.25, 1.0),
    ("w", "W", 2.5, 2.25, 1.0),
    ("e", "E", 3.5, 2.25, 1.0),
    ("r", "R", 4.5, 2.25, 1.0),
    ("t", "T", 5.5, 2.25, 1.0),
    ("y", "Y", 6.5, 2.25, 1.0),
    ("u", "U", 7.5, 2.25, 1.0),
    ("i", "I", 8.5, 2.25, 1.0),
    ("o", "O", 9.5, 2.25, 1.0),
    ("p", "P", 10.5, 2.25, 1.0),
    ("lbracket", "[", 11.5, 2.25, 1.0),
    ("rbracket", "]", 12.5, 2.25, 1.0),
    ("backslash", "\\", 13.5, 2.25, 1.5),
    ("pgup", "PgUp", 15.4, 2.25, 1.0),
    ("capslock", "Caps Lock", 0.0, 3.25, 1.75),
    ("a", "A", 1.75, 3.25, 1.0),
    ("s", "S", 2.75, 3.25, 1.0),
    ("d", "D", 3.75, 3.25, 1.0),
    ("f", "F", 4.75, 3.25, 1.0),
    ("g", "G", 5.75, 3.25, 1.0),
    ("h", "H", 6.75, 3.25, 1.0),
    ("j", "J", 7.75, 3.25, 1.0),
    ("k", "K", 8.75, 3.25, 1.0),
    ("l", "L", 9.75, 3.25, 1.0),
    ("semicolon", ";", 10.75, 3.25, 1.0),
    ("quote", "'", 11.75, 3.25, 1.0),
    ("enter", "Enter", 12.75, 3.25, 2.25),
    ("pgdn", "PgDn", 15.4, 3.25, 1.0),
    ("lshift", "Shift", 0.0, 4.25, 2.25),
    ("z", "Z", 2.25, 4.25, 1.0),
    ("x", "X", 3.25, 4.25, 1.0),
    ("c", "C", 4.25, 4.25, 1.0),
    ("v", "V", 5.25, 4.25, 1.0),
    ("b", "B", 6.25, 4.25, 1.0),
    ("n", "N", 7.25, 4.25, 1.0),
    ("m", "M", 8.25, 4.25, 1.0),
    ("comma", ",", 9.25, 4.25, 1.0),
    ("period", ".", 10.25, 4.25, 1.0),
    ("slash", "/", 11.25, 4.25, 1.0),
    ("rshift", "Shift", 12.25, 4.25, 1.75),
    ("up", "↑", 14.2, 4.45, 1.0),
    ("lctrl", "Ctrl", 0.0, 5.25, 1.25),
    ("win", "Win", 1.25, 5.25, 1.25),
    ("lalt", "Alt", 2.5, 5.25, 1.25),
    ("space", "", 3.75, 5.25, 6.25),
    ("ralt", "Alt", 10.0, 5.25, 1.0),
    ("fn", "Fn", 11.0, 5.25, 1.0),
    ("rctrl", "Ctrl", 12.0, 5.25, 1.0),
    ("left", "←", 13.2, 5.45, 1.0),
    ("down", "↓", 14.2, 5.45, 1.0),
    ("right", "→", 15.2, 5.45, 1.0),
];

/// The two characters on a key, upper and lower, as Windows types them.
pub fn symbols(key: &str, uk: bool) -> Option<(&'static str, &'static str)> {
    Some(match key {
        "grave" if uk => ("¬", "`"),
        "2" if uk => ("\"", "2"),
        "3" if uk => ("£", "3"),
        "quote" if uk => ("@", "'"),
        "backslash" if uk => ("~", "#"),
        "grave" => ("~", "`"),
        "1" => ("!", "1"),
        "2" => ("@", "2"),
        "3" => ("#", "3"),
        "4" => ("$", "4"),
        "5" => ("%", "5"),
        "6" => ("^", "6"),
        "7" => ("&", "7"),
        "8" => ("*", "8"),
        "9" => ("(", "9"),
        "0" => (")", "0"),
        "minus" => ("_", "-"),
        "equal" => ("+", "="),
        "lbracket" => ("{", "["),
        "rbracket" => ("}", "]"),
        "backslash" => ("|", "\\"),
        "semicolon" => (":", ";"),
        "quote" => ("\"", "'"),
        "comma" => ("<", ","),
        "period" => (">", "."),
        "slash" => ("?", "/"),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_overlaps_or_sticks_out() {
        let mut r: Vec<(&str, f32, f32, f32, f32)> = LAYOUT.iter().map(|k| (k.0, k.2, k.3, k.2 + k.4, k.3 + 1.0)).collect();
        r.push(("dial", DIAL.0 - DIAL.2, 0.0, DIAL.0 + DIAL.2, 1.0));
        r.push(("screen", SCREEN.0, SCREEN.1, SCREEN.0 + 1.0, SCREEN.1 + 1.0));
        for (i, a) in r.iter().enumerate() {
            assert!(a.3 <= SIZE.0 + 0.01 && a.4 <= SIZE.1 + 0.01, "{}", a.0);
            for b in &r[i + 1..] {
                let e = 0.01;
                assert!(a.3 <= b.1 + e || b.3 <= a.1 + e || a.4 <= b.2 + e || b.4 <= a.2 + e, "{} and {}", a.0, b.0);
            }
        }
    }

    #[test]
    fn symbols_match_what_macros_type() {
        use ak820::macros::{char_usages, TextLayout};
        for (uk, layout) in [(true, TextLayout::Uk), (false, TextLayout::Us)] {
            for (key, ..) in LAYOUT {
                let Some((up, low)) = symbols(key, uk) else { continue };
                let usage = ak820::keys::usage(key).unwrap();
                let get = |s: &str| char_usages(s.chars().next().unwrap(), layout);
                assert_eq!(get(low).unwrap(), [usage], "{key}");
                if up != "¬" {
                    assert_eq!(get(up).unwrap().last(), Some(&usage), "{key} {up}");
                }
            }
        }
    }
}
