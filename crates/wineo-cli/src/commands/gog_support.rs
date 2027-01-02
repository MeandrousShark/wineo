//! What `import gog` and `update` share: the saved GOG login, how update
//! states read, the JSON for them, progress lines, and the question that
//! offers a Windows installer's own setup window.

use std::collections::HashMap;
use std::process::ExitCode;
use std::time::Duration;
use wineo_core::text::Worded;
use wineo_core::text::{Message, Text};

use serde_json::{Value, json};
use wineo_core::gog;
use wineo_core::gog::account::Session;
use wineo_core::gog::api::Secret;
use wineo_core::gog::folder::{FolderError, Journal};
use wineo_core::gog::update::galaxy::GalaxyError;
use wineo_core::gog::update::install::InstallError;
use wineo_core::gog::update::windows::SetupError;
use wineo_core::gog::update::{
    self, DlcState, DlcStatus, GameError, Progress, Reason, Status, UpdateState,
};
use wineo_core::key_store::SystemKeyring;
use wineo_core::paths::Paths;

use crate::language::{self, tr};
use crate::prompt::{self, Canceled, Prompt, Reply};
use crate::style;

/// What `--json` says for a game that needs a GOG login, which stays English.
pub const LOGGED_OUT: &str = "Log in to GOG first: wineo import gog --login.";

/// `LOGGED_OUT` for a person to read.
pub fn logged_out_message() -> String {
    tr!("gog-logged-out")
}

/// How `journal` is finished: a Galaxy first install by installing the game
/// again, since `wineo update` has no way to carry one on; anything else by
/// updating.
pub fn finish_command(journal: &Journal, name: &str) -> String {
    match journal.galaxy_install() {
        Some(gog_id) => format!("wineo import gog --game {gog_id}"),
        None => format!("wineo update {name}"),
    }
}

/// Ends the message of a failure with how to finish the game's unfinished
/// install or update, decided by the journal still being in its folder and
/// not by what failed or which command was running. Failures that are
/// cancellations (`canceled`) say their own, and a message that already
/// names the command is left alone. For an install that `wineo update`
/// can't finish, core's "install it again" is said with the command instead.
pub fn with_finish_hint(
    paths: &Paths,
    error: anyhow::Error,
    name: &str,
    gog_id: Option<u64>,
    canceled: bool,
) -> anyhow::Error {
    if canceled {
        return error;
    }
    let Some(journal) = update::journal_for(paths, name, gog_id) else {
        return error;
    };
    hinted(error, finish_command(&journal, name))
}

/// `error` with the command that finishes what it left, unless it names the
/// command already.
pub(crate) fn hinted(error: anyhow::Error, command: String) -> anyhow::Error {
    if let Some(FolderError::UnfinishedInstall { name, .. }) = error.downcast_ref() {
        return FinishHint {
            failure: Failure::UnfinishedInstall(name.clone()),
            command,
        }
        .into();
    }
    // It says where to finish the install, which is the folder to give.
    if let Some(InstallError::PendingElsewhere { .. }) = error.downcast_ref() {
        return error;
    }
    let message = Message::of(&error);
    // By the English, which holds the command in every language.
    if message.to_string().contains(&command) {
        return error;
    }
    FinishHint {
        failure: Failure::Message(message),
        command,
    }
    .into()
}

/// A failure and the command that finishes what it left. The hint is the
/// terminal's own sentence, so it stays beside core's words, and
/// `language::error` puts them together when they're shown.
#[derive(Debug, Clone)]
pub(crate) struct FinishHint {
    failure: Failure,
    command: String,
}

#[derive(Debug, Clone)]
enum Failure {
    Message(Message),
    /// Of this environment.
    UnfinishedInstall(String),
}

impl FinishHint {
    pub(crate) fn worded(&self) -> Worded {
        let hint = |message: String| {
            tr!(
                "gog-finish-hint",
                message = wineo_l10n::stopped(&message),
                command = self.command.as_str()
            )
        };
        match &self.failure {
            Failure::Message(message) => language::message(message).inside(hint),
            Failure::UnfinishedInstall(name) => {
                hint(tr!("gog-install-unfinished", name = name.as_str())).into()
            }
        }
    }
}

