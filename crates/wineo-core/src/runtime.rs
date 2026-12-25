use std::collections::BTreeMap;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::io::Read;
use std::os::unix::fs::{FileExt, MetadataExt};
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::ExitStatus;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use jiff::Timestamp;
use rustix::fs::{FlockOperation, flock};
use rustix::io::Errno;
use serde::{Deserialize, Serialize};

use crate::config::Launcher;
use crate::error::{Before, Error, IoContext, Result};
use crate::files::{self, write_atomic};
use crate::launch::{Host, Overrides};
use crate::operation::Operation;
use crate::paths::Paths;
use crate::process::GroupOwnership;
use crate::runner::{self, Family, Killed, Runner};
use crate::text::{Message, Text};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RunStatus {
    Running,
    Exited,
    Failed,
    Stopped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RunPhase {
    Starting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RunMode {
    Detached,
    Attached,
}

/// What a recorded run ran on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunKind {
    Wine,
    Native,
    Proxied(Launcher),
}

/// What `state.toml` records about the latest run of an environment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunState {
    pub status: RunStatus,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lost: bool,
    /// Present only while Steam has accepted a launch but its reaper has not appeared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<RunPhase>,
    pub mode: RunMode,
    pub target: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<Runner>,
    /// Concrete prefix used by this run, preserved if its alias changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefix: Option<PathBuf>,
    /// A native run, which has no runner or prefix and is tracked only
    /// through its process group.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub native: bool,
    /// The launcher of a proxied run. Never set in a file from an older wineo,
    /// so those still read as Wine or native runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launcher: Option<Launcher>,
    pub pid: u32,
    /// The process group the run was spawned into, so what it left behind can
    /// still be killed once whatever owned it is gone. Missing in a state file
    /// written before wineo recorded it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<u32>,
    /// The boot and leader identity needed to recover a lost process group.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boot_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leader_start: Option<u64>,
    pub started_at: Timestamp,
    /// Steam play time begins when its reaper is claimed, not at dispatch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub running_at: Option<Timestamp>,
    /// Stamped about once a minute while the run is live, so a lost run's
    /// session can end here instead of whenever it is cleaned up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heartbeat_at: Option<Timestamp>,
    /// The run lasts until the prefix goes idle, which can be well after the
    /// launched program exits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub program_exited_at: Option<Timestamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<Timestamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    /// Command line overrides, kept so a restart can reuse them. The target is
    /// only kept when `--target` was passed, so a restart picks up a changed default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requested_target: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub env: BTreeMap<String, String>,
    /// The started hook while it runs, so it can still be found if wineo
    /// dies. A finished run never has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started: Option<HookRecord>,
}

/// A started hook's process group, with when its leader started. The run's
/// own leader fields belong to the game, and its boot id covers both.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HookRecord {
    pub group: u32,
    pub leader_start: u64,
}

impl RunState {
    pub fn running(
        mode: RunMode,
        target: String,
        pid: u32,
        group: Option<u32>,
        overrides: &Overrides,
    ) -> Self {
        Self {
            status: RunStatus::Running,
            lost: false,
            phase: None,
            mode,
            target,
            runner: None,
            prefix: None,
            native: false,
            launcher: None,
            pid,
            group,
            boot_id: None,
            leader_start: None,
            started_at: Timestamp::now(),
            running_at: None,
            heartbeat_at: None,
            program_exited_at: None,
            ended_at: None,
            exit_code: None,
            requested_target: overrides.target.clone(),
            args: overrides.args.clone(),
            env: overrides.env.clone(),
            started: None,
        }
    }

    /// Records what the run runs on, so a lost one can be cleaned up.
    pub fn record_host(&mut self, host: &Host) {
        match host {
            Host::Wine { runner, prefix } => {
                self.runner = Some(runner.clone());
                self.prefix = Some(prefix.clone());
            }
            Host::Native { .. } => self.native = true,
            Host::Proxied { .. } => {
                self.launcher = Some(Launcher::Steam);
                self.group = None;
            }
        }
    }

    pub fn starting(&mut self) {
        self.phase = Some(RunPhase::Starting);
    }

    pub fn claimed(&mut self, pid: u32, boot_id: String, start_time: u64) {
        self.phase = None;
        self.pid = pid;
        self.boot_id = Some(boot_id);
        self.leader_start = Some(start_time);
        self.running_at = Some(Timestamp::now());
    }

    /// What the run ran on, from the fields `state.toml` has always had.
    pub fn kind(&self) -> RunKind {
        match (self.launcher, self.native) {
            (Some(launcher), _) => RunKind::Proxied(launcher),
            (None, true) => RunKind::Native,
            (None, false) => RunKind::Wine,
        }
    }

    /// The launched program is gone. The timestamp is only recorded when the
    /// run can outlive it, since otherwise the program's exit and the run's end
    /// are the same moment and `ended_at` already says when.
    pub fn program_exited(&mut self, exit_code: Option<i32>, lingering: bool) {
        if lingering {
            self.program_exited_at = Some(Timestamp::now());
        }
        self.exit_code = exit_code;
    }

