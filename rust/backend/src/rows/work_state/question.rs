//! The question-line convention, until the registry gains structured answer fields. The grammar is rows'.

use crate::pages::site::verbs::PageOption;

#[derive(Default)]
pub(crate) struct Parts {
    pub question: String,
    pub options: Vec<PageOption>,
    pub recommend: String,
    pub page: String,
}

/// A stamp line's `Page: <path>` clause and the line without it: the first `Page:` followed by whitespace and a word,
/// a trailing period left off the path. A line with none comes back whole, with an empty path.
pub(crate) fn split_page(text: &str) -> (String, String) {
    let mut text = text.to_string();
    let page = text.match_indices("Page:").find_map(|(at, _)| {
        let after = at + "Page:".len();
        let rest = &text[after..];
        if !rest.starts_with(char::is_whitespace) { return None; }
        let start = text.len() - rest.trim_start().len();
        let end = start + text[start..].find(char::is_whitespace).unwrap_or(text.len() - start);
        (start < end).then_some((at, start, end))
    });
    let Some((at, start, end)) = page else { return (text, String::new()) };
    let path = text[start..end].strip_suffix('.').unwrap_or(&text[start..end]).to_string();
    text.replace_range(at..end, "");
    (text, path)
}

/// Page first (`split_page`), then the first Options section, then the recommendation ([`recommended`]), a leading
/// "I" or "We" left out of the last option. An option starts at a mark `(x)` whose letter follows the one before it (the
/// first mark any letter), so a letter repeated in an option's text stays text; an option with no text is left out.
pub(crate) fn parts(text: &str) -> Parts {
    let mut out = Parts::default();
    let (text, page) = split_page(text);
    out.page = page;
    let Some((question, options)) = text.split_once("Options:") else {
        out.question = text.trim().to_string();
        return out;
    };
    out.question = question.trim().to_string();
    let mut options = options;
    // ASCII lowercasing keeps every byte where it was, so an index into `lower` is one into `options`.
    let lower = options.to_ascii_lowercase();
    if let Some((at, letter)) = lower.match_indices("recommend").find_map(|(at, _)| Some((at, recommended(options, at, &lower)?))) {
        out.recommend = letter.to_string();
        options = without_speaker(&options[..at]);
    }
    let mut marks: Vec<(usize, u8)> = Vec::new();
    for (at, w) in options.as_bytes().windows(3).enumerate() {
        let follows = marks.last().map_or(true, |(_, last)| w[1].to_ascii_lowercase() == last.to_ascii_lowercase() + 1);
        if w[0] == b'(' && w[1].is_ascii_alphabetic() && w[2] == b')' && follows {
            marks.push((at, w[1]));
        }
    }
    for (i, (at, key)) in marks.iter().enumerate() {
        let end = marks.get(i + 1).map_or(options.len(), |(at, _)| *at);
        let text = options[at + 3..end].trim_matches(|c: char| c.is_whitespace() || c == ';' || c == '.');
        if !text.is_empty() {
            out.options.push(PageOption { key: (*key as char).to_string(), text: text.to_string() });
        }
    }
    out
}

/// How much of a question a page sends to name it, in characters (Unicode code points): some pages' requests have 4 KiB, and a question may be longer.
const NAME: usize = 300;

/// What makes a question another one for the person: its text and its options with their letters, each as ` (letter) text`. The recommendation
/// and the page do not: the same question asked again may have others. The Queue's page puts it together in the same way (`asked`).
fn asked(line: &str) -> String {
    let Parts { question, options, .. } = parts(line);
    options.iter().fold(question, |asked, o| format!("{asked} ({}) {}", o.key, o.text))
}

/// Whether the two lines ask the person the same question.
pub(crate) fn same(a: &str, b: &str) -> bool {
    asked(a) == asked(b)
}

/// Whether `name` is the start of what `line` asks: its first [`NAME`] characters, and all of a shorter one. A line that asks nothing
/// has the empty name, and no other line has.
pub(crate) fn named(name: &str, line: &str) -> bool {
    name.chars().take(NAME).eq(asked(line).chars().take(NAME))
}

