//! Owning a run: waiting for wine, handling stop requests, and recording state.
//! `run` does this attached to the terminal, and `start` hands it to a detached
//! `wineo __supervise` process.

use std::collections::BTreeSet;
use std::fs::{File, OpenOptions};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use rustix::process::{Pid, Signal, WaitId, WaitIdOptions, setsid, waitid};
use serde::{Deserialize, Serialize};
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM, SIGUSR1};
use signal_hook::iterator::exfiltrator::raw::WithRawSiginfo;
use signal_hook::iterator::{Handle, SignalsInfo};

use crate::cancel::{Subscription, Token};
use crate::error::{self, Error, IoContext, Result};
use crate::hooks;
use crate::launch::{Host, Launch, Overrides, StartedHook};
use crate::log::{Cap, Log};
use crate::operation::{Locks, Operation};
use crate::prefix;
use crate::process::{Escalation, GroupOwnership, Step, TrackedChild};
use crate::runtime::{RunMode, RunState, RunStatus, Runtime, exit_code};
use crate::text::{Message, Text, text};

mod steam;

pub(crate) use steam::request as request_steam;
pub use steam::{SteamBegun, SteamHook};

/// The hidden command a detached supervisor runs as.
pub const SUPERVISE_COMMAND: &str = "__supervise";

/// Runs the private supervisor entrypoint before a caller parses arguments.
pub fn dispatch_if_supervise() -> Option<Result<()>> {
    if let Some(result) = steam::dispatch_request_entry() {
        return Some(result);
    }
    std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == SUPERVISE_COMMAND)
        .then(serve)
}

/// How often a kill repeats until the run ends. A program that was still
/// starting up can be invisible to wineserver the first time.
const KILL_RETRY: Duration = Duration::from_secs(1);

/// How long kills go on after the first one when none could prove what they
/// reach, such as a run whose identity was never recorded. Well inside the
/// 10 s a `stop` waits past the grace period, so it sees the run left lost
/// rather than timing out.
const UNKNOWN_GIVE_UP: Duration = Duration::from_secs(5);

/// What a stop's kills have come back with, for giving up on one whose kills
/// can never say what they reach.
#[derive(Debug, Default)]
struct KillProof {
    returned: usize,
    all_unknown: bool,
}

impl KillProof {
    fn record(&mut self, result: &Result<GroupOwnership>) {
        let unknown = matches!(result, Ok(GroupOwnership::Unknown));
        self.all_unknown = unknown && (self.returned == 0 || self.all_unknown);
        self.returned += 1;
    }

    /// True once `UNKNOWN_GIVE_UP` has passed since the first kill and every
    /// kill since came back `Unknown`. Never while one is still out, since it
    /// may yet prove what it reaches.
    fn gives_up(&self, kill_out: bool, killed_at: Option<Instant>, now: Instant) -> bool {
        self.returned > 0
            && self.all_unknown
            && !kill_out
            && killed_at
                .is_some_and(|since| now.saturating_duration_since(since) >= UNKNOWN_GIVE_UP)
    }
}

enum Event {
    Exited(io::Result<ExitStatus>),
    WaitFailed(Error),
    Idle(Result<()>),
    Stop,
    Force,
    StopTimeout,
    /// Nothing else happened for `HEARTBEAT_INTERVAL`, so the run is still live.
    Heartbeat,
    /// The token changed, or something else worth rechecking happened.
    Pulse,
    /// The Steam process being watched exited.
    ReaperExited,
    /// A kill finished.
    Killed(Result<GroupOwnership>),
}

/// How long the run waits between events before it counts as a heartbeat.
/// Reuses the loop's own wait rather than a separate timer, so a live run
/// costs one wakeup a minute rather than none.
const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(60);

/// What a wait that ran out means. The deadline wins a tie, and the heartbeat
/// that lost it is still due on the next pass, so neither starves.
fn timed_out(deadline: Option<Instant>, heartbeat_at: &mut Instant, now: Instant) -> Event {
    if deadline.is_some_and(|d| d <= now) {
        Event::StopTimeout
    } else if *heartbeat_at <= now {
        *heartbeat_at = now + HEARTBEAT_INTERVAL;
        Event::Heartbeat
    } else {
        Event::Pulse
    }
}

/// What the run loop tells whoever is watching it.
#[derive(Debug)]
pub enum Notice {
    /// Programs were asked to close. Another stop request forces it.
    Stopping,
    /// Everything left in the prefix is being killed.
    Killing,
    /// Something failed without ending the run.
    Warning(Error),
    /// The run is still live, for whoever wants to record it.
    Heartbeat,
}

/// What watching a program reports along the way.
#[derive(Debug)]
pub enum Watched {
    /// The program exited, with its code when it could be collected. What it
    /// started may still be running, and is waited for next.
    Exited(Option<i32>),
    Notice(Notice),
}

/// How a watch knows that everything the program started has stopped.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Settle {
    /// Once wineserver goes idle, or for a Proton run, once umu's process
    /// group is empty.
    Idle,
    /// Only once that is confirmed, including that nothing is left in a Proton
    /// program's process group.
    Confirmed,
}

/// How a watched program and everything it started came to an end.
#[derive(Debug)]
pub(crate) struct Ending {
    pub exit_code: Option<i32>,
    /// The same, as the status it came from, for a caller that reports it.
    pub exit_status: Option<ExitStatus>,
    /// A stop was requested, so an exit code can't tell a kill apart.
    pub stopped: bool,
    /// The user forced the stop, as against a `stop_timeout` that ran out.
    pub forced: bool,
    /// Err when it could not be confirmed that nothing is left running.
    pub settled: Result<()>,
}

/// Owns a run until it ends.
pub struct Supervisor {
    events: Receiver<Event>,
    sender: Sender<Event>,
    signals: Option<Handle>,
    signal_thread: Option<JoinHandle<()>>,
    token: Option<Token>,
    /// Wakes the loop when the token rises; ends with the supervisor.
    _subscription: Option<Subscription>,
}

impl Supervisor {
    /// Starts listening for stop signals, before wine starts so an early one
    /// still stops it cleanly. SIGINT, SIGTERM, and SIGHUP ask for a clean stop
    /// and force it when repeated. SIGUSR1 forces it right away.
    pub fn listen() -> Result<Self> {
        // A quick second Ctrl+C must survive arriving before the listener polls.
        let mut signals = SignalsInfo::<WithRawSiginfo>::new([SIGINT, SIGTERM, SIGHUP, SIGUSR1])
            .context(|| text!("core-supervisor-signals"))?;
        let handle = signals.handle();
        let (sender, events) = mpsc::channel();
        let signal_sender = sender.clone();
        let signal_thread = thread::spawn(move || {
            loop {
                // Only SIGINT counts every delivery; other signals keep their
                // original once-per-batch behavior.
                let mut seen = BTreeSet::new();
                for received in signals.wait() {
                    let signal = received.si_signo;
                    if signal != SIGINT && !seen.insert(signal) {
                        continue;
                    }
                    let event = if signal == SIGUSR1 {
                        Event::Force
                    } else {
                        Event::Stop
                    };
                    if signal_sender.send(event).is_err() {
                        return;
                    }
                }
                // Drop closes the handle, which wakes `wait` with an empty batch.
                if signals.is_closed() {
                    return;
                }
            }
        });
        Ok(Self {
            events,
            sender,
            signals: Some(handle),
            signal_thread: Some(signal_thread),
            token: None,
            _subscription: None,
        })
    }

    /// Watches stop requests supplied by a caller rather than process signals.
    pub fn with_token(token: &Token) -> Self {
        let (sender, events) = mpsc::channel();
        let wake = sender.clone();
        // Subscribing before the loop's first check means a cancel can't fall
        // between the two.
        let subscription = token.subscribe(move || {
            let _ = wake.send(Event::Pulse);
        });
        Self {
            events,
            sender,
            signals: None,
            signal_thread: None,
            token: Some(token.clone()),
            _subscription: Some(subscription),
        }
    }

    /// Waits until the program has exited and nothing is left running in the
    /// prefix, recording in `state` when the program exits and how the run
    /// ended, and appending the finished session to `stats_log`.
    ///
    /// A started hook is stopped once the program has ended, before the run
    /// is finished, so the run stays live until the hook is gone. The
    /// session still ends when the program did.
    #[allow(clippy::too_many_arguments)]
    pub fn wait(
        &self,
        runtime: &Runtime,
        launch: &Launch,
        child: Child,
        state: &mut RunState,
        stop_timeout: Duration,
        stats_log: &Path,
        started: Option<hooks::Running>,
        mut notify: impl FnMut(Notice),
    ) -> Result<()> {
        let identity = state.identity();
        // No `give_up`: a launcher can hand off to a game that runs for hours,
        // and a stop already escalates to kills until the run is over. When
        // the end can't be confirmed, the run is left marked live below.
        let ending = self.watch(
            &launch.host,
            identity.clone(),
            child,
            stop_timeout,
            Settle::Idle,
            None,
            |watched| match watched {
                Watched::Exited(code) => {
                    let lingering = launch.host.outlived_by(identity.as_ref());
                    state.program_exited(code, lingering);
                    if let Err(err) = runtime.write_state(state) {
                        notify(Notice::Warning(err));
                    }
                }
                Watched::Notice(Notice::Heartbeat) => {
                    state.heartbeat();
                    if let Err(err) = runtime.write_state(state) {
                        notify(Notice::Warning(err));
                    }
                }
                Watched::Notice(notice) => notify(notice),
            },
        );

        if let Err(error) = ending.settled {
            // The hook goes now, with nothing left to end with.
            drop(started);
            // Keep the run marked live so ordinary commands cannot pass a
            // process we failed to observe or settle. A failure here must not
            // hide the settle error, which is the one worth reporting.
            if let Err(write_err) = runtime.write_state(state) {
                notify(Notice::Warning(write_err));
            }
            return Err(error);
        }

        // Exit codes can't tell a kill from a normal exit, so a stop is only
        // known from the request.
        let status = match (ending.stopped, state.exit_code) {
            (true, _) => RunStatus::Stopped,
            (false, Some(0)) => RunStatus::Exited,
            (false, _) => RunStatus::Failed,
        };
        let ended_at = jiff::Timestamp::now();
        if let Some(hook) = started {
            self.stop_started(
                hook,
                stop_timeout,
                ending.forced,
                ending.stopped,
                &mut notify,
            );
        }
        state.finish_at(status, ended_at);
        runtime.write_state(state)?;
        // A failed append must not fail the run: it already happened.
        if let Err(err) = crate::stats::append(stats_log, &session(state, status)) {
            notify(Notice::Warning(err));
        }
        Ok(())
    }

