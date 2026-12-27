//! Epic's own art for an installed game, from the addresses in the owned
//! list, with SteamGridDB filling the kinds Epic has no image for (always
//! the icon) when a key is set, as it does for GOG. The install has already
//! succeeded when this runs, so nothing here fails it: each problem becomes
//! a note.

use anyhow::Result;

use super::owned::Image;
use crate::art::{self, Kind, Source};
use crate::art_fetch;
use crate::cancel::Token;
use crate::download::Transport;
use crate::environment::{Environment, EnvironmentIdentity};
use crate::gog::extras::{Filled, Lookup, added_line, fill_from_steamgriddb};
use crate::operation::Locks;
use crate::paths::Paths;
use crate::text::{Message, Text, text};

#[derive(Debug)]
pub enum ArtError {
    OtherGame { name: String, app: String },
}

impl ArtError {
    pub(crate) fn text(&self) -> Text {
        match self {
            Self::OtherGame { name, app } => text!("core-epic-art-other-game", name, app),
        }
    }
}

impl std::fmt::Display for ArtError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.text().fmt(f)
    }
}

impl std::error::Error for ArtError {}

/// What to import, and what to use for it.
pub struct Request<'a> {
    pub name: &'a str,
    pub app_name: &'a str,
    pub images: &'a [Image],
    /// The kinds to fill, like `GlobalConfig::art.fetch.kinds()`.
    pub kinds: &'a [Kind],
    /// Downloads Epic's images and talks to SteamGridDB.
    pub transport: &'a dyn Transport,
    /// The game's title, to find it on SteamGridDB for kinds Epic lacks.
    pub title: &'a str,
    /// SteamGridDB's key, when there is one. Without it a kind Epic lacks
    /// stays empty.
    pub steamgriddb_key: Option<&'a str>,
    /// For ranking SteamGridDB images; see `steamgriddb::language`.
    pub language: &'a str,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// The kinds that now have Epic's art.
    pub art: Vec<Kind>,
    /// The kinds Epic has no image for that SteamGridDB filled.
    pub steamgriddb: Vec<Kind>,
    /// Anything skipped or failed, ready to show as warnings.
    pub notes: Vec<Message>,
}

impl Report {
    /// What Epic added, in a line, or none.
    pub fn line(&self) -> Option<Text> {
        added_line("Epic", &self.art)
    }

    /// What was added from each source, in a line apiece, like GOG's.
    pub fn lines(&self) -> Vec<Text> {
        [self.line(), added_line("SteamGridDB", &self.steamgriddb)]
            .into_iter()
            .flatten()
            .collect()
    }
}

/// Epic's image type for a kind: the tall box art for the poster, the wide
/// one for the hero, and the logo. Epic has no icon, so that comes from
/// SteamGridDB.
pub fn image_type(kind: Kind) -> Option<&'static str> {
    match kind {
        Kind::Grid => Some("DieselGameBoxTall"),
        Kind::Hero => Some("DieselGameBox"),
        Kind::Logo => Some("DieselGameBoxLogo"),
        Kind::Icon => None,
    }
}

/// The address of Epic's image for `kind`, if the game has one.
pub fn link(images: &[Image], kind: Kind) -> Option<&str> {
    let wanted = image_type(kind)?;
    images
        .iter()
        .find(|image| image.kind == wanted)
        .map(|image| image.url.as_str())
}

/// Whether Epic has an image for every kind in `kinds`, so nothing is left
/// for SteamGridDB and its key needn't be looked up.
pub fn covers(images: &[Image], kinds: &[Kind]) -> bool {
    kinds.iter().all(|&kind| link(images, kind).is_some())
}

/// Fills each kind the environment has no art for from Epic's images,
/// never replacing art it has. `token` is checked before each kind and
/// while an image downloads; a cancel keeps what was already written.
pub fn import(paths: &Paths, request: &Request<'_>, token: &Token) -> Result<Report> {
    let name = request.name;
    let identity = {
        let _lock = Locks::new(paths).config(&paths.environment_config(name))?;
        let environment = Environment::load(paths, name)?;
        if environment.config.epic_id.as_deref() != Some(request.app_name) {
            return Err(ArtError::OtherGame {
                name: name.to_owned(),
                app: request.app_name.to_owned(),
            }
            .into());
        }
        EnvironmentIdentity::acquire(paths, name)?
            .ok_or_else(|| crate::Error::UnknownEnvironment(name.to_owned()))?
    };
    let mut report = Report::default();
    let mut lacking = Vec::new();
    for kind in Kind::ALL
        .into_iter()
        .filter(|kind| request.kinds.contains(kind))
    {
        let Some(url) = link(request.images, kind) else {
            // Only a key makes a missing image worth anything, so without one
            // the art isn't even looked at, as before SteamGridDB was used.
            if request.steamgriddb_key.is_some() && missing(paths, name, kind, &mut report) {
                lacking.push(kind);
            }
            continue;
        };
        if token.is_canceled() {
            report.notes.push(canceled(kind));
            continue;
        }
        if !missing(paths, name, kind, &mut report) {
            continue;
        }
        match store(paths, request, kind, url, identity, token) {
            Err(_) if token.is_canceled() => {
                report.notes.push(canceled(kind));
            }
            Ok(true) => report.art.push(kind),
            // Art appeared since the check, and it is kept.
            Ok(false) => {}
            Err(error) => report.notes.push(
                text!(
                    "core-epic-art-failed",
                    kind = kind.as_str(),
                    error = Message::of(&error)
                )
                .into(),
            ),
        }
    }
    // A failed Epic image isn't Epic lacking the art, so it doesn't fall back.
    if let Some(key) = request.steamgriddb_key {
        let lookup = Lookup {
            name,
            title: request.title,
            key,
            language: request.language,
            transport: request.transport,
        };
        let mut filled: Vec<Filled> = Vec::new();
        fill_from_steamgriddb(
            paths,
            &lookup,
            &lacking,
            identity,
            token,
            &mut filled,
            &mut report.notes,
        );
        report.steamgriddb = filled.into_iter().map(|filled| filled.kind).collect();
    }
    Ok(report)
}

/// The note for a kind a cancel skipped.
fn canceled(kind: Kind) -> Message {
    text!("core-gog-extras-canceled", what = kind.as_str()).into()
}

/// Whether `kind` has no art yet. A problem reading it is a note, and the
/// kind is left alone.
fn missing(paths: &Paths, name: &str, kind: Kind, report: &mut Report) -> bool {
    match art_fetch::existing(paths, name, None, kind) {
        Ok(found) => found.is_none(),
        Err(error) => {
            report.notes.push(
                text!(
                    "core-gog-art-skipped",
                    kind = kind.as_str(),
                    error = Message::top(&error)
                )
                .into(),
            );
            false
        }
    }
}

fn store(
    paths: &Paths,
    request: &Request<'_>,
    kind: Kind,
    url: &str,
    identity: EnvironmentIdentity,
    token: &Token,
) -> Result<bool> {
    let (bytes, format) = crate::gog::extras::fetch_image(request.transport, url, kind, token)?;
    let stored = art::publish_source(
        paths,
        request.name,
        None,
        kind,
        &bytes,
        format,
        Source::Epic(request.app_name.to_owned()),
        false,
        Some(token),
        identity,
    )?;
    Ok(stored.is_some())
}

// The tests run the fake Legendary, which only works on Linux.
#[cfg(all(test, target_os = "linux"))]
mod tests;
