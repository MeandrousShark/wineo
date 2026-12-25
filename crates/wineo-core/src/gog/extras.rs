//! What GOG adds to a migrated game once it is an environment: its total
//! playtime and its artwork.
//!
//! The migration has already succeeded when this runs, so nothing here fails
//! the call because GOG or the network does: each problem becomes a note in
//! the report. Only a request that can't be about this environment (a
//! portable root, an environment that doesn't run the game) is an error, and
//! that is decided before anything is fetched.
//!
//! The network is used with no lock held. The environment's config lock is
//! taken only to raise the playtime baseline, and `art::publish_source` takes
//! the art file's own lock, so the two never nest. Config locks come last in
//! the order `folder.rs` describes, and this takes no lock before them.

use anyhow::Result;
use wineo_gog::{Client, GameArt};

use super::account::Session;
use super::migrate::host_only;
use crate::art::{self, Kind, Source};
use crate::art_fetch::{self, Fetched, Mode};
use crate::cancel::Token;
use crate::download::Transport;
use crate::environment::{Currency, Environment, EnvironmentIdentity};
use crate::operation::Locks;
use crate::paths::Paths;
use crate::stats::{self, Imported};
use crate::steamgriddb::{Api, download_image};
use crate::text::{Message, Text};

#[derive(Debug, thiserror::Error)]
pub enum ExtrasError {
    #[error("{name} doesn't run GOG game {gog_id}.")]
    OtherGame { name: String, gog_id: u64 },
}

/// What to import, and what to use for it.
pub struct Request<'a> {
    pub name: &'a str,
    pub gog_id: u64,
    /// The game's title, to find it on SteamGridDB for kinds GOG lacks.
    pub title: &'a str,
    /// The kinds to fill, like `GlobalConfig::art.fetch.kinds()`.
    pub kinds: &'a [Kind],
    /// Downloads GOG's images and talks to SteamGridDB.
    pub transport: &'a dyn Transport,
    /// SteamGridDB's key, when there is one. Without it a kind GOG lacks
    /// stays empty.
    pub steamgriddb_key: Option<&'a str>,
    /// For ranking SteamGridDB images; see `steamgriddb::language`.
    pub language: &'a str,
}

/// The imported playtime baseline before and after.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Playtime {
    /// GOG's total.
    pub gog_seconds: i64,
    pub before_seconds: i64,
    pub after_seconds: i64,
}

impl Playtime {
    /// Whether the baseline went up.
    pub fn raised(&self) -> bool {
        self.after_seconds > self.before_seconds
    }
}

/// A kind that now has art, and where it came from: `Source::Gog`, or
/// `Source::SteamGridDb` for a kind GOG lacks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filled {
    pub kind: Kind,
    pub source: Source,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// None when playtime was skipped, GOG has none, or it failed; a note
    /// says which.
    pub playtime: Option<Playtime>,
    pub art: Vec<Filled>,
    /// Anything skipped or failed, ready to show as warnings.
    pub notes: Vec<Message>,
}

impl Report {
    /// What happened, in a line or two: GOG playtime that raised the total,
    /// then the art added from each source.
    pub fn lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        if let Some(playtime) = self.playtime.filter(|playtime| playtime.raised()) {
            lines.push(format!(
                "Imported {} of GOG playtime.",
                duration(playtime.gog_seconds)
            ));
        }
        let gog: fn(&Source) -> bool = |source| matches!(source, Source::Gog(_));
        let grid: fn(&Source) -> bool = |source| matches!(source, Source::SteamGridDb(_));
        for (name, wanted) in [("GOG", gog), ("SteamGridDB", grid)] {
            let kinds: Vec<Kind> = self
                .art
                .iter()
                .filter(|filled| wanted(&filled.source))
                .map(|filled| filled.kind)
                .collect();
            lines.extend(added_line(name, &kinds));
        }
        lines
    }
}