    /// Stamps that the run is still alive, for a lost run's session to end at.
    pub fn heartbeat(&mut self) {
        self.heartbeat_at = Some(Timestamp::now());
    }

    /// Whoever calls this has dealt with the started hook already, so the
    /// record goes with it.
    pub fn finish(&mut self, status: RunStatus) {
        self.finish_at(status, Timestamp::now());
    }

    /// Finishes the run at when the game ended, which can be a moment before
    /// its started hook was stopped.
    pub fn finish_at(&mut self, status: RunStatus, ended_at: Timestamp) {
        self.status = status;
        self.phase = None;
        self.ended_at = Some(ended_at);
        self.started = None;
    }

    /// Records the started hook's group. False when it can't be checked
    /// against the run's boot id later, which makes the record useless.
    pub fn record_started(&mut self, hook: &crate::process::Identity) -> bool {
        if self.boot_id.as_deref() != Some(hook.boot_id.as_str()) {
            return false;
        }
        self.started = Some(HookRecord {
            group: hook.group,
            leader_start: hook.leader_start,
        });
        true
    }

    /// The recorded started hook, checked with the run's boot id.
    pub fn started_identity(&self) -> Option<crate::process::Identity> {
        let record = self.started?;
        crate::process::Identity::recorded(
            Some(record.group),
            self.boot_id.as_deref(),
            Some(record.leader_start),
        )
    }

    /// The command line overrides this run was started with.
    pub fn overrides(&self) -> Overrides {
        Overrides {
            target: self.requested_target.clone(),
            env: self.env.clone(),
            args: self.args.clone(),
        }
    }
}

/// What `operation.toml` records while an operation runs programs in the
/// prefix, so what it started can still be found and stopped if wineo dies
/// first. It stays until everything has stopped, which is what keeps other
/// work refused until then.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OperationState {
    pub operation: Operation,
    /// What was run, for messages.
    pub program: String,
    /// Resolved when the operation started, so a cleanup reaches the same
    /// wineserver even if the environment's runner has changed since.
    pub runner: Runner,
    /// The configured prefix, which is what `Runner` methods take.
    pub prefix: PathBuf,
    /// Missing until the program is running.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<u32>,
    /// The boot it ran in and when its group's leader started, so a cleanup
    /// never signals a later process group that reused the number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boot_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leader_start: Option<u64>,
    pub started_at: Timestamp,
}

impl OperationState {
    pub fn identity(&self) -> Option<crate::process::Identity> {
        crate::process::Identity::recorded(self.group, self.boot_id.as_deref(), self.leader_start)
    }

    pub fn group_ownership(&self) -> crate::process::GroupOwnership {
        crate::process::group_ownership(self.identity().as_ref())
    }
}

impl RunState {
    pub fn identity(&self) -> Option<crate::process::Identity> {
        crate::process::Identity::recorded(self.group, self.boot_id.as_deref(), self.leader_start)
    }

    pub fn group_ownership(&self) -> crate::process::GroupOwnership {
        crate::process::group_ownership(self.identity().as_ref())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Running,
    Starting,
    #[serde(rename = "running")]
    SteamRunning,
    Exited,
    Failed,
    Stopped,
    /// Never started.
    Inactive,
}

impl State {
    pub fn as_str(self) -> &'static str {
        match self {
            State::Running => "running",
            State::Starting => "starting",
            State::SteamRunning => "running (started from Steam)",
            State::Exited => "exited",
            State::Failed => "failed",
            State::Stopped => "stopped",
            State::Inactive => "inactive",
        }
    }
}

impl fmt::Display for State {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// An environment's state, derived from its run lock and `state.toml`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Status {
    pub state: State,
    /// The latest run. Missing if there never was one, or while a new run is
    /// still starting up.
    pub run: Option<RunState>,
    /// `state.toml` says running but nothing holds the lock, so whatever owned
    /// the run died before it could record how the run ended.
    pub lost: bool,
}

/// What cleaning up after a lost run did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LostRunCleanup {
    /// There was no lost run, or another command dealt with it first.
    NotLost,
    /// What the run started had already exited. `warning` is set if its
    /// session could not be logged.
    Gone { warning: Option<Message> },
    /// What the run left behind was killed. `warning` is set if its session
    /// could not be logged.
    Killed { warning: Option<Message> },
    /// Ownership or cleanup could not be confirmed, so the state is kept.
    /// `warning` is the error behind it, when there is one.
    Unresolved { warning: Option<Message> },
}

/// What cleaning up after a lost run did with its started hook. It is apart
/// from the game's answer, so a killed hook can't stand for a stopped game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HookCleanup {
    /// The run recorded no started hook.
    None,
    /// It had already exited, or the machine rebooted since.
    Gone,
    Killed,
    /// Killed, but something in its group was still running once the wait
    /// for it ran out. The run is released all the same, as a live stop
    /// releases it.
    Outlived,
    /// Its group can't be told apart from a stranger's, as when its shell
    /// exited and left a child behind, so nothing in it was signaled.
    Unverified {
        group: u32,
    },
    /// Signaled at least in part, and then its group couldn't be read or
    /// told apart any more, so what's left of it isn't known.
    Unconfirmed,
}

