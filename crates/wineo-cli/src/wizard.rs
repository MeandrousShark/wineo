//! Guided `wineo new`. Every question comes before anything is written, and
//! nothing is created until the review is accepted. Creating then runs the
//! installer and carries on into the same target picker `setup` uses.

use std::fs;
use std::io::{self, Write};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use wineo_core::cancel::Token;
use wineo_core::capabilities::{Capabilities, Feature};
use wineo_core::config::{Arch, ArtFetch, GlobalConfig};
use wineo_core::create::{self, AfterInstall, CreateEvent, CreateRequest, Stepped};
use wineo_core::environment::{Environment, EnvironmentIdentity};
use wineo_core::error::Error;
use wineo_core::install::{self, Wanted};
use wineo_core::installer::{Outcome, Output};
use wineo_core::launch::Launch;
use wineo_core::paths::Paths;
use wineo_core::prefix;
use wineo_core::programs::{Program, Source};
use wineo_core::runner::{Family, Runner};
use wineo_core::runners::{CandidateKind, Runners};
use wineo_core::runtime::Runtime;
use wineo_core::steamgriddb::Key;
use wineo_core::supervisor::Watched;
use wineo_core::targets::Batch;
use wineo_core::templates::{NEWEST_PROTON, Template, Templates};
use wineo_core::winpath;

use crate::cancel;
use crate::commands::art::{Access, AutoFetch, KeyCheck, Pick, Picked};
use crate::commands::setup::{self, Ran};
use crate::commands::transfer::Cancellation;
use crate::commands::{components, desktop, external_runners};
use crate::language::{self, tr};
use crate::picker::{self, Place};
use crate::prompt::{self, Canceled, Input, Prompt, Reply, numbered};

/// The tag that makes a template a game's, which is what the one-time runner
/// question goes with.
const GAME_TAG: &str = "game";

/// What the command line already said, which the questions start from.
#[derive(Debug, Default, Clone)]
pub struct Prefill {
    pub name: Option<String>,
    pub dir: Option<String>,
    pub runner: Option<String>,
    pub template: Option<String>,
    pub arch: Option<Arch>,
    pub install_exe: Option<String>,
    /// `--native`, which skips the kind question and picks the native branch.
    pub native: bool,
    /// `--exe`, which prefills the native branch's exe question, or the Wine
    /// "already installed" path, picked as the way to add the game.
    pub exe: Option<String>,
}

impl Prefill {
    /// Whether any flag was given at all.
    fn flagged(&self) -> bool {
        self.name.is_some() || self.native || self.exe.is_some() || self.wine_only()
    }

    /// Whether a flag only a Wine environment has was given, which answers
    /// the kind question.
    fn wine_only(&self) -> bool {
        self.dir.is_some()
            || self.runner.is_some()
            || self.template.is_some()
            || self.arch.is_some()
            || self.install_exe.is_some()
    }
}

/// How the new environment gets its program.
#[derive(Debug, Clone, PartialEq, Eq)]
enum How {
    Installer(String),
    /// Already on disk, as a target's `exe` would hold it.
    Existing(String),
    Nothing,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Kind,
    /// A native environment's executable.
    Exe,
    Template,
    Name,
    Location,
    Settings,
    How,
    Art,
    Review,
}

/// The answers so far. Each question starts from what is here.
struct Answers {
    /// A native environment, which skips everything about a prefix.
    native: bool,
    /// A native environment's executable, as its target's `exe` holds it.
    exe: Option<String>,
    template: Option<(String, Template)>,
    name: Option<String>,
    dir: Option<String>,
    runner: Option<String>,
    arch: Option<Arch>,
    /// Whether `arch` came from a flag or the template, which an existing
    /// prefix may not quietly override.
    arch_asked: bool,
    how: Option<How>,
    /// The search term, or None for no art.
    art: Option<String>,
    /// Whether the art question was answered, so going back to it starts
    /// from that answer.
    art_asked: bool,
}

/// What guided creation came to, for the exit code and the last words.
pub struct Guided {
    /// The environment once it is registered, so a cancel after that point
    /// says it was kept.
    pub registered: Option<String>,
}