/// "Added GOG art: poster, icon." for the kinds a source filled, or none.
pub(crate) fn added_line(source: &str, kinds: &[Kind]) -> Option<String> {
    let names: Vec<&str> = [Kind::Grid, Kind::Hero, Kind::Logo, Kind::Icon]
        .into_iter()
        .filter(|kind| kinds.contains(kind))
        .map(|kind| match kind {
            Kind::Grid => "poster",
            other => other.as_str(),
        })
        .collect();
    (!names.is_empty()).then(|| format!("Added {source} art: {}.", names.join(", ")))
}

/// Whole hours, or minutes for under an hour.
fn duration(seconds: i64) -> String {
    if seconds >= 3600 {
        format!("{} h", (seconds + 1800) / 3600)
    } else {
        format!("{} min", seconds / 60)
    }
}

/// Imports GOG's playtime (with a login) and artwork (without one) for the
/// environment that runs `request.gog_id`. Read-only toward GOG.
///
/// `token` is checked before playtime, before each kind of art, and while
/// GOG's images download. A cancel keeps what was already written and adds
/// a note for each part it skipped.
pub fn import(
    paths: &Paths,
    session: Option<&mut Session<'_>>,
    request: &Request<'_>,
    token: &Token,
) -> Result<Report> {
    let client = super::client_from_env();
    import_with(paths, session, request, client.as_ref(), token)
}

/// The note for a part a cancel skipped.
fn canceled(what: &str) -> String {
    format!("Skipped {what}: canceled.")
}

#[cfg(test)]
fn run(
    paths: &Paths,
    session: Option<&mut Session<'_>>,
    request: &Request<'_>,
    client: Result<Client, wineo_gog::Error>,
    token: &Token,
) -> Result<Report> {
    import_with(paths, session, request, client.as_ref(), token)
}

/// `import` with GOG's artwork client supplied, so a batch of games builds
/// it once instead of once per game. A batch builds it with
/// `client_from_env`, as `import` does.
pub fn import_with(
    paths: &Paths,
    session: Option<&mut Session<'_>>,
    request: &Request<'_>,
    client: Result<&Client, &wineo_gog::Error>,
    token: &Token,
) -> Result<Report> {
    host_only(paths)?;
    let name = request.name;
    // One snapshot under the config lock, so the game that is checked and the
    // identity that later writes are held to are the same environment.
    let identity = {
        let _lock = Locks::new(paths).config(&paths.environment_config(name))?;
        let environment = Environment::load(paths, name)?;
        if environment.config.gog_id.as_deref() != Some(request.gog_id.to_string().as_str()) {
            return Err(ExtrasError::OtherGame {
                name: name.to_owned(),
                gog_id: request.gog_id,
            }
            .into());
        }
        // Writes below only land on this environment, not one that replaced
        // it while GOG was answering. Nothing to write takes no identity,
        // so it never gives an old environment an id.
        if session.is_none() && (request.kinds.is_empty() || client.is_err()) {
            None
        } else {
            Some(
                EnvironmentIdentity::acquire(paths, name)?
                    .ok_or_else(|| crate::Error::UnknownEnvironment(name.to_owned()))?,
            )
        }
    };

    let mut report = Report::default();
    match (session, identity) {
        (Some(_), _) if token.is_canceled() => report
            .notes
            .push(Text::plain(canceled("GOG playtime")).into()),
        (Some(session), Some(identity)) => {
            playtime(paths, request, session, identity, token, &mut report)
        }
        _ => report
            .notes
            .push(Text::plain("Skipped GOG playtime: not logged in to GOG.").into()),
    }
    match (client, identity) {
        (Ok(_), _) if token.is_canceled() => report
            .notes
            .push(Text::plain(canceled("GOG artwork")).into()),
        (Ok(client), Some(identity)) => {
            artwork(paths, request, client, identity, token, &mut report)
        }
        // No kinds were asked for.
        (Ok(_), None) => {}
        (Err(error), _) => report
            .notes
            .push(Text::plain(format!("Skipped GOG artwork: {error}.")).into()),
    }
    Ok(report)
}