impl HookCleanup {
    pub fn warning(&self) -> Option<Message> {
        match self {
            Self::Unverified { group } => Some(Text::plain(format!(
                "the started hook of the lost run (process group {group}) could not be confirmed as wineo's, so it was left alone"
            )).into()),
            Self::Outlived => Some(Text::plain(crate::hooks::STARTED_OUTLIVED).into()),
            Self::Unconfirmed => Some(Text::plain(crate::hooks::STARTED_UNCONFIRMED).into()),
            Self::None | Self::Gone | Self::Killed => None,
        }
    }
}

/// Both parts of cleaning up after a lost run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LostRun {
    pub run: LostRunCleanup,
    pub hook: HookCleanup,
}

/// A probe from `is_running` holds a shared lock for a moment, so taking the
/// run lock retries for about this long before deciding another run holds it.
const LOCK_ATTEMPTS: u32 = 20;
const LOCK_RETRY: Duration = Duration::from_millis(5);

/// The process holding a run lock, as it recorded itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Holder {
    pub pid: u32,
    /// As `process::start_time` reads it. None from a wineo that recorded
    /// only its pid, or couldn't record its own start time.
    pub start_time: Option<u64>,
}

impl Holder {
    /// The lock file's text: a pid alone, as 1.13 and this version write it.
    /// Builds between the two put the start time after it.
    fn parse(text: &str) -> Option<Self> {
        let mut words = text.split_whitespace();
        let pid = words.next()?.parse().ok()?;
        let start_time = match words.next() {
            Some(word) => Some(word.parse().ok()?),
            None => None,
        };
        words.next().is_none().then_some(Self { pid, start_time })
    }
}

/// When a file was last written, in seconds and nanoseconds.
type Written = (i64, i64);

fn written(file: &File) -> io::Result<Written> {
    let metadata = file.metadata()?;
    Ok((metadata.mtime(), metadata.mtime_nsec()))
}

/// The run lock holder's start time, kept beside the lock file, which older
/// releases read whole as a pid. Its first line is `pid start_time`, written
/// before the lock's pid is, and its second is when that pid was written.
/// A release that doesn't know this file rewrites the lock without it, so a
/// start time only counts for the exact write of the lock it names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct HolderStart {
    pid: u32,
    start_time: u64,
    /// None until the lock's pid is written, or when the holder died first.
    lock_written: Option<Written>,
}

impl HolderStart {
    fn parse(text: &str) -> Option<Self> {
        let mut lines = text.lines();
        let (pid, start_time) = lines.next()?.split_once(' ')?;
        let lock_written = match lines.next() {
            Some(line) => {
                let (seconds, nanos) = line.split_once(' ')?;
                Some((seconds.parse().ok()?, nanos.parse().ok()?))
            }
            None => None,
        };
        Some(Self {
            pid: pid.parse().ok()?,
            start_time: start_time.parse().ok()?,
            lock_written,
        })
    }

    /// The holder of a lock that says `pid`, last written at `written`.
    fn holder(record: Option<Self>, pid: u32, written: Written) -> Option<Holder> {
        let start_time = match record.filter(|record| record.pid == pid) {
            Some(record) => match record.lock_written {
                Some(at) if at == written => Some(record.start_time),
                // Still running, so the pid can't be anyone else's.
                _ if crate::process::start_time(pid) == Some(record.start_time) => {
                    Some(record.start_time)
                }
                // Written since by a release that doesn't record its start.
                Some(_) => None,
                // Its writer died before saying whether the lock's pid is
                // its own, so nobody can be named.
                None => return None,
            },
            None => None,
        };
        Some(Holder { pid, start_time })
    }
}

/// How many times `holder` reads its two files for two reads that agree.
const HOLDER_READS: u32 = 10;

/// The runtime state directory of one environment.
#[derive(Debug, Clone)]
pub struct Runtime {
    dir: PathBuf,
}

/// Held for as long as an environment runs. The kernel drops the flock when
/// the holder dies, so a crash can never leave a stale lock behind.
#[derive(Debug)]
pub struct RunLock {
    file: File,
    /// The holder's start time beside it, when it could be recorded.
    start: Option<File>,
}

impl Drop for RunLock {
    fn drop(&mut self) {
        // Best effort. `stop` only trusts the pid while the lock is held, and
        // a cleared file keeps it from ever reading a pid that was reused.
        let _ = self.file.set_len(0);
        if let Some(start) = &self.start {
            let _ = start.set_len(0);
        }
        // A forked child can hold a copy of the fd, which keeps a flock held on
        // the open file description until it exits or execs. Unlocking
        // explicitly frees it the moment this holder is done, whatever copies
        // still exist.
        let _ = flock(&self.file, FlockOperation::Unlock);
    }
}

impl Runtime {
    pub fn new(paths: &Paths, name: &str) -> Self {
        Self::at(paths.runtime_dir(name))
    }

