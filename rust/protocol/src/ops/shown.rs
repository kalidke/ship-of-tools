// the shown op (wire guarantee 18): a window tells a daemon what its preview shows, and any client asks for it

use serde::de::Error as _;
use serde::Deserializer;

use super::*;
use crate::chat::within;

/// The longest `workspace_id` (a row id, as the chat family bounds a row).
pub const MAX_SHOWN_WORKSPACE: usize = 256;
/// The longest `node_id`: a project path.
pub const MAX_SHOWN_NODE: usize = 4096;
/// The longest words of why a page is not drawn; a window cuts its own to this.
pub const MAX_SHOWN_WHY: usize = 1024;

/// The fixed refusal codes of `fe.shown` and `fe.shown.read`, the `code` of the standard error payload.
pub mod shown_code {
    pub const NO_WINDOW: &str = "no_window";
    pub const AWAY: &str = "away";
    pub const NO_REPORT: &str = "no_report";
    pub const NOT_A_WINDOW: &str = "not_a_window";
}

/// `deserialize_with` for a zoom: finite and positive.
fn zoom<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    let z = f32::deserialize(d)?;
    if z.is_finite() && z > 0.0 {
        Ok(z)
    } else {
        Err(D::Error::custom("a zoom is finite and positive"))
    }
}

/// What a decoder reads before it checks that a region stays inside its size.
#[derive(Deserialize)]
struct RawRegion {
    width: u32,
    height: u32,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
}

/// The visible rectangle `x, y, w, h` of a raster `width` by `height`, all in that raster's pixels. Decoding refuses
/// one that leaves its size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RawRegion")]
pub struct Region {
    pub width: u32,
    pub height: u32,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl TryFrom<RawRegion> for Region {
    type Error = String;
    fn try_from(r: RawRegion) -> Result<Self, String> {
        if u64::from(r.x) + u64::from(r.w) > u64::from(r.width) || u64::from(r.y) + u64::from(r.h) > u64::from(r.height)
        {
            return Err("a region leaves its size".to_string());
        }
        Ok(Region {
            width: r.width,
            height: r.height,
            x: r.x,
            y: r.y,
            w: r.w,
            h: r.h,
        })
    }
}

/// What a decoder reads before it checks a view's bounds.
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum RawFileView {
    Image {
        #[serde(deserialize_with = "zoom")]
        zoom: f32,
        #[serde(default)]
        region: Option<Region>,
    },
    Page {
        page: u32,
        pages: u32,
        #[serde(deserialize_with = "zoom")]
        zoom: f32,
        #[serde(default)]
        region: Option<Region>,
    },
    Picture,
    Lines {
        first: u32,
        last: u32,
    },
    Text,
    Editing,
}

/// How much of a file is in view. `Image`: served-image pixels, `zoom` 1 meaning the picture fits the pane. `Page`: the
/// 1-based page of `pages`, its region in the page raster's pixels. A `region` is none while nothing is drawn (the
/// preview is covered), the kind and the zoom still being the view's. `Picture` is an SVG, a video's poster or a plugin's
/// picture with no page. `Lines` are 1-based and inclusive. `Text` is text whose lines cannot be told. `Editing` says
/// the text on screen may differ from the file. Decoding refuses a zoom that is not finite and positive, `first` after
/// `last` and a page outside its count.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "RawFileView", tag = "kind", rename_all = "snake_case")]
pub enum FileView {
    Image {
        zoom: f32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        region: Option<Region>,
    },
    Page {
        page: u32,
        pages: u32,
        zoom: f32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        region: Option<Region>,
    },
    Picture,
    Lines {
        first: u32,
        last: u32,
    },
    Text,
    Editing,
}

impl TryFrom<RawFileView> for FileView {
    type Error = String;
    fn try_from(r: RawFileView) -> Result<Self, String> {
        Ok(match r {
            RawFileView::Image { zoom, region } => FileView::Image { zoom, region },
            RawFileView::Page {
                page,
                pages,
                zoom,
                region,
            } if (1..=pages).contains(&page) => FileView::Page {
                page,
                pages,
                zoom,
                region,
            },
            RawFileView::Page { .. } => return Err("a page is outside its count".to_string()),
            RawFileView::Picture => FileView::Picture,
            RawFileView::Lines { first, last } if first <= last => FileView::Lines { first, last },
            RawFileView::Lines { .. } => return Err("first is after last".to_string()),
            RawFileView::Text => FileView::Text,
            RawFileView::Editing => FileView::Editing,
        })
    }
}

/// `deserialize_with` for optional words of at most `MAX_SHOWN_WHY` bytes.
fn why<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    let why = Option::<String>::deserialize(d)?;
    if why.as_ref().is_some_and(|why| why.len() > MAX_SHOWN_WHY) {
        return Err(D::Error::custom(format_args!("more than {MAX_SHOWN_WHY} bytes")));
    }
    Ok(why)
}

/// How the preview shows a file that is a web page: `drawn` live in the pane, or not, and then `why` says why its text
/// shows instead, or is none while the page is on its way and the pane shows neither.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ShownWebPage {
    pub drawn: bool,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "why")]
    pub why: Option<String>,
}

/// What the preview pane holds. `Other` is anything with no project file: a folder's page, a session or computer page,
/// the preamble, the refused-hello notice, a concept note in the editor. A file's `web_page` is none for a file that is no
/// web page, for one in the editor or under the home page, and from a window that predates it, whose drawn page is told by
/// `FileView::Text` alone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ShownPreview {
    Empty,
    Canvas,
    ChatPicture,
    Other,
    File {
        #[serde(deserialize_with = "within::<_, MAX_SHOWN_NODE>")]
        node_id: String,
        pinned: bool,
        view: FileView,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        web_page: Option<ShownWebPage>,
    },
}

/// The session whose preview the window shows. `covered` says a full-height drawer or a maximized pane hides the
/// preview, so the person does not see it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShownRow {
    #[serde(deserialize_with = "within::<_, MAX_SHOWN_WORKSPACE>")]
    pub workspace_id: String,
    pub covered: bool,
    pub preview: ShownPreview,
}

/// `fe.shown`: what this window shows of the daemon it is sent to. `row: None` is a session of another computer, or
/// none. A later report replaces an earlier one. `draws_web_pages`: whether this window can draw a web page in its preview
/// at all, none from a window that predates the field.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FeShownReq {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row: Option<ShownRow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draws_web_pages: Option<bool>,
}

/// `fe.shown` reply: a bare ack, as `fe.presence`'s; the window ignores it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeShownRes {
    pub ok: bool,
}

/// `fe.shown.read`: ask for what the window in use shows.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FeShownReadReq {}

/// A reported row as the daemon resolved it: `workspace_id` canonical and `slug` when rows knows the row, the file's
/// absolute `path` and its `in_project` node id (less `files:`) only when files accepts the node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShownRowRead {
    pub workspace_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slug: Option<String>,
    pub covered: bool,
    pub preview: ShownPreview,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_project: Option<String>,
}

/// `fe.shown.read` reply: the window in use (its hello name), why it was chosen (`last-used`, `same-computer`,
/// `last-connected`), the age in seconds of its last input (`used_s`, none when none was seen) and of its report, the
/// row it shows of this computer, none when it shows no session of this computer, and `draws_web_pages` as it told it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FeShownReadRes {
    pub window: String,
    pub why: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub used_s: Option<u64>,
    pub report_s: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row: Option<ShownRowRead>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draws_web_pages: Option<bool>,
}

#[cfg(test)]
#[path = "shown_tests.rs"]
mod shown_tests;
