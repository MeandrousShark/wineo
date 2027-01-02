//! What **Start anyway** was about. It's carried to the launch, which starts
//! nothing if the game, or what it runs, isn't that any more. A game is the
//! same one only while its id in the library is, whatever its name. The
//! program's own file being replaced isn't noticed. A start that nothing was
//! asked about carries none of this.

use std::collections::BTreeMap;

use jiff::Timestamp;
use wineo_core::capabilities::Capabilities;
use wineo_core::config::{EnvironmentConfig, Kind, Target};
use wineo_core::details::{self, AntiCheatWarning, Warned};
use wineo_core::environment::Environment;
use wineo_core::library::{self, Entry, Id};
use wineo_core::paths::Paths;
use wineo_core::source::Platform;

use crate::library::Card;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Identity {
    pub(crate) id: Option<Id>,
    pub(crate) added: Option<Timestamp>,
}

impl Identity {
    pub(crate) fn of(entry: &Entry) -> Self {
        Self {
            id: entry.id,
            added: entry.added,
        }
    }

    pub(crate) fn of_card(card: &Card) -> Self {
        Self {
            id: card.id,
            added: card.added,
        }
    }

    /// Whether `now` is still the same game. An older environment has no id
    /// until something needs one, so getting its first doesn't change it.
    pub(crate) fn is_still(&self, now: &Self) -> bool {
        match self.id {
            Some(_) => self.id == now.id,
            None => self.added == now.added,
        }
    }
}

/// What a target runs, without how: its settings don't make it another.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Runs {
    Program {
        exe: String,
        args: Vec<String>,
        cwd: Option<String>,
        /// None for a native game.
        prefix: Option<String>,
    },
    /// Steam's number for it.
    Steam(String),
}

impl Runs {
    fn program(paths: &Paths, target: &Target, prefix: Option<&str>) -> Self {
        // `~` and the home folder it stands for are one place.
        let place = |path: &str| {
            if path.starts_with('~') {
                paths.expand(path).to_string_lossy().into_owned()
            } else {
                path.to_owned()
            }
        };
        Self::Program {
            exe: place(&target.exe),
            args: target.args.clone(),
            cwd: target.cwd.as_deref().map(place),
            prefix: prefix.map(place),
        }
    }

    /// What each target of an environment runs.
    pub(crate) fn all(paths: &Paths, config: &EnvironmentConfig) -> BTreeMap<String, Self> {
        let prefix = match &config.kind {
            Kind::Proxied(proxied) => {
                return BTreeMap::from([("steam".to_owned(), Self::Steam(proxied.app_id.clone()))]);
            }
            Kind::Wine(wine) => Some(wine.prefix.as_str()),
            Kind::Native => None,
        };
        let targets = config.targets.iter();
        targets
            .map(|(name, target)| (name.clone(), Self::program(paths, target, prefix)))
            .collect()
    }
}

/// A start that was asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Start {
    pub(crate) name: String,
    pub(crate) target: String,
    /// What the game was called when it was pressed.
    pub(crate) title: String,
    /// From the tray or the Dock, so the window may be closed.
    pub(crate) from_tray: bool,
    pub(crate) identity: Identity,
    /// What the card said `target` runs.
    pub(crate) runs: Option<Runs>,
}

impl Start {
    pub(crate) fn new(card: &Card, target: String, from_tray: bool) -> Self {
        Self {
            name: card.name.clone(),
            title: card.display_title.clone(),
            identity: Identity::of_card(card),
            runs: card.runs.get(&target).cloned(),
            target,
            from_tray,
        }
    }

    /// Whether `card` is the same game, with the same target.
    pub(crate) fn is_on(&self, card: &Card) -> bool {
        card.name == self.name
            && self.identity.is_still(&Identity::of_card(card))
            && card.targets.contains(&self.target)
            && card.runs.get(&self.target) == self.runs.as_ref()
    }
}

/// What `details::warned_on` goes by.
#[derive(Debug, Clone)]
pub(crate) struct Look {
    pub(crate) paths: Paths,
    pub(crate) capabilities: Capabilities,
    pub(crate) name: String,
    pub(crate) title: String,
    pub(crate) platform: Option<Platform>,
}

impl Look {
    /// Reads files, so never while drawing.
    pub(crate) fn read(&self) -> Option<AntiCheatWarning> {
        let environment = Environment::load(&self.paths, &self.name).ok()?;
        self.read_for(&environment, &entry(&self.paths, &self.name))
    }

    /// Both whether to ask and whether a yes still holds go by this, so what
    /// one asks about the other never refuses.
    fn read_for(&self, environment: &Environment, entry: &Entry) -> Option<AntiCheatWarning> {
        if !details::is_allowed(&self.paths) {
            return None;
        }
        details::warned_on(
            self.capabilities,
            &self.paths,
            environment,
            entry,
            || self.title.clone(),
            || self.platform,
        )
    }
}

fn entry(paths: &Paths, name: &str) -> Entry {
    let mut library = library::load(paths);
    library.environments.remove(name).unwrap_or_default()
}

/// A confirmed start on its way to the launch. What it was about has to be so
/// until then.
#[derive(Debug, Clone)]
pub(crate) struct Handoff {
    pub(crate) start: Start,
    pub(crate) look: Look,
    pub(crate) about: Warned,
}

/// Why a confirmed start didn't happen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refused {
    Changed,
    /// It runs already.
    Busy,
}

/// The game isn't what was pressed, or what was confirmed about it isn't so.
#[derive(Debug)]
pub(crate) struct Changed;

impl std::fmt::Display for Changed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the game changed")
    }
}

impl std::error::Error for Changed {}

impl Handoff {
    /// Checks the press against the config the launch goes by.
    pub(crate) fn check(&self, paths: &Paths, environment: &Environment) -> anyhow::Result<()> {
        let Start {
            name,
            target,
            identity,
            runs,
            ..
        } = &self.start;
        let entry = entry(paths, name);
        let now = Runs::all(paths, &environment.config);
        // A card that can be started always says what it runs.
        let runs_it = runs
            .as_ref()
            .is_none_or(|runs| now.get(target) == Some(runs));
        let holds = self
            .look
            .read_for(environment, &entry)
            .is_some_and(|now| now.about == self.about);
        if runs_it && holds && identity.is_still(&Identity::of(&entry)) {
            Ok(())
        } else {
            Err(Changed.into())
        }
    }
}