    /// Waits for `child` and then for everything it started, asking programs
    /// to close on the first stop request and killing them on the next one or
    /// once `stop_timeout` passes. Kills repeat until the prefix is idle, or
    /// until `give_up` has passed since the first one, when a caller has to
    /// report rather than wait on for good. A kill runs on a thread, since
    /// `wineserver -k` can hang, and only one runs at a time.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn watch(
        &self,
        host: &Host,
        identity: Option<crate::process::Identity>,
        mut child: Child,
        stop_timeout: Duration,
        settle: Settle,
        give_up: Option<Duration>,
        mut watched: impl FnMut(Watched),
    ) -> Ending {
        let sender = self.sender.clone();
        let (reap, release_child) = mpsc::channel();
        let (reaped, child_reaped) = mpsc::channel::<()>();
        thread::spawn(move || {
            let pid = i32::try_from(child.id()).ok().and_then(Pid::from_raw);
            if let Some(pid) = pid {
                loop {
                    // NOWAIT keeps the child a zombie, so its pid can't be
                    // reused while `watch` still checks the group and leader.
                    // A child that outlives `watch` keeps this thread blocked,
                    // which costs nothing, until it exits.
                    match waitid(
                        WaitId::Pid(pid),
                        WaitIdOptions::EXITED | WaitIdOptions::NOWAIT,
                    ) {
                        Ok(Some(status)) => {
                            let _ = sender.send(Event::Exited(Ok(wait_status(status))));
                            break;
                        }
                        Ok(None) => {}
                        Err(err) => {
                            let err = io::Error::from(err);
                            if err.kind() == io::ErrorKind::Interrupted {
                                continue;
                            }
                            let _ = sender.send(Event::WaitFailed(Error::Io {
                                context: text!("core-supervisor-inspect"),
                                source: err,
                            }));
                            return;
                        }
                    }
                }
            } else {
                let _ = sender.send(Event::WaitFailed(Error::Unsettled(
                    text!("core-supervisor-bad-pid").into(),
                )));
                return;
            }
            // Either way `watch` is over, so the zombie can go.
            let _ = release_child.recv();
            let _ = child.wait();
            let _ = reaped.send(());
        });

        let mut exit = None;
        let mut exit_status = None;
        let mut observed_exit = false;
        let mut heartbeat_at = Instant::now() + HEARTBEAT_INTERVAL;
        let mut escalation = Escalation::new(stop_timeout, Some(KILL_RETRY));
        // Tells when the request to close is done, since it runs wine too.
        let mut ending_session: Option<Receiver<()>> = None;
        let asks = CloseGuard(TrackedChild::default());
        let kills = CloseGuard(TrackedChild::default());
        let mut kill_out = false;
        let mut proof = KillProof::default();
        let mut rekill_waiting = false;
        let mut forced = false;
        let lost = || Err(Error::Unsettled(text!("core-supervisor-lost-track").into()));
        let settled = loop {
            let followed =
                (self.token.as_ref()).and_then(|token| escalation.follow(token, Instant::now()));
            let step = if followed.is_some() {
                // `follow` also hands back the kill a timeout makes due, which
                // isn't the user's, so the force is read from the token.
                forced |= self.token.as_ref().is_some_and(Token::is_forced);
                followed
            } else {
                // Heartbeats continue through a stop, since a lost run's end
                // time comes from the last one.
                let deadline = escalation.deadline();
                let until = deadline.map_or(heartbeat_at, |d| d.min(heartbeat_at));
                let event = match self
                    .events
                    .recv_timeout(until.saturating_duration_since(Instant::now()))
                {
                    Ok(event) => event,
                    Err(RecvTimeoutError::Timeout) => {
                        timed_out(deadline, &mut heartbeat_at, Instant::now())
                    }
                    Err(RecvTimeoutError::Disconnected) => break lost(),
                };
                match event {
                    Event::Pulse | Event::ReaperExited => continue,
                    Event::Heartbeat => {
                        watched(Watched::Notice(Notice::Heartbeat));
                        continue;
                    }
                    Event::Exited(status) => {
                        observed_exit = true;
                        exit_status = status.ok();
                        exit = exit_status.map(exit_code);
                        watched(Watched::Exited(exit));
                        // Launchers often hand off to another process and exit, so
                        // this lasts until nothing is left running in the prefix.
                        let sender = self.sender.clone();
                        let (host, identity) = (host.clone(), identity.clone());
                        let unbounded = give_up.is_none();
                        thread::spawn(move || {
                            let result = match settle {
                                Settle::Idle => host.wait_idle(identity.as_ref(), unbounded),
                                Settle::Confirmed => {
                                    host.wait_settled_live(identity.as_ref(), unbounded)
                                }
                            };
                            let _ = sender.send(Event::Idle(result));
                        });
                        continue;
                    }
                    Event::WaitFailed(error) => break Err(error),
                    // umu's exit ends an unidentified Proton run, but during
                    // a stop nothing confirmed what it left, so the run stays
                    // live for `stop` to clean up as lost.
                    Event::Idle(Ok(()))
                        if escalation.stopping()
                            && matches!(settle, Settle::Idle)
                            && host.idles_unwatched(identity.as_ref()) =>
                    {
                        break Err(Error::Unsettled(text!("core-process-no-identity").into()));
                    }
                    Event::Idle(result) => break result,
                    Event::Stop => {
                        let step = escalation.request(false, Instant::now());
                        // A second request is a force.
                        forced |= matches!(step, Some(Step::Kill | Step::Rekill));
                        step
                    }
                    Event::Force => {
                        forced = true;
                        escalation.request(true, Instant::now())
                    }
                    Event::StopTimeout => escalation.poll(Instant::now()),
                    Event::Killed(result) => {
                        kill_out = false;
                        proof.record(&result);
                        match result {
                            Ok(GroupOwnership::Owned | GroupOwnership::Gone) => {}
                            Ok(GroupOwnership::Unknown) => {
                                watched(Watched::Notice(Notice::Warning(Error::Unsettled(
                                    text!("core-process-unconfirmed").into(),
                                ))))
                            }
                            Err(err) => watched(Watched::Notice(Notice::Warning(err))),
                        }
                        std::mem::take(&mut rekill_waiting).then_some(Step::Rekill)
                    }
                }
            };
            match step {
                Some(Step::Ask) => {
                    watched(Watched::Notice(Notice::Stopping));
                    let (host, identity) = (host.clone(), identity.clone());
                    let (done, ended) = mpsc::channel();
                    ending_session = Some(ended);
                    let tracked = asks.0.clone();
                    thread::spawn(move || {
                        let _ = host.end_session_live(identity.as_ref(), &tracked);
                        let _ = done.send(());
                    });
                }
                Some(step @ (Step::Kill | Step::Rekill)) => {
                    if step == Step::Kill {
                        watched(Watched::Notice(Notice::Killing));
                    }
                    if proof.gives_up(kill_out, escalation.killed_at(), Instant::now()) {
                        break Err(Error::Unsettled(
                            text!("core-supervisor-owner-unknown-gave-up").into(),
                        ));
                    }
                    if let Some(limit) = give_up
                        && escalation
                            .killed_at()
                            .is_some_and(|since| since.elapsed() >= limit)
                    {
                        break Err(Error::StillRunning((stop_timeout + limit).as_secs().max(1)));
                    }
                    if kill_out {
                        rekill_waiting = true;
                        continue;
                    }
                    kill_out = true;
                    let sender = self.sender.clone();
                    let (host, identity) = (host.clone(), identity.clone());
                    let tracked = kills.0.clone();
                    thread::spawn(move || {
                        let result = host.kill_live(identity.as_ref(), &tracked);
                        let _ = sender.send(Event::Killed(result));
                    });
                }
                None => {}
            }
        };
        if !kills.0.close() {
            watched(Watched::Notice(Notice::Warning(Error::Unsettled(
                text!("core-supervisor-kill-unconfirmed").into(),
            ))));
        }
        // The request to close can still be starting wine when the prefix
        // goes idle, so it gets a moment to finish before this counts as over.
        if let Some(ended) = ending_session {
            let _ = ended.recv_timeout(stop_timeout.max(KILL_RETRY));
        }
        if !asks.0.close() {
            watched(Watched::Notice(Notice::Warning(Error::Unsettled(
                text!("core-supervisor-close-unconfirmed").into(),
            ))));
        }
        if observed_exit {
            let _ = reap.send(());
            let _ = child_reaped.recv();
        }
        Ending {
            exit_code: exit,
            exit_status,
            stopped: escalation.stopping(),
            forced,
            settled,
        }
    }

    /// Stops the started hook once the game has ended. It gets its own TERM
    /// and grace whatever ended the game, unless the user forced the stop,
    /// before or now. wineo's own TERM to the hook isn't a request.
    fn stop_started(
        &self,
        hook: hooks::Running,
        stop_timeout: Duration,
        forced: bool,
        requested: bool,
        notify: &mut impl FnMut(Notice),
    ) {
        let mut requested = requested;
        if let Err(err) = hook.stop(stop_timeout, forced, || self.hook_force(&mut requested)) {
            notify(Notice::Warning(err));
        }
    }

    /// Whether the user has forced the stop by now. `wineo run` follows its
    /// token. The supervisor reads the requests the program's watch left,
    /// where a second stop is a force; other events were the watch's own.
    fn hook_force(&self, requested: &mut bool) -> bool {
        if let Some(token) = &self.token {
            return token.is_forced();
        }
        for event in self.events.try_iter() {
            match event {
                Event::Force => return true,
                Event::Stop if *requested => return true,
                Event::Stop => *requested = true,
                _ => {}
            }
        }
        false
    }
}