pub fn run<I: Input, W: Write>(
    paths: &Paths,
    loaded: &GlobalConfig,
    prefill: &Prefill,
    prompt: &mut Prompt<I, W>,
    guided: &mut Guided,
    access: &Access,
) -> anyhow::Result<ExitCode> {
    // Replaces `loaded` once the one-time runner question is answered, so the
    // runner choice that follows sees the answer.
    let mut reloaded: Option<GlobalConfig> = None;
    let templates = Templates::new(paths);
    let template = match &prefill.template {
        Some(name) => Some((name.clone(), templates.resolve(name)?)),
        None => None,
    };
    let mut answers = Answers {
        native: prefill.native,
        exe: prefill.exe.clone(),
        arch_asked: prefill.arch.is_some()
            || template.as_ref().is_some_and(|(_, t)| t.arch.is_some()),
        arch: prefill.arch,
        template,
        name: prefill.name.clone(),
        dir: prefill.dir.clone(),
        runner: prefill.runner.clone(),
        how: prefill
            .install_exe
            .clone()
            .map(How::Installer)
            .or_else(|| prefill.exe.clone().map(How::Existing)),
        art: None,
        art_asked: false,
    };
    // Looked up once, so going back and forth never raises a keyring prompt
    // again. The key itself is read when the art is fetched.
    let mut has_key: Option<bool> = None;
    // A template from the command line isn't asked about, but going back
    // still reaches the question.
    let mut step = if prefill.native || prefill.template.is_some() {
        Step::Name
    } else if prefill.wine_only() {
        Step::Template
    } else {
        Step::Kind
    };
    let first_step = step;
    // Only a kind question that was asked can be gone back to.
    let kind_asked = step == Step::Kind;
    let chosen = loop {
        prompt.set_first_question(step == first_step);
        let global = reloaded.as_ref().unwrap_or(loaded);
        match step {
            Step::Kind => {
                answers.native = ask_kind(prompt)?;
                step = if answers.native || prefill.template.is_some() {
                    Step::Name
                } else {
                    Step::Template
                };
            }
            Step::Exe => {
                let name = answers.name.clone().expect("named before this");
                match ask_exe(prompt, paths, global, &name, answers.exe.as_deref())? {
                    Reply::Value(exe) => {
                        answers.exe = Some(exe);
                        step = Step::Art;
                    }
                    Reply::Back => step = Step::Name,
                }
            }
            Step::Template => {
                let current = answers.template.as_ref().map(|(name, _)| name.as_str());
                let Reply::Value(template) = ask_template(prompt, &templates, current, kind_asked)?
                else {
                    step = Step::Kind;
                    continue;
                };
                // Any flag marks a scripted run, which never asks.
                if template
                    .as_ref()
                    .is_some_and(|(_, t)| t.tags.iter().any(|tag| tag == GAME_TAG))
                    && !prefill.flagged()
                    && external_runners::due(paths, global)
                {
                    match external_runners::offer(prompt, paths)? {
                        Reply::Value(_) => reloaded = Some(GlobalConfig::load(paths)?),
                        Reply::Back => continue,
                    }
                }
                answers.arch_asked = prefill.arch.is_some()
                    || template.as_ref().is_some_and(|(_, t)| t.arch.is_some());
                answers.template = template;
                step = Step::Name;
            }
            Step::Name => match ask_name(prompt, paths, answers.name.as_deref(), answers.native)? {
                Reply::Value(Name::New(name)) => {
                    answers.name = Some(name);
                    step = if answers.native {
                        Step::Exe
                    } else {
                        Step::Location
                    };
                }
                Reply::Value(Name::Existing(name)) => {
                    guided.registered = Some(name.clone());
                    return setup::setup(paths, global, &name, prompt);
                }
                Reply::Back if answers.native || prefill.template.is_some() => {
                    step = if prefill.wine_only() {
                        Step::Template
                    } else {
                        Step::Kind
                    };
                }
                Reply::Back => step = Step::Template,
            },
            Step::Location => {
                let name = answers.name.clone().expect("named before this");
                match ask_location(prompt, paths, global, &name, answers.dir.as_deref())? {
                    Reply::Value(dir) => {
                        answers.dir = Some(dir);
                        step = Step::Settings;
                    }
                    Reply::Back => step = Step::Name,
                }
            }
            Step::Settings => match settings(prompt, paths, global, &mut answers)? {
                Reply::Value(()) => step = Step::How,
                // Always back to the template, which decides the rest.
                Reply::Back => step = Step::Template,
            },
            Step::How => match ask_how(prompt, paths, &answers)? {
                Reply::Value(how) => {
                    answers.how = Some(how);
                    step = Step::Art;
                }
                Reply::Back => step = Step::Settings,
            },
            Step::Art => {
                if global.art.fetch.kinds().is_empty() {
                    step = Step::Review;
                    continue;
                }
                let found = match has_key {
                    Some(found) => found,
                    None => {
                        let check = (access.key_saved)();
                        if let Some(line) = check.skip_line() {
                            prompt.say(line)?;
                        }
                        *has_key.insert(matches!(check, KeyCheck::Found(_)))
                    }
                };
                if !found {
                    step = Step::Review;
                    continue;
                }
                let name = answers.name.as_deref().expect("named before this");
                match ask_art(prompt, name, &answers)? {
                    Reply::Value(term) => {
                        answers.art = term;
                        answers.art_asked = true;
                        step = Step::Review;
                    }
                    Reply::Back if answers.native => step = Step::Exe,
                    Reply::Back => step = Step::How,
                }
            }
            Step::Review if answers.native => match review_native(prompt, &answers)? {
                Reply::Value(()) => break None,
                Reply::Back if has_key == Some(true) => step = Step::Art,
                Reply::Back => step = Step::Exe,
            },
            Step::Review => match review(prompt, paths, global, &answers)? {
                Reply::Value(chosen) => break Some(chosen),
                Reply::Back if has_key == Some(true) => step = Step::Art,
                Reply::Back => step = Step::How,
            },
        }
    };

    let global = reloaded.as_ref().unwrap_or(loaded);
    let art = answers.art.clone();
    let Some((runner, arch, dir)) = chosen else {
        let name = answers.name.expect("named before the review");
        let exe = answers.exe.expect("chosen before the review");
        return create_native(paths, global, prompt, guided, access, &name, exe, art);
    };

    let name = answers.name.clone().expect("named before the review");
    let how = answers.how.clone().expect("chosen before the review");
    let template = answers
        .template
        .map(|(_, template)| template.for_runner(&runner).0);
    create(
        paths,
        prompt,
        guided,
        access,
        Creating {
            name,
            dir,
            runner,
            arch,
            template,
            how,
            art,
            kinds: global.art.fetch,
        },
    )
}

/// Whether to fetch art, and the search for it. None is no art.
fn ask_art<I: Input, W: Write>(
    prompt: &mut Prompt<I, W>,
    name: &str,
    answers: &Answers,
) -> anyhow::Result<Reply<Option<String>>> {
    let choices = numbered([(tr!("wizard-art-yes"), true), (tr!("wizard-art-no"), false)]);
    loop {
        let default = if answers.art_asked && answers.art.is_none() {
            "2"
        } else {
            "1"
        };
        match prompt.choose(
            &tr!("wizard-art-question"),
            &tr!("wizard-art-label"),
            &choices,
            Some(default),
            true,
        )? {
            Reply::Back => return Ok(Reply::Back),
            Reply::Value(false) => return Ok(Reply::Value(None)),
            Reply::Value(true) => {}
        }
        let current = answers.art.as_deref().unwrap_or(name);
        let reply = prompt.text(&tr!("wizard-art-search"), Some(current), |answer| {
            if answer.is_empty() {
                Err(tr!("wizard-art-enter-term"))
            } else {
                Ok(answer.to_owned())
            }
        })?;
        if let Reply::Value(term) = reply {
            return Ok(Reply::Value(Some(term)));
        }
    }
}

enum Name {
    New(String),
    /// Already registered, and to be set up instead.
    Existing(String),
}

fn ask_template<I: Input, W: Write>(
    prompt: &mut Prompt<I, W>,
    templates: &Templates,
    current: Option<&str>,
    back: bool,
) -> anyhow::Result<Reply<Option<(String, Template)>>> {
    let mut entries = vec![(tr!("wizard-template-none"), None)];
    let mut broken = Vec::new();
    for listed in templates.list()? {
        match templates.resolve(&listed.name) {
            Ok(template) => entries.push((
                format!("{}  ({})", listed.name, describe_template(&template)),
                Some((listed.name.clone(), template)),
            )),
            Err(err) => broken.push((listed.name, err)),
        }
    }
    let default = current
        .and_then(|current| {
            entries
                .iter()
                .position(|(_, entry)| entry.as_ref().is_some_and(|(name, _)| name == current))
        })
        .map_or(1, |index| index + 1)
        .to_string();
    let mut heading = tr!("wizard-template-question");
    for (name, err) in broken {
        heading.push('\n');
        heading.push_str(&tr!(
            "wizard-template-broken",
            note = format!("{name}: {}", language::top(&err).whole())
        ));
    }
    prompt.choose(
        &heading,
        &tr!("wizard-template-label"),
        &numbered(entries),
        Some(&default),
        back,
    )
}

