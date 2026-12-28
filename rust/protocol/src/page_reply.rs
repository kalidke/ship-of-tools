//! The one grammar for page text, an offered line and a confirmed line.

pub const MARK: &str = "[sot-page] ";
pub const MAX_TEXT: usize = 512;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal(String);

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Refusal {}

/// Trim ASCII spaces, leave out the marks that only choose a character's look, refuse unsafe or oversized text, and add the visible
/// provenance mark.
pub fn line(text: &str) -> Result<String, Refusal> {
    let text: String = text.chars().filter(|c| !look(*c)).collect();
    let text = text.trim_matches(' ');
    if text.is_empty() {
        return Err(Refusal("reply text is empty".into()));
    }
    if text.len() > MAX_TEXT {
        return Err(Refusal(format!("reply text exceeds {MAX_TEXT} bytes")));
    }
    if let Some(c) = text.chars().find(|c| unsafe_char(*c)) {
        return Err(Refusal(format!("reply text contains U+{:04X}", u32::from(c))));
    }
    Ok(format!("{MARK}{text}"))
}

/// The marks that choose how the character before them is drawn, as in color for an emoji. They are drawn as nothing themselves, so
/// they are no part of a text a person reads, and an emoji in an answer is no reason to refuse it.
fn look(c: char) -> bool {
    matches!(c, '\u{fe00}'..='\u{fe0f}')
}

/// A control or direction character, or one that is drawn as nothing (Unicode's default ignorable ones and the empty braille cell),
/// which page text never carries: a person who confirms a text has seen all of it.
pub fn unsafe_char(c: char) -> bool {
    c.is_control() || look(c) || matches!(c,
        '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}' | '\u{180b}'..='\u{180f}' |
        '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{2800}' | '\u{3164}' |
        '\u{feff}' | '\u{ffa0}' | '\u{fff0}'..='\u{fffb}' | '\u{fffe}' | '\u{ffff}' |
        '\u{1bca0}'..='\u{1bca3}' | '\u{1d173}'..='\u{1d17a}' | '\u{e0000}'..='\u{e0fff}')
}

/// A confirmed line must already be exactly the canonical output of `line`.
pub fn check_line(offered: &str) -> Result<(), Refusal> {
    let text = offered.strip_prefix(MARK).ok_or_else(|| Refusal("reply line lacks [sot-page] mark".into()))?;
    if line(text)? != offered {
        return Err(Refusal("reply line is not canonical".into()));
    }
    Ok(())
}

#[cfg(test)]
#[path = "page_reply_tests.rs"]
mod tests;