/// Starts the started hook for a run that is recorded, and records its
/// group. A hook that can't be recorded is killed at once, since nothing
/// could find it if wineo died. Failing to start is a warning: the game
/// runs on.
pub fn start_hook(
    runtime: &Runtime,
    state: &mut RunState,
    hook: Option<&StartedHook>,
    output: impl FnOnce() -> Result<hooks::Output>,
    notify: &mut impl FnMut(Notice),
) -> Option<hooks::Running> {
    let hook = hook?;
    let running = match output().and_then(|output| hook.spawn(output)) {
        Ok(running) => running,
        Err(err) => {
            notify(Notice::Warning(err));
            return None;
        }
    };
    let recorded = if state.record_started(running.identity()) {
        runtime.write_state(state)
    } else {
        Err(Error::Unsettled(
            text!("core-supervisor-hook-no-boot-id").into(),
        ))
    };
    if let Err(err) = recorded {
        drop(running);
        state.started = None;
        notify(Notice::Warning(Error::Unsettled(
            text!(
                "core-supervisor-hook-unrecorded",
                error = Message::of_error(&err)
            )
            .into(),
        )));
        return None;
    }
    Some(running)
}

/// The session a finished run adds to its environment's play log.
fn session(state: &RunState, status: RunStatus) -> crate::stats::Session {
    let end = match status {
        RunStatus::Exited => crate::stats::End::Exited,
        RunStatus::Failed => crate::stats::End::Failed,
        RunStatus::Stopped => crate::stats::End::Stopped,
        RunStatus::Running => unreachable!("a finished run is never still running"),
    };
    crate::stats::Session::new(
        state.target.clone(),
        state.started_at,
        state.ended_at.unwrap_or(state.started_at),
        end,
    )
}

fn wait_status(status: rustix::process::WaitIdStatus) -> ExitStatus {
    let raw = if let Some(code) = status.exit_status() {
        code << 8
    } else if let Some(signal) = status.terminating_signal() {
        signal | i32::from(status.dumped()) << 7
    } else {
        0
    };
    ExitStatus::from_raw(raw)
}

/// Ends work still out when a watch ends, however it ends: the locks go next,
/// and a late `wineserver -k` or `wineboot --end-session` would hit the next
/// run in the prefix.
struct CloseGuard(TrackedChild);

impl Drop for CloseGuard {
    fn drop(&mut self) {
        self.0.close();
    }
}

impl Drop for Supervisor {
    fn drop(&mut self) {
        if let Some(signals) = &self.signals {
            signals.close();
        }
        if let Some(thread) = self.signal_thread.take() {
            let _ = thread.join();
        }
    }
}

/// Everything a detached supervisor needs. `start` resolves it beforehand, so
/// config problems are reported there.
#[derive(Debug, Serialize, Deserialize)]
pub struct Spec {
    pub claim: Claim,
    pub runtime_dir: PathBuf,
    pub stats_log: PathBuf,
    pub stop_timeout: u32,
    pub log_limit_mb: u32,
    pub launch: Launch,
    pub overrides: Overrides,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<crate::launch::AfterHook>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started: Option<StartedHook>,
}

/// What a detached supervisor needs to hold its own operation lock and confirm
/// the environment is still there once it has it.
#[derive(Debug, Serialize, Deserialize)]
pub struct Claim {
    pub name: String,
    pub locks: Locks,
    pub config: PathBuf,
    #[serde(default)]
    pub builds: Vec<crate::build_lock::Lock>,
    /// The in-use locks of the GOG folders the run uses.
    #[serde(default)]
    pub folders: Vec<crate::gog::folder::InUseLock>,
}

/// How handing a run to a new supervisor went.
#[derive(Debug, PartialEq, Eq)]
pub enum Started {
    /// Wine is running with this pid.
    Running(u32),
    /// Something else started the environment first.
    AlreadyRunning,
    SteamRequested,
    SteamAdopted,
}

/// The single line a supervisor sends back to `start`.
#[derive(Debug, PartialEq, Eq)]
enum Report {
    Started(u32),
    AlreadyRunning,
    SteamRequested,
    SteamAdopted,
    Failed(Message),
}

impl Report {
    fn to_line(&self) -> String {
        match self {
            Report::Started(pid) => format!("started {pid}\n"),
            Report::SteamRequested => "steam-requested\n".to_owned(),
            Report::SteamAdopted => "steam-adopted\n".to_owned(),
            Report::AlreadyRunning => "already-running\n".to_owned(),
            Report::Failed(message) => {
                let message = message.clone().spaced();
                match message.encode() {
                    Some(encoded) => format!("failed-message {encoded}\n"),
                    None => format!("failed {message}\n"),
                }
            }
        }
    }

    fn parse(line: &str) -> Option<Self> {
        // Without the newline, the supervisor died partway through writing.
        let line = line.strip_suffix('\n')?;
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        match word {
            "started" => rest.parse().ok().map(Report::Started),
            "already-running" => Some(Report::AlreadyRunning),
            "steam-requested" => Some(Report::SteamRequested),
            "steam-adopted" => Some(Report::SteamAdopted),
            // None for one that can't be read, which is never shown: a run's
            // details can hold an Epic game's secrets.
            "failed-message" => Message::decode(rest).map(Report::Failed),
            "failed" => Some(Report::Failed(Text::plain(rest).into())),
            _ => None,
        }
    }
}

/// The most `start` reads for a report, which is one line. A longer one is
/// cut before its newline, so it counts as none.
const REPORT_MAX_BYTES: u64 = 1024 * 1024;

/// Starts a detached supervisor by running `exe __supervise`, then waits for it
/// to report whether wine is running. A portable folder is passed along with
/// `--portable`, so the run stays tied to the folder it was started from.
pub fn start(exe: &Path, portable: Option<&Path>, spec: &Spec) -> Result<Started> {
    let text = toml::to_string(spec).map_err(|err| {
        let error = Message::top_error(&err);
        Error::StartFailed(text!("core-supervisor-prepare", error).into())
    })?;
    let mut child = supervise_command(exe, portable)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context(|| text!("core-process-run", program = exe))?;
    let mut stdin = child.stdin.take().expect("stdin is piped");
    // If this fails the supervisor died early, and the missing report says so.
    let _ = stdin.write_all(text.as_bytes());
    drop(stdin);

    let mut line = String::new();
    let stdout = child.stdout.take().expect("stdout is piped");
    let report = BufReader::new(stdout.take(REPORT_MAX_BYTES))
        .read_line(&mut line)
        .ok()
        .and_then(|_| Report::parse(&line));
    match report {
        Some(Report::Started(pid)) => {
            // Reaps the supervisor when it's done, for callers that outlive it.
            thread::spawn(move || child.wait());
            Ok(Started::Running(pid))
        }
        Some(Report::SteamRequested | Report::SteamAdopted) => {
            let adopted = matches!(report, Some(Report::SteamAdopted));
            thread::spawn(move || child.wait());
            Ok(if adopted {
                Started::SteamAdopted
            } else {
                Started::SteamRequested
            })
        }
        Some(Report::AlreadyRunning) => {
            let _ = child.wait();
            Ok(Started::AlreadyRunning)
        }
        Some(Report::Failed(message)) => {
            let _ = child.wait();
            Err(Error::StartFailed(message))
        }
        None => {
            let status = child.wait().context(|| text!("core-supervisor-wait"))?;
            let status = Text::plain(status.to_string());
            Err(Error::StartFailed(
                text!("core-supervisor-no-report", status).into(),
            ))
        }
    }
}

fn supervise_command(exe: &Path, portable: Option<&Path>) -> Command {
    let mut command = Command::new(exe);
    command.arg(SUPERVISE_COMMAND);
    if let Some(root) = portable {
        command.arg("--portable").arg(root);
    }
    command
}

