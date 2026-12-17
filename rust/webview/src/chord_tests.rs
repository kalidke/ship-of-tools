//! A Windows virtual key or a GDK key value and the held modifiers convert to the neutral chord.

use super::{from_gdk_key, from_virtual_key, Arrow, Chord, ChordKey};

#[test]
fn virtual_keys_convert_to_chords() {
    let chord = |key, ctrl, alt, shift| Some(Chord { ctrl, alt, shift, super_: false, key });
    // Ctrl+Shift+H arrives as the virtual key of H (0x48) with Control and Shift held; a letter is its lowercase form.
    assert_eq!(from_virtual_key(0x48, true, false, true, false), chord(ChordKey::Char('h'), true, false, true));
    assert_eq!(from_virtual_key(0x41, false, false, false, false), chord(ChordKey::Char('a'), false, false, false));
    assert_eq!(from_virtual_key(0x5A, false, true, false, false), chord(ChordKey::Char('z'), false, true, false));
    assert_eq!(from_virtual_key(0x30, true, false, false, false), chord(ChordKey::Char('0'), true, false, false));
    assert_eq!(from_virtual_key(0x39, false, false, false, false), chord(ChordKey::Char('9'), false, false, false));
    assert_eq!(from_virtual_key(0x70, false, false, false, false), chord(ChordKey::Function(1), false, false, false));
    assert_eq!(from_virtual_key(0x74, false, false, false, false), chord(ChordKey::Function(5), false, false, false));
    assert_eq!(from_virtual_key(0x87, false, false, false, false), chord(ChordKey::Function(24), false, false, false));
    for (vk, arrow) in [(0x25, Arrow::Left), (0x26, Arrow::Up), (0x27, Arrow::Right), (0x28, Arrow::Down)] {
        assert_eq!(from_virtual_key(vk, true, false, false, false), chord(ChordKey::Arrow(arrow), true, false, false));
    }
    assert_eq!(from_virtual_key(0x48, false, false, false, true).map(|c| c.super_), Some(true));
    // Enter, Escape, the punctuation keys and the keys just outside each range have no name in the form.
    for vk in [0x0D, 0x1B, 0xBF, 0xBB, 0x40, 0x5B, 0x2F, 0x3A, 0x6F, 0x88, 0x29] {
        assert_eq!(from_virtual_key(vk, true, false, false, false), None, "{vk:#x}");
    }
}

#[test]
fn gdk_keys_convert_to_chords() {
    let chord = |key, ctrl, alt, shift| Some(Chord { ctrl, alt, shift, super_: false, key });
    // GDK reports Ctrl+Shift+H as the capital H (0x48), and the same keys without Shift as h (0x68).
    assert_eq!(from_gdk_key(0x48, true, false, true, false), chord(ChordKey::Char('h'), true, false, true));
    assert_eq!(from_gdk_key(0x68, true, false, false, false), chord(ChordKey::Char('h'), true, false, false));
    assert_eq!(from_gdk_key(0x7A, false, true, false, false), chord(ChordKey::Char('z'), false, true, false));
    assert_eq!(from_gdk_key(0x30, false, false, false, false), chord(ChordKey::Char('0'), false, false, false));
    assert_eq!(from_gdk_key(0xFFBE, false, false, false, false), chord(ChordKey::Function(1), false, false, false));
    assert_eq!(from_gdk_key(0xFFD5, false, false, false, false), chord(ChordKey::Function(24), false, false, false));
    for (keyval, arrow) in [(0xFF51, Arrow::Left), (0xFF52, Arrow::Up), (0xFF53, Arrow::Right), (0xFF54, Arrow::Down)] {
        assert_eq!(from_gdk_key(keyval, false, true, false, false), chord(ChordKey::Arrow(arrow), false, true, false));
    }
    assert_eq!(from_gdk_key(0x68, false, false, false, true).map(|c| c.super_), Some(true));
    // Enter, Escape, a shifted digit's symbol and the keys just outside each range have no name in the form.
    for keyval in [0xFF0D, 0xFF1B, 0x21, 0x40, 0x5B, 0x60, 0x7B, 0x2F, 0x3A, 0xFFBD, 0xFFD6, 0xFF50, 0xFF55] {
        assert_eq!(from_gdk_key(keyval, true, false, false, false), None, "{keyval:#x}");
    }
}