/// In English, like core's errors, for `--json` and the logs.
impl std::fmt::Display for FinishHint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&wineo_l10n::with_language("en-US", || {
            self.worded().whole()
        }))
    }
}

impl std::error::Error for FinishHint {}

/// The keyring item that holds the GOG login. Sessions borrow it, so it has
/// to outlive them.
pub struct Account {
    keyring: SystemKeyring,
}

impl Account {
    pub fn new() -> Self {
        Self {
            keyring: SystemKeyring::gog(),
        }
    }

    pub fn keyring(&self) -> &SystemKeyring {
        &self.keyring
    }

    /// The saved login, ready to use, or None when logged out. Finishing an
    /// interrupted update from saved packages works without one.
    pub fn open(&self, paths: &Paths) -> anyhow::Result<Option<Session<'_>>> {
        let client = gog::client_from_env()?;
        Ok(Session::open(paths, &self.keyring, client)?)
    }

    /// The saved login, ready to use. Logged out is an error that says how
    /// to log in.
    pub fn session(&self, paths: &Paths) -> anyhow::Result<Session<'_>> {
        let client = gog::client_from_env()?;
        Session::open(paths, &self.keyring, client)?
            .ok_or_else(|| anyhow::anyhow!(logged_out_message()))
    }
}

/// Prints `error: MESSAGE` and gives the exit code for a command line that
/// can't do what it was asked, without having changed anything.
pub fn usage_error(message: impl std::fmt::Display + AsRef<str>) -> ExitCode {
    eprintln!(
        "{}",
        style::error_stderr(tr!("error-line", message = message.to_string()))
    );
    ExitCode::from(2)
}

/// Takes text and not anything that prints, since core's messages print as
/// English. Those go through `warn_core`.
pub fn warn(message: impl Into<Worded>) {
    let line = message
        .into()
        .within(|message| tr!("warning-line", message = message));
    eprintln!("{}", style::warning_stderr(line));
}

pub fn warn_core(message: &Message) {
    eprintln!("{}", style::warning_stderr(language::warning_line(message)));
}

/// How a game's update state reads in a table: a pinned game with a newer
/// build waiting says so instead of offering it.
pub fn state_label(status: &Status) -> String {
    match &status.reason {
        Some(Reason::Pinned { .. }) => tr!("update-state-pinned"),
        _ => update_label(status.state),
    }
}

/// How an update state reads in a table.
pub fn update_label(state: UpdateState) -> String {
    match state {
        UpdateState::UpToDate => tr!("update-state-up-to-date"),
        UpdateState::Available => tr!("update-state-available"),
        UpdateState::OnGog => tr!("update-state-on-gog"),
        UpdateState::CantCompare => tr!("update-state-cant-compare"),
    }
}

/// The lines beneath a game for its DLC, when they differ or aren't known.
pub fn dlc_notes(status: &Status) -> Vec<String> {
    status
        .dlc
        .iter()
        .filter(|dlc| dlc.state != DlcState::UpToDate)
        .map(|dlc| {
            let label = dlc.label(&status.title);
            let line = language::as_one(|| {
                let what = match dlc.state {
                    DlcState::Available => tr!(
                        "dlc-version-change",
                        installed = dlc.installed.as_deref().unwrap_or("?"),
                        available = dlc.available.as_deref().unwrap_or("?")
                    ),
                    DlcState::Unknown => tr!("dlc-version-unknown"),
                    DlcState::CantCompare => tr!("update-state-cant-compare"),
                    DlcState::Failed => tr!("dlc-failed"),
                    DlcState::Unavailable => tr!("dlc-unavailable"),
                    DlcState::NotInstalled => tr!("dlc-not-installed"),
                    DlcState::UpToDate => unreachable!("filtered out"),
                };
                // An unnamed DLC's label already starts with "DLC".
                if dlc.label_says_dlc(&status.title) {
                    tr!(
                        "dlc-note-unnamed",
                        label = language::text(&label),
                        state = what
                    )
                } else {
                    tr!("dlc-note", label = language::text(&label), state = what)
                }
            })
            .whole();
            format!("  {line}")
        })
        .collect()
}

