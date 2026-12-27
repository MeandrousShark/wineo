//! Changing every marked game at once: adding or removing a tag, favoriting,
//! or hiding. The cards change at once, each game is written off the UI
//! thread, and the ones that fail go back. One card's favorite and hidden
//! toggles share the queue here. Tags go through core's
//! `change_tags`, the flags through `set_favorite_for` and `set_hidden_for`.

use std::collections::BTreeMap;

use iced::Task;
use jiff::Timestamp;
use wineo_core::error::Error;
use wineo_core::library::{self, Guarded};
use wineo_core::paths::Paths;
use wineo_core::settings::{self, TagChange};

use crate::language::{Saying, tr};
use crate::library::Card;
use crate::library_actions::Flag;
use crate::{App, Message, rescan};

/// How many failed games a notice names before it counts the rest.
const NAMED_FAILURES: usize = 3;

/// What a batch changes on each game. For a tag the value is whether the
/// game has it, for a flag whether it's set.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Change {
    Tag(String),
    Flag(Flag),
}

impl Change {
    /// Whether `card` has this change's value now.
    fn present(&self, card: &Card) -> bool {
        match self {
            Self::Tag(tag) => has_tag(card, tag),
            Self::Flag(flag) => flag.of(card),
        }
    }

    fn set(&self, card: &mut Card, value: bool) {
        match self {
            Self::Tag(tag) => set_tag(card, tag, value),
            Self::Flag(flag) => flag.set(card, value),
        }
    }
}

/// The writes in flight, one per game and change. A change made meanwhile is
/// written when the one in flight returns, so the last state wins.
#[derive(Debug, Default)]
pub(crate) struct Writes(BTreeMap<(String, Change), Pending>);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Pending {
    /// The card's `added` when it was changed, so a removed and recreated
    /// environment of the same name gets none of the old change.
    pub(crate) added: Option<Timestamp>,
    /// The value being written: whether the game has the tag, or the flag.
    pub(crate) writing: bool,
    /// What to write once `writing` lands, when the window wants otherwise.
    pub(crate) next: Option<bool>,
}

impl Pending {
    fn wanted(self) -> bool {
        self.next.unwrap_or(self.writing)
    }
}

impl Writes {
    /// A write is in flight, which closing the window waits for.
    pub(crate) fn pending(&self) -> bool {
        !self.0.is_empty()
    }

    /// Records that `value` is wanted, and says whether to write it now. A
    /// write already in flight for this environment queues it instead.
    pub(crate) fn start(
        &mut self,
        name: &str,
        added: Option<Timestamp>,
        change: &Change,
        value: bool,
    ) -> bool {
        let key = (name.to_owned(), change.clone());
        if let Some(pending) = self.0.get_mut(&key)
            && pending.added == added
        {
            pending.next = (value != pending.writing).then_some(value);
            return false;
        }
        // Any other write of this name was for an environment that's gone,
        // so its reply no longer matches and is ignored.
        self.0.insert(
            key,
            Pending {
                added,
                writing: value,
                next: None,
            },
        );
        true
    }

    /// Ends the write a reply is for and gives what was queued behind it.
    /// None when the reply is for an environment that has since left the
    /// library.
    pub(crate) fn landed(
        &mut self,
        name: &str,
        added: Option<Timestamp>,
        change: &Change,
    ) -> Option<Option<bool>> {
        let key = (name.to_owned(), change.clone());
        if self.0.get(&key)?.added != added {
            return None;
        }
        self.0.remove(&key).map(|pending| pending.next)
    }

    pub(crate) fn flags_pending(&self) -> bool {
        self.0
            .keys()
            .any(|(_, change)| matches!(change, Change::Flag(_)))
    }

    pub(crate) fn tags_pending(&self) -> bool {
        self.0
            .keys()
            .any(|(_, change)| matches!(change, Change::Tag(_)))
    }

    #[cfg(test)]
    pub(crate) fn get(&self, name: &str, tag: &str) -> Option<Pending> {
        self.get_change(name, &Change::Tag(tag.to_owned()))
    }

    #[cfg(test)]
    pub(crate) fn get_flag(&self, name: &str, flag: Flag) -> Option<Pending> {
        self.get_change(name, &Change::Flag(flag))
    }

    #[cfg(test)]
    fn get_change(&self, name: &str, change: &Change) -> Option<Pending> {
        self.0.get(&(name.to_owned(), change.clone())).copied()
    }