fn playtime(
    paths: &Paths,
    request: &Request<'_>,
    session: &mut Session<'_>,
    identity: EnvironmentIdentity,
    token: &Token,
    report: &mut Report,
) {
    let (user, gog_id) = (session.user_id(), request.gog_id);
    let answer = session.call(|client, access| client.playtime(access, user, gog_id));
    // GOG's answer can't be interrupted, so a cancel that came meanwhile is
    // honored here, before anything is written.
    if token.is_canceled() {
        report
            .notes
            .push(Text::plain(canceled("GOG playtime")).into());
        return;
    }
    let minutes = match answer {
        Ok(Some(minutes)) => minutes,
        Ok(None) => {
            report
                .notes
                .push(Text::plain(format!("GOG has no playtime for {}.", request.title)).into());
            return;
        }
        Err(error) => {
            report
                .notes
                .push(Text::plain(format!("Couldn't import GOG playtime: {error}")).into());
            return;
        }
    };
    let Some(gog_seconds) = minutes
        .checked_mul(60)
        .and_then(|seconds| i64::try_from(seconds).ok())
    else {
        report
            .notes
            .push(Text::plain("Couldn't import GOG playtime: the total is out of range.").into());
        return;
    };
    match raise_baseline(paths, request.name, gog_seconds, identity, token) {
        Ok(Ok(playtime)) => report.playtime = Some(playtime),
        Err(_) if token.is_canceled() => report
            .notes
            .push(Text::plain(canceled("GOG playtime")).into()),
        Ok(Err(Currency::LibraryUnreadable)) => report.notes.push(
            Text::plain(format!(
                "Skipped GOG playtime: library.toml can't be read, so {} couldn't be checked.",
                request.name
            ))
            .into(),
        ),
        Ok(Err(_)) => report.notes.push(
            Text::plain(format!(
                "Skipped GOG playtime: {} changed while it was being fetched.",
                request.name
            ))
            .into(),
        ),
        Err(error) => report
            .notes
            .push(Text::plain(format!("Couldn't save GOG playtime: {error}")).into()),
    }
}

/// Makes the imported baseline the larger of what it is and `gog_seconds`.
/// The log is append-only, so a total that isn't larger appends nothing,
/// and running this again changes nothing. When the identity isn't current,
/// nothing is written and the answer says why.
fn raise_baseline(
    paths: &Paths,
    name: &str,
    gog_seconds: i64,
    identity: EnvironmentIdentity,
    token: &Token,
) -> crate::Result<Result<Playtime, Currency>> {
    // Held across the read and the append, so two runs can't each read a
    // small baseline and the smaller total be the one that lands last.
    #[cfg(test)]
    crate::art::test_hook("extras.lock");
    let _lock = Locks::new(paths).config(&paths.environment_config(name))?;
    // A cancel that came while waiting for the lock still writes nothing.
    if token.is_canceled() {
        return Err(crate::Error::Canceled(crate::error::Work::PlaytimeImport));
    }
    match identity.is_current(paths, name) {
        Currency::Current => {}
        other => return Ok(Err(other)),
    }
    let existing = stats::read(&paths.stats_log(name))?.imported;
    let before_seconds = existing.map_or(0, |imported| imported.seconds);
    let after_seconds = before_seconds.max(gog_seconds);
    #[cfg(test)]
    crate::art::test_hook("extras.raise_baseline");
    // The last check, right before the append.
    if token.is_canceled() {
        return Err(crate::Error::Canceled(crate::error::Work::PlaytimeImport));
    }
    if after_seconds > before_seconds {
        stats::set_imported(
            paths,
            name,
            Imported {
                seconds: after_seconds,
                last_played: existing.and_then(|imported| imported.last_played),
            },
        )?;
    }
    Ok(Ok(Playtime {
        gog_seconds,
        before_seconds,
        after_seconds,
    }))
}

