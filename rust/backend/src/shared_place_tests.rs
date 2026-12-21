use std::io::{Error, ErrorKind};

use super::*;

/// What the platform's link call refuses is the answer's reason: a computer that has no such call has not built it, an entry
/// in the way is named, and any other error is a fault and no reason of the place's.
#[test]
fn an_unsupported_link_is_said_not_built() {
    assert_eq!(refused(Error::from(ErrorKind::Unsupported), "data/run-1"), Stop::Shut("not_built"));
    for kind in [ErrorKind::AlreadyExists, ErrorKind::InvalidInput] {
        let Stop::InTheWay(words) = refused(Error::new(kind, "\"data\" is not a plain folder"), "data/run-1") else { panic!("{kind:?}") };
        assert!(words.contains("data/run-1") && words.contains("not a plain folder"), "{words}");
    }
    assert!(matches!(refused(Error::from(ErrorKind::StorageFull), "data/run-1"), Stop::Fault(_)));
}