    pub fn at(dir: PathBuf) -> Self {
        Self { dir }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Takes the run lock without blocking and records this process as its
    /// holder. None means something else holds it.
    pub fn try_lock(&self) -> Result<Option<RunLock>> {
        self.try_lock_with(written)
    }

    /// `try_lock`, reading when the lock was written through `written`.
    fn try_lock_with(
        &self,
        written: impl Fn(&File) -> io::Result<Written>,
    ) -> Result<Option<RunLock>> {
        let file = self.open_lock()?;
        let mut attempts = 1;
        while !self.flock(&file, FlockOperation::NonBlockingLockExclusive)? {
            if attempts == LOCK_ATTEMPTS {
                return Ok(None);
            }
            attempts += 1;
            thread::sleep(LOCK_RETRY);
        }
        let path = self.lock_path();
        let pid = std::process::id();
        let failed = || Text::plain(format!("failed to write {}", path.display()));
        // The old pid goes before the start time beside it changes, and the
        // new one comes after, so neither is ever read with the other's.
        file.set_len(0).context(failed)?;
        // The start time lets `stop` tell this process from a later one that
        // got its number after a crash left it in the file. One that can't be
        // recorded leaves the pid alone, which `stop` treats as 1.13's.
        let start = self.record_start(pid).ok().flatten();
        // Exactly what 1.13 writes: it reads the whole file as the pid, so
        // anything more would keep it from stopping this run.
        file.write_all_at(format!("{pid}\n").as_bytes(), 0)
            .context(failed)?;
        // Kept even when this second line can't be written, so letting go of
        // the lock still clears the first.
        let start = start.map(|(start, end)| {
            if let Ok((seconds, nanos)) = written(&file) {
                let _ = start.write_all_at(format!("{seconds} {nanos}\n").as_bytes(), end);
            }
            start
        });
        Ok(Some(RunLock { file, start }))
    }

    /// Writes the first line of the holder's start time, for a lock whose
    /// pid is cleared, and returns the file with where the second line goes.
    /// None when the start time can't be read, with an earlier one cleared.
    fn record_start(&self, pid: u32) -> io::Result<Option<(File, u64)>> {
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.start_path())?;
        file.set_len(0)?;
        let Some(start) = crate::process::start_time(pid) else {
            return Ok(None);
        };
        let line = format!("{pid} {start}\n");
        file.write_all_at(line.as_bytes(), 0)?;
        Ok(Some((file, line.len() as u64)))
    }

    /// A momentary check, so the answer can be stale by the time it is used.
    pub fn is_running(&self) -> Result<bool> {
        if !self.lock_path().exists() {
            return Ok(false);
        }
        let file = self.open_lock()?;
        Ok(!self.probe(&file)?)
    }

    /// A single shared attempt, released explicitly the instant it succeeds so
    /// a forked child holding a copy of the fd can never keep it held.
    fn probe(&self, file: &File) -> Result<bool> {
        // Shared, so probes running at the same time never see each other as a run.
        let acquired = self.flock(file, FlockOperation::NonBlockingLockShared)?;
        if acquired {
            let _ = flock(file, FlockOperation::Unlock);
        }
        Ok(acquired)
    }

    /// The pid the lock holder recorded. None while a new holder is still
    /// writing it, or when nothing ran yet.
    pub fn holder_pid(&self) -> Result<Option<u32>> {
        Ok(self.holder()?.map(|holder| holder.pid))
    }

    /// The process the lock holder recorded as itself. None while a new
    /// holder is still writing it, when nothing ran yet, or when the file
    /// doesn't parse.
    pub fn holder(&self) -> Result<Option<Holder>> {
        // The start time is in a file of its own, so the two are only taken
        // together when neither changed while they were read.
        let mut last = None;
        for _ in 0..HOLDER_READS {
            let read = (self.read_start()?, self.read_lock()?);
            let (start, (text, written)) = &read;
            let Some(holder) = Holder::parse(text) else {
                return Ok(None);
            };
            if holder.start_time.is_some() {
                return Ok(Some(holder));
            }
            if last.as_ref() == Some(&read) {
                let record = HolderStart::parse(start);
                return Ok(HolderStart::holder(record, holder.pid, *written));
            }
            last = Some(read);
        }
        Ok(None)
    }

    /// The lock file's text and when it was written. A missing file is empty.
    fn read_lock(&self) -> Result<(String, Written)> {
        let path = self.lock_path();
        let mut file = match File::open(&path) {
            Ok(file) => file,
            Err(err) if err.kind() == io::ErrorKind::NotFound => {
                return Ok((String::new(), (0, 0)));
            }
            Err(err) => {
                return Err(err)
                    .context(|| Text::plain(format!("failed to read {}", path.display())));
            }
        };
        let mut text = String::new();
        file.read_to_string(&mut text)
            .and_then(|_| written(&file))
            .map(|written| (text, written))
            .context(|| Text::plain(format!("failed to read {}", path.display())))
    }