pub fn dlc_json(dlc: &[DlcStatus]) -> Vec<Value> {
    dlc.iter()
        .map(|dlc| {
            json!({
                "id": dlc.id.to_string(),
                "title": dlc.title,
                "state": dlc.state.as_str(),
            })
        })
        .collect()
}

pub fn reason_json(reason: &Option<Reason>) -> Value {
    reason
        .as_ref()
        .map_or(Value::Null, |reason| json!(reason.as_str()))
}

/// A game that couldn't be checked, for `errors`. The name is the owning
/// environment, which a state file that can't be read doesn't have.
pub fn error_json(error: &GameError) -> Value {
    json!({
        "name": error.environment,
        "id": error.id.map(|id| id.to_string()),
        "message": error.message,
    })
}

/// Prints one line per stage and a progress line about once a second, the
/// way other downloads do.
pub struct Reporter(update::Reporter);

impl Reporter {
    /// `labels` names each product, by id, the way the review does.
    pub fn new(labels: HashMap<u64, Text>) -> Self {
        Self(update::Reporter::new(labels, Duration::from_secs(1)))
    }

    pub fn show(&mut self, step: &Progress) {
        if let Some(line) = self.0.line(step) {
            eprintln!("{}", language::text(&line));
        }
    }
}

/// The game's label when its Windows installer never started and running
/// it as its own wizard may get further.
pub fn offers_wizard(error: &anyhow::Error) -> Option<Text> {
    match error.downcast_ref::<SetupError>() {
        Some(SetupError::NotStarted {
            label,
            wizard: true,
            ..
        }) => Some(label.clone()),
        _ => None,
    }
}

/// Asks once whether to run an installer that never started as its own
/// setup window. No is false; Esc and Ctrl+C cancel.
pub fn ask_wizard<I: crate::prompt::Input, W: std::io::Write>(
    prompt: &mut Prompt<I, W>,
    label: &Text,
) -> anyhow::Result<bool> {
    // Nothing comes before it to go back to, so Esc cancels.
    prompt.set_first_question(true);
    let question = tr!("gog-run-setup-window", label = language::text(label));
    match prompt.confirm(&question, true)? {
        Reply::Value(answer) => Ok(answer),
        Reply::Back => Err(Canceled.into()),
    }
}

