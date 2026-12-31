//! What the daemon's log says of a text that a person typed, or may have typed: how long it is, and nothing of it (server's guarantee 15).

use std::fmt;

/// A text that a person typed into a session, or that stood in its input box. Printed for a log it is its length alone, and it has no
/// `Display`, so no line of the log can have its words by oversight. [`Typed::words`] gives them to what types them and to what tells the
/// person.
#[derive(Clone, Default, PartialEq, Eq)]
pub(crate) struct Typed(String);

impl Typed {
    pub(crate) fn words(&self) -> &str {
        &self.0
    }
}

impl From<String> for Typed {
    fn from(text: String) -> Self {
        Self(text)
    }
}

impl fmt::Debug for Typed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} characters", self.0.chars().count())
    }
}

/// An error as its whole chain, for the log. A request that does not decode is said to be one, with no more than the name of a missing
/// field: serde quotes the value it read, which may be what a person typed. Who asked is answered with the error itself.
pub(crate) fn error_for_log(error: &anyhow::Error) -> String {
    let say = |cause: &(dyn std::error::Error + 'static)| {
        let said = cause.to_string();
        if cause.is::<serde_json::Error>() && !said.starts_with("missing field") { "a value of the wrong kind".to_string() } else { said }
    };
    error.chain().map(say).collect::<Vec<_>>().join(": ")
}