/// Runs a detached supervisor: reads a `Spec` from stdin, reports to `start`
/// on stdout, then owns the run until it ends.
pub fn serve() -> Result<()> {
    let mut reporter = Reporter::default();
    let result = serve_run(&mut reporter);
    if let Err(err) = &result {
        reporter.send(Report::Failed(Message::of_error(err)));
    }
    result
}

/// Without the parser's own words when it fails: they quote what they stopped
/// at, which can be an Epic game's arguments.
fn read_spec(text: &str) -> Result<Spec> {
    toml::from_str(text)
        .map_err(|_| Error::StartFailed(text!("core-supervisor-spec-invalid").into()))
}

fn serve_run(reporter: &mut Reporter) -> Result<()> {
    // Out of the terminal's session, closing the terminal doesn't end the run.
    // This only fails for a process that already leads a session.
    let _ = setsid();
    let mut text = String::new();
    io::stdin()
        .read_to_string(&mut text)
        .context(|| text!("core-supervisor-spec-read"))?;
    let spec = read_spec(&text)?;

    // `start` holds a lock of its own until this one is taken, but it lets go
    // when it exits, so the run keeps its protection here instead.
    let held: Vec<&Path> = spec.launch.host.prefix().into_iter().collect();
    let claim = spec
        .claim
        .locks
        .acquire(Operation::Launch, &spec.claim.name, &held)?;
    let _build_guards = spec
        .claim
        .builds
        .iter()
        .map(crate::build_lock::Lock::shared)
        .collect::<Result<Vec<_>>>()?;
    // `start` still holds these, so no update can have taken one since.
    let _folder_guards = spec
        .claim
        .folders
        .iter()
        .map(|lock| {
            lock.try_shared(&spec.claim.name)
                .and_then(|guard| {
                    guard.ok_or_else(|| {
                        anyhow::Error::new(text!(
                            "core-supervisor-folder-updating",
                            path = lock.folder()
                        ))
                    })
                })
                .map_err(|err| Error::StartFailed(Message::of(&err)))
        })
        .collect::<Result<Vec<_>>>()?;
    // The spec was prepared before the lock, so it can be stale by now.
    if !spec.claim.config.is_file() {
        return Err(Error::UnknownEnvironment(spec.claim.name.clone()));
    }
    if let Host::Wine { runner, prefix } = &spec.launch.host
        && !prefix::is_prefix(&runner.wine_prefix(prefix))
    {
        return Err(Error::MissingPrefix(prefix.clone()));
    }

    let native = matches!(spec.launch.host, Host::Native { .. });
    let runtime = Runtime::at(spec.runtime_dir.clone());
    let Some(lock) = runtime.try_lock()? else {
        reporter.send(Report::AlreadyRunning);
        return Ok(());
    };
    let supervisor = Supervisor::listen()?;
    let log = runtime.rotate_log()?;
    let session = Log::new(runtime.log_path());
    if let Err(err) = session.begin() {
        log_notice(&log, native, Notice::Warning(err));
    }
    // Anything wineo itself prints from here on, even a panic, lands in the log.
    let _ = rustix::stdio::dup2_stderr(&log);

    let log_path = runtime.log_path();
    let clone_log = || {
        log.try_clone()
            .context(|| text!("core-files-open", path = &log_path))
    };
    let hook_output = || Ok(hooks::Output::File(clone_log()?));
    if matches!(spec.launch.host, Host::Proxied { .. }) {
        let started_hook = spec.started.as_ref().map(|hook| SteamHook {
            hook,
            output: &hook_output,
        });
        let SteamBegun {
            mut state,
            adopted,
            shaders,
            started,
        } = supervisor.begin_steam(
            &runtime,
            &spec.launch,
            RunMode::Detached,
            &spec.overrides,
            &spec.claim.name,
            started_hook.as_ref(),
            |notice| log_notice(&log, false, notice),
        )?;
        reporter.send(if adopted {
            Report::SteamAdopted
        } else {
            Report::SteamRequested
        });
        let cap = Cap::start(&session, clone_log()?, spec.log_limit_mb);
        let result = supervisor.wait_steam(
            &runtime,
            &spec.launch,
            &mut state,
            shaders,
            &spec.claim.name,
            Duration::from_secs(spec.stop_timeout.into()),
            started_hook.as_ref(),
            started,
            |notice| log_notice(&log, false, notice),
        );
        drop(cap);
        if state.status != RunStatus::Running
            && spec.after.is_some()
            && let Err(err) = finish_after(&spec, claim, lock, &state, &log, false)
        {
            log_notice(&log, false, Notice::Warning(err));
        }
        return result;
    }
    // Its own process group, so the whole tree can be signalled as one and a
    // signal to it never reaches this supervisor.
    let spawned = spec
        .launch
        .command()
        .stdin(Stdio::null())
        .stdout(clone_log()?)
        .stderr(clone_log()?)
        .process_group(0)
        .spawn()
        .context(|| text!("core-process-start", program = spec.launch.host.launcher()));
    let child = spawned?;
    let mut state = RunState::running(
        RunMode::Detached,
        spec.launch.target.clone().unwrap_or_default(),
        child.id(),
        Some(child.id()),
        &spec.overrides,
    );
    state.record_host(&spec.launch.host);
    state.boot_id = crate::process::boot_id();
    state.leader_start = crate::process::start_time(child.id());
    if let Err(err) = runtime.write_state(&state) {
        log_notice(&log, native, Notice::Warning(err));
    }
    let started = start_hook(
        &runtime,
        &mut state,
        spec.started.as_ref(),
        hook_output,
        &mut |notice| log_notice(&log, native, notice),
    );
    // After the hook is recorded, so a `stop` as soon as `start` returns
    // knows to wait for it too.
    reporter.send(Report::Started(child.id()));

    // Started once wine is up, so an oversized log is cleared throughout the
    // run, including while background processes keep writing after the program
    // itself has exited.
    let cap = Cap::start(&session, clone_log()?, spec.log_limit_mb);

    let stop_timeout = Duration::from_secs(spec.stop_timeout.into());
    let mut forced = false;
    let result = supervisor.wait(
        &runtime,
        &spec.launch,
        child,
        &mut state,
        stop_timeout,
        &spec.stats_log,
        started,
        |notice| {
            if matches!(notice, Notice::Killing) {
                forced = true;
            }
            log_notice(&log, native, notice);
        },
    );
    // One final check before the run lock goes, so whoever is following the
    // log can still see the last reset.
    drop(cap);
    if state.status != RunStatus::Running && spec.after.is_some() {
        let mut hook_state = state.clone();
        if forced {
            hook_state.exit_code = None;
        }
        if let Err(err) = finish_after(&spec, claim, lock, &hook_state, &log, native) {
            log_notice(&log, native, Notice::Warning(err));
        }
    }
    result
}

fn finish_after(
    spec: &Spec,
    claim: crate::operation::Guard,
    lock: crate::runtime::RunLock,
    state: &RunState,
    log: &File,
    native: bool,
) -> Result<()> {
    let Some(after) = &spec.after else {
        return Ok(());
    };
    let guard = spec
        .claim
        .locks
        .after_launch(claim, &spec.claim.name)
        .map_err(|err| {
            Error::StartFailed(
                text!(
                    "core-supervisor-after-skipped",
                    error = Message::of_error(&err)
                )
                .into(),
            )
        })?;
    drop(lock);
    let output = log
        .try_clone()
        .context(|| text!("core-supervisor-hook-output"))?;
    if let Err(err) = after.run(
        &guard,
        state,
        &Token::new(),
        Duration::from_secs(spec.stop_timeout.into()),
        crate::hooks::Output::File(output),
    ) {
        log_notice(log, native, Notice::Warning(err));
    }
    Ok(())
}

fn log_notice(mut log: &File, native: bool, notice: Notice) {
    let message = match notice {
        Notice::Stopping => "stopping, asking programs to close".to_owned(),
        Notice::Killing if native => "killing everything left in the process group".to_owned(),
        Notice::Killing => "killing everything left in the prefix".to_owned(),
        Notice::Warning(err) => format!("warning: {}", error::chain(&err)),
        // Silent: nothing worth telling whoever is following the log.
        Notice::Heartbeat => return,
    };
    let _ = writeln!(log, "wineo: {message}");
}

#[derive(Default)]
struct Reporter {
    sent: bool,
}

impl Reporter {
    /// Sends the one report `start` waits for, then lets go of stdout, since
    /// the supervisor outlives `start`.
    fn send(&mut self, report: Report) {
        if std::mem::replace(&mut self.sent, true) {
            return;
        }
        let mut stdout = io::stdout().lock();
        let _ = stdout
            .write_all(report.to_line().as_bytes())
            .and_then(|()| stdout.flush());
        drop(stdout);
        if let Ok(null) = OpenOptions::new().write(true).open("/dev/null") {
            let _ = rustix::stdio::dup2_stdout(&null);
        }
    }
}

/// Asks whatever owns a run to stop it, SIGTERM for a clean stop or SIGUSR1 to
/// force it, then waits for the run to end. Returns false if nothing was running.
pub fn stop(runtime: &Runtime, force: bool, timeout: Duration) -> Result<bool> {
    Ok(stop_with_after(runtime, force, timeout, false)?.is_some())
}