/// Lets a test stop an update at a known point: with
/// `WINEO_TEST_UPDATE_PAUSE=download` or `publish`, the first step of that
/// kind waits for Ctrl+C, and `publish:NAME` only for that environment.
/// Release builds never look at it.
#[cfg(debug_assertions)]
pub fn pause_for_test(environment: &str, step: &Progress, token: &wineo_core::cancel::Token) {
    let wanted = std::env::var("WINEO_TEST_UPDATE_PAUSE").unwrap_or_default();
    let (at, only) = wanted.split_once(':').unwrap_or((wanted.as_str(), ""));
    let here = matches!(
        (at, step),
        ("download", Progress::Download { .. }) | ("publish", Progress::Publish { .. })
    ) && (only.is_empty() || only == environment);
    while here && !token.is_canceled() {
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// What a failed plan says about a private branch it needs a password for,
/// when asking could get the plan through.
pub struct NeedsPassword {
    pub title: String,
    pub branch: String,
    /// How to run the command again with the branch named.
    pub command: String,
}

pub fn needs_password(error: &anyhow::Error) -> Option<NeedsPassword> {
    match error.downcast_ref::<GalaxyError>() {
        Some(GalaxyError::NeedsPassword {
            title,
            branch,
            command,
        }) => Some(NeedsPassword {
            title: title.clone(),
            branch: branch.clone(),
            command: command.clone(),
        }),
        _ => None,
    }
}

/// A password read from standard input for `--password-stdin`: one line,
/// without echo when it comes from a terminal. Spaces around it are part
/// of it.
pub fn password_from_stdin() -> anyhow::Result<Secret> {
    let Some(password) = prompt::password(&format!("{}: ", tr!("gog-password")))?
        .filter(|password| !password.is_empty())
    else {
        anyhow::bail!(tr!("gog-password-stdin-empty"));
    };
    Ok(Secret::new(password))
}

/// What to say when a password is needed and there is no terminal. With
/// `--branch` on the command line only `--password-stdin` is missing;
/// without it, the command that works is named.
fn without_terminal(needed: &NeedsPassword, branch_named: bool) -> String {
    let NeedsPassword {
        branch, command, ..
    } = needed;
    if branch_named {
        tr!("gog-branch-private-flag", branch = branch.as_str())
    } else {
        tr!(
            "gog-branch-private-command",
            branch = branch.as_str(),
            command = command.as_str()
        )
    }
}

/// Asks for a private branch's password at a terminal, without echo.
/// Without one it says how to give it: `branch_named` is whether `--branch`
/// is on the command line, which `--password-stdin` needs.
pub fn ask_password(needed: &NeedsPassword, branch_named: bool) -> anyhow::Result<Secret> {
    let NeedsPassword { title, branch, .. } = needed;
    if !prompt::interactive() {
        anyhow::bail!("{}", without_terminal(needed, branch_named));
    }
    let Some(password) = prompt::password(&format!(
        "{}: ",
        tr!(
            "gog-branch-password",
            branch = branch.as_str(),
            title = title.as_str()
        )
    ))?
    .filter(|password| !password.is_empty()) else {
        anyhow::bail!(tr!("gog-password-empty"));
    };
    Ok(Secret::new(password))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use wineo_core::gog::folder::{Platform, Track};

    use super::*;

    #[test]
    fn the_no_terminal_message_names_a_command_that_works() {
        let needed = |command: &str| NeedsPassword {
            title: "Game".to_owned(),
            branch: "Legacy (64-bit)".to_owned(),
            command: command.to_owned(),
        };
        assert_eq!(
            without_terminal(
                &needed("wineo update game --branch 'Legacy (64-bit)'"),
                true
            ),
            "Branch Legacy (64-bit) is private. Give its password with --password-stdin."
        );
        assert_eq!(
            without_terminal(
                &needed("wineo update game --branch 'Legacy (64-bit)'"),
                false
            ),
            "Branch Legacy (64-bit) is private. Give its password with: wineo update game --branch 'Legacy (64-bit)' --password-stdin"
        );
        assert_eq!(
            without_terminal(&needed("wineo import gog --game 7 --branch beta"), false),
            "Branch Legacy (64-bit) is private. Give its password with: wineo import gog --game 7 --branch beta --password-stdin"
        );
    }

    #[test]
    fn a_command_is_added_to_a_failure_once_in_any_language() {
        let command = "wineo update rimworld";
        let told = |error: anyhow::Error| {
            let error = hinted(error, command.to_owned());
            language::error(&error).whole()
        };
        // One of core's sentences that another language words its own way.
        let missing = || wineo_core::Error::ExeNotFound("game.exe".to_owned());
        let plain = missing().to_string();
        for tag in ["en-US", "en-x-pseudo"] {
            wineo_l10n::with_language(tag, || {
                let shown = told(missing().into());
                assert_eq!(shown.matches(command).count(), 1, "{tag}: {shown}");
                assert_eq!(shown.contains(&plain), tag == "en-US", "{tag}: {shown}");
                // The command is inside a message of core's own here.
                let already = anyhow::anyhow!("It stopped. Run: {command}");
                assert_eq!(told(already), format!("It stopped. Run: {command}"));
                // Known by its type, since the hint takes the place of its
                // own advice.
                let unfinished = FolderError::UnfinishedInstall {
                    name: "rimworld".to_owned(),
                    gog_id: 7,
                };
                let advice = unfinished.to_string();
                let shown = told(anyhow::Error::from(unfinished).context("updating"));
                assert_eq!(shown.matches(command).count(), 1, "{tag}: {shown}");
                assert!(!shown.contains(&advice), "{tag}: {shown}");
            });
        }
        assert_eq!(
            told(missing().into()),
            format!("{plain}. Finish it with: {command}")
        );
    }

    fn dlc(id: u64, title: Option<&str>, name: Option<&str>) -> DlcStatus {
        DlcStatus {
            id,
            title: title.map(str::to_owned),
            name: name.map(str::to_owned),
            installed: None,
            available: None,
            state: DlcState::Unknown,
        }
    }

    fn status(dlc: Vec<DlcStatus>) -> Status {
        Status {
            environment: "rimworld".to_owned(),
            gog_id: 1,
            title: "RimWorld".to_owned(),
            folder: PathBuf::from("/games/rimworld"),
            platform: Platform::Linux,
            track: Track::Installer,
            language: "en".to_owned(),
            installed: None,
            available: None,
            installed_name: None,
            available_name: None,
            branch: None,
            pinned: None,
            pinned_name: None,
            state: UpdateState::UpToDate,
            applicable: false,
            reason: None,
            unfinished: false,
            galaxy_install: false,
            warnings: Vec::new(),
            dlc,
        }
    }

    #[test]
    fn dlc_notes_name_each_dlc_with_its_id() {
        let status = status(vec![
            dlc(1233017772, Some("Royalty"), Some("RimWorld - Royalty")),
            dlc(1827857764, None, Some("RimWorld - Ideology")),
            dlc(1865538500, None, None),
        ]);
        assert_eq!(
            dlc_notes(&status),
            [
                "  DLC Royalty (1233017772): version unknown",
                "  DLC Ideology (1827857764): version unknown",
                "  DLC (1865538500): version unknown",
            ]
        );
    }

    #[test]
    fn a_dlc_update_is_laid_out_by_the_language() {
        let mut royalty = dlc(1, Some("Royalty"), None);
        royalty.state = DlcState::Available;
        royalty.installed = Some("1.0".to_owned());
        royalty.available = Some("1.1".to_owned());
        let mut unknown = royalty.clone();
        unknown.installed = None;
        let status = status(vec![royalty, unknown]);
        assert_eq!(
            dlc_notes(&status),
            [
                "  DLC Royalty (1): 1.0 -> 1.1",
                "  DLC Royalty (1): ? -> 1.1",
            ]
        );
        // Brackets of its own, so the arrow is a message's too.
        let own = wineo_l10n::with_language("en-x-pseudo", || dlc_notes(&status));
        assert!(own[0].contains("[1.0 -> 1.1"), "{own:?}");
    }

    /// A label of core's that the test language has no words for.
    #[test]
    fn a_games_label_goes_into_a_sentence_in_one_language() {
        use crate::language::testing_tests::assert_all_english;
        use crate::prompt::Script;
        let label = wineo_core::text::listed(&["Disco".to_owned(), "Elysium".to_owned()]);
        assert_all_english(|| {
            let mut prompt = Prompt::new(Script::new(&["n"]), Vec::new());
            ask_wizard(&mut prompt, &label).unwrap();
            let output = String::from_utf8_lossy(prompt.output()).into_owned();
            // The keys after the question are the language's own.
            let end = output.find('?').expect("a question");
            output[..end].rsplit('\n').next().unwrap().to_owned()
        });
        let status = Status {
            environment: "game".to_owned(),
            gog_id: 1,
            title: "Game".to_owned(),
            folder: "/games/game".into(),
            platform: gog::folder::Platform::Windows,
            track: gog::folder::Track::Installer,
            language: "en-US".to_owned(),
            installed: None,
            available: None,
            installed_name: None,
            available_name: None,
            branch: None,
            pinned: None,
            pinned_name: None,
            state: UpdateState::UpToDate,
            applicable: false,
            reason: None,
            unfinished: false,
            galaxy_install: false,
            warnings: Vec::new(),
            dlc: vec![DlcStatus {
                id: 5,
                title: None,
                name: None,
                installed: None,
                available: None,
                state: DlcState::Unknown,
            }],
        };
        assert_all_english(|| dlc_notes(&status));
    }
}