/// What a question's card asks the person to tick before an answer: the words after `Irreversible:` and those after an
/// older `Pane only:`, each up to the other, in the part before `Options:` (`Parts::question`); empty, and one click answers.
pub(crate) fn caution(question: &str) -> String {
    let marks = ["Irreversible:", "Pane only:"];
    let said = marks.map(|mark| {
        let after = question.split_once(mark).map_or("", |(_, after)| after);
        after[..marks.iter().filter_map(|m| after.find(m)).min().unwrap_or(after.len())].trim()
    });
    said.join(" ").trim().to_string()
}

/// Why a blocked question owes a decision page it does not name (`Page:`), or `None`: a merge, a tag or a registration
/// (an `Irreversible:` clause, or an older line's `Pane only:`) always carries one. Whether any other question needs
/// one is its decision's context, not its length (the maintainer, 2026-10-27: a question often has one or two sentences
/// for something very complicated), which no parser can read, so that half of the rule is taught, not refused.
pub(crate) fn page_owed(text: &str) -> Option<&'static str> {
    if !parts(text).page.is_empty() {
        return None;
    }
    (text.contains("Irreversible:") || text.contains("Pane only:"))
        .then_some("an Irreversible question (a merge, a tag, a registration) always carries a decision page")
}

/// The words by which a wait's line addresses the session's person, or `None`: "you" or "your" and their forms, as whole
/// words in any case, or the person named as such ("the user", "its person", "the maintainer"). Waiting on the person
/// is no wait (the maintainer, 2026-11-01: a wait on the person is red, not purple); a decision that parks work is a card,
/// raised by ending the turn with a closing block that opens with the question line. A name is not read: none is in the repository.
pub(crate) fn addresses_person(text: &str) -> Option<String> {
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !(c.is_alphanumeric() || c == '\''))
        .map(|w| w.strip_suffix("'s").unwrap_or(w))
        .filter(|w| !w.is_empty())
        .collect();
    if let Some(w) = words.iter().find(|w| matches!(**w, "you" | "your" | "yours" | "yourself" | "you're" | "you'll" | "you've")) {
        return Some((*w).to_string());
    }
    words.windows(2).find(|p| matches!(*p, ["the", "user"] | ["its", "person"] | ["the", "maintainer"])).map(|p| p.join(" "))
}

/// The letter that the word "recommend" at `at` recommends, where it opens a sentence that does: `Recommend[ed][:] (letter)`, or a bare letter
/// that ends there or stands behind a colon. The same word among an option's own opens none, and leaves the options after it.
fn recommended(options: &str, at: usize, lower: &str) -> Option<char> {
    let head = without_speaker(&options[..at]);
    if !(options[at..].starts_with('R') || head.is_empty() || head.trim_end().ends_with(['.', ';', '?', '!'])) {
        return None;
    }
    let said = &lower[at + "recommend".len()..];
    let said = said.strip_prefix("ed").unwrap_or(said).trim_start();
    let (behind_colon, said) = said.strip_prefix(':').map_or((false, said), |said| (true, said.trim_start()));
    let (letter, next) = match said.strip_prefix('(') {
        Some(said) => (said.chars().next(), said.chars().nth(1).filter(|c| *c == ')')?),
        None => (said.chars().next(), said.chars().nth(1).unwrap_or('.')),
    };
    let alone = matches!(next, ')' | '.' | ',' | ';') || behind_colon && !next.is_alphanumeric();
    letter.filter(|letter| letter.is_ascii_alphabetic() && alone)
}

/// The options before a recommendation, without the word that opens it ("... measured. I recommend (a)").
fn without_speaker(head: &str) -> &str {
    let head = head.trim_end();
    for word in ["I", "i", "We", "we"] {
        if let Some(before) = head.strip_suffix(word) {
            if before.is_empty() || before.ends_with(|c: char| c.is_whitespace() || c == '.' || c == ';') {
                return before;
            }
        }
    }
    head
}

#[cfg(test)]
#[path = "question_tests.rs"]
mod tests;
