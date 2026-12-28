// a session's project and the widgets of its folder (wire guarantee 20): optional fields of a declared session

use serde::Deserializer;

use super::*;

/// The longest id, of a shared workspace or of a node, a `ProjectRef` may carry, in characters.
pub const MAX_PROJECT_ID: usize = 128;
/// The longest widget label, in characters.
pub const MAX_WIDGET_LABEL: usize = 60;
/// The longest widget name, in characters, which is a file name's length: a longer one is no widget, since a cut name is
/// another widget's.
pub const MAX_WIDGET_NAME: usize = 255;
/// The longest text of a `value` widget, in characters.
pub const MAX_WIDGET_TEXT: usize = 40;
/// The longest unit of a `value` or `series` widget, in characters.
pub const MAX_WIDGET_UNIT: usize = 16;
/// The most points a `series` widget keeps: its last ones.
pub const MAX_WIDGET_POINTS: usize = 500;
/// The most widgets a folder shows.
pub const MAX_WIDGETS: usize = 8;
/// A widget whose file was not written for this many seconds is taken for one of a job that does not run.
pub const WIDGET_RUNS_SECS: u64 = 15 * 60;
/// The longest path of an `image` widget's file or of a `page` widget's page, in characters: a longer one is no widget, since a
/// cut path names another file.
pub const MAX_WIDGET_FILE: usize = 512;
/// The most bytes the widgets of one answer take, as JSON ([`fit_widgets`]). Each entry says its newest twice, so with this
/// they take at most half of an envelope and never fail the list that carries them.
pub const MAX_WIDGETS_BYTES: usize = crate::codec::MAX_ENVELOPE_BYTES / 4;

/// A project of a shared workspace: the workspace's id beside the node's id, so a project of a workspace a hub no
/// longer holds reads as unknown and never as another workspace's project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectRef {
    pub workspace: String,
    pub node: String,
}

impl ProjectRef {
    /// The words for what makes this project unfit to keep, `None` when it is fit: each id is a non-empty text of at most
    /// `MAX_PROJECT_ID` characters. A daemon checks nothing more of it (no id is looked up in a shared workspace).
    pub fn refusal(&self) -> Option<String> {
        let long = |id: &str| id.chars().count() > MAX_PROJECT_ID;
        if self.workspace.is_empty() || self.node.is_empty() {
            Some("a project names its shared workspace and its node, and neither id may be empty".to_string())
        } else if long(&self.workspace) || long(&self.node) {
            Some(format!("a project's ids are at most {MAX_PROJECT_ID} characters each"))
        } else {
            None
        }
    }
}

/// The shape of a widget, by `form` on the wire and in its file. A form this build does not know does not decode, and a
/// reader of a record that holds one reads it as no widget ([`lenient_widget`], [`lenient_widgets`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "form", rename_all = "snake_case")]
pub enum WidgetForm {
    Value {
        /// A number in its place is read as its text.
        #[serde(deserialize_with = "text_or_number")]
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unit: Option<String>,
    },
    Progress {
        value: f64,
        of: f64,
    },
    Series {
        /// `null`, which is what JSON has for a number that is not finite, is left out.
        #[serde(deserialize_with = "finite_points")]
        points: Vec<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unit: Option<String>,
    },
    /// A picture in the session's folder: its path from there, with `/`.
    Image {
        file: String,
    },
    /// A web page that draws what the file's `data` holds: one in the session's folder, by the same path, which ends in `.html`, or
    /// by its bare name one that comes with the release ([`is_ready_page`]). The data is no member here: a list and a declaration say
    /// that there is such a widget, and who draws it reads the data from its file.
    Page {
        page: String,
        /// One this build does not know reads as the middle one.
        #[serde(default, deserialize_with = "lenient_size")]
        size: WidgetSize,
        /// The last write of the page or of its data, in Unix milliseconds, as the daemon that reads the folder sees it, and never from the
        /// widget's file: who shows the page asks for the widget again when this moves, which `at` does only once a second.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        made: Option<u64>,
    },
}

/// How much room a page is given: one tile, two side by side, or two by two.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WidgetSize {
    S,
    #[default]
    M,
    L,
}

/// Whether a `page` widget's `page` names one that comes with the release, and no file of the session's folder.
pub fn is_ready_page(page: &str) -> bool {
    !page.to_ascii_lowercase().ends_with(".html")
}

/// How a job ended. A widget with none is of a job that runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WidgetState {
    Done,
    Failed,
}