    fn read_start(&self) -> Result<String> {
        let path = self.start_path();
        files::read_to_string_optional(&path)
            .map(Option::unwrap_or_default)
            .context(|| Text::plain(format!("failed to read {}", path.display())))
    }

    pub fn status(&self) -> Result<Status> {
        // State is read before the lock is checked, so a run that is just
        // starting never shows up with the previous run's details.
        let run = self.read_state()?;
        if self.is_running()? {
            return Ok(Status {
                state: if run
                    .as_ref()
                    .is_some_and(|run| run.phase == Some(RunPhase::Starting))
                {
                    State::Starting
                } else {
                    State::Running
                },
                run: run.filter(|run| run.status == RunStatus::Running),
                lost: false,
            });
        }
        let run = match run {
            // The run may have finished between reading the state and checking the lock.
            Some(run) if run.status == RunStatus::Running => self.read_state()?,
            run => run,
        };
        let Some(run) = run else {
            return Ok(Status {
                state: State::Inactive,
                run: None,
                lost: false,
            });
        };
        let (state, lost) = match run.status {
            RunStatus::Running => (State::Failed, true),
            RunStatus::Exited => (State::Exited, false),
            RunStatus::Failed => (State::Failed, false),
            RunStatus::Stopped => (State::Stopped, false),
        };
        Ok(Status {
            state,
            run: Some(run),
            lost,
        })
    }

    pub fn read_state(&self) -> Result<Option<RunState>> {
        let path = self.state_path();
        let Some(text) = files::read_to_string_optional(&path)
            .context(|| Text::plain(format!("failed to read {}", path.display())))?
        else {
            return Ok(None);
        };
        toml::from_str(&text)
            .map(Some)
            .map_err(|source| Error::StateSyntax {
                path,
                source: Box::new(source),
            })
    }

    pub fn write_state(&self, state: &RunState) -> Result<()> {
        let text = toml::to_string(state).expect("run state always serializes");
        write_atomic(&self.state_path(), &text)
    }

    /// The operation `operation.toml` records. To a caller holding an operation
    /// lock on the environment, one being there means whatever wrote it is gone
    /// without having confirmed that everything it started has stopped.
    pub fn read_operation(&self) -> Result<Option<OperationState>> {
        let path = self.operation_path();
        let Some(text) = files::read_to_string_optional(&path)
            .context(|| Text::plain(format!("failed to read {}", path.display())))?
        else {
            return Ok(None);
        };
        toml::from_str(&text)
            .map(Some)
            .map_err(|source| Error::StateSyntax {
                path,
                source: Box::new(source),
            })
    }

    pub fn write_operation(&self, state: &OperationState) -> Result<()> {
        let text = toml::to_string(state).expect("operation state always serializes");
        write_atomic(&self.operation_path(), &text)
    }

    pub fn clear_operation(&self) -> Result<()> {
        let path = self.operation_path();
        files::remove_if_present(&path)
            .map(drop)
            .context(|| Text::plain(format!("failed to remove {}", path.display())))
    }

    /// Refuses work that needs the prefix to itself: a run going on, a run
    /// whose owner died, or an operation that never confirmed it was done.
    /// Only meaningful under an exclusive operation lock.
    pub fn check_quiet(&self, name: &str) -> Result<()> {
        if self.is_running()? {
            return Err(Error::Running {
                name: name.to_owned(),
                before: Before::Anything,
            });
        }
        match self.status() {
            Ok(status) if status.lost => return Err(Error::LostRun(name.to_owned())),
            Err(Error::StateSyntax { .. }) => return Err(Error::LostRun(name.to_owned())),
            Err(err) => return Err(err),
            Ok(_) => {}
        }
        self.check_resolved(name)
    }

    /// Refuses anything that would use the prefix while an operation that
    /// never confirmed it was done may still have programs running in it.
    pub fn check_resolved(&self, name: &str) -> Result<()> {
        match self.read_operation() {
            Ok(None) => Ok(()),
            // An unreadable record still says something was left unresolved.
            Ok(Some(_)) | Err(Error::StateSyntax { .. }) => Err(Error::Unresolved(name.to_owned())),
            Err(err) => Err(err),
        }?;
        match self.status() {
            Ok(status) if status.lost => Err(Error::LostRun(name.to_owned())),
            Err(Error::StateSyntax { .. }) => Err(Error::LostRun(name.to_owned())),
            Err(err) => Err(err),
            Ok(_) => Ok(()),
        }
    }

    /// The game's part of `clean_up_lost`, for tests that only look at it.
    #[cfg(test)]
    pub fn clean_up_lost_run(
        &self,
        settle_timeout: Duration,
        stats_log: &Path,
    ) -> Result<LostRunCleanup> {
        self.clean_up_lost(settle_timeout, stats_log)
            .map(|lost| lost.run)
    }

