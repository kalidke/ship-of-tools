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
/// The longest `now` of a widget, in characters.
pub const MAX_WIDGET_NOW: usize = 60;
/// The longest unit of a `value` or `series` widget, in characters.
pub const MAX_WIDGET_UNIT: usize = 16;
/// The most points a `series` widget keeps: its last ones.
pub const MAX_WIDGET_POINTS: usize = 500;
/// The most widgets a folder shows.
pub const MAX_WIDGETS: usize = 8;
/// A widget that says nothing of how often it is read has stopped being read after this many seconds.
pub const WIDGET_RUNS_SECS: u64 = 15 * 60;
/// And one that says it, after this many times that long, and never before a minute.
const MISSED: u64 = 3;
const LEAST_SECS: u64 = 60;
/// The longest path of an `image` widget's file or of a widget's page, in characters: a longer one is none, since a cut path names
/// another file.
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

/// The graphic of a widget's small card, by `form` on the wire and in its file. A form this build does not know does not decode, and a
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
    /// None of these: the widget has a page ([`Widget::page`]), and its small card shows how far its job is, or what runs.
    Page,
}

/// Whether a widget's `page` names one that comes with the release, and no file of the session's folder.
pub fn is_ready_page(page: &str) -> bool {
    !page.to_ascii_lowercase().ends_with(".html")
}

/// How a job ended, that it waits for its person, or that a thing is there and in order and does not run, such as an instrument that is
/// free. A widget with none is of a job that runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WidgetState {
    Done,
    Failed,
    Asks,
    Idle,
}

/// How far a job is. A member that is no number is none.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct HowFar {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub of: Option<f64>,
}

/// One widget of a session's folder: the file `.sot-widgets/<name>.json` there, and `at`, the Unix second of its last write.
/// On the wire the form's own members sit beside the others, for example
/// `{"form":"progress","name":"epoch","label":"epoch","at":1767225600,"value":3,"of":10}`. What every widget may say of its job, whatever
/// its form, is `now`, `value` and `of`, `read` and `every`; and every one may have a `page`. A `size`, which a page once had, is read by
/// nobody.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Widget {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// What is no text is none.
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
    /// What runs now, in a few words.
    #[serde(default, skip_serializing_if = "String::is_empty", deserialize_with = "text_or_none")]
    pub now: String,
    /// The Unix second at which the job's own state was read, by the clock of who read it.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "lenient_seconds")]
    pub read: Option<u64>,
    /// How many seconds lie between two readings.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "lenient_seconds_up")]
    pub every: Option<u64>,
    /// Its full card, a web page that draws what the file's `data` holds: one in the session's folder, by an image's kind of path, which ends
    /// in `.html`, or by its bare name one that comes with the release ([`is_ready_page`]). The data is no member here: a list and a
    /// declaration say that there is such a page, and who draws it reads the data from the file.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "lenient_text")]
    pub page: Option<String>,
    /// The last write of the page or of its data, in Unix milliseconds, as the daemon that reads the folder sees it, and never from the
    /// widget's file: who shows the page asks for the widget again when this moves, which `at` does only once a second.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub made: Option<u64>,
    #[serde(flatten)]
    pub form: WidgetForm,
    /// Of every form but `progress`, whose own members these two are ([`Widget::far`]): of one it is none.
    #[serde(flatten, deserialize_with = "how_far_beside")]
    pub how_far: HowFar,
}

/// The first `max` characters of `s`: a cut is on a character boundary.
fn cut(s: String, max: usize) -> String {
    match s.char_indices().nth(max) {
        Some((end, _)) => s[..end].to_string(),
        None => s,
    }
}

/// What runs, as it can be read on one line: without the characters that are drawn as nothing or turn others round, blanks alone as none, and
/// with a mark where it is cut to [`MAX_WIDGET_NOW`] characters.
fn said(now: &str) -> String {
    let seen: String = now.chars().map(|c| if c.is_whitespace() { ' ' } else { c }).filter(|c| !crate::page_reply::unsafe_char(*c)).collect();
    let line = seen.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= MAX_WIDGET_NOW { line } else { cut(line, MAX_WIDGET_NOW - 1).trim_end().to_string() + "\u{2026}" }
}

impl Widget {
    /// The widget of a job that runs and says nothing of itself but its form.
    pub fn new(name: impl Into<String>, at: u64, form: WidgetForm) -> Self {
        Widget { name: name.into(), label: String::new(), at, state: None, ends: None, now: String::new(), read: None, every: None, page: None, made: None, form, how_far: HowFar::default() }
    }

