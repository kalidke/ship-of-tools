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

/// A letter is its lowercase form; Shift is a flag, as the key table's own matcher reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChordKey {
    Char(char),
    Function(u8),
    Arrow(Arrow),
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

/// A Windows virtual-key code and the modifiers held with it, as a chord; `None` for a key the form has no name for
/// (letters, digits, F1 to F24 and the arrows only).
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn from_virtual_key(vk: u32, ctrl: bool, alt: bool, shift: bool, super_: bool) -> Option<Chord> {
    let key = match vk {
        0x41..=0x5A | 0x30..=0x39 => ChordKey::Char((vk as u8).to_ascii_lowercase() as char),
        0x70..=0x87 => ChordKey::Function((vk - 0x6F) as u8),
        0x25 => ChordKey::Arrow(Arrow::Left),
        0x26 => ChordKey::Arrow(Arrow::Up),
        0x27 => ChordKey::Arrow(Arrow::Right),
        0x28 => ChordKey::Arrow(Arrow::Down),
        _ => return None,
    };
    Some(Chord { ctrl, alt, shift, super_, key })
}

/// A GDK key value and the modifiers held with it, as a chord; `None` for a key the form has no name for (letters, digits,
/// F1 to F24 and the arrows only). GDK reports a letter held with Shift as its capital, and a shifted digit as its symbol,
/// which the form does not name.
#[cfg_attr(not(all(target_os = "linux", feature = "helper")), allow(dead_code))]
pub(crate) fn from_gdk_key(keyval: u32, ctrl: bool, alt: bool, shift: bool, super_: bool) -> Option<Chord> {
    let key = match keyval {
        0x41..=0x5A | 0x61..=0x7A | 0x30..=0x39 => ChordKey::Char((keyval as u8).to_ascii_lowercase() as char),
        0xFFBE..=0xFFD5 => ChordKey::Function((keyval - 0xFFBD) as u8),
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