/// One widget of a session's folder: the file `.sot-widgets/<name>.json` there, and `at`, the Unix second of its last write.
/// On the wire the form's own members sit beside the others, for example
/// `{"form":"progress","name":"epoch","label":"epoch","at":1767225600,"value":3,"of":10}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Widget {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// `null` is none.
    #[serde(default, deserialize_with = "text_or_none")]
    pub label: String,
    pub at: u64,
    /// A state this build does not know reads as none.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "lenient_state")]
    pub state: Option<WidgetState>,
    /// The Unix second at which a bar that runs will be full at the pace it moves, as the daemon that reads its folder has seen it;
    /// none where that is not known, and never from the file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ends: Option<u64>,
    #[serde(flatten)]
    pub form: WidgetForm,
}

/// The first `max` characters of `s`: a cut is on a character boundary.
fn cut(s: String, max: usize) -> String {
    match s.char_indices().nth(max) {
        Some((end, _)) => s[..end].to_string(),
        None => s,
    }
}

impl Widget {
    /// The widget as the wire may carry it: the one function of its bounds, which the reader of a widget's file and every
    /// reader of a peer's widget applies. A label is cut to `MAX_WIDGET_LABEL` characters, a text to `MAX_WIDGET_TEXT`, a unit to `MAX_WIDGET_UNIT` (an empty one is none), and a series keeps its last
    /// `MAX_WIDGET_POINTS` points; a cut is never a refusal. A number JSON cannot carry (not finite) never reaches the wire:
    /// a series drops that point (before it keeps its last ones). `None` for those that have nothing to cut to: a progress
    /// with such a number, an image or a page whose path is empty or longer than `MAX_WIDGET_FILE`, a page of the release whose name has
    /// anything but letters, digits, `-` and `_`, and a name longer than `MAX_WIDGET_NAME`.
    pub fn bounded(self) -> Option<Widget> {
        if self.name.chars().count() > MAX_WIDGET_NAME {
            return None;
        }
        let unit_of = |unit: Option<String>| unit.filter(|u| !u.is_empty()).map(|u| cut(u, MAX_WIDGET_UNIT));
        let form = match self.form {
            WidgetForm::Value { text, unit } => WidgetForm::Value { text: cut(text, MAX_WIDGET_TEXT), unit: unit_of(unit) },
            WidgetForm::Progress { value, of } if value.is_finite() && of.is_finite() => WidgetForm::Progress { value, of },
            WidgetForm::Progress { .. } => return None,
            WidgetForm::Series { mut points, unit } => {
                points.retain(|p| p.is_finite());
                keep_last(&mut points, MAX_WIDGET_POINTS);
                WidgetForm::Series { points, unit: unit_of(unit) }
            }
            WidgetForm::Image { file } if (1..=MAX_WIDGET_FILE).contains(&file.chars().count()) => WidgetForm::Image { file },
            WidgetForm::Page { page, size, made }
                if (1..=MAX_WIDGET_FILE).contains(&page.chars().count())
                    && (!is_ready_page(&page) || page.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))) => WidgetForm::Page { page, size, made },
            WidgetForm::Image { .. } | WidgetForm::Page { .. } => return None,
        };
        Some(Widget {
            name: self.name, label: cut(self.label, MAX_WIDGET_LABEL), at: self.at, state: self.state, ends: self.ends, form,
        })
    }
}

fn keep_last(points: &mut Vec<f64>, max: usize) {
    let extra = points.len().saturating_sub(max);
    points.drain(..extra);
}

/// The one widget a record still says beside its list, for a page that draws one (`widget`), of those with a form such a page
/// draws, which an image and a page are not: the first by name of those written within [`WIDGET_RUNS_SECS`] of the last written, so it stays
/// the same one while a job writes several in turn, and after the job.
pub fn one_widget(widgets: &[Widget]) -> Option<Widget> {
    let drawn = || widgets.iter().filter(|w| !matches!(w.form, WidgetForm::Image { .. } | WidgetForm::Page { .. }));
    let last = drawn().map(|w| w.at).max()?;
    drawn().filter(|w| last - w.at < WIDGET_RUNS_SECS).min_by(|a, b| a.name.cmp(&b.name)).cloned()
}

/// A session with widgets, as the Widgets page knows one: by its computer's name and its row's id there. The daemon lists its own to the
/// page, and a window tells it those of the other computers it is connected to (`fe.widgets`), whose folders this daemon does not read.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionWidgets {
    pub host: String,
    pub row: String,
    /// Empty for a session with no agent.
    #[serde(default)]
    pub handle: String,
    /// What the window's session strip calls it.
    #[serde(default)]
    pub name: String,
    #[serde(default, deserialize_with = "lenient_widgets")]
    pub widgets: Vec<Widget>,
}