/// A template line for a card, with what was left out for the runner.
fn shown_template(template: Option<&(String, Template)>, runner: Option<&Runner>) -> String {
    let Some((name, template)) = template else {
        return tr!("wizard-none");
    };
    // The runner has its own line on a card.
    let template = &Template {
        runner: None,
        ..template.clone()
    };
    match runner.map(|runner| (runner, template.for_runner(runner))) {
        Some((runner, (fitted, true))) if runner.is_crossover() => tr!(
            "wizard-template-row-crossover",
            name = name.as_str(),
            sets = describe_template(&fitted)
        ),
        Some((_, (fitted, true))) => tr!(
            "wizard-template-row-proton",
            name = name.as_str(),
            sets = describe_template(&fitted)
        ),
        _ => format!("{name} ({})", describe_template(template)),
    }
}

/// What a template sets, as a short list.
fn describe_template(template: &Template) -> String {
    let mut parts = Vec::new();
    match template.runner.as_deref() {
        Some(NEWEST_PROTON) => parts.push(tr!("wizard-sets-newest-proton")),
        Some(runner) => parts.push(tr!("wizard-sets-runner", runner = runner)),
        None => {}
    }
    if let Some(arch) = template.arch {
        parts.push(arch.to_string());
    }
    if let Some(dxvk) = &template.dxvk {
        parts.push(format!("DXVK {dxvk}"));
    }
    if let Some(vkd3d) = &template.vkd3d {
        parts.push(format!("vkd3d-proton {vkd3d}"));
    }
    let gamescope = template
        .gamescope
        .as_ref()
        .map(|gamescope| gamescope.on().is_some());
    for (tool, setting) in [
        ("gamemode", template.gamemode),
        ("mangohud", template.mangohud),
        ("wayland", template.wayland),
        ("gamescope", gamescope),
    ] {
        match setting {
            Some(true) => parts.push(tr!("wizard-sets-on", tool = tool)),
            Some(false) => parts.push(tr!("wizard-sets-off", tool = tool)),
            None => {}
        }
    }
    if let Some(hooks) = template.hooks.as_ref().and_then(|hooks| hooks.on()) {
        match (
            hooks.before.is_some(),
            hooks.started.is_some(),
            hooks.after.is_some(),
        ) {
            (false, false, false) => {}
            (true, false, false) => parts.push(tr!("wizard-sets-before-hook")),
            (false, false, true) => parts.push(tr!("wizard-sets-after-hook")),
            (true, false, true) => parts.push(tr!("wizard-sets-both-hooks")),
            (false, true, false) => parts.push(tr!("wizard-sets-started-hook")),
            (true, true, false) => parts.push(tr!("wizard-sets-before-started-hooks")),
            (false, true, true) => parts.push(tr!("wizard-sets-started-after-hooks")),
            (true, true, true) => parts.push(tr!("wizard-sets-all-hooks")),
        }
    }
    if let Some(gameid) = &template.gameid {
        parts.push(tr!("wizard-sets-gameid", gameid = gameid.as_str()));
    }
    if let Some(store) = &template.store {
        parts.push(tr!("wizard-sets-store", store = store.to_string()));
    }
    if !template.env.is_empty() {
        parts.push(tr!("wizard-sets-env", count = template.env.len()));
    }
    if parts.is_empty() {
        tr!("wizard-sets-nothing")
    } else {
        language::list(&parts)
    }
}

/// Wine or native. Asked first, since it decides every question after it.
fn ask_kind<I: Input, W: Write>(prompt: &mut Prompt<I, W>) -> anyhow::Result<bool> {
    let choices = if Capabilities::current().is_macos() {
        numbered([
            (tr!("wizard-kind-crossover"), false),
            (tr!("wizard-kind-native-mac"), true),
        ])
    } else {
        numbered([
            (tr!("wizard-kind-wine"), false),
            (tr!("wizard-kind-native"), true),
        ])
    };
    let (heading, enter) = (tr!("wizard-kind-question"), tr!("wizard-kind-enter"));
    match prompt.review(&heading, None, &enter, &choices, false)? {
        Reply::Value(native) => Ok(native.unwrap_or(false)),
        Reply::Back => unreachable!("the first question has nowhere to go back to"),
    }
}

/// A native environment's executable, checked the way a launch resolves it.
fn ask_exe<I: Input, W: Write>(
    prompt: &mut Prompt<I, W>,
    paths: &Paths,
    global: &GlobalConfig,
    name: &str,
    current: Option<&str>,
) -> anyhow::Result<Reply<String>> {
    prompt.text(&tr!("picker-exe-native"), current, |answer| {
        picker::native_exe(paths, name, &global.env, answer)
    })
}

fn ask_name<I: Input, W: Write>(
    prompt: &mut Prompt<I, W>,
    paths: &Paths,
    default: Option<&str>,
    native: bool,
) -> anyhow::Result<Reply<Name>> {
    prompt.say(if native {
        tr!("wizard-name-native")
    } else {
        tr!("wizard-name-wine")
    })?;
    loop {
        let reply =
            prompt.text(
                &tr!("wizard-name-label"),
                default,
                |answer| match picker::name_problem(answer) {
                    Some(problem) => Err(problem),
                    None => Ok(answer.to_owned()),
                },
            )?;
        let Reply::Value(name) = reply else {
            return Ok(Reply::Back);
        };
        if !paths.environment_config(&name).exists() {
            return Ok(Reply::Value(Name::New(name)));
        }
        let heading = tr!("wizard-name-exists", name = name.as_str());
        let choices = numbered([
            (tr!("wizard-name-set-up", name = name.as_str()), true),
            (tr!("wizard-name-another"), false),
        ]);
        let label = prompt::choice_label();
        if prompt.choose(&heading, &label, &choices, Some("1"), true)? == Reply::Value(true) {
            return Ok(Reply::Value(Name::Existing(name)));
        }
    }
}

fn ask_location<I: Input, W: Write>(
    prompt: &mut Prompt<I, W>,
    paths: &Paths,
    global: &GlobalConfig,
    name: &str,
    default: Option<&str>,
) -> anyhow::Result<Reply<String>> {
    let suggested = match default {
        Some(default) => default.to_owned(),
        None => {
            let dir = global.prefix_root(paths)?.join(name);
            paths
                .contract(&dir)
                .unwrap_or_else(|_| dir.display().to_string())
        }
    };
    let reply = prompt.text(&tr!("wizard-location-label"), Some(&suggested), |answer| {
        let answer = &picker::clean_path(answer);
        let dir = paths
            .absolute(answer)
            .map_err(|err| language::top(&err).whole())?;
        paths
            .check_prefix(&dir)
            .map_err(|err| language::top(&err).whole())?;
        match fs::read_dir(&dir).map(|mut entries| entries.next().is_some()) {
            Ok(true) if !prefix::holds_prefix(&dir) => Err(tr!("wizard-location-not-empty")),
            Ok(_) => Ok(answer.to_owned()),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(answer.to_owned()),
            Err(err) => Err(language::top(&err).within(|error| {
                tr!(
                    "wizard-location-unusable",
                    path = answer.as_str(),
                    error = error
                )
            })),
        }
    })?;
    // A bottle is never adopted, so the settings say why instead.
    if let Reply::Value(dir) = &reply
        && let Ok(absolute) = paths.absolute(dir)
        && prefix::holds_prefix(&absolute)
        && !wineo_core::crossover::bottle::is_bottle(&absolute)
    {
        prompt.say(tr!("wizard-location-existing"))?;
    }
    Ok(reply)
}

