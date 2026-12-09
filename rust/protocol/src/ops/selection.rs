// the selection op (A1): a window tells the daemon which text of a previewed file it shows selected

use super::*;
use crate::chat::within;

/// The longest `workspace_id` (a row id, as the chat family bounds a row).
pub const MAX_SELECTION_WORKSPACE: usize = 256;
/// The longest `node_id`: a project path.
pub const MAX_SELECTION_NODE: usize = 4096;
/// The most bytes a selection may span, the daemon's read of the project file.
pub const MAX_SELECTION_LEN: u32 = 2 * 1024 * 1024;
/// The most points a drawing may hold in all strokes together; each stroke has a point, so this also bounds the strokes.
pub const MAX_INK_POINTS: usize = 16384;

/// The fixed refusal codes of `selection.set`, the `code` of the standard error payload.
pub mod selection_code {
    pub const UNKNOWN_WORKSPACE: &str = "unknown_workspace";
    pub const BAD_NODE_ID: &str = "bad_node_id";
    pub const NOT_FILE_TEXT: &str = "not_file_text";
    pub const NO_AGENT: &str = "no_agent";
    pub const NOT_A_WINDOW: &str = "not_a_window";
    pub const PUBLISH_FAILED: &str = "publish_failed";
    pub const NOT_AN_IMAGE: &str = "not_an_image";
    pub const TOO_LARGE: &str = "too_large";
}

/// FNV-1a 64 of the UTF-8 bytes of the file's text at the range (see `TextPos`), lines joined by LF: what the window
/// and the daemon both compute. The one definition.
pub fn selection_digest(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3))
}

/// The range and text of the 1-based lines `first..=last` of `text`, in the form `selection.set` names the file's text:
/// a line ends at LF, one CR before the LF (or at the end of the text) is dropped, the range runs from the start of
/// `first` to the end of `last` (`end` exclusive, positions `(line, byte)` from 0), and the text is those lines joined
/// by LF. A range whose `last` line is empty ends at byte 0, and the daemon reports its last line as `last - 1`.
/// `None` when `first` is 0 or after `last`, `last` is past the text, or the range is a single empty line. `Some` is
/// not an acceptance: the daemon still refuses a text with a CR not before an LF, U+0085, U+2028 or U+2029 before the
/// range's end.
pub fn whole_lines(text: &str, first: usize, last: usize) -> Option<(((usize, usize), (usize, usize)), String)> {
    if first == 0 || first > last {
        return None;
    }
    let lines: Vec<&str> =
        text.split('\n').skip(first - 1).take(last - first + 1).map(|l| l.strip_suffix('\r').unwrap_or(l)).collect();
    if lines.len() != last - first + 1 {
        return None;
    }
    let end = (last - 1, lines[lines.len() - 1].len());
    let joined = lines.join("\n");
    (!joined.is_empty()).then_some((((first - 1, 0), end), joined))
}

/// A position in the shown file's text: a 0-based line and a UTF-8 byte offset in it, LF-ended lines with a CR before
/// the LF dropped. "The file's text at the range" is the text from `start` to `end`, lines joined by LF. A plain or
/// token preview's buffer is that text; a rendered markdown preview's is not, so the window names the source lines it
/// was rendered from, whole (`whole_lines`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextPos {
    pub line: u32,
    pub byte: u32,
}

/// What a decoder reads before it checks the bounds a `SelectedText` keeps.
#[derive(Deserialize)]
struct RawSelectedText {
    #[serde(deserialize_with = "within::<_, MAX_SELECTION_NODE>")]
    node_id: String,
    start: TextPos,
    end: TextPos,
    len: u32,
    digest: u64,
}

/// The selected range of one node: `end` exclusive, `start` before `end`, `len` the bytes of the file's text at the range
/// (1 to `MAX_SELECTION_LEN`). The text itself never travels. Decoding refuses a range that breaks these.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RawSelectedText")]
pub struct SelectedText {
    pub node_id: String,
    pub start: TextPos,
    pub end: TextPos,
    pub len: u32,
    pub digest: u64,
}

impl TryFrom<RawSelectedText> for SelectedText {
    type Error = String;
    fn try_from(r: RawSelectedText) -> Result<Self, String> {
        if (r.start.line, r.start.byte) >= (r.end.line, r.end.byte) {
            return Err("start is not before end".to_string());
        }
        Ok(SelectedText { node_id: r.node_id, start: r.start, end: r.end, len: bounded_len(r.len)?, digest: r.digest })
    }
}

/// The bound of a shared text's `len`, a text selection's and a page's words' alike: 1 to `MAX_SELECTION_LEN`.
fn bounded_len(len: u32) -> Result<u32, String> {
    (1..=MAX_SELECTION_LEN).contains(&len).then_some(len).ok_or_else(|| format!("len is not 1 to {MAX_SELECTION_LEN}"))
}