    /// Kills whatever a run left in the prefix when the process that owned it
    /// died, then records the run as stopped so this only happens once. A
    /// Wine or native run's session is logged to `stats_log` as `lost`,
    /// ending at its last heartbeat rather than whenever this cleanup
    /// happened to run. A proxied (Steam) run is only released and logs
    /// nothing. A started hook is dealt with first, on every path: killed
    /// when it is still provably wineo's, left alone otherwise. When the
    /// game's part fails, the hook's warning goes to the run's log instead.
    pub fn clean_up_lost(&self, settle_timeout: Duration, stats_log: &Path) -> Result<LostRun> {
        let not_lost = || {
            Ok(LostRun {
                run: LostRunCleanup::NotLost,
                hook: HookCleanup::None,
            })
        };
        match self.status() {
            Ok(status) if status.lost => {}
            Ok(_) => return not_lost(),
            Err(err) => {
                return Ok(LostRun {
                    run: LostRunCleanup::Unresolved {
                        warning: Some(Message::of_error(&err)),
                    },
                    hook: HookCleanup::None,
                });
            }
        }
        // Holding the lock keeps a new run from starting in the middle of this,
        // and the state is read again in case one already came and went.
        let Some(_lock) = self.try_lock()? else {
            return not_lost();
        };
        let run = match self.read_state() {
            Ok(Some(run)) if run.status == RunStatus::Running => run,
            Ok(_) => return not_lost(),
            Err(err) => {
                return Ok(LostRun {
                    run: LostRunCleanup::Unresolved {
                        warning: Some(Message::of_error(&err)),
                    },
                    hook: HookCleanup::None,
                });
            }
        };
        // Before any return, so whatever finishes the run below has dealt
        // with the hook, and one that can't be verified blocks nothing.
        let hook = end_lost_hook(&run, settle_timeout);
        let cleanup = self.clean_up_lost_game(run, settle_timeout, stats_log);
        // An error has no room for the warning, and it's still worth having.
        if cleanup.is_err()
            && let Some(warning) = hook.warning()
        {
            self.log_warning(&warning.to_string());
        }
        Ok(LostRun {
            run: cleanup?,
            hook,
        })
    }

    fn clean_up_lost_game(
        &self,
        run: RunState,
        settle_timeout: Duration,
        stats_log: &Path,
    ) -> Result<LostRunCleanup> {
        self.clean_up_lost_game_with(run, settle_timeout, stats_log, |identity, graces| {
            runner::wait_for_recorded_group_within(Some(identity), graces)
        })
    }

    /// `clean_up_lost_game`, waiting for the group with `wait_group` once
    /// any wineserver is gone.
    fn clean_up_lost_game_with(
        &self,
        mut run: RunState,
        settle_timeout: Duration,
        stats_log: &Path,
        wait_group: impl Fn(&crate::process::Identity, runner::Graces) -> Result<()> + Send + 'static,
    ) -> Result<LostRunCleanup> {
        let unresolved = |warning: Option<Message>| Ok(LostRunCleanup::Unresolved { warning });
        if matches!(run.kind(), RunKind::Proxied(_)) {
            // Steam playtime comes from Steam, so wineo records no sessions
            // for Steam games, lost or not (docs/stats.md, "Steam playtime").
            run.finish(RunStatus::Stopped);
            run.lost = true;
            run.ended_at = Some(run.heartbeat_at.unwrap_or(run.started_at));
            self.write_state(&run)?;
            return Ok(LostRunCleanup::Gone { warning: None });
        }
        // None for a native run, which is cleaned up through its group like Proton.
        let wine = match (run.kind(), run.runner.clone(), run.prefix.clone()) {
            (RunKind::Wine, Some(runner), Some(prefix)) => Some((runner, prefix)),
            (RunKind::Native, None, None) => None,
            (RunKind::Proxied(_), ..) => unreachable!("handled above"),
            _ => return unresolved(None),
        };
        // CrossOver's arm64 wineserver ends a lost run the way Wine's does.
        let wineserver = wine
            .as_ref()
            .is_some_and(|(runner, _)| match runner.family() {
                Family::Wine | Family::CrossOver => true,
                Family::Proton => false,
            });
        let Some(identity) = run.identity() else {
            return unresolved(None);
        };
        let group = match identity.ownership() {
            GroupOwnership::Unknown => return unresolved(None),
            GroupOwnership::Gone => GroupOwnership::Gone,
            GroupOwnership::Owned => {
                match identity.signal_if_owned(rustix::process::Signal::KILL) {
                    Ok(ownership) => ownership,
                    Err(err) => return unresolved(Some(Message::of_error(&err))),
                }
            }
        };
        if group == GroupOwnership::Unknown {
            return unresolved(None);
        }
        // CrossOver runs the program apart from the recorded group, so a
        // gone group says nothing about it, and the bottle answers instead.
        let left_running = group == GroupOwnership::Gone
            && wine.as_ref().is_some_and(|(runner, prefix)| {
                crate::crossover::bottle::left_running(runner, prefix)
            });
        if let Some((runner, prefix)) = &wine
            && wineserver
        {
            match runner.kill(prefix, run.group) {
                Ok(Killed::Untracked) => return unresolved(None),
                Ok(Killed::Done | Killed::Gone) => {}
                Err(err) => return unresolved(Some(Message::of_error(&err))),
            }
        }
        // A lost group's leader is dead or dying, so a member still exiting
        // reads as leaderless; the live stop's graces are too short for that
        // on a loaded Mac, so this waits out the cleanup's whole timeout.
        let graces = runner::Graces::lost(settle_timeout);
        if (wineserver || group == GroupOwnership::Owned)
            && let Err(err) = wait_settled_bounded(settle_timeout, move || {
                if let Some((runner, prefix)) = &wine {
                    runner.wait_server_gone(prefix)?;
                }
                wait_group(&identity, graces)
            })
        {
            return unresolved(Some(Message::of_error(&err)));
        }
        // The state write is what makes this idempotent: it stops any retry
        // from seeing the run as lost again, so it must go first and its
        // error must stop this from appending a second `lost` session.
        run.finish(RunStatus::Stopped);
        self.write_state(&run)?;
        let ended_at = run.heartbeat_at.unwrap_or(run.started_at);
        // Best effort: a lost session is worth logging, but not worth failing
        // the cleanup over if it can't be, since the state is already saved.
        let warning = crate::stats::append(
            stats_log,
            &crate::stats::Session::new(
                run.target.clone(),
                run.started_at,
                ended_at,
                crate::stats::End::Lost,
            ),
        )
        .err()
        .map(|err| Message::of_error(&err));
        Ok(if group == GroupOwnership::Gone && !left_running {
            LostRunCleanup::Gone { warning }
        } else {
            LostRunCleanup::Killed { warning }
        })
    }