/// The runner and architecture, shown with where each came from, accepted
/// as they are or changed. Anything that can't work together is explained
/// instead of offered.
fn settings<I: Input, W: Write>(
    prompt: &mut Prompt<I, W>,
    paths: &Paths,
    global: &GlobalConfig,
    answers: &mut Answers,
) -> anyhow::Result<Reply<()>> {
    let runners = Runners::new(paths, global)?;
    let name = answers.name.clone().expect("named before this");
    let dir = paths.absolute(answers.dir.as_deref().expect("placed before this"))?;
    // Asked at most once per component, so declining doesn't ask again every
    // time the loop redraws with the same missing build.
    let mut offered_download = Vec::new();
    loop {
        let template = answers.template.as_ref().map(|(_, template)| template);
        let from_template = match template {
            Some(template) => template.runner_name(&runners, &global.defaults.runner)?,
            None => None,
        };
        let runner_name = answers
            .runner
            .clone()
            .or(from_template)
            .unwrap_or_else(|| global.defaults.runner.clone());
        let arch = answers
            .arch
            .or_else(|| template.and_then(|template| template.arch))
            .unwrap_or(global.defaults.arch);
        let runner = runners.resolve(&runner_name);

        if let Ok(runner) = &runner
            && let Some(template) = template
            && let Err(error) = install::check_available(
                paths,
                global,
                &name,
                runner,
                &template_wanted(runner, template),
            )
            && let Some(component) = components::missing_build_component(&error)
            && !offered_download.contains(&component)
        {
            offered_download.push(component);
            let version = components::missing_build_version(&error);
            let question = match version {
                Some(name) => tr!(
                    "wizard-download-exact",
                    component = component.label(),
                    build = name
                ),
                None => tr!("wizard-download-latest", component = component.label()),
            };
            if components::offer_download(prompt, paths, global, component, version, &question)? {
                continue;
            }
        }

        let problem = match &runner {
            Err(err) => Some(
                language::top(err).within(|error| tr!("wizard-runner-unusable", error = error)),
            ),
            Ok(runner) => combination_problem(paths, global, &name, &dir, runner, arch, answers),
        };

        let mut heading = tr!("wizard-settings-title", name = name.as_str());
        let shown_runner = match &runner {
            Ok(runner) => runner_row(paths, runner),
            Err(_) => tr!("wizard-runner-not-usable", runner = runner_name.as_str()),
        };
        let adopted = runner
            .as_ref()
            .ok()
            .and_then(|runner| adopted_arch(runner, &dir));
        let shown_arch = match (&runner, adopted) {
            (Ok(runner), _) if runner.is_proton() => tr!("wizard-arch-proton"),
            (_, Some(adopted)) => tr!("wizard-arch-adopted", arch = adopted.to_string()),
            _ => arch.to_string(),
        };
        let shown_template = shown_template(answers.template.as_ref(), runner.as_ref().ok());
        heading.push('\n');
        heading.push_str(&card_rows(&[
            (tr!("wizard-field-runner"), shown_runner),
            (tr!("wizard-field-arch"), shown_arch),
            (tr!("wizard-field-template"), shown_template),
        ]));
        if let Some(problem) = &problem {
            heading.push('\n');
            heading.push_str(problem);
        }

        #[derive(Clone, Copy)]
        enum Change {
            Accept,
            Runner,
            Download,
            Arch,
        }
        let mut entries = Vec::new();
        if problem.is_none() {
            entries.push((tr!("wizard-settings-accept"), Change::Accept));
        }
        entries.push((tr!("wizard-settings-runner"), Change::Runner));
        // CrossOver has only win64 bottles, so there's nothing to pick.
        let crossover = runner.as_ref().is_ok_and(Runner::is_crossover);
        if adopted.is_none() && !crossover {
            entries.push((tr!("wizard-settings-arch"), Change::Arch));
        }
        if Capabilities::current().has(Feature::RunnerDownloads) {
            entries.push((tr!("wizard-settings-download"), Change::Download));
        }
        let label = prompt::choice_label();
        match prompt.choose(&heading, &label, &numbered(entries), Some("1"), true)? {
            Reply::Back => return Ok(Reply::Back),
            Reply::Value(Change::Accept) => {
                answers.runner = Some(runner_name);
                answers.arch = Some(arch);
                return Ok(Reply::Value(()));
            }
            Reply::Value(Change::Runner) => {
                if let Reply::Value(chosen) = pick_runner(prompt, &runners, &runner_name)? {
                    answers.runner = Some(chosen);
                }
            }
            Reply::Value(Change::Download) => {
                let _ = crate::commands::download::choose_and_install(
                    paths,
                    global,
                    prompt,
                    &crate::commands::download::PROVIDERS,
                    false,
                )?;
            }
            Reply::Value(Change::Arch) => {
                let choices = numbered([
                    ("win64".to_owned(), Arch::Win64),
                    ("win32".to_owned(), Arch::Win32),
                ]);
                let default = if arch == Arch::Win32 { "2" } else { "1" };
                let (heading, label) = (tr!("wizard-arch-question"), tr!("wizard-arch-label"));
                if let Reply::Value(chosen) =
                    prompt.choose(&heading, &label, &choices, Some(default), true)?
                {
                    answers.arch = Some(chosen);
                    answers.arch_asked = true;
                }
            }
        }
    }
}