    /// Matches the writes to cards just read. A write whose environment is
    /// gone, or was removed and made again, is forgotten: its queued change
    /// never starts and its reply is ignored. The rest put the window's
    /// choice over the cards, so a read made before a write landed doesn't
    /// undo it on screen meanwhile.
    pub(crate) fn reconcile(&mut self, cards: &mut [Card]) {
        self.0.retain(|(name, change), pending| {
            match cards
                .iter_mut()
                .find(|card| &card.name == name && card.added == pending.added)
            {
                Some(card) => {
                    change.set(card, pending.wanted());
                    true
                }
                None => false,
            }
        });
    }
}

/// Whether `card` has `tag`.
pub(crate) fn has_tag(card: &Card, tag: &str) -> bool {
    card.tags.iter().any(|existing| existing == tag)
}

/// Adds `tag` at the end, where core appends it, or removes it.
fn set_tag(card: &mut Card, tag: &str, value: bool) {
    if value {
        if !has_tag(card, tag) {
            card.tags.push(tag.to_owned());
        }
    } else {
        card.tags.retain(|existing| existing != tag);
    }
}

/// One game's write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// The config has the tag as asked, whether it was written or already so.
    Done,
    /// The environment was gone by the time its write ran.
    Gone,
}

#[derive(Debug, Clone)]
pub(crate) struct Saved {
    pub(crate) change: Change,
    /// Whether the batch added the tag, or set the flag.
    pub(crate) value: bool,
    /// Each game in the batch, with its `added` when the change was made.
    pub(crate) games: Vec<(String, Option<Timestamp>)>,
    /// One result per game, in order, or why the worker gave none.
    pub(crate) results: Result<Vec<Result<Outcome, Saying>>, Saying>,
}

/// Makes `change` on each of `games` in turn. Each stands alone, so one that
/// fails leaves the rest changed, as with `wineo tag`.
pub(crate) fn save(
    paths: &Paths,
    watch: &rescan::Watch,
    games: &[(String, Option<Timestamp>)],
    change: &Change,
    value: bool,
) -> Vec<Result<Outcome, Saying>> {
    let results = games
        .iter()
        .map(|(name, added)| {
            let written = match change {
                Change::Tag(tag) => write_tag(paths, name, tag, value),
                Change::Flag(flag) => write_flag(paths, name, *added, *flag, value),
            };
            match written {
                Ok(outcome) => Ok(outcome),
                // A parse error spans lines, which a notice can't.
                Err(error) => Err(crate::sort_control::error_text(paths, &error).one_line()),
            }
        })
        .collect();
    if matches!(change, Change::Flag(_)) {
        // Whether the writes saved or not, so the rescan's cache never holds
        // a value that wasn't saved.
        watch.refresh_library(paths);
    }
    results
}

fn write_tag(paths: &Paths, name: &str, tag: &str, value: bool) -> Result<Outcome, Error> {
    let change = if value {
        TagChange::Add(tag)
    } else {
        TagChange::Remove(tag)
    };
    match settings::change_tags(paths, name, change) {
        Ok(_) => Ok(Outcome::Done),
        Err(Error::UnknownEnvironment(_)) => Ok(Outcome::Gone),
        Err(error) => Err(error),
    }
}

/// The `added` check happens in core under the library lock, so a game
/// removed or recreated since the window read it is `Gone`.
fn write_flag(
    paths: &Paths,
    name: &str,
    added: Option<Timestamp>,
    flag: Flag,
    value: bool,
) -> Result<Outcome, Error> {
    let guarded = match flag {
        Flag::Favorite => library::set_favorite_for(paths, name, added, value),
        Flag::Hidden => library::set_hidden_for(paths, name, added, value),
    }?;
    Ok(match guarded {
        Guarded::Set(_) => Outcome::Done,
        Guarded::Gone => Outcome::Gone,
    })
}

