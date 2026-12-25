//! The row: `Workspace`, its phase cell and the observations that move it.

use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::Result;

use super::*;
use crate::comm::registry::registry::{epoch_of, iso8601_utc_from_secs};
use crate::paths;

/// `Default` is `Stopped`: no observation yet reads as "never started".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Phase {
    #[default]
    Stopped,
    Starting,
    Ready,
    Ending,
    EndedNoRespawn,
    Terminal,
    Unreachable,
    Foreign,
}

impl Phase {
    pub const fn as_wire_str(self) -> &'static str {
        match self {
            Phase::Stopped => "stopped",
            Phase::Starting => "starting",
            Phase::Ready => "ready",
            Phase::Ending => "ending",
            Phase::EndedNoRespawn => "ended_no_respawn",
            Phase::Terminal => "terminal",
            Phase::Unreachable => "unreachable",
            Phase::Foreign => "foreign",
        }
    }

    /// `Terminal` latches for its supervisor, `EndedNoRespawn` for its
    /// run — see [`Workspace::apply_phase_observation`].
    pub(crate) fn is_latched(self) -> bool {
        matches!(self, Phase::EndedNoRespawn | Phase::Terminal)
    }
}

/// A capsule authority's identity (pid + creation time). Compared by
/// EQUALITY only, never ordering — two processes can share a creation tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SupervisorIdentity {
    pub pid: u32,
    pub created: u64,
}

#[derive(Debug, Clone)]
pub(crate) enum Observation {
    /// `None` run keeps the cell's last-seen run rather than clearing it. A run is the supervisor's current run, or, while
    /// it rests, the run it rests on.
    Phase { phase: Phase, supervisor: SupervisorIdentity, run: Option<uuid::Uuid> },
    Stopped,
    Foreign,
    Failed,
    /// The watch ended and the supervisor's process with it: nothing answers now, whatever its last report said. A rest
    /// (`ended_no_respawn`) does not outlive its supervisor; `terminal` does, since the watchdog or the next start owns it.
    Gone,
}

/// What the observer's watch told of the supervisor the row last watched: who it was, and whether it said `ready`
/// (the supervisor's word, once its agent lived 2 s). The watchdog's budget reads it after the supervisor's end, so the
/// observer does not clear it at the watch's end; the spawn paths clear it just before each spawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Watched {
    pub supervisor: SupervisorIdentity,
    pub ready: bool,
}

/// The watch record, the row's spawn generation and the trust leg record, under one lock. The generation counts the spawns this daemon has made
/// for the row ([`Workspace::begin_spawn`]); everything that outlives a spawn (an observer's round, a watchdog's exit)
/// carries the generation it began under and acts on its outcome only while the row is still at that generation.
#[derive(Debug, Default)]
pub(super) struct WatchState {
    generation: u64,
    record: Option<Watched>,
    /// The argv of the Claude supervisor spawned at this generation whose agent has not yet shown its main box: what a
    /// trust restart would rerun. A resume over an ended run starts no agent and leaves it open until the next spawn.
    /// Memory only.
    trust_leg: Option<Vec<String>>,
    /// A trust restart ran and no main box has shown since: at most one per row per episode (an episode ends when a main
    /// box shows), whatever the agent does.
    trust_spent: bool,
}

/// What [`Workspace::take_trust_leg`] answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TrustTake {
    /// No leg is open at that generation (a spawn moved it, or the leg never opened).
    NotOpen,
    /// A restart already ran this episode and a leg was open; the leg is closed, so this answers once per leg.
    Spent,
    /// The row's root is not covered by the trust scope; the leg is closed.
    Outside,
    /// The leg to rerun; it is closed and the episode is spent.
    Leg(Vec<String>),
}

/// One lock: a rejection check and the write it gates share one critical section.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct PhaseCell {
    phase: Phase,
    supervisor: Option<SupervisorIdentity>,
    run: Option<uuid::Uuid>,
    /// Reaching 2 sets `Unreachable` (unless already latched).
    consecutive_failures: u8,
}

