//! The test tool of the protocol's done test: the five commands a client offers it, over the crate's own pieces. Not
//! product: nothing runs it but a person's test, and it installs nothing.
//!
//!   done_test_client <folder> join <invitation>
//!   done_test_client <folder> read [<seconds>]
//!   done_test_client <folder> change          the sets, a JSON list, on standard input
//!   done_test_client <folder> invite <node> <level> <name>
//!   done_test_client <folder> log [<node>]
//!
//! The folder holds the member's key, the copy of the records and the joined workspace (`joined.json`). Each command
//! prints one JSON value on standard output; a refusal is printed as the server sent it, with exit status 1.

use std::error::Error;
use std::io::{ErrorKind, Read as _};
use std::path::Path;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::json;
use sot_platform::host::{read_regular, write_durable_private};
use sot_shared::{
    Change, Changed, Client, Invitation, Joined, Key, Log, Offer, Pin, Present, Read, ReadAnswer,
    Refusal, Request, Set, Store, Terms,
};

/// What `joined.json` keeps: where the member's workspace is and who they are in it.
#[derive(Serialize, Deserialize)]
struct Home {
    workspace: String,
    member: String,
    certificate: String,
    addresses: Vec<String>,
}

enum Stop {
    /// The server refused: its status and its body, the body printed as sent.
    Refused(u16, Vec<u8>),
    Failed(Box<dyn Error>),
}

impl<E: Into<Box<dyn Error>>> From<E> for Stop {
    fn from(e: E) -> Stop {
        Stop::Failed(e.into())
    }
}

type Answer = Result<Vec<u8>, Stop>;

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// The member's client: the key, the pin and the addresses to try in order.
struct Member {
    key: Key,
    client: Client,
    addresses: Vec<String>,
}

impl Member {
    /// The server's answer body to `request`, or the server's refusal.
    async fn call<R: Request>(&self, request: &R) -> Answer {
        let mut last: Box<dyn Error> = "no address to try".into();
        for address in &self.addresses {
            let signed = self.key.sign_request(request, now())?;
            match self.client.send(address, signed).await {
                Ok((200, _, body)) => return Ok(body),
                Ok((status, _, body)) => return Err(Stop::Refused(status, body)),
                Err(e) => last = e.into(),
            }
        }
        Err(Stop::Failed(last))
    }
}