    /// What to tell someone when a lost run could not be cleaned up.
    pub fn unresolved_run_message(&self, name: &str) -> Text {
        Text::plain(format!(
            "wineo could not confirm ownership of {name}'s last run. Verify its processes have stopped, then remove {} to clear this block",
            self.state_path().display()
        ))
    }

    /// Adds a warning to the latest run's log, as the supervisor words its
    /// own. Best effort.
    pub fn log_warning(&self, warning: &str) {
        use std::io::Write;
        let _ = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.log_path())
            .and_then(|mut log| writeln!(log, "wineo: warning: {warning}"));
    }

    /// Output of the latest detached run.
    pub fn log_path(&self) -> PathBuf {
        self.dir.join("output.log")
    }

    /// Output of the detached run before the latest one.
    pub fn previous_log_path(&self) -> PathBuf {
        self.dir.join("output.log.1")
    }

    /// Moves the latest log aside and opens a fresh one for a new run.
    pub fn rotate_log(&self) -> Result<File> {
        fs::create_dir_all(&self.dir)
            .context(|| Text::plain(format!("failed to create {}", self.dir.display())))?;
        let (log, previous) = (self.log_path(), self.previous_log_path());
        match fs::rename(&log, &previous) {
            Ok(()) => {}
            Err(err) if err.kind() == io::ErrorKind::NotFound => {}
            Err(err) => {
                return Err(err)
                    .context(|| Text::plain(format!("failed to rotate {}", log.display())));
            }
        }
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log)
            .context(|| Text::plain(format!("failed to open {}", log.display())))
    }

    fn open_lock(&self) -> Result<File> {
        let path = self.lock_path();
        fs::create_dir_all(&self.dir)
            .context(|| Text::plain(format!("failed to create {}", self.dir.display())))?;
        OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(&path)
            .context(|| Text::plain(format!("failed to open {}", path.display())))
    }

    /// Returns false if another open file holds a conflicting lock.
    fn flock(&self, file: &File, operation: FlockOperation) -> Result<bool> {
        match flock(file, operation) {
            Ok(()) => Ok(true),
            Err(Errno::WOULDBLOCK) => Ok(false),
            Err(err) => Err(io::Error::from(err))
                .context(|| Text::plain(format!("failed to lock {}", self.lock_path().display()))),
        }
    }

    fn lock_path(&self) -> PathBuf {
        self.dir.join("lock")
    }

    fn start_path(&self) -> PathBuf {
        self.dir.join("lock-start")
    }

    fn state_path(&self) -> PathBuf {
        self.dir.join("state.toml")
    }

    /// Where an operation's recovery record is, for telling someone to delete
    /// it when nothing else can clear it.
    pub fn operation_path(&self) -> PathBuf {
        self.dir.join("operation.toml")
    }

    /// Where an installer's output goes when it is not shown on the terminal.
    pub fn install_log_path(&self) -> PathBuf {
        self.dir.join("install.log")
    }
}

/// Kills a lost run's started hook while its leader still proves the group
/// is the hook's, then waits up to `bound` for the group to settle. Nothing
/// pins the group once its supervisor is gone, so a group whose shell has
/// exited is never signaled.
fn end_lost_hook(run: &RunState, bound: Duration) -> HookCleanup {
    let Some(record) = run.started else {
        return HookCleanup::None;
    };
    let unverified = HookCleanup::Unverified {
        group: record.group,
    };
    let Some(identity) = run.started_identity() else {
        return unverified;
    };
    match identity.ownership() {
        GroupOwnership::Gone => HookCleanup::Gone,
        GroupOwnership::Unknown => unverified,
        GroupOwnership::Owned => {
            let (answer, signaled) = identity.signal_if_owned_noting(rustix::process::Signal::KILL);
            settle_hook_kill(
                identity.group,
                answer,
                signaled,
                bound,
                || identity.ownership(),
                crate::process::group_has_live_members,
                crate::process::leaderless_group_settled,
            )
        }
    }
}