impl std::fmt::Debug for Workspace {
    // Custom Debug so the un-Debug-able resource handles don't infect
    // tracing macros. The handles are intentionally opaque — their
    // "is constructed yet" state is the only thing worth logging.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Workspace")
            .field("workspace_id", &self.workspace_id)
            .field("slug", &self.slug)
            .field("label", &self.label)
            .field("project_root", &self.project_root)
            .field("session_name", &self.session_name)
            .field("created", &self.created)
            .field("autostart_claude", &self.autostart_claude)
            .field("agent", &self.agent())
            .field("agent_name", &self.agent_name())
            .field("task", &self.task)
            .field("runtime", &self.runtime)
            .field("account", &self.account())
            .field("project", &self.project())
            .field("project_chat", &self.project_chat)
            .field("agent_handle", &crate::rows::handle::declared_handle(self))
            .field("phase", &self.phase())
            .field("watchdog_owner", &self.watchdog_owner())
            .field("activation_error", &self.activation_error())
            .field("files_mode_built", &self.files_mode.get().is_some())
            .field("concept_built", &self.concept.get().is_some())
            .field("kernel_built", &self.kernel.get().is_some())
            .field("repl_built", &self.repl.get().is_some())
            .finish()
    }
}

impl Workspace {
    /// Build a workspace whose resources are *not yet* constructed.
    pub fn meta_only(
        workspace_id: String,
        slug: String,
        label: String,
        project_root: PathBuf,
        session_name: String,
        created: i64,
        autostart_claude: bool,
        agent: String,
        agent_name: String,
        task: String,
    ) -> Self {
        Workspace {
            workspace_id,
            slug,
            label,
            project_root,
            session_name,
            created,
            autostart_claude,
            agent: Mutex::new(agent),
            agent_name: Mutex::new(agent_name),
            task,
            // Callers with a decided value set it on the returned row
            // (`load_toml`'s `runtime` key, `insert`, workspace.create).
            runtime: "capsule".to_string(),
            // Same pattern as `runtime` just above: a caller with a
            // decided value (`load_toml`'s `account` key, `insert`,
            // `workspace.create`'s own resolution) sets it after
            // construction. `""` here is the default account.
            account: Mutex::new(String::new()),
            // None until `workspace.create` or `workspace.place` is told one (`load_toml` reads a stored one).
            project: Mutex::new(None),
            project_chat: false,
            agent_handle: crate::rows::handle::Declared::default(),
            phase_cell: Mutex::new(PhaseCell::default()),
            watched: Mutex::new(WatchState::default()),
            input_at: std::sync::atomic::AtomicU64::new(0),
            mail_at: std::sync::atomic::AtomicU64::new(0),
            watchdog_owner: Mutex::new(None),
            activation_error: Mutex::new(None),
            start_queued: std::sync::atomic::AtomicBool::new(false),
            mail_withheld: Mutex::new(None),
            widget: widget::WidgetCell::default(),
            files_mode: OnceLock::new(),
            concept: OnceLock::new(),
            kernel: OnceLock::new(),
            repl: OnceLock::new(),
            watcher: Mutex::new(Weak::new()),
        }
    }

    /// A row of the same facts, id and session name among them, with none of its resources built and nothing observed of it:
    /// what a row registered again starts from. Every field is named, so one added to the row does not build until it is said
    /// here whether it is a fact of the row.
    pub(super) fn facts(&self) -> Self {
        let Workspace {
            workspace_id, slug, label, project_root, session_name, created, autostart_claude, agent: _, agent_name: _, task, runtime,
            account: _, project: _, project_chat, agent_handle,
            phase_cell: _, watched: _, input_at: _, mail_at: _, watchdog_owner: _, activation_error: _, start_queued: _, mail_withheld: _,
            widget: _, files_mode: _, concept: _, kernel: _, repl: _, watcher: _,
        } = self;
        let mut facts = Workspace::meta_only(
            workspace_id.clone(),
            slug.clone(),
            label.clone(),
            project_root.clone(),
            session_name.clone(),
            *created,
            *autostart_claude,
            self.agent(),
            self.agent_name(),
            task.clone(),
        );
        facts.runtime = runtime.clone();
        facts.account = Mutex::new(self.account());
        facts.project = Mutex::new(self.project());
        facts.project_chat = *project_chat;
        facts.agent_handle = agent_handle.copy();
        facts
    }