/// The workspace this folder has joined, if it has.
fn joined(folder: &Path) -> Result<Option<Home>, Box<dyn Error>> {
    match read_regular(&folder.join("joined.json"), 1 << 16) {
        Ok(text) => Ok(Some(serde_json::from_str(&text)?)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

fn home(folder: &Path) -> Result<Home, Box<dyn Error>> {
    Ok(joined(folder)?.ok_or("this folder has joined no workspace")?)
}

fn member(folder: &Path, home: &Home) -> Result<Member, Box<dyn Error>> {
    let pin = Pin::from_hex(&home.certificate).ok_or("joined.json holds no certificate hash")?;
    Ok(Member {
        key: Key::load_or_make(folder)?,
        client: Client::new(pin)?,
        addresses: home.addresses.clone(),
    })
}

async fn join(folder: &Path, text: &str) -> Answer {
    let invitation = Invitation::decode(text)?;
    // One key pair for each workspace (section 3): a folder that has joined one joins no other, and nothing is touched.
    if let Some(home) = joined(folder)?.filter(|h| h.workspace != invitation.workspace) {
        return Err(format!(
            "this folder has joined the workspace {}; join another in a new folder",
            home.workspace
        )
        .into());
    }
    let key = Key::load_or_make(folder)?;
    let who = Member {
        client: Client::new(invitation.certificate)?,
        addresses: invitation.addresses.clone(),
        key,
    };
    let body = who
        .call(&who.key.join(&invitation.workspace, &invitation.code, None))
        .await?;
    let joined: Joined = serde_json::from_slice(&body)?;
    let home = Home {
        workspace: invitation.workspace,
        member: joined.member,
        certificate: invitation.certificate.to_hex(),
        addresses: invitation.addresses,
    };
    write_durable_private(&folder.join("joined.json"), &serde_json::to_vec(&home)?)?;
    Ok(body)
}

/// Reads what is new into `store`, the first read waiting up to `seconds`, until `more` is false; who is present after.
async fn catch_up(who: &Member, store: &mut Store, seconds: u8) -> Result<Vec<Present>, Stop> {
    let mut wait = seconds;
    loop {
        let request = Read {
            workspace: store.workspace().into(),
            since: store.since().map(Into::into),
            wait: (wait > 0).then_some(wait),
            here: None,
        };
        let answer: ReadAnswer = serde_json::from_slice(&who.call(&request).await?)?;
        store.apply_read(&answer);
        if !answer.more {
            store.flush()?;
            return Ok(answer.present);
        }
        wait = 0;
    }
}

/// Reads what is new, waiting up to `seconds`; the whole copy after.
async fn read(folder: &Path, seconds: u8) -> Answer {
    let home = home(folder)?;
    let who = member(folder, &home)?;
    let mut store = Store::open(folder, &home.workspace, &home.member)?;
    let present = catch_up(&who, &mut store, seconds).await?;
    let view = serde_json::to_value(store.view())?;
    let copy = json!({ "records": view["records"], "names": view["names"], "present": present });
    Ok(serde_json::to_vec(&copy)?)
}

/// Queues `sets` as one change with `via` `script`, sends the queue in order up to it, and gives its answer as the
/// server sent it.
async fn change(folder: &Path, sets: Vec<Set>) -> Answer {
    let home = home(folder)?;
    let who = member(folder, &home)?;
    let mut store = Store::open(folder, &home.workspace, &home.member)?;
    let mine = store.queue(sets, now(), "script")?;
    loop {
        let next: Change = store.next().cloned().ok_or("the change left the queue")?;
        let body = match who.call(&next).await {
            Err(Stop::Refused(status, body)) => {
                store.refuse(&next.change_id, &Refusal::read(status, &body))?;
                return Err(Stop::Refused(status, body));
            }
            other => other?,
        };
        let changed: Changed = serde_json::from_slice(&body)?;
        store.answered(&changed)?;
        if next.change_id == mine {
            return Ok(body);
        }
    }
}

async fn invite(folder: &Path, node: &str, level: &str, name: &str) -> Answer {
    let home = home(folder)?;
    let pin = Pin::from_hex(&home.certificate).ok_or("joined.json holds no certificate hash")?;
    let terms = Terms {
        node: node.into(),
        level: level.into(),
        name: name.into(),
        days: 7,
    };
    let offer = Offer::make(&home.workspace, pin, home.addresses.clone(), terms, now())?;
    change(folder, offer.sets()).await?;
    // The string is given when a read after the change shows the invitation in the copy.
    let who = member(folder, &home)?;
    let mut store = Store::open(folder, &home.workspace, &home.member)?;
    catch_up(&who, &mut store, 0).await?;
    Ok(serde_json::to_vec(&offer.finish(&store)?)?)
}

async fn log(folder: &Path, node: Option<&str>) -> Answer {
    let home = home(folder)?;
    let request = Log {
        workspace: home.workspace.clone(),
        from: None,
        to: None,
        node: node.map(Into::into),
    };
    member(folder, &home)?.call(&request).await
}

async fn run(args: &[String]) -> Answer {
    let (folder, rest) = args.split_first().ok_or("give the folder first")?;
    let folder = Path::new(folder);
    let word = |n: usize| rest.get(n).map(String::as_str);
    match (word(0), word(1), word(2), word(3)) {
        (Some("join"), Some(text), None, None) => join(folder, text).await,
        (Some("read"), seconds, None, None) => {
            read(folder, seconds.map_or(Ok(0), str::parse)?).await
        }
        (Some("change"), None, None, None) => {
            let mut text = String::new();
            std::io::stdin().read_to_string(&mut text)?;
            change(folder, serde_json::from_str(&text)?).await
        }
        (Some("invite"), Some(node), Some(level), Some(name)) => {
            invite(folder, node, level, name).await
        }
        (Some("log"), node, None, None) => log(folder, node).await,
        _ => Err("commands: join <invitation>, read [<seconds>], change, invite <node> <level> <name>, log [<node>]".into()),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a runtime");
    match runtime.block_on(run(&args)) {
        Ok(body) => {
            println!("{}", String::from_utf8_lossy(&body));
            ExitCode::SUCCESS
        }
        Err(Stop::Refused(_, body)) => {
            println!("{}", String::from_utf8_lossy(&body));
            ExitCode::from(1)
        }
        Err(Stop::Failed(e)) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_join_of_another_workspace_is_refused_with_words_and_touches_nothing() {
        let folder = tempfile::tempdir().unwrap();
        let home = Home {
            workspace: "a".repeat(32),
            member: "1".repeat(32),
            certificate: "0".repeat(64),
            addresses: vec!["127.0.0.1:1".into()],
        };
        let file = folder.path().join("joined.json");
        write_durable_private(&file, &serde_json::to_vec(&home).unwrap()).unwrap();
        let invitation = Invitation {
            workspace: "b".repeat(32),
            certificate: Pin([7; 32]),
            addresses: vec!["127.0.0.1:1".into()],
            code: "c".repeat(32),
        };
        let before = std::fs::read(&file).unwrap();
        match join(folder.path(), &invitation.encode().unwrap()).await {
            Err(Stop::Failed(words)) => assert!(words.to_string().contains(&home.workspace)),
            _ => panic!("another workspace's invitation was not refused with words"),
        }
        let left: Vec<_> = std::fs::read_dir(folder.path()).unwrap().collect();
        assert_eq!(left.len(), 1, "no key or other file was made");
        assert_eq!(std::fs::read(&file).unwrap(), before);
    }

    #[tokio::test]
    async fn a_second_join_of_the_same_workspace_keeps_the_folders_key() {
        let folder = tempfile::tempdir().unwrap();
        let home = Home {
            workspace: "a".repeat(32),
            member: "1".repeat(32),
            certificate: "0".repeat(64),
            addresses: vec!["127.0.0.1:1".into()],
        };
        write_durable_private(&folder.path().join("joined.json"), &serde_json::to_vec(&home).unwrap()).unwrap();
        let key = Key::load_or_make(folder.path()).unwrap().public_key();
        let invitation = Invitation {
            workspace: home.workspace.clone(),
            certificate: Pin([7; 32]),
            addresses: vec!["127.0.0.1:1".into()],
            code: "c".repeat(32),
        };
        // Nothing listens at the address, so the join fails on the network: it was not refused for the workspace.
        match join(folder.path(), &invitation.encode().unwrap()).await {
            Err(Stop::Failed(words)) => assert!(!words.to_string().contains("has joined the workspace"), "{words}"),
            _ => panic!("a join with no server answering succeeded or was refused by the server"),
        }
        assert_eq!(Key::load_or_make(folder.path()).unwrap().public_key(), key, "the folder's key is the one it held");
    }
}