fn artwork(
    paths: &Paths,
    request: &Request<'_>,
    client: &Client,
    identity: EnvironmentIdentity,
    token: &Token,
    report: &mut Report,
) {
    let name = request.name;
    let mut missing = Vec::new();
    for kind in Kind::ALL
        .into_iter()
        .filter(|kind| request.kinds.contains(kind))
    {
        match art_fetch::existing(paths, name, None, kind) {
            Ok(None) => missing.push(kind),
            Ok(Some(_)) => {}
            Err(error) => report
                .notes
                .push(Text::plain(format!("Skipped {kind} artwork: {error}")).into()),
        }
    }
    if missing.is_empty() {
        return;
    }
    // A GOG failure isn't GOG lacking the art, so it doesn't fall back.
    let links = match client.game_art(request.gog_id) {
        Ok(links) => links,
        Err(error) => {
            report
                .notes
                .push(Text::plain(format!("Couldn't get GOG artwork: {error}")).into());
            return;
        }
    };
    let mut lacking = Vec::new();
    for kind in missing {
        if token.is_canceled() {
            report
                .notes
                .push(Text::plain(canceled(&format!("{kind} artwork"))).into());
            continue;
        }
        let Some(url) = link(&links, kind) else {
            lacking.push(kind);
            continue;
        };
        match store(paths, request, kind, url, identity, token) {
            Err(_) if token.is_canceled() => {
                report
                    .notes
                    .push(Text::plain(canceled(&format!("{kind} artwork"))).into());
            }
            Ok(true) => report.art.push(Filled {
                kind,
                source: Source::Gog(request.gog_id),
            }),
            // Art appeared since the check, and it is kept.
            Ok(false) => {}
            Err(error) => report
                .notes
                .push(Text::plain(format!("Couldn't fetch GOG {kind} artwork: {error}")).into()),
        }
    }
    steamgriddb(paths, request, &lacking, identity, token, report);
}

/// The link for a kind: the cover for the poster, the wider Galaxy
/// background for the hero, and the square icon for the icon.
pub(super) fn link(links: &GameArt, kind: Kind) -> Option<&str> {
    match kind {
        Kind::Grid => links.box_art.as_deref(),
        Kind::Hero => links
            .galaxy_background
            .as_deref()
            .or(links.background.as_deref()),
        Kind::Logo => links.logo.as_deref(),
        Kind::Icon => links.icon_square.as_deref().or(links.icon.as_deref()),
    }
}

/// Downloads one image and checks it is a format `kind` accepts. Nothing is
/// written, and a cancel that came during the download fails it.
pub(crate) fn fetch_image(
    transport: &dyn Transport,
    url: &str,
    kind: Kind,
    token: &Token,
) -> Result<(Vec<u8>, art::Format)> {
    let bytes = download_image(transport, url, |_, _| {}, token)?;
    if token.is_canceled() {
        anyhow::bail!("canceled");
    }
    let Some(format) = art::detect(&bytes).filter(|format| kind.accepts(*format)) else {
        anyhow::bail!("it isn't a {} image", art::accepted(kind));
    };
    Ok((bytes, format))
}

/// Downloads and publishes one image without replacing anything. False when
/// the kind got art in the meantime.
fn store(
    paths: &Paths,
    request: &Request<'_>,
    kind: Kind,
    url: &str,
    identity: EnvironmentIdentity,
    token: &Token,
) -> Result<bool> {
    let (bytes, format) = fetch_image(request.transport, url, kind, token)?;
    let stored = art::publish_source(
        paths,
        request.name,
        None,
        kind,
        &bytes,
        format,
        Source::Gog(request.gog_id),
        false,
        // Checked again under the art lock, so a cancel that came while
        // waiting for it publishes nothing.
        Some(token),
        identity,
    )?;
    Ok(stored.is_some())
}