/// Why this runner can't be used with the rest of the answers, if it can't.
fn combination_problem(
    paths: &Paths,
    global: &GlobalConfig,
    name: &str,
    dir: &Path,
    runner: &Runner,
    arch: Arch,
    answers: &Answers,
) -> Option<String> {
    if answers.arch_asked
        && matches!(
            create::check_arch(runner, Some(arch)),
            Err(Error::ProtonWin32(_))
        )
    {
        return Some(tr!("wizard-proton-win64"));
    }
    // A bottle is always made new, in a folder that isn't there yet, and is
    // always win64. Only an arch asked for in this run counts, as for
    // Proton, so a shared win32 default doesn't block it.
    if runner.is_crossover() {
        if answers.arch_asked
            && let Err(err) = create::check_arch(runner, Some(arch))
        {
            return Some(language::top(&err).whole());
        }
        if let Err(err) = prefix::check_new(runner, dir) {
            return Some(language::top(&err).whole());
        }
    }
    // The layout decides which kind of runner an existing prefix is for.
    let wine_prefix = runner.wine_prefix(dir);
    let occupied = fs::read_dir(dir).is_ok_and(|mut entries| entries.next().is_some());
    let runner_is_proton = runner.is_proton();
    if occupied && !prefix::is_prefix(&wine_prefix) {
        let (dir, runner) = (dir.display().to_string(), runner.name());
        return Some(if runner_is_proton {
            tr!("wizard-holds-wine-prefix", dir = dir, runner = runner)
        } else {
            tr!("wizard-holds-proton-prefix", dir = dir, runner = runner)
        });
    }
    if answers.arch_asked
        && let Some(adopted) = adopted_arch(runner, dir)
        && adopted != arch
        && !runner.is_proton()
    {
        return Some(tr!("wizard-prefix-is", arch = adopted.to_string()));
    }
    if let Some((template_name, template)) = &answers.template {
        let wanted = template_wanted(runner, template);
        if let Err(err) = install::check_available(paths, global, name, runner, &wanted) {
            return Some(language::top(&err).within(|error| {
                tr!(
                    "wizard-template-unusable",
                    template = template_name.as_str(),
                    error = error
                )
            }));
        }
    }
    None
}

/// The DXVK/vkd3d-proton a template asks for once fitted to `runner`, ready
/// to check or offer to download.
fn template_wanted(runner: &Runner, template: &Template) -> Wanted {
    let (fitted, _) = template.for_runner(runner);
    Wanted {
        dxvk: fitted.dxvk,
        vkd3d: fitted.vkd3d,
    }
}

fn adopted_arch(runner: &Runner, dir: &Path) -> Option<Arch> {
    let wine_prefix = runner.wine_prefix(dir);
    if !prefix::is_prefix(&wine_prefix) {
        return None;
    }
    prefix::detect_arch(&wine_prefix).ok().flatten()
}

/// A runner line for a card, with the launcher folded into its parenthesis
/// when the build isn't wineo's own.
fn runner_row(paths: &Paths, runner: &Runner) -> String {
    let launcher = match runner.owner(paths) {
        wineo_core::external_runners::Source::Wineo => None,
        launcher => Some(launcher.to_string()),
    };
    describe_runner_from(runner, launcher)
}

fn describe_runner(runner: &Runner) -> String {
    describe_runner_from(runner, None)
}

fn describe_runner_from(runner: &Runner, launcher: Option<String>) -> String {
    let mut text = if runner.selection() != runner.name() {
        format!("{} -> {}", runner.selection(), runner.name())
    } else {
        runner.name().to_owned()
    };
    let mut details = Vec::new();
    let version = runner.version();
    match (runner.is_proton(), version) {
        (true, Some(version)) if version != runner.name() => {
            details.extend(["Proton".to_owned(), version]);
        }
        (true, _) => details.push("Proton".to_owned()),
        (false, Some(version)) => details.push(version),
        (false, None) => {}
    }
    details.extend(launcher);
    if !details.is_empty() {
        text.push_str(&format!(" ({})", language::list(&details)));
    }
    text
}

fn pick_runner<I: Input, W: Write>(
    prompt: &mut Prompt<I, W>,
    runners: &Runners,
    current: &str,
) -> anyhow::Result<Reply<String>> {
    let listing = runners.list()?;
    let mut entries = Vec::new();
    let mut unusable = Vec::new();
    // A platform without Linux runners offers only CrossOver.
    let linux = Capabilities::current().has(Feature::LinuxRunners);
    for candidate in runners
        .candidates(&listing)
        .into_iter()
        .filter(|candidate| linux || candidate.kind == CandidateKind::CrossOver)
    {
        match (candidate.kind, candidate.runner) {
            (CandidateKind::System, Ok(runner)) => entries.push((
                tr!("wizard-runner-system", runner = describe_runner(&runner)),
                candidate.name,
            )),
            (CandidateKind::System, Err(err)) => {
                unusable.push(format!(
                    "{}: {}",
                    candidate.name,
                    language::top(&err).whole()
                ));
            }
            (_, Ok(runner)) => entries.push((describe_runner(&runner), candidate.name)),
            (_, Err(err)) => unusable.push(language::top(&err).whole()),
        }
    }
    if linux {
        for (name, reason) in &listing.skipped {
            unusable.push(format!("{name}: {}", language::text(&reason.text())));
        }
    }
    let mut heading = tr!("wizard-runner-question");
    if !unusable.is_empty() {
        heading.push('\n');
        heading.push_str(&tr!(
            "wizard-runner-unusable-in",
            dir = runners.root().display().to_string()
        ));
        for note in unusable {
            heading.push_str(&format!("\n  {note}"));
        }
    }
    let default = entries
        .iter()
        .position(|(_, name)| name == current)
        .map(|index| (index + 1).to_string());
    prompt.choose(
        &heading,
        &tr!("wizard-runner-label"),
        &numbered(entries),
        default.as_deref(),
        true,
    )
}

fn ask_how<I: Input, W: Write>(
    prompt: &mut Prompt<I, W>,
    paths: &Paths,
    answers: &Answers,
) -> anyhow::Result<Reply<How>> {
    let name = answers.name.as_deref().expect("named before this");
    let dir = paths.absolute(answers.dir.as_deref().expect("placed before this"))?;
    // A Windows path can only name something in a prefix that already exists.
    let wine_prefix = prefix::wine_prefix_in(&dir);
    loop {
        #[derive(Clone, Copy, PartialEq)]
        enum Way {
            Installer,
            Existing,
            Nothing,
        }
        let choices = numbered([
            (tr!("wizard-how-installer"), Way::Installer),
            (tr!("wizard-how-existing"), Way::Existing),
            (tr!("wizard-how-nothing"), Way::Nothing),
        ]);
        let default = match &answers.how {
            Some(How::Existing(_)) => "2",
            Some(How::Nothing) => "3",
            _ => "1",
        };
        let heading = tr!("wizard-how-question", name = name);
        let label = prompt::choice_label();
        let way = match prompt.choose(&heading, &label, &choices, Some(default), true)? {
            Reply::Value(way) => way,
            Reply::Back => return Ok(Reply::Back),
        };
        let reply = match way {
            Way::Nothing => return Ok(Reply::Value(How::Nothing)),
            Way::Installer => {
                let current = match &answers.how {
                    Some(How::Installer(path)) => Some(path.as_str()),
                    _ => None,
                };
                prompt
                    .text(&tr!("wizard-how-installer-label"), current, |answer| {
                        let answer = picker::clean_path(answer);
                        local_file(paths, wine_prefix.as_deref(), &answer).map(|_| answer)
                    })?
                    .map(How::Installer)
            }
            Way::Existing => {
                let current = match &answers.how {
                    Some(How::Existing(exe)) => Some(exe.as_str()),
                    _ => None,
                };
                prompt
                    .text(&tr!("wizard-how-exe-label"), current, |answer| {
                        let answer = picker::clean_path(answer);
                        let unix = local_file(paths, wine_prefix.as_deref(), &answer)?;
                        Ok(if winpath::is_windows_path(&answer) {
                            answer
                        } else {
                            wine_prefix
                                .as_deref()
                                .and_then(|wine_prefix| winpath::from_unix(wine_prefix, &unix))
                                .or_else(|| paths.store(&unix).ok())
                                .unwrap_or_else(|| unix.display().to_string())
                        })
                    })?
                    .map(How::Existing)
            }
        };
        if let Reply::Value(how) = reply {
            return Ok(Reply::Value(how));
        }
    }
}