/// What `stop_with_after` found once it had signalled the run's holder.
#[derive(Debug)]
pub(crate) struct Signalled {
    /// The run state as read just after the signal, while the holder still
    /// held the lock. None when the lock went before any holder was
    /// signalled, or the state couldn't be read.
    pub run: Option<RunState>,
}

/// `stop`, returning None when nothing was running.
pub(crate) fn stop_with_after(
    runtime: &Runtime,
    force: bool,
    timeout: Duration,
    has_after: bool,
) -> Result<Option<Signalled>> {
    if !runtime.is_running()? {
        return Ok(None);
    }
    let deadline = Instant::now() + timeout;
    let timed_out = || Error::StillRunning(timeout.as_secs());
    let signal = if force { Signal::USR1 } else { Signal::TERM };
    loop {
        if !runtime.is_running()? {
            return Ok(Some(Signalled { run: None }));
        }
        // The pid is missing for a moment while a new holder starts up. The
        // holder may exit and its number go to another process between
        // reading it and signalling, so the lock is checked again once the
        // process is pinned. A crashed holder's line stays in the file until
        // the next holder rewrites it, so the pinned process must also have
        // the recorded start time. False when it's already gone, so the lock
        // is about to be released.
        if let Some(holder) = runtime.holder()?
            && crate::process::signal_pinned(holder.pid, signal, || {
                Ok(runtime.is_running()?
                    && runtime.holder()? == Some(holder)
                    && holder
                        .start_time
                        .is_none_or(|start| crate::process::start_time(holder.pid) == Some(start)))
            })?
        {
            break;
        }
        if Instant::now() >= deadline {
            return Err(timed_out());
        }
        thread::sleep(Duration::from_millis(50));
    }
    let signalled = Signalled {
        run: runtime.read_state().ok().flatten(),
    };
    while runtime.is_running()? {
        // The after handoff retains the run lock only until its exclusive
        // guard is ready. The program's deadline ends with its recorded end.
        if has_after
            && runtime
                .read_state()?
                .is_some_and(|run| run.status != RunStatus::Running)
        {
            return Ok(Some(signalled));
        }
        if Instant::now() >= deadline {
            return Err(timed_out());
        }
        thread::sleep(Duration::from_millis(50));
    }
    Ok(Some(signalled))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::process::Identity;
    use crate::runner::Runner;
    use crate::test_script::{
        KillOnDrop, kill_fake_programs, process_exists, process_running, write_script,
    };

    /// Records itself in `forest-pids` so the fixture can end it. `-w` holds
    /// until idle-release, and `-k` until kill-release, then counts as landed.
    /// Both give up after 20 s.
    const HANGING_WINESERVER: &str = r#"#!/bin/sh
hold() {
    i=0
    while [ ! -e "$WINEPREFIX/$1" ] && [ "$i" -lt 400 ]; do
        sleep 0.05
        i=$((i + 1))
    done
}
echo "$$" >>"$WINEPREFIX/forest-pids"
case "$1" in
-w) hold idle-release ;;
-k)
    echo "$$" >>"$WINEPREFIX/kills"
    hold kill-release
    : >"$WINEPREFIX/kill-landed"
    ;;
esac
"#;

    /// Records itself and a descendant in `asks` and `forest-pids`. The
    /// descendant holds until ask-release, for 20 s at most, then counts as
    /// landed.
    const HANGING_WINE: &str = r#"#!/bin/sh
echo "$$" >>"$WINEPREFIX/forest-pids"
echo "$$" >>"$WINEPREFIX/asks"
if [ "$1" = wineboot ]; then
    "$0" descendant &
    wait
    exit
fi
i=0
while [ ! -e "$WINEPREFIX/ask-release" ] && [ "$i" -lt 400 ]; do
    sleep 0.05
    i=$((i + 1))
