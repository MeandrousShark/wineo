//! The builds GOG offers for a Galaxy game, read only: what `--builds`
//! lists, and what a version picker offers.

use anyhow::Result;
use wineo_gog::{Builds, Secret};

use super::install::{self, GalaxyError};
use super::private;
use super::record::Follow;
use crate::environment::Environment;
use crate::gog::account::Session;
use crate::gog::folder::{Platform, Track};
use crate::gog::migrate::host_only;
use crate::gog::update::UpdateError;
use crate::gog::{names, product};
use crate::paths::Paths;
use crate::text::{Message, Say, Text};

/// One generation 2 build GOG lists, and how it stands against the game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// None for the default branch.
    pub branch: Option<String>,
    pub build: String,
    pub version: Option<String>,
    /// GOG's timestamp for it, as given.
    pub published: Option<String>,
    /// The game has this build installed.
    pub installed: bool,
    /// The first build GOG lists on its branch, which an update goes to.
    pub latest: bool,
    /// The game is pinned to it.
    pub pinned: bool,
    /// It is on a branch other than the default one that the game follows.
    pub followed: bool,
    /// It is on a private branch, listed with a password.
    pub private: bool,
}

impl Listed {
    /// The day it was published, like `2026-06-16`.
    pub fn published_date(&self) -> Option<&str> {
        let date = self.published.as_deref()?.get(..10)?;
        let digits = |range: std::ops::Range<usize>| {
            date.get(range)
                .is_some_and(|part| part.bytes().all(|byte| byte.is_ascii_digit()))
        };
        (digits(0..4)
            && date.get(4..5) == Some("-")
            && digits(5..7)
            && date.get(7..8) == Some("-")
            && digits(8..10))
        .then_some(date)
    }

    /// The marks that apply, in the order a listing shows them.
    pub fn marks(&self) -> Vec<&'static str> {
        [
            (self.installed, "installed"),
            (self.latest, "latest"),
            (self.pinned, "pinned"),
            (self.followed, "followed"),
            (self.private, "private"),
        ]
        .into_iter()
        .filter_map(|(on, mark)| on.then_some(mark))
        .collect()
    }
}

/// The builds GOG lists for one game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listing {
    pub environment: String,
    pub gog_id: u64,
    pub title: String,
    /// What the game follows now.
    pub follow: Follow,
    /// The base game's installed build.
    pub installed: Option<String>,
    /// Whether GOG says the game has branches only a password lists.
    pub private_branches: bool,
    /// The default branch first, then each other branch in the order GOG
    /// lists it; newest first within each branch.
    pub builds: Vec<Listed>,
    pub warnings: Vec<Message>,
}