/// A file that has to exist before anything is created: a Unix path, or a
/// Windows path inside a prefix that is already there.
fn local_file(paths: &Paths, wine_prefix: Option<&Path>, answer: &str) -> Result<PathBuf, String> {
    if answer.is_empty() {
        return Err(tr!("wizard-enter-path"));
    }
    let found = if winpath::is_windows_path(answer) {
        wine_prefix.and_then(|wine_prefix| winpath::to_unix(wine_prefix, answer))
    } else {
        paths.absolute(answer).ok()
    };
    match found {
        Some(path) if path.is_file() => Ok(path),
        _ if winpath::is_windows_path(answer) && wine_prefix.is_none() => {
            Err(tr!("wizard-unix-path-only"))
        }
        _ => Err(tr!("wizard-path-missing", path = answer)),
    }
}

/// Everything creation needs, checked again right before it happens.
struct Creating {
    name: String,
    dir: PathBuf,
    runner: Runner,
    arch: Arch,
    template: Option<Template>,
    how: How,
    /// The search term when art is to be fetched.
    art: Option<String>,
    kinds: ArtFetch,
}

fn review<I: Input, W: Write>(
    prompt: &mut Prompt<I, W>,
    paths: &Paths,
    global: &GlobalConfig,
    answers: &Answers,
) -> anyhow::Result<Reply<(Runner, Arch, PathBuf)>> {
    let name = answers.name.as_deref().expect("named before the review");
    let shown_dir = answers.dir.as_deref().expect("placed before the review");
    let dir = paths.absolute(shown_dir)?;
    let runner = Runners::new(paths, global)?
        .resolve(answers.runner.as_deref().expect("chosen in the settings"))?;
    let adopted = adopted_arch(&runner, &dir);
    let arch = if runner.is_proton() || runner.is_crossover() {
        Arch::Win64
    } else {
        adopted.unwrap_or(answers.arch.unwrap_or(global.defaults.arch))
    };
    let existing = prefix::is_prefix(&runner.wine_prefix(&dir));

    let location = if existing {
        tr!("wizard-review-location-existing", dir = shown_dir)
    } else {
        tr!("wizard-review-location-new", dir = shown_dir)
    };
    let program = match answers.how.as_ref().expect("chosen before the review") {
        How::Installer(path) => tr!("wizard-review-installer", path = path.as_str()),
        How::Existing(exe) => tr!("wizard-review-existing", exe = exe.as_str()),
        How::Nothing => tr!("wizard-review-nothing"),
    };
    let mut heading = tr!("wizard-review-title", name = name);
    heading.push('\n');
    heading.push_str(&card_rows(&[
        (tr!("wizard-field-location"), location),
        (tr!("wizard-field-runner"), runner_row(paths, &runner)),
        (tr!("wizard-field-arch"), arch.to_string()),
        (
            tr!("wizard-field-template"),
            shown_template(answers.template.as_ref(), Some(&runner)),
        ),
        (tr!("wizard-field-program"), program),
        (tr!("wizard-field-art"), shown_art(answers)),
    ]));
    if runner.is_proton() {
        heading.push('\n');
        heading.push_str(&tr!("wizard-review-umu"));
    }
    Ok(
        match prompt.confirm_review(&heading, &tr!("wizard-create-it"), true)? {
            Reply::Value(true) => Reply::Value((runner, arch, dir)),
            Reply::Value(false) => return Err(Canceled.into()),
            Reply::Back => Reply::Back,
        },
    )
}

fn review_native<I: Input, W: Write>(
    prompt: &mut Prompt<I, W>,
    answers: &Answers,
) -> anyhow::Result<Reply<()>> {
    let name = answers.name.as_deref().expect("named before the review");
    let exe = answers.exe.as_deref().expect("chosen before the review");
    let mut heading = tr!("wizard-review-title", name = name);
    heading.push('\n');
    heading.push_str(&card_rows(&[
        (tr!("wizard-field-kind"), tr!("wizard-review-native")),
        (
            tr!("wizard-field-program"),
            tr!("wizard-review-existing", exe = exe),
        ),
        (tr!("wizard-field-art"), shown_art(answers)),
    ]));
    Ok(
        match prompt.confirm_review(&heading, &tr!("wizard-create-it"), true)? {
            Reply::Value(true) => Reply::Value(()),
            Reply::Value(false) => return Err(Canceled.into()),
            Reply::Back => Reply::Back,
        },
    )
}

/// The art row of a review.
fn shown_art(answers: &Answers) -> String {
    match &answers.art {
        Some(term) => tr!("wizard-review-art", term = term.as_str()),
        None => tr!("wizard-none"),
    }
}

/// A card's rows, lined up past the widest label any of the guided new's
/// cards has, so every card lines up the same.
fn card_rows(rows: &[(String, String)]) -> String {
    let labels = [
        tr!("wizard-field-location"),
        tr!("wizard-field-runner"),
        tr!("wizard-field-arch"),
        tr!("wizard-field-template"),
        tr!("wizard-field-program"),
        tr!("wizard-field-art"),
        tr!("wizard-field-kind"),
    ];
    picker::card_rows(rows, &labels)
}

/// Says creating failed before anything was kept, so `wineo new` can start
/// over.
fn not_created<I: Input, W: Write>(
    prompt: &mut Prompt<I, W>,
    name: &str,
    error: &anyhow::Error,
) -> io::Result<()> {
    prompt.say(language::error(error).within(|message| tr!("error-line", message = message)))?;
    prompt.say(tr!("wizard-not-created", name = name))
}