    /// The widget as the wire may carry it: the one function of its bounds, which the reader of a widget's file and every
    /// reader of a peer's widget applies. A label is cut to `MAX_WIDGET_LABEL` characters, a text to `MAX_WIDGET_TEXT`, a unit to `MAX_WIDGET_UNIT` (an empty one is none), and a series keeps its last
    /// `MAX_WIDGET_POINTS` points; a cut is never a refusal. A number JSON cannot carry (not finite) never reaches the wire:
    /// a series drops that point (before it keeps its last ones). `None` for those that have nothing to cut to: a progress
    /// with such a number, an image whose path is empty or longer than `MAX_WIDGET_FILE`, and a name longer than `MAX_WIDGET_NAME`. A page
    /// of such a path, or one of the release whose name has anything but letters, digits, `-` and `_`, is no page, and a widget of the form
    /// `page` is none without one.
    pub fn bounded(self) -> Option<Widget> {
        if self.name.chars().count() > MAX_WIDGET_NAME {
            return None;
        }
        let unit_of = |unit: Option<String>| unit.filter(|u| !u.is_empty()).map(|u| cut(u, MAX_WIDGET_UNIT));
        let named = |page: &String| (1..=MAX_WIDGET_FILE).contains(&page.chars().count())
            && (!is_ready_page(page) || page.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')));
        let page = self.page.filter(named);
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
            WidgetForm::Page if page.is_some() => WidgetForm::Page,
            WidgetForm::Image { .. } | WidgetForm::Page => return None,
        };
        let finite = |n: Option<f64>| n.filter(|n| n.is_finite());
        let how_far = HowFar { value: finite(self.how_far.value), of: finite(self.how_far.of) };
        Some(Widget {
            name: self.name, label: cut(self.label, MAX_WIDGET_LABEL), at: self.at, state: self.state, ends: self.ends, now: said(&self.now),
            // nothing was read after the file that says so was written: a later second is of another clock, or no count of seconds
            read: self.read.map(|read| read.min(self.at)), every: self.every.filter(|secs| *secs > 0), made: self.made.filter(|_| page.is_some()), page, form, how_far,
        })
    }

    /// How far its job is, as its form says or as is said beside it: the value, and of how many.
    pub fn far(&self) -> Option<(f64, Option<f64>)> {
        match self.form {
            WidgetForm::Progress { value, of } => Some((value, Some(of))),
            _ => self.how_far.value.map(|value| (value, self.how_far.of)),
        }
    }

    /// The Unix second its job was last read: as it says, or that of its file's last write.
    pub fn read_at(&self) -> u64 {
        self.read.unwrap_or(self.at)
    }

    /// Whether it is read no more, at the Unix second `now`: what it says is old and says nothing of now. What ended is not read, and a job
    /// that waits for its person may say nothing meanwhile, so that one has stopped only where it says how often it is read.
    pub fn stopped(&self, now: u64) -> bool {
        let bound = match (self.state, self.every) {
            (Some(WidgetState::Done | WidgetState::Failed), _) | (Some(WidgetState::Asks), None) => return false,
            (_, Some(secs)) => secs.saturating_mul(MISSED).max(LEAST_SECS),
            (_, None) => WIDGET_RUNS_SECS,
        };
        now.saturating_sub(self.read_at()) > bound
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
    let drawn = || widgets.iter().filter(|w| !matches!(w.form, WidgetForm::Image { .. } | WidgetForm::Page));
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
    /// The session's own work state, by the registry's word (`working`, `waiting`, `blocked`, `done`, `idle`); empty where none is known.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub state: String,
    #[serde(default, deserialize_with = "lenient_widgets")]
    pub widgets: Vec<Widget>,
    /// The project it was placed in, as its own computer keeps it.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "lenient_project")]
    pub project: Option<ProjectRef>,
    /// The node it stands under on the page. The daemon alone says it, by its copy of the shared workspace.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<WidgetGroup>,
}

/// A node of the shared workspace, of whatever kind, that a session with widgets stands under: the one it was placed in, or, `suggested`,
/// the one its folder is a place of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WidgetGroup {
    pub node: String,
    /// The node's name as the copy has it, its id where it has none.
    pub name: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub suggested: bool,
}

/// `fe.widgets`: every session with widgets of the computers this window is connected to but the daemon's own, and the session it shows where
/// that is one of theirs, whole, in place of the window's last. The answer is [`super::FePresenceRes`], a bare ack.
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

/// `deserialize_with` for a label and for what runs: anything but a text is an empty one.
fn text_or_none<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(serde_json::Value::deserialize(d)?.as_str().unwrap_or_default().to_string())
}

/// `deserialize_with` for a series: its numbers, whatever is not one left out.
fn finite_points<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<f64>, D::Error> {
    Ok(Vec::<serde_json::Value>::deserialize(d)?.iter().filter_map(serde_json::Value::as_f64).collect())
}

/// `deserialize_with` for a widget's state: one this build does not know, or of another type, is none.
fn lenient_state<'de, D: Deserializer<'de>>(d: D) -> Result<Option<WidgetState>, D::Error> {
    Ok(serde_json::from_value(serde_json::Value::deserialize(d)?).unwrap_or(None))
}

/// `deserialize_with` for a number: anything else is none.
fn lenient_number<'de, D: Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
    Ok(serde_json::Value::deserialize(d)?.as_f64())
}

/// `deserialize_with` for how far a job is: none beside a form that says it itself.
fn how_far_beside<'de, D: Deserializer<'de>>(d: D) -> Result<HowFar, D::Error> {
    #[derive(Deserialize)]
    struct Beside {
        form: String,
        #[serde(default, deserialize_with = "lenient_number")]
        value: Option<f64>,
        #[serde(default, deserialize_with = "lenient_number")]
        of: Option<f64>,
    }
    let Beside { form, value, of } = Beside::deserialize(d)?;
    Ok(if form == "progress" { HowFar::default() } else { HowFar { value, of } })
}

/// `deserialize_with` for whole seconds: a fraction is dropped, or, of a time between two readings, made whole; anything else is none.
fn lenient_seconds<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u64>, D::Error> {
    Ok(lenient_number(d)?.filter(|secs| *secs >= 0.0).map(|secs| secs as u64))
}

fn lenient_seconds_up<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u64>, D::Error> {
    Ok(lenient_number(d)?.filter(|secs| *secs > 0.0).map(|secs| secs.ceil() as u64))
}

/// `deserialize_with` for a page's name: what is no text is none.
fn lenient_text<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    Ok(serde_json::Value::deserialize(d)?.as_str().map(String::from))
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