/// The notice for a batch setting `change` to `value` where `failed` of
/// `total` games failed, naming them and the first reason. Each action has
/// its own whole sentence, so a language words each its own way.
fn failure_notice(
    change: &Change,
    value: bool,
    failed: &[(String, Saying)],
    total: usize,
) -> Saying {
    let (change, failed) = (change.clone(), failed.to_vec());
    failed[0].1.clone().framed(move |reason| {
        if total == 1 {
            let title = failed[0].0.as_str();
            return match (&change, value) {
                (Change::Tag(_), true) => tr!("bulk-tag-failed", title = title, reason = reason),
                (Change::Tag(_), false) => tr!("bulk-untag-failed", title = title, reason = reason),
                (Change::Flag(Flag::Favorite), true) => {
                    tr!("bulk-favorite-failed", title = title, reason = reason)
                }
                (Change::Flag(Flag::Favorite), false) => {
                    tr!("bulk-unfavorite-failed", title = title, reason = reason)
                }
                (Change::Flag(Flag::Hidden), true) => {
                    tr!("bulk-hide-failed", title = title, reason = reason)
                }
                (Change::Flag(Flag::Hidden), false) => {
                    tr!("bulk-show-failed", title = title, reason = reason)
                }
            };
        }
        let count = failed.len();
        let titles = failed_titles(&failed);
        let titles = titles.as_str();
        match (&change, value) {
            (Change::Tag(_), true) => tr!(
                "bulk-tag-failed-some",
                count = count,
                total = total,
                titles = titles,
                reason = reason
            ),
            (Change::Tag(_), false) => tr!(
                "bulk-untag-failed-some",
                count = count,
                total = total,
                titles = titles,
                reason = reason
            ),
            (Change::Flag(Flag::Favorite), true) => tr!(
                "bulk-favorite-failed-some",
                count = count,
                total = total,
                titles = titles,
                reason = reason
            ),
            (Change::Flag(Flag::Favorite), false) => tr!(
                "bulk-unfavorite-failed-some",
                count = count,
                total = total,
                titles = titles,
                reason = reason
            ),
            (Change::Flag(Flag::Hidden), true) => tr!(
                "bulk-hide-failed-some",
                count = count,
                total = total,
                titles = titles,
                reason = reason
            ),
            (Change::Flag(Flag::Hidden), false) => tr!(
                "bulk-show-failed-some",
                count = count,
                total = total,
                titles = titles,
                reason = reason
            ),
        }
    })
}

/// The first few failed games' titles, and a count of the rest. Each shape
/// is its own whole string, so a translation can order it as it needs.
pub(crate) fn failed_titles(failed: &[(String, Saying)]) -> String {
    let title = |index: usize| failed[index].0.as_str();
    match failed.len() {
        0 => String::new(),
        1 => title(0).to_owned(),
        2 => tr!("failed-titles-two", first = title(0), second = title(1)),
        3 => tr!(
            "failed-titles-three",
            first = title(0),
            second = title(1),
            third = title(2)
        ),
        count => tr!(
            "failed-titles-more",
            first = title(0),
            second = title(1),
            third = title(2),
            count = count - NAMED_FAILURES
        ),
    }
}

impl App {
    /// The marked games' cards, in name order.
    pub(crate) fn marked_cards(&self) -> Vec<&Card> {
        let mut cards: Vec<&Card> = self
            .cards
            .iter()
            .filter(|card| self.marked.contains(&card.name))
            .collect();
        // A scan already lists cards by name, which this sort only checks.
        cards.sort_by(|a, b| a.name.cmp(&b.name));
        cards
    }

    /// Adds `tag` to every marked game that lacks it, or removes it from
    /// every one that has it. The cards change at once and the writes run
    /// off the UI thread.
    pub(crate) fn tag_marked(&mut self, tag: &str, value: bool) -> Task<Message> {
        self.change_marked(&Change::Tag(tag.to_owned()), value)
    }

    /// Sets `flag` on every marked game that doesn't have it as `value`.
    pub(crate) fn flag_marked(&mut self, flag: Flag, value: bool) -> Task<Message> {
        self.change_marked(&Change::Flag(flag), value)
    }