/// `fe.widgets`: every session with widgets of the computers this window is connected to but the daemon's own, whole, in place of the
/// window's last. The answer is [`super::FePresenceRes`], a bare ack.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FeWidgetsReq {
    pub sessions: Vec<SessionWidgets>,
}

/// Cuts the widgets of one answer's entries to [`MAX_WIDGETS_BYTES`] together, so that no folder's files can make a list too
/// long to be sent: every series keeps fewer of its last points, by halves, then every entry fewer of its widgets.
pub fn fit_widgets(entries: &mut [&mut Vec<Widget>]) {
    let (mut points, mut most) = (MAX_WIDGET_POINTS, MAX_WIDGETS);
    let bytes = |entries: &[&mut Vec<Widget>]| -> usize {
        entries.iter().map(|widgets| serde_json::to_vec(widgets).map_or(0, |json| json.len())).sum()
    };
    while bytes(entries) > MAX_WIDGETS_BYTES && most > 0 {
        if points > 1 { points /= 2 } else { most -= 1 }
        for widget in entries.iter_mut().flat_map(|widgets| {
            widgets.truncate(most);
            widgets.iter_mut()
        }) {
            if let WidgetForm::Series { points: held, .. } = &mut widget.form {
                keep_last(held, points);
            }
        }
    }
}

/// `deserialize_with` for a text: a number is its text.
fn text_or_number<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    match serde_json::Value::deserialize(d)? {
        serde_json::Value::String(text) => Ok(text),
        serde_json::Value::Number(number) => Ok(number.to_string()),
        _ => Err(serde::de::Error::custom("a text or a number")),
    }
}

/// `deserialize_with` for a label: `null` is an empty one.
fn text_or_none<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(Option::<String>::deserialize(d)?.unwrap_or_default())
}

/// `deserialize_with` for a series: its numbers, whatever is not one left out.
fn finite_points<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<f64>, D::Error> {
    Ok(Vec::<serde_json::Value>::deserialize(d)?.iter().filter_map(serde_json::Value::as_f64).collect())
}

/// `deserialize_with` for a widget's state: one this build does not know, or of another type, is none.
fn lenient_state<'de, D: Deserializer<'de>>(d: D) -> Result<Option<WidgetState>, D::Error> {
    Ok(serde_json::from_value(serde_json::Value::deserialize(d)?).unwrap_or(None))
}

/// `deserialize_with` for a page's size, read as a widget's state is.
fn lenient_size<'de, D: Deserializer<'de>>(d: D) -> Result<WidgetSize, D::Error> {
    Ok(serde_json::from_value(serde_json::Value::deserialize(d)?).unwrap_or_default())
}

fn read_widget(raw: serde_json::Value) -> Option<Widget> {
    serde_json::from_value::<Widget>(raw).ok().and_then(Widget::bounded)
}

/// `deserialize_with` for a record's widget: a widget this build cannot read (a form it does not know, a member missing
/// or of the wrong type) is no widget, so it never fails the record that holds it nor the answer that holds the record,
/// and one it can read is bounded.
pub(crate) fn lenient_widget<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Widget>, D::Error> {
    Ok(Option::<serde_json::Value>::deserialize(d)?.and_then(read_widget))
}

/// `deserialize_with` for a record's list of widgets: each read as [`lenient_widget`] reads the one, those it cannot read left
/// out, and the first `MAX_WIDGETS` kept; anything but a list is none.
pub(crate) fn lenient_widgets<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Widget>, D::Error> {
    let raw = serde_json::Value::deserialize(d)?;
    let list = if let serde_json::Value::Array(list) = raw { list } else { Vec::new() };
    Ok(list.into_iter().filter_map(read_widget).take(MAX_WIDGETS).collect())
}

/// `deserialize_with` for a record's project, read as the widget is: a project this build cannot read (a text, a
/// member missing or of the wrong type, a shape a later build gives it) is no project, so it never fails the record that
/// holds it nor the answer that holds the record.
pub(crate) fn lenient_project<'de, D: Deserializer<'de>>(d: D) -> Result<Option<ProjectRef>, D::Error> {
    let raw = Option::<serde_json::Value>::deserialize(d)?;
    Ok(raw.and_then(|v| serde_json::from_value::<ProjectRef>(v).ok()))
}

#[cfg(test)]
#[path = "project_widget_tests.rs"]
mod project_widget_tests;
