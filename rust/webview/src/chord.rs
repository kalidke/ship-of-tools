//! The chord a view takes from its page, as data no engine's key codes leak into. The window converts its resolved key
//! table's chords to this form; a chord the form cannot express is not taken from the page.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arrow {
    Left,
    Right,
    Up,
    Down,
}

/// A letter is its lowercase form; Shift is a flag, as the key table's own matcher reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChordKey {
    Char(char),
    Function(u8),
    Arrow(Arrow),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chord {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// Command on a Mac, the Windows key elsewhere.
    pub super_: bool,
    pub key: ChordKey,
}