    pub fn agent(&self) -> String {
        self.agent.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Which account this row's agent spends right now -- `""` is the
    /// agent's own default config folder. Changes only through
    /// [`Workspaces::set_account`] (ADR 0046 decision 6).
    pub fn account(&self) -> String {
        self.account.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// The shared-workspace project the person placed this session in, as the daemon keeps it (rows' contract, Identity).
    /// Changes only through [`Workspaces::set_project_on`].
    pub fn project(&self) -> Option<sot_protocol::ProjectRef> {
        self.project.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn agent_name(&self) -> String {
        self.agent_name.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// The row's last activity, the one statement of the rule (rows' contract, Activity): the newest of its creation,
    /// the time it was last typed into or sent mail ([`Workspace::given_at`]), and `status_at`, its shown work-state
    /// stamp, which counts only when it reads as a stamp. In the stamp's form.
    pub(crate) fn active_at(&self, status_at: &str) -> String {
        let created = u64::try_from(self.created).unwrap_or(0);
        iso8601_utc_from_secs(created.max(self.given_at()).max(epoch_of(status_at).unwrap_or(0)))
    }

    /// The observer's report of the second the row's terminal last took typed input: the row holds what its
    /// supervisor last reported. One watch's reports arrive in order, and a supervisor with no input time sends none,
    /// so nothing older can replace it; a second recorded while the supervisor's clock was wrong is replaced by the
    /// next report.
    pub(crate) fn note_input(&self, at: u64) {
        self.input_at.store(at, std::sync::atomic::Ordering::Relaxed);
    }

    /// The wake's look at the row's inbox: when its newest counted line was filed. What the inbox says now replaces what
    /// it said before, so a line a failed append cut back does not count; an inbox that says nothing (none, or one that
    /// could not be read) changes nothing.
    pub(crate) fn note_mail(&self, filed: Option<u64>) {
        if let Some(at) = filed {
            self.mail_at.store(at, std::sync::atomic::Ordering::Relaxed);
        }
    }

    /// The comm wake's word on this row's mail: `Some(reason)` while a session at rest has had no wake typed for its unread mail
    /// for the bound's time, the reason of the wake's latest refusal ([`Workspace::mail_withheld`]).
    pub(crate) fn set_mail_withheld(&self, reason: Option<&'static str>) {
        *self.mail_withheld.lock().unwrap_or_else(|e| e.into_inner()) = reason;
    }

    /// The reason the wake has been refused for this row's unread mail for the bound's time, if it has.
    pub(crate) fn mail_withheld(&self) -> Option<&'static str> {
        *self.mail_withheld.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The unix second the row's terminal last took typed input, 0 when none was reported.
    pub(crate) fn input_at(&self) -> u64 {
        self.input_at.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// The unix second the row was last given anything: input typed into its terminal, or mail filed to its handle.
    pub(crate) fn given_at(&self) -> u64 {
        self.input_at().max(self.mail_at.load(std::sync::atomic::Ordering::Relaxed))
    }

    /// Mutates in place, on the SAME `Arc`, rather than replacing it through `insert`.
    pub(super) fn reset_agent_in_place(&self) {
        *self.agent.lock().unwrap_or_else(|e| e.into_inner()) = "none".to_string();
        *self.agent_name.lock().unwrap_or_else(|e| e.into_inner()) = String::new();
        // Nothing runs in an inert anchor, so it holds no handle against a join from outside any row.
        crate::rows::handle::clear_declared(self);
    }

    pub fn phase(&self) -> Phase {
        self.phase_cell.lock().unwrap_or_else(|e| e.into_inner()).phase
    }

    /// Only a Ready row can use its binding. A resting supervisor still names its last run.
    /// Read both facts together without a status query on the listing or selection path.
    pub(crate) fn observed_ready_run(&self) -> Option<uuid::Uuid> {
        let cell = self.phase_cell.lock().unwrap_or_else(|e| e.into_inner());
        if cell.phase == Phase::Ready { cell.run } else { None }
    }

    /// The widget this row's session set, while that session runs (rows' contract, Widget).
    pub(crate) fn widget(&self) -> Option<sot_protocol::Widget> {
        self.widget.get(self.observed_ready_run())
    }

    /// Keeps the widget `set` makes at the Unix second `now` for the session now running in this row; `Err` when no
    /// session runs here (the row is not Ready, or has named no run), and `Ok(None)` for a progress with a number JSON
    /// cannot carry, which changes nothing.
    pub(crate) fn set_widget(&self, set: sot_protocol::WidgetSet, now: u64) -> std::result::Result<Option<sot_protocol::Widget>, widget::NoSession> {
        let run = self.observed_ready_run().ok_or(widget::NoSession)?;
        Ok(self.widget.set(run, set, now))
    }

    pub(crate) fn clear_widget(&self) {
        self.widget.clear();
    }

    /// The way `phase_cell.supervisor` changes (beside an empty cell's first prover). Resets phase/run/failure-count
    /// fresh — the only thing that clears a `Terminal` latch.
    pub(crate) fn begin_supervisor_epoch(&self, identity: SupervisorIdentity) {
        let mut cell = self.phase_cell.lock().unwrap_or_else(|e| e.into_inner());
        *cell = PhaseCell { supervisor: Some(identity), ..PhaseCell::default() };
    }

    /// The row's spawn generation: how many spawns this daemon has made for it.
    pub(crate) fn spawn_generation(&self) -> u64 {
        self.watched.lock().unwrap_or_else(|e| e.into_inner()).generation
    }

    /// Under the row's guard, just before each spawn: a new generation begins and the supervisor about to start has been
    /// watched by no one, so the record is cleared. Returns the new generation, which the spawn's watchdog carries.
    pub(crate) fn begin_spawn(&self) -> u64 {
        let mut state = self.watched.lock().unwrap_or_else(|e| e.into_inner());
        state.generation += 1;
        state.record = None;
        state.trust_leg = None;
        state.generation
    }

    /// A Claude leg started at `generation`: its `argv` is what a trust restart reruns. Refused once a spawn has moved
    /// the generation.
    pub(crate) fn open_trust_leg(&self, generation: u64, argv: Vec<String>) {
        let mut state = self.watched.lock().unwrap_or_else(|e| e.into_inner());
        if state.generation == generation {
            state.trust_leg = Some(argv);
        }
    }

    /// The generation to read for a trust dialog: `Some` while a leg is open or the row's restart is spent.
    pub(crate) fn trust_reading(&self) -> Option<u64> {
        let state = self.watched.lock().unwrap_or_else(|e| e.into_inner());
        (state.trust_leg.is_some() || state.trust_spent).then_some(state.generation)
    }

    /// Whether a leg is open at `generation`; reads only.
    pub(crate) fn trust_leg_open(&self, generation: u64) -> bool {
        let state = self.watched.lock().unwrap_or_else(|e| e.into_inner());
        state.generation == generation && state.trust_leg.is_some()
    }

    /// The trust restart's one question, at `generation`: `covered` is whether the row's root is under the trust scope.
    /// `Spent` and `Outside` close the leg; `Leg` closes it and spends the episode.
    pub(crate) fn take_trust_leg(&self, generation: u64, covered: bool) -> TrustTake {
        let mut state = self.watched.lock().unwrap_or_else(|e| e.into_inner());
        if state.generation != generation {
            return TrustTake::NotOpen;
        }
        let open = state.trust_leg.take();
        if state.trust_spent {
            return if open.is_some() { TrustTake::Spent } else { TrustTake::NotOpen };
        }
        let Some(argv) = open else { return TrustTake::NotOpen };
        if !covered {
            return TrustTake::Outside;
        }
        state.trust_spent = true;
        TrustTake::Leg(argv)
    }

    /// The main box showed at `generation`: the leg and the spent mark are cleared.
    pub(crate) fn trust_passed(&self, generation: u64) {
        let mut state = self.watched.lock().unwrap_or_else(|e| e.into_inner());
        if state.generation == generation {
            state.trust_leg = None;
            state.trust_spent = false;
        }
    }

    /// The watch record (see [`Watched`]), the current generation's.
    pub(crate) fn watched(&self) -> Option<Watched> {
        self.watched.lock().unwrap_or_else(|e| e.into_inner()).record
    }

    /// A watch's first reply, from a round that began at `generation`: the record now names `supervisor`, `ready` as that
    /// reply said or as the record already held for the same supervisor (a reconnect does not forget it). Refused, and
    /// `false`, once a spawn has begun a newer generation: the reply may be a supervisor the spawn is replacing.
    pub(crate) fn record_watch(&self, generation: u64, supervisor: SupervisorIdentity, ready: bool) -> bool {
        let mut state = self.watched.lock().unwrap_or_else(|e| e.into_inner());
        if state.generation != generation {
            return false;
        }
        let kept = state.record.is_some_and(|w| w.supervisor == supervisor && w.ready);
        state.record = Some(Watched { supervisor, ready: ready || kept });
        true
    }

    /// A `row.phase {ready}` of `supervisor`: it counts only while the record names that supervisor (a spawn may have
    /// cleared it since).
    pub(crate) fn note_watch_ready(&self, supervisor: SupervisorIdentity) {
        if let Some(watched) = self.watched.lock().unwrap_or_else(|e| e.into_inner()).record.as_mut().filter(|w| w.supervisor == supervisor) {
            watched.ready = true;
        }
    }

    /// Whether the supervisor spawned at `generation` told `ready` on a watch: false for one that died before any watch
    /// named it, whose agent had not lived 2 s, or whose generation a later spawn has replaced.
    pub(crate) fn watch_said_ready(&self, generation: u64) -> bool {
        let state = self.watched.lock().unwrap_or_else(|e| e.into_inner());
        state.generation == generation && state.record.is_some_and(|w| w.ready)
    }

    /// The watchdog's give-up, under the row's guard: the restart budget is spent, so the row is `terminal` whatever
    /// supervisor its cell was last claimed by. A supervisor that exits before it answers its lane is never learned, so
    /// no observation could name it and the cell keeps an earlier, dead one. A start's `begin_supervisor_epoch` clears it.
    pub(crate) fn latch_terminal(&self) {
        let mut cell = self.phase_cell.lock().unwrap_or_else(|e| e.into_inner());
        cell.phase = Phase::Terminal;
        cell.consecutive_failures = 0;
    }

    /// Whether a watchdog currently owns this row's restarts — see the
    /// field's own doc. Read by [`crate::rows::run::activation::
    /// resume_locked`] before ever spawning a resume.
    pub(crate) fn watchdog_owner(&self) -> Option<u64> {
        *self.watchdog_owner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The watchdog task's own announcement, once, at install — a plain
    /// overwrite: the caller is by construction the newest watchdog, and
    /// its token is unique for this daemon's lifetime.
    pub(crate) fn set_watchdog_owner(&self, token: u64) {
        *self.watchdog_owner.lock().unwrap_or_else(|e| e.into_inner()) = Some(token);
    }

    /// Compare-and-clear: `None`s the field only if it still holds
    /// `expected` — a superseded watchdog's own belated cleanup can
    /// never erase a replacement's ownership set after it.
    pub(crate) fn clear_watchdog_owner_if(&self, expected: u64) {
        let mut cell = self.watchdog_owner.lock().unwrap_or_else(|e| e.into_inner());
        if *cell == Some(expected) {
            *cell = None;
        }
    }

    pub(crate) fn current_supervisor(&self) -> Option<SupervisorIdentity> {
        self.phase_cell.lock().unwrap_or_else(|e| e.into_inner()).supervisor
    }

    /// The observer's single write path. One sentence: an EMPTY cell
    /// takes the first prover; a non-empty cell changes epoch only where
    /// the observer's watch names another supervisor (through
    /// [`Workspace::begin_supervisor_epoch`]; one fence means hellos
    /// arrive in supervisor order).
    /// So a `Phase` observation is rejected unless `supervisor` EQUALS
    /// the cell's current epoch (never an ordering comparison) -- with
    /// `supervisor: None` meaning "unclaimed", which the observation
    /// itself then claims. Within an epoch, phases are run-ordered
    /// (one supervisor's runs order by their ids, which are UUIDv7) and a
    /// `Terminal`/`EndedNoRespawn` latch rejects anything but a strictly
    /// newer run.
    pub(crate) fn apply_phase_observation(&self, observation: Observation) -> bool {
        let mut cell = self.phase_cell.lock().unwrap_or_else(|e| e.into_inner());
        match observation {
            Observation::Phase { phase, supervisor, run } => {
                // An unclaimed cell adopts its first prover, on exactly
                // the terms `begin_supervisor_epoch` would -- a fresh
                // epoch, judged below like any other.
                if cell.supervisor.is_none() {
                    *cell = PhaseCell { supervisor: Some(supervisor), ..PhaseCell::default() };
                }
                if cell.supervisor != Some(supervisor) {
                    return false;
                }
                if phase == Phase::Terminal {
                    cell.phase = Phase::Terminal;
                    if let Some(r) = run {
                        cell.run = Some(r);
                    }
                    cell.consecutive_failures = 0;
                    return true;
                }
                if cell.phase == Phase::Terminal {
                    return false;
                }
                // A supervisor's run never goes from named to unnamed, so an observation that names none once the cell
                // holds one is a stale rest, and one that names a lower run is stale too.
                if let Some(held) = cell.run {
                    if run.is_none_or(|r| r < held) {
                        return false;
                    }
                }
                let newer = match (run, cell.run) {
                    (Some(r), Some(held)) => r > held,
                    (Some(_), None) => true,
                    (None, _) => false,
                };
                if cell.phase == Phase::EndedNoRespawn && !newer {
                    return false;
                }
                cell.phase = phase;
                if let Some(r) = run {
                    cell.run = Some(r);
                }
                cell.consecutive_failures = 0;
                true
            }
            Observation::Stopped | Observation::Foreign => {
                if cell.phase.is_latched() {
                    return false;
                }
                cell.phase = if matches!(observation, Observation::Stopped) { Phase::Stopped } else { Phase::Foreign };
                cell.consecutive_failures = 0;
                true
            }
            Observation::Gone => {
                if cell.phase == Phase::Terminal {
                    return false;
                }
                cell.phase = Phase::Unreachable;
                cell.consecutive_failures = 0;
                true
            }
            Observation::Failed => {
                if cell.phase.is_latched() {
                    return false;
                }
                cell.consecutive_failures = cell.consecutive_failures.saturating_add(1);
                if cell.consecutive_failures >= 2 {
                    cell.phase = Phase::Unreachable;
                }
                true
            }
        }
    }

    pub fn activation_error(&self) -> Option<String> {
        self.activation_error.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Never touches `phase`.
    pub fn set_activation_error(&self, detail: Option<String>) {
        *self.activation_error.lock().unwrap_or_else(|e| e.into_inner()) = detail;
    }

    /// The boot resume's mark: set for every row it will start, cleared at the row's turn.
    pub fn set_start_queued(&self, queued: bool) {
        self.start_queued.store(queued, std::sync::atomic::Ordering::Relaxed);
    }

    /// The phase word the list shows: `queued` while the boot resume holds the start of a row nothing answers for, so a
    /// row waiting its turn does not read as broken; else the cell's own word.
    pub fn shown_phase(&self) -> &'static str {
        let phase = self.phase();
        let queued = self.start_queued.load(std::sync::atomic::Ordering::Relaxed);
        if queued && matches!(phase, Phase::Stopped | Phase::Unreachable) { "queued" } else { phase.as_wire_str() }
    }


    /// Lazily get this workspace's `FilesMode`, constructing it (and
    /// stating the project root) on first access. Subsequent calls
    /// return the cached `Arc`. Errors only on the *first* construction
    /// — once cached we re-emit `Ok` without re-stat'ing.
    pub fn files_mode(&self) -> Result<Arc<FilesMode>> {
        if let Some(fm) = self.files_mode.get() {
            return Ok(fm.clone());
        }
        let fm = Arc::new(FilesMode::new(self.project_root.clone())?);
        // OnceLock::set silently fails if another thread won the race;
        // either way we resolve through `get` again so both threads see
        // the same instance.
        let _ = self.files_mode.set(fm);
        Ok(self
            .files_mode
            .get()
            .expect("files_mode set/get race resolved")
            .clone())
    }

    /// The root as this row's `FilesMode` resolved it, the spelling of every path its watcher reports; `None` until
    /// `files_mode` has succeeded (`Workspaces::insert` calls it). Memory only.
    pub fn canonical_root(&self) -> Option<&std::path::Path> {
        self.files_mode.get().map(|fm| fm.root_path())
    }

    /// The watcher of this row's folder, for a connection that shows the row and holds it for as long as it does: the
    /// one another connection holds, else a new one publishing on `bus`. `None` when it cannot be started (the system
    /// allows no more, or the folder is not there): the row shows without live refresh, and the next activation tries
    /// again.
    pub(crate) fn watch(&self, bus: &broadcast::Sender<PreviewChanged>) -> Option<Arc<Watcher>> {
        let mut held = self.watcher.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(watcher) = held.upgrade() {
            return Some(watcher);
        }
        let started = self.files_mode().and_then(|fm| Watcher::spawn(fm.root_path(), fm.clone(), bus.clone(), Some(self.slug.clone())));
        match started {
            Ok(watcher) => {
                *held = Arc::downgrade(&watcher);
                Some(watcher)
            }
            Err(e) => {
                tracing::warn!(slug = %self.slug, error = %format!("{e:#}"),
                    "workspace watcher spawn failed; nav will not live-refresh here until it is shown again");
                None
            }
        }
    }

    /// The live watcher of this row's folder, if a connection shows the row.
    pub(crate) fn watcher(&self) -> Option<Arc<Watcher>> {
        self.watcher.lock().unwrap_or_else(|e| e.into_inner()).upgrade()
    }

    /// Lazily get this workspace's `ConceptStore`. Rooted at the
    /// workspace's `project_root/.concept/` exactly as today's single-
    /// store backend did, just per-workspace.
    pub fn concept(&self) -> Arc<ConceptStore> {
        self.concept
            .get_or_init(|| Arc::new(ConceptStore::new(&self.project_root)))
            .clone()
    }

    /// Lazily get this workspace's `Kernel` handle. The Julia child is
    /// spawned lazily by the Kernel itself on first `request` — this
    /// just constructs the handle (no child yet) so per-workspace
    /// kernel state is correctly isolated when ops start routing.
    pub fn kernel(&self) -> Kernel {
        self.kernel
            .get_or_init(|| {
                Kernel::new(Kernel::default_kernel_project(), self.project_root.clone())
            })
            .clone()
    }

    /// A test's stand-in kernel for this row, set before the first `kernel()` (the stand-in is a shell script).
    #[cfg(all(test, unix))]
    pub(crate) fn set_kernel(&self, kernel: Kernel) {
        let _ = self.kernel.set(kernel);
    }

    /// Lazily get this workspace's `Repl` handle. Like Kernel above,
    /// the Julia child is spawned on first eval — this just gives us a
    /// per-workspace REPL identity so `x = 5` in workspace A doesn't
    /// leak into workspace B. `frame_tx` is the per-backend broadcast sink
    /// for streamed `repl.frame` evts; the Repl stamps this workspace's id
    /// onto every frame so the frontend routes them to the right drawer.
    /// Threaded in by the caller (`workspaces.repl_frame_tx()`) so the
    /// registry doesn't have to own the bus before startup wires it.
    pub fn repl(&self, frame_tx: broadcast::Sender<ReplFrameMsg>) -> Repl {
        self.repl
            .get_or_init(|| {
                // Default the REPL into THIS workspace's directory so user code
                // runs in the session package's env, not the ShipToolsRepl
                // shim, whether or not it has a Project.toml yet.
                let (id, project) = (Some(self.workspace_id.clone()), self.project_root.clone());
                // A test's REPL host runs in the test's process, its folder a temporary one.
                #[cfg(test)]
                return Repl::in_process(frame_tx, id, project, sot_containment::process());
                #[cfg(not(test))]
                return Repl::new(frame_tx, id, project, sot_containment::process(), repl_folder(&self.workspace_id), std::sync::Arc::new(repl_host_birth));
            })
            .clone()
    }

    /// Ends this row's REPL for the row's end (`Repl::end_for_row`); with no handle built, the host of its folder, which
    /// an earlier daemon may have started. An error while the REPL is not proven ended: the caller keeps the row.
    pub async fn end_repl(&self) -> anyhow::Result<()> {
        if let Some(repl) = self.repl.get() {
            return repl.end_for_row().await;
        }
        #[cfg(not(test))]
        if let Some(folder) = repl_folder(&self.workspace_id) {
            return crate::sidecars::repl::host::end_host(&folder).await;
        }
        Ok(())
    }

    /// Whether the Kernel handle has been constructed yet. Reflects
    /// in-memory state only; a kernel that died silently still shows
    /// `true` until the next request notices. Consumed by `workspace.list`
    /// to populate the `kernel_running` flag without paying a probe cost.
    pub fn kernel_built(&self) -> bool {
        self.kernel.get().is_some()
    }

    /// Lifecycle of this workspace's persistent REPL child, as a wire word
    /// (`not_started`/`starting`/`ready`/`dead`). `not_started` when the
    /// `Repl` handle was never constructed — the pre-first-eval norm.
    /// Consumed by `workspace.list` (`repl_state`) so a precompiling first
    /// boot renders as *starting* rather than dead; no probe cost — the
    /// supervisor maintains the state, this only reads the cell.
    pub fn repl_state(&self) -> &'static str {
        self.repl
            .get()
            .map(|r| r.state().as_str())
            .unwrap_or(crate::sidecars::repl::lifecycle::ReplLifecycle::NotStarted.as_str())
    }

    /// Whether this workspace's REPL outlives a restart of its daemon (`Repl::survives`); false with no handle.
    /// Consumed by `workspace.list` (`repl_survives`) and so by `sotd update repls`.
    pub fn repl_survives(&self) -> bool {
        self.repl.get().is_some_and(|r| r.survives())
    }
}

impl Workspace {
    /// Construct a workspace from a label + project_root, deriving slug
    /// and tmux session name from the conventions in `paths`. Used both
    /// for fresh `workspace.create` calls and the default workspace at
    /// daemon startup (label = the `--label` arg or derived from
    /// project_root basename). Resources are lazy. `autostart_claude`
    /// is supplied by the caller — the create handler threads it from
    /// the request; the default startup workspace passes `false`.
    pub fn from_label(
        label: &str,
        project_root: PathBuf,
        autostart_claude: bool,
        agent: String,
        agent_name: String,
        task: String,
    ) -> Self {
        let slug = paths::slug(label);
        let session_name = super::session_name(label);
        use std::sync::atomic::{AtomicU64, Ordering};
        static SEED: OnceLock<u64> = OnceLock::new();
        static SEQUENCE: AtomicU64 = AtomicU64::new(0);
        let seed = *SEED.get_or_init(|| std::process::id() as u64 ^ now_unix() as u64);
        let workspace_id = format!("ws-{slug}-{:x}", seed + SEQUENCE.fetch_add(1, Ordering::Relaxed));
        // `agent_name` is stored EXACTLY as given — empty is a real,
        // supported case: no synthesized default is written here. A row
        // with a name has it written into its pinned self file at its
        // start (`self_file::pin_row`); one without derives its handle at
        // its first join, through that same `SOT_COMM_SELF_FILE`.
        Workspace::meta_only(
            workspace_id,
            slug,
            label.to_string(),
            project_root,
            session_name,
            now_unix(),
            autostart_claude,
            agent,
            agent_name,
            task,
        )
    }
}

/// The REPL's folder: `repl` in the row's state folder (`None`: this computer has no state folder, so no REPL starts).
#[cfg_attr(test, allow(dead_code, reason = "a test's REPL folder is a temporary one"))]
pub(crate) fn repl_folder(workspace_id: &str) -> Option<std::path::PathBuf> {
    let root = sot_platform::host::state_dir::sot_state_dir()?;
    Some(crate::rows::spawn::state_root::state_dir_for(&root, workspace_id).join("repl"))
}

/// The REPL's host birth (`sidecars::repl::host::HostBirth`): `sotd repl-host` from the daemon's own path as it
/// started (`own_sotd_bin`, else `current_exe`), its standard error the daemon's log. On Unix the durable parent births
/// it as it does a capsule's supervisor, with the REPL's folder as the claimed state folder and no scope of its own, so
/// it outlives the daemon: on Linux in the parent's scope when the user manager gave the parent one (`--survives 1`),
/// else in the daemon's control group (`--survives 0`); on macOS always (`--survives 1`). The host's working folder is
/// the REPL's folder and its environment the daemon's.
#[cfg(unix)]
#[cfg_attr(test, allow(dead_code, reason = "a test's REPL host runs in the test's process"))]
fn repl_host_birth(launch: &sot_repl_host::host::Launch) -> std::io::Result<crate::sidecars::repl::host::Born> {
    use crate::rows::spawn::durable;
    let mut launch = launch.clone();
    launch.survives = cfg!(target_os = "macos") || durable::proxy::client().is_ok_and(|parent| parent.has_own_group());
    let spec = durable::Spec {
        state_dir: launch.dir.clone(),
        program: own_sotd()?,
        args: std::iter::once("repl-host".into()).chain(launch.args()).collect(),
        inject_at: 1,
        env: std::env::vars_os().collect(),
        cwd: launch.dir.clone(),
    };
    let stderr = crate::rows::spawn::detach::supervisor_stderr_file().or_else(|_| std::fs::File::open("/dev/null"))?;
    let child = match durable::launch(spec, &stderr)? {
        durable::Launched::Child(child) => child,
        durable::Launched::Contended => return Ok(crate::sidecars::repl::host::Born::Contended),
    };
    let (exited, born) = tokio::sync::oneshot::channel();
    tokio::spawn(async move {
        let _ = exited.send(child.wait().await.ok().flatten());
    });
    Ok(crate::sidecars::repl::host::Born::Started(born))
}

/// The daemon's own path as it started (`own_sotd_bin`), else the running image's.
pub(crate) fn own_sotd() -> std::io::Result<std::path::PathBuf> {
    match crate::agents::env::own_sotd_bin() {
        Some(own) => Ok(std::path::PathBuf::from(own)),
        None => std::env::current_exe(),
    }
}

/// The REPL's host birth on Windows: `sotd repl-host` created directly (`spawn::detach::spawn_repl_host`), outside the
/// daemon's job where the job allows breakaway (`--survives 1`; the host then says it survives only when it is in no job
/// at all) and else inside it (`--survives 0`), its working folder the REPL's folder and its environment the daemon's.
#[cfg(windows)]
#[cfg_attr(test, allow(dead_code, reason = "a test's REPL host runs in the test's process"))]
fn repl_host_birth(launch: &sot_repl_host::host::Launch) -> std::io::Result<crate::sidecars::repl::host::Born> {
    let args = |survives| sot_repl_host::host::Launch { survives, ..launch.clone() }.args();
    let mut host = crate::rows::spawn::detach::spawn_repl_host(&own_sotd()?, args, &launch.dir)?;
    let (exited, born) = tokio::sync::oneshot::channel();
    tokio::spawn(async move {
        let _ = exited.send(host.wait().await.ok().and_then(|status| status.code()));
    });
    Ok(crate::sidecars::repl::host::Born::Started(born))
}

pub(crate) fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
#[path = "workspace_tests.rs"]
mod tests;