    fn change_marked(&mut self, change: &Change, value: bool) -> Task<Message> {
        let targets: Vec<(String, Option<Timestamp>)> = self
            .marked_cards()
            .into_iter()
            .filter(|card| change.present(card) != value)
            .map(|card| (card.name.clone(), card.added))
            .collect();
        if targets.is_empty() {
            return Task::none();
        }
        // Same as a single card's toggle: the banner already says the file
        // can't be used, so nothing is written and nothing changes.
        if matches!(change, Change::Flag(_))
            && let Some(problem) = &self.library_problem
        {
            let refused = Error::LibraryUnreadable {
                newer_version: problem.newer_version,
                source: problem.message().into(),
            };
            let failed: Vec<(String, Saying)> = self
                .marked_cards()
                .into_iter()
                .filter(|card| change.present(card) != value)
                .map(|card| (card.display_title.clone(), Saying::top(&refused)))
                .collect();
            let notice = failure_notice(change, value, &failed, failed.len());
            self.flag_notice(notice);
            return Task::none();
        }
        let mut start = Vec::new();
        for (name, added) in &targets {
            if self.tag_writes.start(name, *added, change, value) {
                start.push((name.clone(), *added));
            }
        }
        let names: Vec<String> = targets.into_iter().map(|(name, _)| name).collect();
        let successor = self.successor_after_hide(&names, change, value);
        let shown = self.show_change(&names, change, value);
        let selection = successor.map_or_else(Task::none, |next| self.select_successor(next));
        let write = self.write_batch(start, change, value);
        Task::batch([shown, selection, write])
    }

    /// The selected card's successor once the batch is shown, when the batch
    /// hides the selected card out of view, as with hiding one card.
    fn successor_after_hide(
        &self,
        names: &[String],
        change: &Change,
        value: bool,
    ) -> Option<crate::library_actions::Successor> {
        if *change != Change::Flag(Flag::Hidden) || !value || self.filters.show_hidden {
            return None;
        }
        let selected = self.selected.as_deref()?;
        if !names.iter().any(|name| name == selected) {
            return None;
        }
        self.successor_after_leaving(|gone| names.iter().any(|name| name == gone))
    }

    fn write_batch(
        &mut self,
        games: Vec<(String, Option<Timestamp>)>,
        change: &Change,
        value: bool,
    ) -> Task<Message> {
        if games.is_empty() {
            return Task::none();
        }
        let paths = self.paths.clone();
        let watch = self.shown.clone();
        let work = games.clone();
        let change = change.clone();
        let reply = change.clone();
        crate::task::blocking_value(
            move || save(&paths, &watch, &work, &change, value),
            move |results| {
                Message::Tags(crate::action_bar::Event::Saved(Saved {
                    change: reply,
                    value,
                    games,
                    results,
                }))
            },
        )
    }

    pub(crate) fn batch_saved(&mut self, saved: Saved) -> Task<Message> {
        let Saved {
            change,
            value,
            games,
            results,
        } = saved;
        let worker = results.as_ref().err().cloned();
        let results = results.unwrap_or_else(|error| vec![Err(error); games.len()]);
        let mut failed = Vec::new();
        let mut back = Vec::new();
        let mut again = Vec::new();
        let mut gone = false;
        for ((name, added), result) in games.iter().zip(results) {
            let Some(next) = self.tag_writes.landed(name, *added, &change) else {
                continue;
            };
            match result {
                Ok(Outcome::Done) => {
                    // Only while the card is still the one it was queued for.
                    if next.is_some()
                        && self
                            .cards
                            .iter()
                            .any(|card| &card.name == name && card.added == *added)
                    {
                        again.push((name.clone(), *added));
                    }
                }
                Ok(Outcome::Gone) => gone = true,
                Err(error) => {
                    // A change queued behind a failed write is dropped too:
                    // the card goes back to what the file has.
                    let title = self
                        .cards
                        .iter()
                        .find(|card| &card.name == name)
                        .map_or(name.as_str(), |card| card.display_title.as_str());
                    failed.push((title.to_owned(), error));
                    back.push(name.clone());
                }
            }
        }
        if self.exiting {
            return Task::none();
        }
        let reads = self.outdate_reads();
        if !failed.is_empty() {
            let notice = failure_notice(&change, value, &failed, games.len());
            self.flag_notice(notice);
        }
        let back = self.show_change(&back, &change, !value);
        // A worker that died may have written some before it did, so the
        // file says which.
        let reload = if worker.is_some() || gone {
            self.reload_library_once()
        } else {
            Task::none()
        };
        // Everything queued behind this batch wants the opposite of it.
        for (name, added) in &again {
            self.tag_writes.start(name, *added, &change, !value);
        }
        let follow = self.write_batch(again, &change, !value);
        Task::batch([reads, back, reload, follow])
    }

