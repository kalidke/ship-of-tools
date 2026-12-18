//! A Windows virtual key or a GDK key value and the held modifiers convert to the neutral chord.

use super::{from_gdk_key, from_virtual_key, unshifted, Arrow, Chord, ChordKey};

#[test]
fn virtual_keys_convert_to_chords() {
    let chord = |key, ctrl, alt, shift| Some(Chord { ctrl, alt, shift, super_: false, key });
    // Ctrl+Shift+H arrives as the virtual key of H (0x48) with Control and Shift held; a letter is its lowercase form.
    assert_eq!(from_virtual_key(0x48, true, false, true, false), chord(ChordKey::Char('h'), true, false, true));
    // Ctrl+H, the home key, is the virtual key of H with Control alone held.
    assert_eq!(from_virtual_key(0x48, true, false, false, false), chord(ChordKey::Char('h'), true, false, false));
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
    // Escape is the one key outside the ranges that has a name; bare, with or without the modifiers held.
    assert_eq!(from_virtual_key(0x1B, false, false, false, false), chord(ChordKey::Escape, false, false, false));
    assert_eq!(from_virtual_key(0x1B, true, false, true, false), chord(ChordKey::Escape, true, false, true));
    // Enter and the keys just outside each range have no name in the form.
    for vk in [0x0D, 0x1C, 0xB9, 0xC1, 0xDA, 0xDF, 0x40, 0x5B, 0x2F, 0x3A, 0x6F, 0x88, 0x29] {
        assert_eq!(from_virtual_key(vk, true, false, false, false), None, "{vk:#x}");
    }
}

#[test]
fn gdk_keys_convert_to_chords() {
    let chord = |key, ctrl, alt, shift| Some(Chord { ctrl, alt, shift, super_: false, key });
    // GDK reports Ctrl+Shift+H as the capital H (0x48), and the same keys without Shift as h (0x68).
    assert_eq!(from_gdk_key(0x48, true, false, true, false), chord(ChordKey::Char('h'), true, false, true));
    assert_eq!(from_gdk_key(0x68, true, false, false, false), chord(ChordKey::Char('h'), true, false, false)); // Ctrl+H, the home key
    assert_eq!(from_gdk_key(0x7A, false, true, false, false), chord(ChordKey::Char('z'), false, true, false));
    assert_eq!(from_gdk_key(0x30, false, false, false, false), chord(ChordKey::Char('0'), false, false, false));
    assert_eq!(from_gdk_key(0xFFBE, false, false, false, false), chord(ChordKey::Function(1), false, false, false));
    assert_eq!(from_gdk_key(0xFFD5, false, false, false, false), chord(ChordKey::Function(24), false, false, false));
    for (keyval, arrow) in [(0xFF51, Arrow::Left), (0xFF52, Arrow::Up), (0xFF53, Arrow::Right), (0xFF54, Arrow::Down)] {
        assert_eq!(from_gdk_key(keyval, false, true, false, false), chord(ChordKey::Arrow(arrow), false, true, false));
    }
    assert_eq!(from_gdk_key(0x68, false, false, false, true).map(|c| c.super_), Some(true));
    // Escape is the one key outside the ranges that has a name.
    assert_eq!(from_gdk_key(0xFF1B, false, false, false, false), chord(ChordKey::Escape, false, false, false));
    assert_eq!(from_gdk_key(0xFF1B, true, false, true, false), chord(ChordKey::Escape, true, false, true));
    // Enter, Delete and the keys just outside each range have no name in the form.
    for keyval in [0xFF0D, 0xFF1C, 0x7F, 0x20, 0xFFBD, 0xFFD6, 0xFF50, 0xFF55] {
        assert_eq!(from_gdk_key(keyval, true, false, false, false), None, "{keyval:#x}");
    }
}

/// A symbol is its unshifted key on the US layout with Shift held, whichever engine reports it: Windows gives the unshifted
/// key and GDK the shifted symbol, so `Ctrl+?` is one chord, the one the window's key table names.
#[test]
fn a_symbol_is_its_unshifted_key_with_shift_on_both_engines() {
    let chord = |c, shift| Some(Chord { ctrl: true, alt: false, shift, super_: false, key: ChordKey::Char(c) });
    for (vk, key) in [(0xBF, '/'), (0xBB, '='), (0xBD, '-'), (0xBA, ';'), (0xBC, ','), (0xBE, '.'), (0xC0, '`'), (0xDB, '['), (0xDC, '\\'), (0xDD, ']'), (0xDE, '\'')] {
        assert_eq!(from_virtual_key(vk, true, false, false, false), chord(key, false), "{vk:#x}");
        assert_eq!(from_virtual_key(vk, true, false, true, false), chord(key, true), "{vk:#x} with Shift");
    }
    // GDK: Ctrl+Shift+/ is `?` (0x3F), Ctrl+Shift+= is `+` (0x2B), Ctrl+Shift+- is `_` (0x5F), Ctrl+= is `=` (0x3D)
    assert_eq!(from_gdk_key(0x3F, true, false, true, false), chord('/', true));
    assert_eq!(from_gdk_key(0x2B, true, false, true, false), chord('=', true));
    assert_eq!(from_gdk_key(0x5F, true, false, true, false), chord('-', true));
    assert_eq!(from_gdk_key(0x3D, true, false, false, false), chord('=', false));
    assert_eq!(from_gdk_key(0x21, true, false, true, false), chord('1', true));
    assert_eq!(unshifted('?'), '/');
    assert_eq!(unshifted('h'), 'h');
}
