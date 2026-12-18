//! The chord a view takes from its page, as data no engine's key codes leak into. The window converts its resolved key
//! table's chords to this form; a chord the form cannot express is not taken from the page.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Arrow {
    Left,
    Right,
    Up,
    Down,
}

/// A letter is its lowercase form; Shift is a flag, as the key table's own matcher reads it. A symbol is its unshifted key
/// on the US layout, with Shift as held (`?` is `/` with Shift), so every engine and the window's table say one chord one way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChordKey {
    Char(char),
    Function(u8),
    Arrow(Arrow),
    /// Escape, with the modifiers held as for any key; the window's key table names it bare, and the window gives it to the
    /// preview pane's page alone.
    Escape,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chord {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// Command on a Mac, the Windows key elsewhere.
    pub super_: bool,
    pub key: ChordKey,
}

/// The US layout's shifted symbol of each unshifted printable key, which the window's key table reads too.
pub const US_SHIFTED: [(&str, &str); 21] = [
    ("/", "?"), ("=", "+"), ("-", "_"), (";", ":"), ("'", "\""), (",", "<"), (".", ">"), ("[", "{"), ("]", "}"), ("\\", "|"),
    ("`", "~"), ("1", "!"), ("2", "@"), ("3", "#"), ("4", "$"), ("5", "%"), ("6", "^"), ("7", "&"), ("8", "*"), ("9", "("),
    ("0", ")"),
];

/// The unshifted key of a symbol the US layout types with Shift, or the key itself.
pub fn unshifted(c: char) -> char {
    US_SHIFTED.iter().find(|(_, s)| s.starts_with(c)).map_or(c, |(b, _)| b.chars().next().unwrap_or(c))
}

/// A Windows virtual-key code and the modifiers held with it, as a chord; `None` for a key the form has no name for
/// (letters, digits, the US layout's punctuation keys, F1 to F24, the arrows and Escape only).
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn from_virtual_key(vk: u32, ctrl: bool, alt: bool, shift: bool, super_: bool) -> Option<Chord> {
    let key = match vk {
        0x41..=0x5A | 0x30..=0x39 => ChordKey::Char((vk as u8).to_ascii_lowercase() as char),
        0xBA..=0xC0 | 0xDB..=0xDE => ChordKey::Char(match vk {
            0xBA => ';', 0xBB => '=', 0xBC => ',', 0xBD => '-', 0xBE => '.', 0xBF => '/', 0xC0 => '`', 0xDB => '[', 0xDC => '\\', 0xDD => ']', _ => '\'',
        }),
        0x70..=0x87 => ChordKey::Function((vk - 0x6F) as u8),
        0x1B => ChordKey::Escape,
        0x25 => ChordKey::Arrow(Arrow::Left),
        0x26 => ChordKey::Arrow(Arrow::Up),
        0x27 => ChordKey::Arrow(Arrow::Right),
        0x28 => ChordKey::Arrow(Arrow::Down),
        _ => return None,
    };
    Some(Chord { ctrl, alt, shift, super_, key })
}

/// A GDK key value and the modifiers held with it, as a chord; `None` for a key the form has no name for (letters, digits,
/// the US layout's punctuation, F1 to F24, the arrows and Escape only). GDK reports a letter held with Shift as its capital and
/// a shifted key as its symbol, which the form names by the unshifted key.
#[cfg_attr(not(all(target_os = "linux", feature = "helper")), allow(dead_code))]
pub(crate) fn from_gdk_key(keyval: u32, ctrl: bool, alt: bool, shift: bool, super_: bool) -> Option<Chord> {
    let key = match keyval {
        0x21..=0x7E => ChordKey::Char(unshifted((keyval as u8).to_ascii_lowercase() as char)),
        0xFFBE..=0xFFD5 => ChordKey::Function((keyval - 0xFFBD) as u8),
        0xFF1B => ChordKey::Escape,
        0xFF51 => ChordKey::Arrow(Arrow::Left),
        0xFF52 => ChordKey::Arrow(Arrow::Up),
        0xFF53 => ChordKey::Arrow(Arrow::Right),
        0xFF54 => ChordKey::Arrow(Arrow::Down),
        _ => return None,
    };
    Some(Chord { ctrl, alt, shift, super_, key })
}

#[cfg(test)]
#[path = "chord_tests.rs"]
mod tests;
