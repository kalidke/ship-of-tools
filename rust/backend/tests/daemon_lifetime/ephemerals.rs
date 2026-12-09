//! Ephemerals the daemon itself starts, and their end: a daemon with a ready row and a tree it started at its start
//! (`SOT_TEST_SPAWN_TREE`, the fault feature's hook) that ignores TERM and HUP and has left the daemon's session, the
//! drain that outlasts a forking child and the guard that ends only its own subtree. Every process these cases end is
//! one this test spawned (the launched guard); the tree's processes are watched.

use crate::fixture_owner::Fixture;
use crate::guard::Run;
use crate::routes::{all_ended, ready_row, supervisor_in, watch_tree};
use crate::support::{connect_and_hello, Env};
use crate::tree::{session_members, Tree};
use crate::SERIAL;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

/// A daemon with a ready row and the tree it started; the tree's identities are held.
pub struct Spinning {
    pub run: Run,
    pub state_dir: PathBuf,
    pub ids: Vec<usize>,
}

pub async fn start_spinning(tag: &str, fx: &mut Fixture, forking: bool) -> Spinning {
    start_spinning_with(tag, fx, forking, &[]).await
}

/// [`start_spinning`] with more daemon variables.
pub async fn start_spinning_with(
    tag: &str,
    fx: &mut Fixture,
    forking: bool,
    extra: &[(&str, &str)],
) -> Spinning {
    start_spinning_at(tag, fx, forking, extra, None).await
}

/// [`start_spinning_with`] for the daemon binary at `program` (a copy in an install-shaped folder) when it is given. The
/// daemon starts the tree itself, through its own signal, under a shell that ignores TERM and HUP and with `setsid`, as
/// a child the daemon started would detach; no request is open on the daemon.
pub async fn start_spinning_at(
    tag: &str,
    fx: &mut Fixture,
    forking: bool,
    extra: &[(&str, &str)],
    program: Option<&Path>,
) -> Spinning {
    let env = Env::new(tag);
    let tree = Tree::new(env._tmp.path(), "daemon-tree");
    let hook = format!("trap '' TERM HUP; setsid {}", tree.shell_command(forking));
    let mut vars = vec![("SOT_TEST_SPAWN_TREE", hook.as_str())];
    vars.extend_from_slice(extra);
    let run = match program {
        Some(program) => Run::boot_at(env, program, &vars).await,
        None => Run::boot(env, &vars, false, false).await,
    };
    run.assert_guarded();
    let (mut conn, mut next_id) = connect_and_hello(&run.env.socket_path).await;
    let (_, state_dir) = ready_row(&run.env, &mut conn, &mut next_id, "tree").await;
    drop(conn);
    let ids = watch_tree(fx, &tree, forking, "the daemon's").await;
    Spinning {
        run,
        state_dir,
        ids,
    }
}

#[tokio::test]
async fn the_drain_outlasts_a_forking_child() {
    let _serial = SERIAL.lock().await;
    let mut fx = Fixture::new("drain_outlasts_a_forking_child");
    let spinning = start_spinning("gdrn", &mut fx, true).await;
    let leader = fx.identity(spinning.ids[0]).pid;
    let alive_before = session_members(leader).len();
    let _daemon = fx
        .watch(spinning.run.daemon, None, "the daemon")
        .expect("an identity for the daemon");
    spinning.run.daemon_does("raise:9");
    fx.save(
        "leader_gone",
        all_ended(&fx, &spinning.ids, Duration::from_secs(10)),
    );
    // Every process of the leader's session, young children included.
    let deadline = Instant::now() + Duration::from_secs(10);
    while !session_members(leader).is_empty() && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    fx.save("session_left", format!("{:?}", session_members(leader)));
    let cleanup = fx.cleanup();
    assert!(cleanup.complete(), "{cleanup:?}");
    assert!(alive_before >= 1, "the forking tree never ran");
    assert_eq!(
        fx.saved("leader_gone"),
        Some("true"),
        "the forking tree's leader outlived the daemon"
    );
    assert_eq!(
        fx.saved("session_left"),
        Some("[]"),
        "processes of the forking tree's session outlived the daemon"
    );
}

#[tokio::test]
async fn the_guard_ends_only_its_own_subtree() {
    let _serial = SERIAL.lock().await;
    let mut fx = Fixture::new("guard_ends_only_its_own_subtree");
    let mut a = start_spinning("gsua", &mut fx, false).await;
    let b = start_spinning("gsub", &mut fx, false).await;
    // A process the case starts outside both daemons: a child of this test, ended through its own handle.
    let mut outside = std::process::Command::new("sleep")
        .arg("3160")
        .stdin(Stdio::null())
        .spawn()
        .expect("start the outside process");
    // The capsule's supervisor, as daemon A's own lane reports it (the lane is found through A's runtime folder).
    let supervisor = supervisor_in(&a.run.env, &a.state_dir)
        .await
        .expect("daemon A's supervisor answers");
    let capsule = fx
        .watch(
            supervisor.0,
            Some(supervisor.1),
            "daemon A's capsule supervisor",
        )
        .expect("an identity for the reported supervisor");

    let daemon = fx
        .watch(a.run.daemon, None, "daemon A")
        .expect("an identity for daemon A");
    a.run.daemon_does("raise:9");
    assert!(
        fx.identity(daemon).exited(Duration::from_secs(10)),
        "daemon A did not end by its own SIGKILL"
    );
    fx.save(
        "a_tree_ended",
        all_ended(&fx, &a.ids, Duration::from_secs(10)),
    );
    // The guard ends after its drain, so what it was going to end is ended by now.
    fx.save(
        "a_guard_ended",
        a.run.status_within(Duration::from_secs(60)).await.is_some(),
    );
    fx.save(
        "b_tree_alive",
        b.ids
            .iter()
            .all(|i| !fx.identity(*i).exited(Duration::ZERO)),
    );
    // `try_wait` reaps a process that has ended, so a zombie does not read as alive.
    fx.save(
        "outside_alive",
        outside
            .try_wait()
            .expect("try_wait the outside process")
            .is_none(),
    );
    fx.save(
        "capsule_alive",
        !fx.identity(capsule).exited(Duration::from_secs(1)),
    );
    let cleanup = fx.cleanup();
    let _ = outside.kill();
    let _ = outside.wait();
    assert!(cleanup.complete(), "{cleanup:?}");
    assert_eq!(
        fx.saved("a_tree_ended"),
        Some("true"),
        "daemon A's tree outlived it"
    );
    assert_eq!(
        fx.saved("a_guard_ended"),
        Some("true"),
        "daemon A's guard did not end after its drain"
    );
    assert_eq!(
        fx.saved("b_tree_alive"),
        Some("true"),
        "daemon A's guard ended daemon B's tree"
    );
    assert_eq!(
        fx.saved("outside_alive"),
        Some("true"),
        "daemon A's guard ended a process outside its subtree"
    );
    assert_eq!(
        fx.saved("capsule_alive"),
        Some("true"),
        "daemon A's guard ended the capsule it started"
    );
}