/// Lists the generation 2 builds GOG offers for `name`'s Galaxy game.
/// Reads only, apart from GOG's product details cache (unless `read_only`)
/// and a renewed login.
///
/// A private branch's builds are listed when its password is saved, and
/// `entered` gives one for this call, as `(branch, password)`, which is saved
/// once GOG lists the branch with it (unless `read_only`). A saved password
/// that doesn't list its branch is removed (unless `read_only`) and said so
/// in the warnings.
///
/// An installer-tracked game has no builds to list: `UpdateError::NotGalaxy`.
pub fn list(
    paths: &Paths,
    session: &mut Session,
    name: &str,
    entered: Option<(&str, &Secret)>,
    refresh: bool,
    read_only: bool,
) -> Result<Listing> {
    host_only(paths)?;
    Environment::ensure_exists(paths, name)?;
    let mut state = crate::gog::update::game_of(paths, name)?;
    let committed = state.committed.clone().say(|| {
        // TODO 4b: a message shared with update.rs and apply.rs.
        Text::plain(format!("{name}'s GOG install hasn't started."))
    })?;
    if committed.track != Track::Galaxy {
        return Err(UpdateError::NotGalaxy {
            name: name.to_owned(),
            windows: committed.platform == Platform::Windows,
        }
        .into());
    }
    if committed.platform != Platform::Windows {
        return Err(GalaxyError::NotWindows.into());
    }
    // A build another tool installed counts, without being recorded.
    if state.journal.is_none()
        && state.owner.is_some()
        && let Some(seen) = crate::gog::update::seen_build(&state)
    {
        state.committed = Some(seen.committed);
    }
    let gog_id = committed.gog_id;
    let mut warnings = Vec::new();
    let title = match product::load_with(paths, session.client(), gog_id, refresh, !read_only) {
        Ok(details) => {
            warnings.extend(details.warning);
            Some(details.product.title).filter(|title| !title.is_empty())
        }
        Err(_) => None,
    }
    .or_else(|| names::product_names(&state.folder).get(&gog_id).cloned())
    .unwrap_or_else(|| format!("GOG game {gog_id}"));
    let public = match install::builds_of(session, gog_id, None, None) {
        Ok(fetched) => Some(fetched.builds),
        // No content system for the game: nothing to list.
        Err(error)
            if error
                .downcast_ref::<wineo_gog::Error>()
                .is_some_and(|error| error.kind() == wineo_gog::ErrorKind::Status(404)) =>
        {
            None
        }
        Err(error) => return Err(error),
    };
    let mut builds = public.unwrap_or(Builds {
        items: Vec::new(),
        has_private_branches: false,
    });
    let public_branches: Vec<Option<String>> = builds
        .items
        .iter()
        .map(|build| build.branch.clone())
        .collect();
    // The saved passwords, with an entered one taking the place of the one
    // saved for its branch.
    let mut passwords: Vec<(String, bool)> = session
        .branch_passwords(gog_id)?
        .into_iter()
        .map(|(branch, _)| (branch, false))
        .collect();
    if let Some((branch, _)) = entered {
        passwords.retain(|(saved, _)| saved != branch);
        passwords.push((branch.to_owned(), true));
    }
    passwords.sort();
    let game = private::Game {
        title: &title,
        gog_id,
        name: Some(name),
    };
    let mut private_branches: Vec<String> = Vec::new();
    // Nothing is asked of a branch the public list already has.
    for (branch, is_entered) in passwords
        .into_iter()
        .filter(|(branch, _)| !public_branches.contains(&Some(branch.clone())))
    {
        let password = entered.filter(|_| is_entered).map(|(_, password)| password);
        let fetched = install::builds_of(session, gog_id, Some(&branch), password)?;
        if fetched.lists(&branch) {
            warnings.extend(fetched.accept(session, &game, &branch, read_only));
            builds.items.extend(
                fetched
                    .builds
                    .items
                    .into_iter()
                    .filter(|build| build.branch.as_deref() == Some(branch.as_str())),
            );
            private_branches.push(branch);
        } else {
            // Said the same whether it was typed or saved: GOG can't tell
            // either from a branch that isn't there.
            warnings.push(Message::top_error(&GalaxyError::Refused {
                title: title.clone(),
                branch: branch.clone(),
            }));
            if !read_only && let Err(error) = fetched.forget_refused(session, gog_id, &branch) {
                warnings.push(
                    // TODO 4b: a message shared with update.rs.
                    Text::plain(format!(
                        "Couldn't remove the saved password for branch {branch}: {error}"
                    ))
                    .into(),
                );
            }
        }
    }
    let follow = super::follow_of(paths, &state.folder);
    let installed = state
        .committed
        .as_ref()
        .and_then(crate::gog::update::base_build)
        .map(str::to_owned);

    let mut branches: Vec<Option<&str>> = vec![None];
    for build in &builds.items {
        if build.generation == Some(2) && !branches.contains(&build.branch.as_deref()) {
            branches.push(build.branch.as_deref());
        }
    }
    let mut listed = Vec::new();
    for branch in branches {
        let mut first = true;
        for build in builds
            .items
            .iter()
            .filter(|build| build.generation == Some(2) && build.branch.as_deref() == branch)
        {
            listed.push(Listed {
                branch: build.branch.clone(),
                build: build.build_id.clone(),
                version: build.version_name.clone().filter(|name| !name.is_empty()),
                published: build.date_published.clone(),
                installed: installed.as_deref() == Some(build.build_id.as_str()),
                latest: std::mem::take(&mut first),
                pinned: follow.pinned.as_deref() == Some(build.build_id.as_str()),
                followed: branch.is_some() && follow.branch.as_deref() == branch,
                private: branch
                    .is_some_and(|branch| private_branches.iter().any(|name| name == branch)),
            });
        }
    }
    Ok(Listing {
        environment: name.to_owned(),
        gog_id,
        title,
        follow,
        installed,
        private_branches: builds.has_private_branches,
        builds: listed,
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listed(published: Option<&str>) -> Listed {
        Listed {
            branch: None,
            build: "1".to_owned(),
            version: None,
            published: published.map(str::to_owned),
            installed: true,
            latest: true,
            pinned: false,
            followed: false,
            private: false,
        }
    }

    #[test]
    fn the_published_day_is_the_date_part_of_gogs_timestamp() {
        assert_eq!(
            listed(Some("2026-06-16T10:00:00+00:00")).published_date(),
            Some("2026-06-16")
        );
        assert_eq!(
            listed(Some("2026-01-02T03:04:05+0000")).published_date(),
            Some("2026-01-02")
        );
        assert_eq!(listed(Some("sometime")).published_date(), None);
        assert_eq!(listed(None).published_date(), None);
    }

    #[test]
    fn marks_come_in_a_fixed_order() {
        let mut build = listed(None);
        assert_eq!(build.marks(), ["installed", "latest"]);
        build.pinned = true;
        build.followed = true;
        assert_eq!(build.marks(), ["installed", "latest", "pinned", "followed"]);
    }
}