/// What came of a lost hook's kill, from its `answer` and whether it
/// `signaled` anything, after waiting up to `bound` for the group. Only a
/// kill that sent nothing may say the hook was left alone, and only one that
/// sent something may say wineo stopped it. A zero bound, as `status` passes
/// for its quick cleanup, waits for nothing, so nothing can be found still
/// running either.
fn settle_hook_kill(
    group: u32,
    answer: io::Result<GroupOwnership>,
    signaled: bool,
    bound: Duration,
    ownership: impl Fn() -> GroupOwnership,
    live: impl Fn(u32) -> Option<bool>,
    settled: impl Fn(u32) -> Option<bool>,
) -> HookCleanup {
    if !signaled {
        return match answer {
            Ok(GroupOwnership::Gone) => HookCleanup::Gone,
            // Nothing in it was left running to signal.
            Ok(GroupOwnership::Owned) if bound.is_zero() => HookCleanup::Killed,
            Ok(_) if !bound.is_zero() => {
                settle_unsignaled_hook(group, bound, ownership, live, settled)
            }
            Ok(_) | Err(_) => HookCleanup::Unverified { group },
        };
    }
    if bound.is_zero() {
        return match answer {
            Ok(GroupOwnership::Owned) => HookCleanup::Killed,
            Ok(_) | Err(_) => HookCleanup::Unconfirmed,
        };
    }
    match settle_lost_hook(group, bound, ownership, live, settled) {
        HookCleanup::Unverified { .. } => HookCleanup::Unconfirmed,
        cleaned => cleaned,
    }
}

/// Waits up to `bound` for a lost hook's killed group to settle, with its
/// reads given as for `runner::wait_for_owned_group_within`. Members still
/// live once the bound runs out get the live stop's warning and don't fail
/// the cleanup; only a group that can't be read stays unverified. The wait
/// runs right here, with no thread that could poll on after it returns.
fn settle_lost_hook(
    group: u32,
    bound: Duration,
    ownership: impl Fn() -> GroupOwnership,
    live: impl Fn(u32) -> Option<bool>,
    settled: impl Fn(u32) -> Option<bool>,
) -> HookCleanup {
    let waited = runner::wait_for_owned_group_within(
        group,
        runner::Graces::lost(bound),
        ownership,
        &live,
        settled,
    );
    match waited {
        Ok(()) => HookCleanup::Killed,
        Err(_) => match live(group) {
            Some(true) => HookCleanup::Outlived,
            Some(false) => HookCleanup::Killed,
            None => HookCleanup::Unverified { group },
        },
    }
}

/// How long a lost hook that nothing was signaled in gets to go by itself.
const UNSIGNALED_WAIT: Duration = Duration::from_secs(5);

/// `settle_lost_hook` for a group its kill never reached, whose shell had
/// exited. What's left in it gets a few seconds to go by itself, and only the
/// live stop's graces once the shell is reaped, since then nothing proves the
/// group is the hook's. One still there is left alone as unverified, whoever
/// it belongs to: wineo stopped nothing.
fn settle_unsignaled_hook(
    group: u32,
    bound: Duration,
    ownership: impl Fn() -> GroupOwnership,
    live: impl Fn(u32) -> Option<bool>,
    settled: impl Fn(u32) -> Option<bool>,
) -> HookCleanup {
    let graces = runner::Graces {
        until: runner::Graces::lost(bound.min(UNSIGNALED_WAIT)).until,
        ..runner::Graces::LIVE
    };
    match runner::wait_for_owned_group_within(group, graces, ownership, live, settled) {
        Ok(()) => HookCleanup::Killed,
        Err(_) => HookCleanup::Unverified { group },
    }
}

fn wait_settled_bounded(
    timeout: Duration,
    wait: impl FnOnce() -> Result<()> + Send + 'static,
) -> Result<()> {
    let (sender, settled) = mpsc::channel();
    thread::spawn(move || {
        let _ = sender.send(wait());
    });
    match settled.recv_timeout(timeout) {
        Ok(result) => result,
        Err(mpsc::RecvTimeoutError::Timeout) => Err(Error::Unsettled(
            Text::plain(format!(
                "cleanup did not settle within {} ms",
                timeout.as_millis()
            ))
            .into(),
        )),
        Err(mpsc::RecvTimeoutError::Disconnected) => Err(Error::Unsettled(
            Text::plain("cleanup settlement check stopped unexpectedly").into(),
        )),
    }
}

/// Shell convention: a process killed by a signal reports 128 plus the signal number.
pub fn exit_code(status: ExitStatus) -> i32 {
    status
        .code()
        .unwrap_or_else(|| 128 + status.signal().unwrap_or(0))
}

#[cfg(test)]
pub(crate) mod tests;