/// What a decoder reads before it checks the bounds a `SelectedWords` keeps.
#[derive(Deserialize)]
struct RawSelectedWords {
    #[serde(deserialize_with = "within::<_, MAX_SELECTION_NODE>")]
    node_id: String,
    page: u32,
    first: u32,
    last: u32,
    len: u32,
    digest: u64,
}

/// The selected words of one page of a node the daemon's kernel reads in pages (a PDF): the 1-based `page`, the words
/// `first..=last` by their place in the page's document (`PageWords`), and `len` and `digest` of their text as
/// `PageWords::text` gives it (`len` 1 to `MAX_SELECTION_LEN`). The text never travels. Decoding refuses a page 0, a
/// `first` after `last` and a `len` outside its bound.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RawSelectedWords")]
pub struct SelectedWords {
    pub node_id: String,
    pub page: u32,
    pub first: u32,
    pub last: u32,
    pub len: u32,
    pub digest: u64,
}

impl TryFrom<RawSelectedWords> for SelectedWords {
    type Error = String;
    fn try_from(r: RawSelectedWords) -> Result<Self, String> {
        if r.page == 0 || r.first > r.last {
            return Err("page is 0 or first is after last".to_string());
        }
        Ok(SelectedWords { node_id: r.node_id, page: r.page, first: r.first, last: r.last, len: bounded_len(r.len)?, digest: r.digest })
    }
}

/// What a drawing is drawn on: the row's blank canvas, an image node of the project, or one page of a node the daemon's
/// kernel previews in pages (a PDF).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InkBase {
    Canvas,
    Figure {
        #[serde(deserialize_with = "within::<_, MAX_SELECTION_NODE>")]
        node_id: String,
        /// The 1-based page drawn on; none for an image node. Left out when none, so an image's base is as it was, and
        /// a daemon built before the field reads a page's base as its node alone, which is no image, and refuses it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        page: Option<u32>,
    },
}

/// What a decoder reads before it checks the bounds a `Drawing` keeps.
#[derive(Deserialize)]
struct RawDrawing {
    base: InkBase,
    strokes: Vec<Vec<[u16; 2]>>,
}

/// Ink over a base: each point is `[x, y]`, `x / 65535` and `y / 65535` the fractions of the base's width and height.
/// At least one stroke, each with a point, and at most `MAX_INK_POINTS` points in all. A
/// one-point stroke is a dot. Decoding refuses a drawing that breaks these.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RawDrawing")]
pub struct Drawing {
    pub base: InkBase,
    pub strokes: Vec<Vec<[u16; 2]>>,
}

impl TryFrom<RawDrawing> for Drawing {
    type Error = String;
    fn try_from(r: RawDrawing) -> Result<Self, String> {
        if r.strokes.is_empty() || r.strokes.iter().any(Vec::is_empty) {
            return Err("a drawing needs strokes, each with a point".to_string());
        }
        if r.strokes.iter().map(Vec::len).sum::<usize>() > MAX_INK_POINTS {
            return Err(format!("more than {MAX_INK_POINTS} points"));
        }
        Ok(Drawing { base: r.base, strokes: r.strokes })
    }
}

/// What a decoder reads before it checks that the request shares one thing.
#[derive(Deserialize)]
struct RawSelectionSetReq {
    #[serde(deserialize_with = "within::<_, MAX_SELECTION_WORKSPACE>")]
    workspace_id: String,
    #[serde(deserialize_with = "Option::deserialize")]
    selection: Option<SelectedText>,
    #[serde(default)]
    drawing: Option<Drawing>,
    #[serde(default)]
    words: Option<SelectedWords>,
}

/// `selection.set`: `selection: null` with no `drawing` and no `words` clears; at most one of the three is set. The
/// `selection` field is required, so a request that lost it is refused rather than read as a clear; `drawing` and
/// `words` default to none and are left out when none, so a request without them is the one an older daemon reads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RawSelectionSetReq")]
pub struct SelectionSetReq {
    pub workspace_id: String,
    pub selection: Option<SelectedText>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drawing: Option<Drawing>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub words: Option<SelectedWords>,
}

impl TryFrom<RawSelectionSetReq> for SelectionSetReq {
    type Error = String;
    fn try_from(r: RawSelectionSetReq) -> Result<Self, String> {
        if [r.selection.is_some(), r.drawing.is_some(), r.words.is_some()].into_iter().filter(|&set| set).count() > 1 {
            return Err("more than one of a selection, a drawing and words".to_string());
        }
        Ok(SelectionSetReq { workspace_id: r.workspace_id, selection: r.selection, drawing: r.drawing, words: r.words })
    }
}

/// `shared`: published and the row's agent takes it; `held`: published, the agent started without the hook.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SelectionState {
    Shared,
    Held,
    /// A state added later: a reader takes it as not shared.
    #[serde(other)]
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectionSetRes {
    pub state: SelectionState,
}

#[cfg(test)]
#[path = "selection_tests.rs"]
mod selection_tests;