/// Registers a native environment, then adds its target the way an
/// already installed program is added to a Wine one.
#[allow(clippy::too_many_arguments)]
fn create_native<I: Input, W: Write>(
    paths: &Paths,
    global: &GlobalConfig,
    prompt: &mut Prompt<I, W>,
    guided: &mut Guided,
    access: &Access,
    name: &str,
    exe: String,
    art: Option<String>,
) -> anyhow::Result<ExitCode> {
    let (environment, identity) =
        match Environment::create_native(paths, global, name, None, false, |warning| {
            eprintln!("{}", language::warning_line(&warning))
        }) {
            Ok(created) => created,
            Err(err) => {
                not_created(prompt, name, &anyhow::Error::from(err))?;
                return Ok(ExitCode::FAILURE);
            }
        };
    guided.registered = Some(name.to_owned());
    prompt.say(tr!("wizard-created", name = name))?;
    if let Some(term) = &art {
        fetch_art(paths, global, prompt, access, (name, identity), term)?;
    }
    let mut native_env = global.env.clone();
    native_env.extend(environment.config.env.clone());
    let place = Place {
        paths,
        name,
        wine_prefix: None,
        native_env: Some(native_env),
        game_folder: None,
    };
    let mut batch = Batch::new(environment.config.targets.clone());
    let program = Program {
        source: Source::Executable,
        name: picker::file_stem(&exe),
        exe,
        lnk: None,
    };
    picker::add_program(prompt, &place, &mut batch, &program)?;
    if batch.is_empty() {
        return setup::finish(paths, global, name, prompt, &batch);
    }
    match setup::save(paths, global, name, prompt, &mut batch, true)? {
        Reply::Value(()) => setup::finish(paths, global, name, prompt, &batch),
        Reply::Back => setup::menu(paths, global, name, prompt, &place, batch),
    }
}

fn create<I: Input, W: Write>(
    paths: &Paths,
    prompt: &mut Prompt<I, W>,
    guided: &mut Guided,
    access: &Access,
    creating: Creating,
) -> anyhow::Result<ExitCode> {
    let Creating {
        name,
        dir,
        runner,
        arch,
        template,
        how,
        art,
        kinds,
    } = creating;
    let shown = paths
        .contract(&dir)
        .unwrap_or_else(|_| dir.display().to_string());
    let install_log = Runtime::new(paths, &name).install_log_path();
    let install_token = Token::new();
    let step = match &how {
        How::Installer(program) => Some(create::Step::Installer {
            program,
            output: Output::Log(&install_log),
            token: &install_token,
        }),
        How::Existing(_) | How::Nothing => None,
    };
    // With an installer, the questions come now, before the create lock and
    // the installer's wait, and the download once the installer has ended.
    // Without one the whole fetch comes once the environment is unlocked.
    let picked = match (&art, &how) {
        (Some(term), How::Installer(_)) => match art_key(prompt, access)? {
            Some(key) => access
                .pick(
                    &key,
                    &AutoFetch {
                        env: &name,
                        term,
                        kinds,
                    },
                    Pick::Ask(&mut *prompt),
                    &mut crate::output::stderr(),
                )?
                .map(|picked| (key, picked)),
            None => None,
        },
        _ => None,
    };
    let mut hooks = WizardHooks {
        prompt,
        guided,
        name: &name,
        shown: &shown,
        cancellation: Some(Cancellation::new()?),
        install_token: install_token.clone(),
        identity: None,
    };
    let token = hooks.cancellation.as_ref().unwrap().token.clone();
    let created = create::create_and_install(
        paths,
        CreateRequest {
            name: name.clone(),
            dir: Some(dir.display().to_string()),
            resolved_runner: Some(runner.clone()),
            arch: (!runner.is_proton()).then_some(arch),
            template,
            ..Default::default()
        },
        step,
        &token,
        &mut hooks,
    );
    // Kept through the installer's report, like `setup`'s own install.
    let install_cancellation = hooks.cancellation.take();
    let identity = hooks.identity;
    let mut created = match created {
        Ok(created) => created,
        Err(err) => {
            if cancel::core(&err) || prompt.input().interrupted() {
                return Err(Canceled.into());
            }
            if guided.registered.is_some() {
                return Err(err);
            }
            not_created(prompt, &name, &err)?;
            return Ok(ExitCode::FAILURE);
        }
    };
    // The builds are no longer in use, and what follows asks questions and
    // may download art.
    created.release_build_locks();
    // What creation read is what the rest of setup goes on with.
    let create::Installed {
        global,
        environment,
        runner,
        step,
        ..
    } = created;
    let global = &global;
    if let (Some(term), How::Existing(_) | How::Nothing) = (&art, &how) {
        // The create lock is released, so a slow SteamGridDB only holds up
        // this command.
        fetch_art(paths, global, prompt, access, (&name, identity), term)?;
    }

    let step = match ended_early(paths, &name, prompt, step, picked.is_some())? {
        ControlFlow::Break(ended) => return ended,
        ControlFlow::Continue(step) => step,
    };

    let place = Place {
        paths,
        name: &name,
        wine_prefix: Some(runner.wine_prefix(&dir)),
        native_env: None,
        game_folder: None,
    };
    let mut batch = Batch::new(environment.config.targets.clone());
    match (how, step) {
        (How::Nothing, _) => {
            return setup::finish(paths, global, &name, prompt, &batch);
        }
        (How::Installer(_), Stepped::Ran { outcome, resolved }) => {
            let art = picked.as_ref().map(|(key, picked)| ArtAfter {
                access,
                key,
                picked,
                kinds: global.art.fetch,
                identity,
            });
            match installer_ended(
                paths,
                &name,
                prompt,
                (outcome, resolved),
                install_cancellation,
                art,
                &mut crate::output::stderr(),
            )? {
                Ran::Finished => picker::pick(prompt, &place, &mut batch).map(|_| ())?,
                Ran::Ended(code) => return Ok(code),
                Ran::Back => unreachable!("an installer that ran never goes back"),
            }
        }
        (_, Stepped::Stopped(_) | Stepped::NotPrepared(_)) => {
            unreachable!("ended before the installer's report above")
        }
        (How::Installer(_), Stepped::None) => unreachable!("an installer always has a step"),
        (How::Existing(exe), _) => {
            let program = Program {
                source: Source::Executable,
                name: picker::file_stem(&exe),
                exe,
                lnk: None,
            };
            picker::add_program(prompt, &place, &mut batch, &program)?;
        }
    }
    if batch.is_empty() {
        return setup::finish(paths, global, &name, prompt, &batch);
    }
    match setup::save(paths, global, &name, prompt, &mut batch, true)? {
        Reply::Value(()) => setup::finish(paths, global, &name, prompt, &batch),
        // Keeping on editing is what `setup` is for.
        Reply::Back => setup::menu(paths, global, &name, prompt, &place, batch),
    }
}

