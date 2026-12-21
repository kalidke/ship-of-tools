use std::io::{Error, ErrorKind};

use super::*;

/// An entry in the way of the link is named, and any other error of the platform's link call is a fault and no reason of the
/// place's.
#[test]
fn a_link_that_was_not_made_is_an_entry_in_the_way_or_a_fault() {
    for kind in [ErrorKind::AlreadyExists, ErrorKind::InvalidInput] {
        let Stop::InTheWay(words) = refused(Error::new(kind, "\"data\" is not a plain folder"), "data/run-1") else { panic!("{kind:?}") };
        assert!(words.contains("data/run-1") && words.contains("not a plain folder"), "{words}");
    }
    for kind in [ErrorKind::Unsupported, ErrorKind::StorageFull] {
        assert!(matches!(refused(Error::from(kind), "data/run-1"), Stop::Fault(_)), "{kind:?}");
    }
}