done
: >"$WINEPREFIX/ask-landed"
"#;

    struct HungKill {
        root: tempfile::TempDir,
        prefix: PathBuf,
        host: Host,
    }

    impl Drop for HungKill {
        fn drop(&mut self) {
            kill_fake_programs(self.root.path());
        }
    }

    /// A program that has already gone, with a prefix that stays busy.
    fn gone_program() -> (Child, Option<Identity>) {
        let child = Command::new("true").process_group(0).spawn().unwrap();
        let identity = Identity::of(child.id());
        assert!(identity.is_some());
        (child, identity)
    }

    impl HungKill {
        fn new() -> Self {
            Self::with_wine(None)
        }

        fn with_hanging_wineboot() -> Self {
            Self::with_wine(Some(HANGING_WINE))
        }

        fn with_wine(script: Option<&str>) -> Self {
            let root = tempfile::tempdir().unwrap();
            let wineserver = root.path().join("wineserver");
            write_script(&wineserver, HANGING_WINESERVER);
            let prefix = root.path().join("prefix");
            std::fs::create_dir(&prefix).unwrap();
            let wine = script.map_or_else(
                || crate::runner::find_on_path("true").unwrap(),
                |script| {
                    let wine = root.path().join("wine");
                    write_script(&wine, script);
                    wine
                },
            );
            let host = Host::Wine {
                runner: Runner::wine_build("hung".to_owned(), wine, wineserver),
                prefix: prefix.clone(),
            };
            Self { root, prefix, host }
        }

        fn watch(
            &self,
            token: &Token,
            give_up: Option<Duration>,
        ) -> (JoinHandle<Ending>, Receiver<Watched>, Sender<Event>) {
            let (sender, notices) = mpsc::channel();
            let (watching, events) =
                self.watch_with(token, give_up, Duration::ZERO, move |watched| {
                    let _ = sender.send(watched);
                });
            (watching, notices, events)
        }

        fn watch_with(
            &self,
            token: &Token,
            give_up: Option<Duration>,
            stop_timeout: Duration,
            on_watched: impl FnMut(Watched) + Send + 'static,
        ) -> (JoinHandle<Ending>, Sender<Event>) {
            let supervisor = Supervisor::with_token(token);
            let events = supervisor.sender.clone();
            let host = self.host.clone();
            let (child, identity) = gone_program();
            let watching = thread::spawn(move || {
                supervisor.watch(
                    &host,
                    identity,
                    child,
                    stop_timeout,
                    Settle::Idle,
                    give_up,
                    on_watched,
                )
            });
            (watching, events)
        }

        /// `watch` with no give-up and the program's identity left out, as
        /// a run whose details couldn't be read records it.
        fn watch_unidentified(&self, token: &Token) -> (JoinHandle<Ending>, Receiver<Watched>) {
            let supervisor = Supervisor::with_token(token);
            let host = self.host.clone();
            let (child, _) = gone_program();
            let (sender, notices) = mpsc::channel();
            let watching = thread::spawn(move || {
                supervisor.watch(
                    &host,
                    None,
                    child,
                    Duration::ZERO,
                    Settle::Idle,
                    None,
                    move |watched| {
                        let _ = sender.send(watched);
                    },
                )
            });
            (watching, notices)
        }

        fn kills(&self) -> Vec<String> {
            let text = std::fs::read_to_string(self.prefix.join("kills")).unwrap_or_default();
            text.lines().map(str::to_owned).collect()
        }

        fn wait_for_kills(&self, count: usize) {
            let deadline = Instant::now() + Duration::from_secs(10);
            while self.kills().len() < count {
                assert!(Instant::now() < deadline, "timed out");
                thread::sleep(Duration::from_millis(10));
            }
        }

        fn wait_until_gone(&self, pid: &str) {
            let deadline = Instant::now() + Duration::from_secs(5);
            while running(pid) {
                assert!(Instant::now() < deadline, "{pid} survived");
                thread::sleep(Duration::from_millis(10));
            }
        }

        fn asks(&self) -> Vec<String> {
            recorded_asks(&self.prefix)
        }

        fn wait_for_wineboot(&self) {
            wait_for_wineboot(&self.prefix);
        }

        /// wineboot and its descendant were ended, and can't land late on a
        /// run that takes over the prefix.
        fn assert_asks_ended(&self) {
            let leader = self.asks().remove(0);
            assert!(!process_exists(pid(&leader)), "{leader} survived");
            for pid in self.asks() {
                self.wait_until_gone(&pid);
            }
            self.release("ask-release");
            thread::sleep(Duration::from_millis(300));
            assert!(!self.prefix.join("ask-landed").exists());
        }

        fn release(&self, name: &str) {
            std::fs::write(self.prefix.join(name), "").unwrap();
        }

        /// The kill was ended, not left to land later.
        fn assert_kills_ended(&self) {
            for kill in self.kills() {
                assert!(!process_exists(pid(&kill)), "{kill} survived");
            }
            assert!(!self.prefix.join("kill-landed").exists());
        }
    }

    fn recorded_asks(prefix: &Path) -> Vec<String> {
        let text = std::fs::read_to_string(prefix.join("asks")).unwrap_or_default();
        text.lines().map(str::to_owned).collect()
    }

    /// Both wineboot and the descendant it leaves.
    fn wait_for_wineboot(prefix: &Path) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while recorded_asks(prefix).len() < 2 {
            assert!(Instant::now() < deadline, "timed out");
            thread::sleep(Duration::from_millis(10));
        }
    }

    /// An orphan can stay a zombie for a moment, which can't ask anything.
    fn running(recorded: &str) -> bool {
        process_running(pid(recorded))
    }

    fn pid(recorded: &str) -> u32 {
        recorded
            .parse()
            .unwrap_or_else(|_| panic!("not a pid: {recorded:?}"))
    }

    #[test]
    fn a_hung_wineboot_is_gone_when_a_watch_ends_on_idle() {
        let f = HungKill::with_hanging_wineboot();
        let token = Token::new();
        let (watching, _notices, _events) = f.watch(&token, None);
        token.cancel();
        f.wait_for_wineboot();
        f.release("idle-release");
        let ending = watching.join().unwrap();
        assert!(ending.settled.is_ok(), "{:?}", ending.settled);
        f.assert_asks_ended();
    }

    #[test]
    fn a_hung_wineboot_is_gone_when_a_watch_gives_up() {
        let f = HungKill::with_hanging_wineboot();
        let token = Token::new();
        let prefix = f.prefix.clone();
        let give_up = Some(Duration::from_millis(300));
        let (watching, _events) = f.watch_with(&token, give_up, Duration::ZERO, move |watched| {
            // Holds the loop, or giving up could call off a wineboot still to start.
            if matches!(watched, Watched::Notice(Notice::Killing)) {
                wait_for_wineboot(&prefix);
            }
        });
        token.cancel();
        let ending = watching.join().unwrap();
        assert!(matches!(ending.settled, Err(Error::StillRunning(_))));
        f.assert_asks_ended();
    }

    #[test]
    fn a_hung_wineboot_is_gone_when_a_watch_panics() {
        let f = HungKill::with_hanging_wineboot();
        let token = Token::new();
        let prefix = f.prefix.clone();
        let (watching, _events) = f.watch_with(&token, None, Duration::ZERO, move |watched| {
            if matches!(watched, Watched::Notice(Notice::Killing)) {
                wait_for_wineboot(&prefix);
                panic!("the watch failed");
            }
        });
        token.cancel();
        assert!(watching.join().is_err());
        f.assert_asks_ended();
    }

    #[test]
    fn a_wineboot_that_finishes_in_its_grace_period_is_left_to_finish() {
        let f = HungKill::with_hanging_wineboot();
        let token = Token::new();
        let (sender, notices) = mpsc::channel();
        let (watching, _events) =
            f.watch_with(&token, None, Duration::from_secs(30), move |watched| {
                let _ = sender.send(watched);
            });
        token.cancel();
        f.wait_for_wineboot();
        token.force();
        f.wait_for_kills(1);
        f.release("idle-release");
        // Only the end of the loop stops this kill, so seeing it stopped puts
        // wineboot's finish inside the wait that follows.
        f.wait_until_gone(&f.kills()[0]);
        f.release("ask-release");
        let ending = watching.join().unwrap();
        assert!(ending.settled.is_ok(), "{:?}", ending.settled);
        assert!(f.prefix.join("ask-landed").exists());
        let warned = notices
            .try_iter()
            .any(|watched| matches!(watched, Watched::Notice(Notice::Warning(_))));
        assert!(!warned);
    }

    #[test]
    fn a_closed_request_to_close_never_starts_wineboot() {
        let f = HungKill::with_hanging_wineboot();
        f.release("ask-release");
        let (mut child, identity) = gone_program();
        let open = TrackedChild::default();
        f.host.end_session_live(identity.as_ref(), &open).unwrap();
        assert_eq!(f.asks().len(), 2);

        let closed = TrackedChild::default();
        assert!(closed.close());
        f.host.end_session_live(identity.as_ref(), &closed).unwrap();
        child.wait().unwrap();
        assert_eq!(f.asks().len(), 2);
    }

    #[test]
    fn signal_only_requests_to_close_go_through_the_same_gate() {
        for host in [
            Host::Native {
                exe: PathBuf::from("/bin/true"),
            },
            Host::Wine {
                runner: Runner::fake_proton("proton"),
                prefix: PathBuf::from("/nonexistent"),
            },
        ] {
            let mut target = KillOnDrop::group(
                Command::new("sleep")
                    .arg("20")
                    .process_group(0)
                    .spawn()
                    .unwrap(),
            );
            let identity = Identity::of(target.id());
            let closed = TrackedChild::default();
            assert!(closed.close());
            host.end_session_live(identity.as_ref(), &closed).unwrap();
            thread::sleep(Duration::from_millis(50));
            assert!(target.try_wait().unwrap().is_none());

            let open = TrackedChild::default();
            host.end_session_live(identity.as_ref(), &open).unwrap();
            assert!(!target.wait().unwrap().success());
        }
    }

    #[test]
    fn a_hung_kill_cant_hold_off_giving_up_and_doesnt_outlast_it() {
        let f = HungKill::new();
        let token = Token::new();
        let (watching, _notices, _events) = f.watch(&token, Some(Duration::from_millis(300)));
        token.force();
        f.wait_for_kills(1);
        let ending = watching.join().unwrap();
        assert!(matches!(ending.settled, Err(Error::StillRunning(_))));
        assert!(ending.stopped);
        f.assert_kills_ended();
    }

    /// Unreadable process details leave every kill unable to say what it
    /// reaches, so the stop gives up rather than retrying for good.
    #[test]
    fn a_stop_whose_kills_never_prove_ownership_gives_up() {
        let f = HungKill::new();
        let token = Token::new();
        let (watching, notices) = f.watch_unidentified(&token);
        let began = Instant::now();
        token.force();
        let ending = bounded_join(watching, UNKNOWN_GIVE_UP * 3);
        let elapsed = began.elapsed();
        f.release("idle-release");
        assert!(
            matches!(&ending.settled, Err(Error::Unsettled(message))
                if *message == "process-group ownership could not be confirmed, so the stop gave up"),
            "{:?}",
            ending.settled
        );
        assert!(ending.stopped);
        assert!(elapsed >= UNKNOWN_GIVE_UP, "{elapsed:?}");
        // Nothing could be proved, so `wineserver -k` never ran.
        assert!(f.kills().is_empty());
        assert!(notices.try_iter().any(|watched| matches!(
            watched,
            Watched::Notice(Notice::Warning(Error::Unsettled(message)))
                if message == "process-group ownership could not be confirmed"
        )));
    }

    /// Kills that reach the run keep going past the give-up for unknown
    /// ones, since the run is still being stopped.
    #[test]
    fn a_stop_whose_kills_prove_ownership_never_gives_up() {
        let f = HungKill::new();
        f.release("kill-release");
        let token = Token::new();
        let (watching, _notices, _events) = f.watch(&token, None);
        token.force();
        let deadline = Instant::now() + UNKNOWN_GIVE_UP + Duration::from_secs(2);
        while Instant::now() < deadline {
            assert!(!watching.is_finished(), "the stop gave up");
            thread::sleep(Duration::from_millis(50));
        }
        assert!(f.kills().len() > 1, "{:?}", f.kills());
        f.release("idle-release");
        let ending = bounded_join(watching, Duration::from_secs(10));
        assert!(ending.settled.is_ok(), "{:?}", ending.settled);
    }

    #[test]
    fn a_stop_gives_up_only_when_every_kill_came_back_unknown() {
        let first = Instant::now();
        let later = first + UNKNOWN_GIVE_UP;
        let unknown = || Ok(GroupOwnership::Unknown);
        let mut proof = KillProof::default();
        assert!(
            !proof.gives_up(false, Some(first), later),
            "no kill came back"
        );
        proof.record(&unknown());
        assert!(!proof.gives_up(false, Some(first), later - Duration::from_millis(1)));
        assert!(proof.gives_up(false, Some(first), later));
        // A kill still out may yet prove what it reaches.
        assert!(!proof.gives_up(true, Some(first), later));

        for other in [
            Ok(GroupOwnership::Owned),
            Ok(GroupOwnership::Gone),
            Err(Error::Unsettled(Text::plain("failed").into())),
        ] {
            let mut proof = KillProof::default();
            proof.record(&unknown());
            proof.record(&other);
            proof.record(&unknown());
            assert!(!proof.gives_up(false, Some(first), later), "{other:?}");
            let mut proof = KillProof::default();
            proof.record(&other);
            proof.record(&unknown());
            assert!(!proof.gives_up(false, Some(first), later), "{other:?}");
        }
    }

    /// A Proton run whose identity couldn't be read ends with umu, but when
    /// umu exits during a stop, nothing confirmed what it left running.
    #[test]
    fn an_unidentified_proton_run_that_ends_during_a_stop_stays_unsettled() {
        let root = tempfile::tempdir().unwrap();
        let host = Host::Wine {
            runner: Runner::proton("proton".to_owned(), root.path().to_owned()),
            prefix: root.path().join("prefix"),
        };
        let token = Token::new();
        let supervisor = Supervisor::with_token(&token);
        let child = Command::new("sleep")
            .arg("0.3")
            .process_group(0)
            .spawn()
            .unwrap();
        let watching = {
            let host = host.clone();
            thread::spawn(move || {
                supervisor.watch(
                    &host,
                    None,
                    child,
                    Duration::ZERO,
                    Settle::Idle,
                    None,
                    |_| {},
                )
            })
        };
        token.force();
        let ending = bounded_join(watching, Duration::from_secs(10));
        assert!(ending.stopped);
        assert!(
            matches!(&ending.settled, Err(Error::Unsettled(message))
                if *message == "no complete process identity was recorded"),
            "{:?}",
            ending.settled
        );

        // Without a stop, umu's exit still ends the run as it always has.
        let token = Token::new();
        let supervisor = Supervisor::with_token(&token);
        let child = Command::new("true").process_group(0).spawn().unwrap();
        let watching = thread::spawn(move || {
            supervisor.watch(
                &host,
                None,
                child,
                Duration::ZERO,
                Settle::Idle,
                None,
                |_| {},
            )
        });
        let ending = bounded_join(watching, Duration::from_secs(10));
        assert!(!ending.stopped);
        assert!(ending.settled.is_ok(), "{:?}", ending.settled);
    }

    /// Joins a watch, failing rather than hanging past `limit`.
    fn bounded_join(watching: JoinHandle<Ending>, limit: Duration) -> Ending {
        let deadline = Instant::now() + limit;
        while !watching.is_finished() {
            assert!(
                Instant::now() < deadline,
                "the watch didn't end within {limit:?}"
            );
            thread::sleep(Duration::from_millis(20));
        }
        watching.join().unwrap()
    }

    /// With no grace, the timeout's kill is due on the pass right after the
    /// request to close, so the token hands it back as it would an event's.
    #[test]
    fn a_kill_the_timeout_makes_due_is_not_a_force() {
        let f = HungKill::new();
        let token = Token::new();
        let (watching, _notices, _events) = f.watch(&token, None);
        token.cancel();
        f.wait_for_kills(1);
        f.release("kill-release");
        f.release("idle-release");
        let ending = watching.join().unwrap();
        assert!(ending.settled.is_ok(), "{:?}", ending.settled);
        assert!(ending.stopped);
        assert!(!ending.forced, "the timeout's kill counted as a force");

        let f = HungKill::new();
        let token = Token::new();
        let (watching, _notices, _events) = f.watch(&token, None);
        token.force();
        f.wait_for_kills(1);
        f.release("kill-release");
        f.release("idle-release");
        assert!(watching.join().unwrap().forced);
    }

    #[test]
    fn the_loop_stays_responsive_during_a_hung_kill_and_idle_ends_it() {
        let f = HungKill::new();
        let token = Token::new();
        let (watching, notices, events) = f.watch(&token, None);
        token.force();
        f.wait_for_kills(1);
        events.send(Event::Heartbeat).unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match notices.recv_timeout(left) {
                Ok(Watched::Notice(Notice::Heartbeat)) => break,
                Ok(_) => {}
                Err(err) => panic!("no heartbeat during the kill: {err}"),
            }
        }
        // A later stop request is taken in too, without a second kill.
        events.send(Event::Stop).unwrap();
        events.send(Event::Force).unwrap();
        thread::sleep(KILL_RETRY + Duration::from_millis(200));
        assert_eq!(f.kills().len(), 1);
        assert!(!watching.is_finished());
        f.release("idle-release");
        let ending = watching.join().unwrap();
        assert!(ending.settled.is_ok(), "{:?}", ending.settled);
        f.assert_kills_ended();
    }

    #[test]
    fn a_rekill_due_during_a_kill_waits_for_it() {
        let f = HungKill::new();
        let token = Token::new();
        let (watching, _notices, _events) = f.watch(&token, None);
        token.force();
        f.wait_for_kills(1);
        thread::sleep(KILL_RETRY + Duration::from_millis(200));
        assert_eq!(f.kills().len(), 1);
        f.release("kill-release");
        f.wait_for_kills(2);
        f.release("idle-release");
        assert!(watching.join().unwrap().settled.is_ok());
    }

    #[test]
    fn a_closed_kill_never_starts_wineserver() {
        let f = HungKill::new();
        let (mut child, identity) = gone_program();
        let tracked = TrackedChild::default();
        assert!(tracked.close());
        f.host.kill_live(identity.as_ref(), &tracked).unwrap();
        child.wait().unwrap();
        assert!(f.kills().is_empty());
    }

    #[test]
    fn signal_only_kills_go_through_the_same_gate() {
        for host in [
            Host::Native {
                exe: PathBuf::from("/bin/true"),
            },
            Host::Wine {
                runner: Runner::fake_proton("proton"),
                prefix: PathBuf::from("/nonexistent"),
            },
        ] {
            let mut target = KillOnDrop::group(
                Command::new("sleep")
                    .arg("20")
                    .process_group(0)
                    .spawn()
                    .unwrap(),
            );
            let identity = Identity::of(target.id());
            let closed = TrackedChild::default();
            assert!(closed.close());
            host.kill_live(identity.as_ref(), &closed).unwrap();
            thread::sleep(Duration::from_millis(50));
            assert!(target.try_wait().unwrap().is_none());

            let open = TrackedChild::default();
            host.kill_live(identity.as_ref(), &open).unwrap();
            assert!(!target.wait().unwrap().success());
        }
    }

    #[test]
    fn heartbeats_continue_while_a_stop_deadline_is_pending() {
        let now = Instant::now();
        let mut heartbeat_at = now;
        let deadline = Some(now + Duration::from_secs(300));
        assert!(matches!(
            timed_out(deadline, &mut heartbeat_at, now),
            Event::Heartbeat
        ));
        assert_eq!(heartbeat_at, now + HEARTBEAT_INTERVAL);
        assert!(matches!(
            timed_out(deadline, &mut heartbeat_at, now),
            Event::Pulse
        ));
    }

    #[test]
    fn a_heartbeat_due_with_the_deadline_does_not_starve_the_stop_timeout() {
        let now = Instant::now();
        let mut heartbeat_at = now;
        assert!(matches!(
            timed_out(Some(now), &mut heartbeat_at, now),
            Event::StopTimeout
        ));
        assert_eq!(heartbeat_at, now);
        let later = Some(now + KILL_RETRY);
        assert!(matches!(
            timed_out(later, &mut heartbeat_at, now),
            Event::Heartbeat
        ));
    }

    #[test]
    fn stop_keeps_its_deadline_after_the_end_record_without_an_after_hook() {
        let root = tempfile::tempdir().unwrap();
        let runtime = Runtime::at(root.path().join("app"));
        let _lock = runtime.try_lock().unwrap().unwrap();
        let mut child = Command::new("sleep").arg("60").spawn().unwrap();
        // Keep the lock held past the end record, but send stop's signal to
        // a disposable child rather than the test process holding the lock.
        std::fs::write(runtime.dir().join("lock"), child.id().to_string()).unwrap();
        let mut state = RunState::running(
            RunMode::Detached,
            "app".to_owned(),
            child.id(),
            None,
            &Overrides::default(),
        );
        state.finish(RunStatus::Exited);
        runtime.write_state(&state).unwrap();
        let timeout = Duration::from_millis(50);
        let result = stop(&runtime, false, timeout);
        let _ = child.kill();
        child.wait().unwrap();
        assert!(matches!(result, Err(Error::StillRunning(_))));
    }

    #[test]
    fn stop_leaves_the_after_handoff_wait_to_the_caller() {
        let root = tempfile::tempdir().unwrap();
        let runtime = Runtime::at(root.path().join("app"));
        let _lock = runtime.try_lock().unwrap().unwrap();
        let mut child = Command::new("sleep").arg("60").spawn().unwrap();
        std::fs::write(runtime.dir().join("lock"), child.id().to_string()).unwrap();
        let mut state = RunState::running(
            RunMode::Detached,
            "app".to_owned(),
            child.id(),
            None,
            &Overrides::default(),
        );
        state.finish(RunStatus::Exited);
        runtime.write_state(&state).unwrap();
        let result = stop_with_after(&runtime, false, Duration::from_millis(50), true);
        let _ = child.kill();
        child.wait().unwrap();
        assert!(result.unwrap().is_some());
        assert!(runtime.is_running().unwrap());
    }

    /// A crashed holder's line stays in the lock until the next holder
    /// rewrites it, and its number can go to another process meanwhile.
    #[test]
    fn stop_never_signals_a_process_without_the_holders_start_time() {
        let root = tempfile::tempdir().unwrap();
        let runtime = Runtime::at(root.path().join("app"));
        let _lock = runtime.try_lock().unwrap().unwrap();
        let mut child = KillOnDrop::new(Command::new("sleep").arg("30").spawn().unwrap());
        let start = crate::process::start_time(child.id()).unwrap();
        let lock = runtime.dir().join("lock");
        std::fs::write(&lock, format!("{} {}\n", child.id(), start + 1)).unwrap();
        let result = stop(&runtime, false, Duration::from_millis(200));
        assert!(matches!(result, Err(Error::StillRunning(_))));
        assert!(
            child.try_wait().unwrap().is_none(),
            "a stranger was signalled"
        );

        std::fs::write(&lock, format!("{} {start}\n", child.id())).unwrap();
        // The test holds the lock, so stop times out after signalling.
        let result = stop(&runtime, false, Duration::from_millis(200));
        assert!(matches!(result, Err(Error::StillRunning(_))));
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(child.wait().unwrap().signal(), Some(15));
    }

    #[test]
    fn stop_still_signals_a_holder_that_recorded_only_its_pid() {
        let root = tempfile::tempdir().unwrap();
        let runtime = Runtime::at(root.path().join("app"));
        let _lock = runtime.try_lock().unwrap().unwrap();
        let mut child = KillOnDrop::new(Command::new("sleep").arg("30").spawn().unwrap());
        std::fs::write(runtime.dir().join("lock"), format!("{}\n", child.id())).unwrap();
        let result = stop(&runtime, false, Duration::from_millis(200));
        assert!(matches!(result, Err(Error::StillRunning(_))));
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(child.wait().unwrap().signal(), Some(15));
    }

    #[test]
    fn reports_round_trip_as_single_lines() {
        for report in [
            Report::Started(4242),
            Report::AlreadyRunning,
            Report::Failed(Text::plain("failed to start wine: No such file or directory").into()),
        ] {
            let line = report.to_line();
            assert_eq!(line.matches('\n').count(), 1, "{line}");
            assert_eq!(Report::parse(&line), Some(report));
        }
        assert_eq!(
            Report::parse(&Report::Failed(Text::plain("two\nlines").into()).to_line()),
            Some(Report::Failed(Text::plain("two lines").into()))
        );
        assert_eq!(Report::parse("started 42"), None);
        assert_eq!(Report::parse("started nope\n"), None);
        assert_eq!(Report::parse(""), None);
        assert_eq!(Report::parse("what\n"), None);
    }

    #[test]
    fn detached_runs_carry_the_portable_folder() {
        let args = |portable: Option<&Path>| {
            supervise_command(Path::new("/usr/bin/wineo"), portable)
                .get_args()
                .map(|arg| arg.to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(args(None), [SUPERVISE_COMMAND]);
        assert_eq!(
            args(Some(Path::new("/mnt/usb/wineo"))),
            [SUPERVISE_COMMAND, "--portable", "/mnt/usb/wineo"]
        );
    }

    /// What `start` shows for a supervisor that answers with `reply`, after
    /// reading its whole spec.
    fn shown_for(reply: &str) -> Message {
        let root = tempfile::tempdir().unwrap();
        let answer = root.path().join("answer");
        std::fs::write(&answer, reply).unwrap();
        let exe = root.path().join("wineo");
        let script = format!("#!/bin/sh\ncat >/dev/null\ncat '{}'\n", answer.display());
        write_script(&exe, &script);
        match start(&exe, None, &spec()) {
            Err(Error::StartFailed(message)) => message,
            other => panic!("{other:?}"),
        }
    }

    fn pseudo(message: &Message) -> String {
        const CATALOG: &str = "core-supervisor-spec-read = NO SPEC";
        const TAG: &str = "en-x-pseudo";
        let language = wineo_l10n::find(TAG).unwrap();
        wineo_l10n::with_catalog(TAG, CATALOG, || message.worded(language).whole())
    }

    #[test]
    fn a_failed_start_shows_the_supervisors_message() {
        let error = Error::Io {
            context: text!("core-supervisor-spec-read"),
            source: io::Error::other("why\nnot"),
        };
        let line = Report::Failed(Message::of_error(&error)).to_line();
        assert!(line.starts_with("failed-message {"), "{line}");
        assert_eq!(line.matches('\n').count(), 1, "{line}");
        let good = shown_for(&line);
        assert_eq!(good.to_string(), "failed to read the run spec: why not");
        assert_eq!(pseudo(&good), "NO SPEC: why not");

        // From a supervisor that knows more messages than this one.
        let newer = shown_for(&line.replace("spec-read", "later"));
        assert_eq!(newer.to_string(), "failed to read the run spec: why not");
        assert_eq!(pseudo(&newer), "failed to read the run spec: why not");

        let plain = shown_for("failed no wine: here\n");
        assert_eq!(pseudo(&plain), "no wine: here");
    }

    const MANY_VERBS: &str = "WINEO_TEST_MANY_VERBS";

    /// In a process of its own, since it registers core's catalogs, which
    /// other tests here count on being left out.
    #[test]
    fn a_long_list_of_verbs_reaches_the_starter_whole() {
        let name = "supervisor::tests::a_long_list_of_verbs_reaches_the_starter_whole";
        if std::env::var_os(MANY_VERBS).is_none() {
            let output = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", name, "--nocapture"])
                .env(MANY_VERBS, "1")
                .output()
                .unwrap();
            let said = String::from_utf8_lossy(&output.stdout);
            assert!(output.status.success(), "{said}");
            assert!(said.contains("1 passed"), "{said}");
            return;
        }
        wineo_l10n::register(crate::text::CATALOGS);
        let verbs: Vec<String> = (0..200).map(|n| format!("verb{n}")).collect();
        let error = crate::winetricks::failed_verbs("game", &verbs).into();
        let line = Report::Failed(Message::of(&error)).to_line();
        assert!(line.starts_with("failed-message {"), "{line}");
        let shown = shown_for(&line);
        assert_eq!(
            shown.to_string(),
            format!(
                "winetricks failed installing {} for game",
                verbs.join(" and ")
            )
        );
        let pseudo = wineo_l10n::find("en-x-pseudo").unwrap();
        let worded = shown.worded(pseudo).whole();
        assert!(worded.starts_with("[ŵîñéţŕîçķš"), "{worded}");
        assert!(worded.contains(&verbs.join("[ and ]")), "{worded}");
        assert!(worded.len() < 2 * line.len(), "{}", worded.len());
    }

    #[test]
    fn a_report_that_cant_be_read_is_never_shown() {
        const GONE: &str = "the supervisor exited without reporting back (exit status: 0)";
        let line = Report::Failed(Text::plain("SECRET").into()).to_line();
        for reply in [
            "",
            "SECRET\n",
            "failed-message SECRET\n",
            "failed-message {\"SECRET\":1}\n",
            "failed SECRET",
            line.trim_end(),
            &line[..line.len() - 3],
        ] {
            assert_eq!(shown_for(reply).to_string(), GONE, "{reply:?}");
        }
    }

    #[test]
    fn a_report_longer_than_its_cap_is_never_shown() {
        let room = REPORT_MAX_BYTES as usize - "failed \n".len();
        let fits = "x".repeat(room);
        assert_eq!(shown_for(&format!("failed {fits}\n")).to_string(), fits);
        let shown = shown_for(&format!("failed x{fits}\n")).to_string();
        assert!(
            shown.starts_with("the supervisor exited without reporting back ("),
            "{}",
            shown.len()
        );
    }

    #[test]
    fn a_message_that_cant_be_encoded_is_sent_in_english() {
        use std::os::unix::ffi::OsStrExt;
        let path = Path::new(std::ffi::OsStr::from_bytes(b"/a\n\xff"));
        let message = Message::from(text!("core-process-run", program = path));
        assert_eq!(
            Report::Failed(message).to_line(),
            "failed failed to run /a \u{fffd}\n"
        );
    }

    /// The run's details can hold an Epic game's secrets, and the parser
    /// quotes what it can't take.
    #[test]
    fn a_broken_spec_never_shows_what_it_held() {
        let text = toml::to_string(&spec()).unwrap();
        let broken = text.replacen("stop_timeout = 10", "stop_timeout = \"SECRET\"", 1);
        assert_ne!(broken, text);
        let parser = toml::from_str::<Spec>(&broken).unwrap_err();
        assert!(parser.message().contains("SECRET"), "{parser}");
        let error = read_spec(&broken).unwrap_err();
        assert_eq!(error::chain(&error), "invalid run spec");
        assert!(!format!("{error:?}").contains("SECRET"), "{error:?}");
        let line = Report::Failed(Message::of_error(&error)).to_line();
        assert!(!line.contains("SECRET"), "{line}");
    }

    #[test]
    fn spec_round_trips_through_toml() {
        let spec = spec();
        let text = toml::to_string(&spec).unwrap();
        let parsed: Spec = toml::from_str(&text).unwrap();
        assert_eq!(format!("{parsed:?}"), format!("{spec:?}"));
    }

    fn spec() -> Spec {
        Spec {
            claim: Claim {
                name: "app".to_owned(),
                locks: Locks::at(PathBuf::from("/state/wineo/.locks")),
                config: PathBuf::from("/config/wineo/environments/app.toml"),
                builds: Vec::new(),
                folders: Vec::new(),
            },
            runtime_dir: PathBuf::from("/state/wineo/app"),
            stats_log: PathBuf::from("/data/wineo/stats/app.jsonl"),
            stop_timeout: 10,
            log_limit_mb: 50,
            launch: Launch {
                host: Host::Wine {
                    runner: Runner::fake("wine"),
                    prefix: PathBuf::from("/prefixes/app"),
                },
                target: Some("app".to_owned()),
                args: vec![r"C:\Program Files\App\app.exe".to_owned(), "-x".to_owned()],
                cwd: PathBuf::from("/prefixes/app/drive_c"),
                env: BTreeMap::from([("DXVK_HUD".to_owned(), "fps".to_owned())]),
                wrappers: crate::launch::Wrappers {
                    gamescope: Some(PathBuf::from("/usr/bin/gamescope")),
                    gamescope_args: vec!["-f".to_owned(), "--mangoapp".to_owned()],
                    mangohud: None,
                    gamemode: Some(PathBuf::from("/usr/bin/gamemoderun")),
                    env: Some(PathBuf::from("/usr/bin/env")),
                    sh: Some(PathBuf::from("/usr/bin/sh")),
                    wineserver: Some(PathBuf::from("/usr/bin/wineserver")),
                },
                wayland: crate::launch::Wayland::On,
                gameid: Some("umu-hades".to_owned()),
                store: Some("gog".to_owned()),
                epic: crate::epic::launch::Secret::default(),
                build_guards: Vec::new(),
            },
            overrides: Overrides {
                target: None,
                env: BTreeMap::from([("DXVK_HUD".to_owned(), "fps".to_owned())]),
                args: vec!["-x".to_owned()],
            },
            after: None,
            started: None,
        }
    }
}