/// Ends setup when a hook stopped the step or the installer couldn't be
/// prepared, saying so for the art picked before it. Any other step goes on.
fn ended_early<I: Input, W: Write>(
    paths: &Paths,
    name: &str,
    prompt: &mut Prompt<I, W>,
    step: Stepped<anyhow::Error>,
    picked: bool,
) -> anyhow::Result<ControlFlow<anyhow::Result<ExitCode>, Stepped<anyhow::Error>>> {
    Ok(match step {
        Stepped::Stopped(err) => {
            art_not_fetched(prompt, name, picked)?;
            ControlFlow::Break(Err(err))
        }
        Stepped::NotPrepared(err) => {
            prompt.say(
                language::error(&err.into()).within(|message| tr!("error-line", message = message)),
            )?;
            setup::report_recovery(paths, name, prompt)?;
            art_not_fetched(prompt, name, picked)?;
            ControlFlow::Break(Ok(ExitCode::FAILURE))
        }
        step => ControlFlow::Continue(step),
    })
}

/// The art picked before an installer ran, to download once it finished.
struct ArtAfter<'a> {
    access: &'a Access<'a>,
    key: &'a Key,
    picked: &'a Picked,
    kinds: ArtFetch,
    /// The environment as created, which the art is stored in only while it
    /// is still the same one.
    identity: Option<EnvironmentIdentity>,
}

/// Reports how the installer ended, downloading the art picked for it only
/// when it finished and saying so when it didn't. `cancellation` was
/// listening for the installer's Ctrl+C and is let go after the report.
fn installer_ended<I: Input, W: Write>(
    paths: &Paths,
    name: &str,
    prompt: &mut Prompt<I, W>,
    (outcome, resolved): (wineo_core::Result<Outcome>, bool),
    cancellation: Option<Cancellation>,
    art: Option<ArtAfter>,
    err: &mut dyn Write,
) -> anyhow::Result<Ran> {
    // Those were the installer's to act on, not a request to leave setup.
    prompt.input().forget_interrupts();
    let ran = match (&outcome, create::after_install(&outcome, resolved)) {
        // Unlike `setup`'s own install, a failing exit still goes on to
        // what got installed, since the environment is new.
        (Ok(Outcome::Finished { exit_code }), AfterInstall::Programs) if *exit_code != Some(0) => {
            setup::report_failed_exit(paths, name, prompt, *exit_code)?;
            Ran::Finished
        }
        _ => setup::report_installer(paths, name, prompt, outcome)?,
    };
    drop(cancellation);
    match (&ran, art) {
        (Ran::Finished, Some(art)) => {
            let request = AutoFetch {
                env: name,
                term: name,
                kinds: art.kinds,
            };
            art.access.fetch_picked(
                paths,
                art.key,
                &request,
                art.picked,
                art.identity,
                (prompt.writer(), err),
            );
        }
        (Ran::Finished, None) => {}
        (_, art) => art_not_fetched(prompt, name, art.is_some())?,
    }
    Ok(ran)
}

/// Says a game picked before the installer got no art, because the installer
/// didn't finish.
fn art_not_fetched<I: Input, W: Write>(
    prompt: &mut Prompt<I, W>,
    name: &str,
    picked: bool,
) -> anyhow::Result<()> {
    if picked {
        prompt.say(crate::commands::new::art_not_fetched(name))?;
    }
    Ok(())
}

/// The guided side of creating a Wine environment, and of its installer.
struct WizardHooks<'a, I: Input, W: Write> {
    prompt: &'a mut Prompt<I, W>,
    guided: &'a mut Guided,
    name: &'a str,
    shown: &'a str,
    /// Listens for Ctrl+C while creating until the config is saved, then
    /// again while the installer runs.
    cancellation: Option<Cancellation>,
    install_token: Token,
    /// The identity creation returned.
    identity: Option<EnvironmentIdentity>,
}

impl<I: Input, W: Write> create::Hooks for WizardHooks<'_, I, W> {
    type Stop = anyhow::Error;

    fn event(&mut self, event: CreateEvent) {
        let (name, shown) = (self.name, self.shown);
        match event {
            CreateEvent::Warning(warning) => {
                eprintln!("{}", language::warning_line(&warning))
            }
            CreateEvent::BuildingPrefix { runner, .. } => {
                let _ = self.prompt.say(match runner.family() {
                    Family::Proton => tr!("wizard-building-proton", dir = shown),
                    Family::Wine => tr!("wizard-building-wine", dir = shown),
                    Family::CrossOver => tr!("wizard-building-bottle", dir = shown),
                });
            }
            CreateEvent::Saved => {
                drop(self.cancellation.take());
                self.guided.registered = Some(name.to_owned());
            }
            CreateEvent::Registered { created_prefix, .. } => {
                let _ = self.prompt.say(if created_prefix {
                    tr!("wizard-created", name = name)
                } else {
                    tr!("wizard-created-adopted", name = name, dir = shown)
                });
            }
            CreateEvent::Components(changes) => {
                for change in changes {
                    eprintln!("{}", components::describe(&change, name));
                }
            }
            CreateEvent::Desktop(changes) => {
                for change in changes {
                    eprintln!("{}", desktop::describe(&change, name));
                }
            }
            // Only store installs download builds for their template.
            CreateEvent::TemplateComponentsOmitted { .. } | CreateEvent::Fetching { .. } => {}
        }
    }

    fn created(&mut self, created: &create::Created) -> anyhow::Result<()> {
        self.identity = created.identity;
        Ok(())
    }

    fn ready(&mut self, _launch: &Launch) -> anyhow::Result<()> {
        self.prompt.say(setup::running())?;
        self.cancellation = Some(Cancellation::with_token(&self.install_token)?);
        Ok(())
    }

    fn watched(&mut self, watched: Watched) {
        if let Some(message) = setup::watched_message(watched) {
            let _ = self.prompt.say(message);
        }
    }
}

/// The key to fetch art with, or None after saying why there is no art.
fn art_key<I: Input, W: Write>(
    prompt: &mut Prompt<I, W>,
    access: &Access,
) -> io::Result<Option<Key>> {
    let check = (access.check_key)();
    if let Some(line) = check.skip_line() {
        prompt.say(line)?;
    }
    Ok(match check {
        KeyCheck::Found(key) => Some(key),
        KeyCheck::Missing | KeyCheck::Failed(_) => None,
    })
}

/// Fetches art into the environment `identity` is, the identity its creation
/// returned.
fn fetch_art<I: Input, W: Write>(
    paths: &Paths,
    global: &GlobalConfig,
    prompt: &mut Prompt<I, W>,
    access: &Access,
    (name, identity): (&str, Option<EnvironmentIdentity>),
    term: &str,
) -> anyhow::Result<()> {
    let Some(key) = art_key(prompt, access)? else {
        return Ok(());
    };
    let request = AutoFetch {
        env: name,
        term,
        kinds: global.art.fetch,
    };
    access.fetch(
        paths,
        &key,
        &request,
        identity,
        Pick::Ask(prompt),
        &mut crate::output::stderr(),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests;
