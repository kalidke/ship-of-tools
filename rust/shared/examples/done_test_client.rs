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
use std::io::Read as _;
use std::path::Path;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::json;
use sot_platform::host::{read_regular, write_durable_private};
use sot_shared::{
    Change, Changed, Client, Invitation, Joined, Key, Log, Offer, Pin, Read, ReadAnswer, Refusal,
    Request, Set, Store, Terms,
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
    /// The server refused: its body, printed as sent.
    Refused(Vec<u8>),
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
                Ok((_, _, body)) => return Err(Stop::Refused(body)),
                Err(e) => last = e.into(),
            }
        }
        Err(Stop::Failed(last))
    }
}

fn home(folder: &Path) -> Result<Home, Box<dyn Error>> {
    let text = read_regular(&folder.join("joined.json"), 1 << 16)
        .map_err(|e| format!("this folder has joined no workspace: {e}"))?;
    Ok(serde_json::from_str(&text)?)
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

/// Reads what is new, the first read waiting up to `seconds`, until `more` is false; the whole copy after.
async fn read(folder: &Path, seconds: u8) -> Answer {
    let home = home(folder)?;
    let who = member(folder, &home)?;
    let mut store = Store::open(folder, &home.workspace, &home.member)?;
    let mut wait = seconds;
    let present = loop {
        let request = Read {
            workspace: home.workspace.clone(),
            since: store.since().map(Into::into),
            wait: (wait > 0).then_some(wait),
            here: None,
        };
        let answer: ReadAnswer = serde_json::from_slice(&who.call(&request).await?)?;
        store.apply_read(&answer);
        if !answer.more {
            break answer.present;
        }
        wait = 0;
    };
    store.flush()?;
    let view = serde_json::to_value(store.view())?;
    let copy = json!({ "records": view["records"], "names": view["names"], "present": present });
    Ok(serde_json::to_vec(&copy)?)
}

/// Queues `sets` as one change with `via` `script`, sends the queue in order up to it, and gives its answer as the
/// server sent it with the parts the caller reads.
async fn change(folder: &Path, sets: Vec<Set>) -> Result<(Vec<u8>, Changed), Stop> {
    let home = home(folder)?;
    let who = member(folder, &home)?;
    let mut store = Store::open(folder, &home.workspace, &home.member)?;
    let mine = store.queue(sets, now(), "script")?;
    loop {
        let next: Change = store.next().cloned().ok_or("the change left the queue")?;
        let body = match who.call(&next).await {
            Err(Stop::Refused(body)) => {
                store.refuse(&next.change_id, &Refusal::read(400, &body))?;
                return Err(Stop::Refused(body));
            }
            other => other?,
        };
        let changed: Changed = serde_json::from_slice(&body)?;
        store.answered(&changed)?;
        if next.change_id == mine {
            return Ok((body, changed));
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
    let (_, changed) = change(folder, offer.sets()).await?;
    Ok(serde_json::to_vec(&offer.finish(&changed)?)?)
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
            Ok(change(folder, serde_json::from_str(&text)?).await?.0)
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
        Err(Stop::Refused(body)) => {
            println!("{}", String::from_utf8_lossy(&body));
            ExitCode::from(1)
        }
        Err(Stop::Failed(e)) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}