    /// Shows `change` as `value` on the cards `names`, as `set_flag` does a
    /// flag. The order is rebuilt, which also drops the marks of games that
    /// a hide takes out of view.
    fn show_change(&mut self, names: &[String], change: &Change, value: bool) -> Task<Message> {
        let before = self.shown_order();
        let mut changed = false;
        for card in self
            .cards
            .iter_mut()
            .filter(|card| names.contains(&card.name))
        {
            if change.present(card) != value {
                change.set(card, value);
                changed = true;
            }
        }
        if !changed {
            Task::none()
        } else if matches!(change, Change::Flag(_)) {
            self.flags_edited(&before)
        } else {
            self.cards_edited(&before)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Change, failed_titles, failure_notice};
    use crate::library_actions::Flag;

    fn failed(titles: &[&str]) -> Vec<(String, crate::language::Saying)> {
        titles
            .iter()
            .map(|title| ((*title).to_owned(), format!("{title} broke").into()))
            .collect()
    }

    #[test]
    fn a_failure_notice_names_the_games_and_the_first_reason() {
        let tag = Change::Tag("rpg".into());
        assert_eq!(
            failure_notice(&tag, true, &failed(&["Hades"]), 1),
            "Couldn't tag Hades: Hades broke"
        );
        assert_eq!(
            failure_notice(&tag, true, &failed(&["Hades", "Celeste"]), 3),
            "Couldn't tag 2 of 3 (Hades, Celeste): Hades broke"
        );
        assert_eq!(
            failure_notice(&tag, false, &failed(&["A", "B", "C", "D", "E"]), 6),
            "Couldn't untag 5 of 6 (A, B, C, and 2 more): A broke"
        );
    }

    #[test]
    fn each_count_of_failed_games_reads_as_a_whole() {
        assert_eq!(failed_titles(&failed(&["A"])), "A");
        assert_eq!(failed_titles(&failed(&["A", "B"])), "A, B");
        assert_eq!(failed_titles(&failed(&["A", "B", "C"])), "A, B, C");
        assert_eq!(
            failed_titles(&failed(&["A", "B", "C", "D"])),
            "A, B, C, and 1 more"
        );
        assert_eq!(
            failed_titles(&failed(&["A", "B", "C", "D", "E", "F", "G"])),
            "A, B, C, and 4 more"
        );
    }

    #[test]
    fn a_notice_gives_only_the_first_reason_when_they_differ() {
        let failed = vec![
            ("Hades".to_owned(), "disk full".into()),
            ("Celeste".to_owned(), "permission denied".into()),
            ("Tunic".to_owned(), "disk full".into()),
            ("Inside".to_owned(), "read-only file system".into()),
        ];
        assert_eq!(
            failure_notice(&Change::Tag("rpg".into()), true, &failed, 5),
            "Couldn't tag 4 of 5 (Hades, Celeste, Tunic, and 1 more): disk full"
        );
    }

    #[test]
    fn each_change_has_its_own_verbs() {
        let one = |change: Change, value| failure_notice(&change, value, &failed(&["A"]), 1);
        let some = |change: Change, value| failure_notice(&change, value, &failed(&["A"]), 2);
        for (change, set, unset) in [
            (Change::Tag("rpg".into()), "tag", "untag"),
            (Change::Flag(Flag::Favorite), "favorite", "unfavorite"),
            (Change::Flag(Flag::Hidden), "hide", "show"),
        ] {
            assert_eq!(
                one(change.clone(), true),
                format!("Couldn't {set} A: A broke")
            );
            assert_eq!(
                one(change.clone(), false),
                format!("Couldn't {unset} A: A broke")
            );
            assert_eq!(
                some(change.clone(), true),
                format!("Couldn't {set} 1 of 2 (A): A broke")
            );
            assert_eq!(
                some(change, false),
                format!("Couldn't {unset} 1 of 2 (A): A broke")
            );
        }
    }

    #[test]
    fn pirate_english_words_each_action_whole() {
        wineo_l10n::with_language("en-x-pirate", || {
            let notice = failure_notice(&Change::Flag(Flag::Hidden), false, &failed(&["A"]), 1);
            assert!(!notice.starts_with("Couldn't show"), "{notice}");
            assert!(
                notice.contains('A') && notice.ends_with("A broke"),
                "{notice}"
            );
            assert_eq!(
                failed_titles(&failed(&["A", "B", "C", "D"])),
                "A, B, C, an' 1 more"
            );
        });
    }
}
