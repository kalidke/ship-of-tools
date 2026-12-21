// a session's project and its widget (wire guarantee 20): two optional fields of a declared session

use serde::Deserializer;

use super::*;

/// The longest id, of a shared workspace or of a node, a `ProjectRef` may carry, in characters.
pub const MAX_PROJECT_ID: usize = 128;
/// The longest widget label, in characters.
pub const MAX_WIDGET_LABEL: usize = 60;
/// The longest text of a `value` widget, in characters.
pub const MAX_WIDGET_TEXT: usize = 40;
/// The longest unit of a `value` or `series` widget, in characters.
pub const MAX_WIDGET_UNIT: usize = 16;
/// The most points a `series` widget keeps: its last ones.
pub const MAX_WIDGET_POINTS: usize = 120;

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

/// The shape of a widget, by `form` on the wire. A form this build does not know (a later build adds `picture`) does
/// not decode, and a reader of a record that holds one reads it as no widget (`lenient_widget`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "form", rename_all = "snake_case")]
pub enum WidgetForm {
    Value {
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unit: Option<String>,
    },
    Progress {
        value: f64,
        of: f64,
    },
    Series {
        points: Vec<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unit: Option<String>,
    },
}

/// One session's widget: a labeled value, progress or series, and the Unix second it was last set. On the wire the
/// form's own members sit beside `label` and `at`, for example
/// `{"form":"progress","label":"epoch","at":1767225600,"value":3,"of":10}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Widget {
    pub label: String,
    pub at: u64,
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
    /// The widget as the wire may carry it: the one function of its bounds, which every setter calls and every reader
    /// of a peer's widget applies. A label is cut to `MAX_WIDGET_LABEL` characters, a text to `MAX_WIDGET_TEXT`, a unit
    /// to `MAX_WIDGET_UNIT`, and a series keeps its last `MAX_WIDGET_POINTS` points; a cut is never a refusal. A number
    /// JSON cannot carry (not finite) never reaches the wire: a series drops that point (before it keeps its last ones)
    /// and a progress with such a number is no widget, so `None`.
    pub fn bounded(self) -> Option<Widget> {
        let form = match self.form {
            WidgetForm::Value { text, unit } => {
                WidgetForm::Value { text: cut(text, MAX_WIDGET_TEXT), unit: unit.map(|u| cut(u, MAX_WIDGET_UNIT)) }
            }
            WidgetForm::Progress { value, of } => {
                if !value.is_finite() || !of.is_finite() {
                    return None;
                }
                WidgetForm::Progress { value, of }
            }
            WidgetForm::Series { mut points, unit } => {
                points.retain(|p| p.is_finite());
                let extra = points.len().saturating_sub(MAX_WIDGET_POINTS);
                points.drain(..extra);
                WidgetForm::Series { points, unit: unit.map(|u| cut(u, MAX_WIDGET_UNIT)) }
            }
        };
        Some(Widget { label: cut(self.label, MAX_WIDGET_LABEL), at: self.at, form })
    }
}

/// What a session sets: a widget's label and form, with no time (`at` is the daemon's clock at the set, so a member
/// of that name in a request is ignored).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WidgetSet {
    pub label: String,
    #[serde(flatten)]
    pub form: WidgetForm,
}

impl WidgetSet {
    /// The widget this set makes at the Unix second `at`, as the wire may carry it (`Widget::bounded`); `None` for a
    /// progress with a number JSON cannot carry.
    pub fn at(self, at: u64) -> Option<Widget> {
        Widget { label: self.label, at, form: self.form }.bounded()
    }
}

/// The row the asking session runs in (its `$SOT_WORKSPACE_ID`): the one name a `session.widget` request carries, so
/// the widget is that row's and no request can name another session (attribution among one account's programs, as a
/// chat post's, not a security boundary).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WidgetBy {
    pub row: String,
}

/// `session.widget` request: exactly one of `set` and `clear: true`; anything else is refused `bad_request`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionWidgetReq {
    pub by: WidgetBy,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set: Option<WidgetSet>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub clear: bool,
}

/// `session.widget` reply: the widget was kept (a set) or is gone (a clear).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionWidgetRes {
    pub ok: bool,
}

/// `deserialize_with` for a record's widget: a widget this build cannot read (a form it does not know, a member missing
/// or of the wrong type) is no widget, so it never fails the record that holds it nor the answer that holds the record,
/// and one it can read is bounded as a setter's is.
pub(crate) fn lenient_widget<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Widget>, D::Error> {
    let raw = Option::<serde_json::Value>::deserialize(d)?;
    Ok(raw.and_then(|v| serde_json::from_value::<Widget>(v).ok()).and_then(Widget::bounded))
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