/// Fills kinds GOG has no image for from SteamGridDB; see `fill_from_steamgriddb`.
fn steamgriddb(
    paths: &Paths,
    request: &Request<'_>,
    kinds: &[Kind],
    identity: EnvironmentIdentity,
    token: &Token,
    report: &mut Report,
) {
    let Some(key) = request.steamgriddb_key else {
        return;
    };
    let game = Lookup {
        name: request.name,
        title: request.title,
        key,
        language: request.language,
        transport: request.transport,
    };
    fill_from_steamgriddb(
        paths,
        &game,
        kinds,
        identity,
        token,
        &mut report.art,
        &mut report.notes,
    );
}

/// What it takes to find a game's art on SteamGridDB.
pub(crate) struct Lookup<'a> {
    pub name: &'a str,
    /// The game's title, matched exactly when the environment has no saved
    /// SteamGridDB game.
    pub title: &'a str,
    pub key: &'a str,
    pub language: &'a str,
    pub transport: &'a dyn Transport,
}

/// Fills `kinds` from SteamGridDB, in the game the environment already has
/// saved, or the one titled exactly like this game. Shared by the stores
/// that have no image for a kind, so each says the same things.
pub(crate) fn fill_from_steamgriddb(
    paths: &Paths,
    lookup: &Lookup<'_>,
    kinds: &[Kind],
    identity: EnvironmentIdentity,
    token: &Token,
    filled: &mut Vec<Filled>,
    notes: &mut Vec<Message>,
) {
    if kinds.is_empty() {
        return;
    }
    // Before the search, which can't be interrupted and whose failure would
    // otherwise be reported instead of the cancel.
    if token.is_canceled() {
        for kind in kinds {
            notes.push(Text::plain(canceled(&format!("{kind} artwork"))).into());
        }
        return;
    }
    let name = lookup.name;
    let title = lookup.title;
    let api = Api::new(lookup.transport, lookup.key);
    let mut note = |text: String| notes.push(Text::plain(text).into());
    let game = match art::saved_game(paths, name) {
        Ok(Some(game)) => game,
        Ok(None) => {
            let games = match api.search(title) {
                Ok(games) => games,
                Err(error) => {
                    note(format!("Couldn't search SteamGridDB: {error}"));
                    return;
                }
            };
            let title = title.trim();
            let Some(game) = games
                .iter()
                .find(|game| game.name.trim().eq_ignore_ascii_case(title))
            else {
                note(format!("SteamGridDB has no game titled {title}."));
                return;
            };
            // The search can't be interrupted, so a cancel that came
            // meanwhile is honored before saving anything.
            if token.is_canceled() {
                for kind in kinds {
                    note(canceled(&format!("{kind} artwork")));
                }
                return;
            }
            if let Err(error) = art::save_game_for(paths, name, game.id, identity, Some(token)) {
                if token.is_canceled() {
                    for kind in kinds {
                        note(canceled(&format!("{kind} artwork")));
                    }
                } else {
                    note(format!("Couldn't save the SteamGridDB game: {error}"));
                }
                return;
            }
            game.id
        }
        Err(error) => {
            note(format!("Skipped SteamGridDB artwork: {error}"));
            return;
        }
    };
    for &kind in kinds {
        if token.is_canceled() {
            note(canceled(&format!("{kind} artwork")));
            continue;
        }
        match art_fetch::fetch_kind_for(
            paths,
            name,
            None,
            kind,
            &api,
            game,
            lookup.language,
            Mode::Fill,
            identity,
            token,
        ) {
            Err(_) if token.is_canceled() => note(canceled(&format!("{kind} artwork"))),
            Ok(Fetched::Stored { asset, .. }) => filled.push(Filled {
                kind,
                source: Source::SteamGridDb(asset),
            }),
            Ok(Fetched::NoneFound) => {
                note(format!("SteamGridDB has no {kind} artwork for {title}."));
            }
            Ok(Fetched::Skipped { .. } | Fetched::AssetNotFound) => {}
            Err(error) => note(format!(
                "Couldn't fetch {kind} artwork from SteamGridDB: {error}"
            )),
        }
    }
}

#[cfg(test)]
mod tests;
