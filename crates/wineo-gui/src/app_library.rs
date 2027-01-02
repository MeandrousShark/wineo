//! Reloading the library and merging what a reload or rescan found.

use iced::Task;
use wineo_core::library::{self as saved, RecordChanges};
use wineo_core::paths::Paths;
use wineo_core::steam::Discovery;

use crate::language::{Saying, tr};
use crate::library::{Card, Loaded, load_library_and_saved};
use crate::{App, Message, order, rescan, sidebar, task, trash_page};

impl App {
    pub(crate) fn reload_library(&mut self) -> Task<Message> {
        self.library_generation = self.library_generation.wrapping_add(1);
        self.shown.reloading_library();
        let generation = self.library_generation;
        let (paths, capabilities) = (self.paths.clone(), self.capabilities);
        let watch = self.shown.clone();
        let revisions = self.shown.revisions();
        task::blocking_value(
            move || {
                let (loaded, saved) = load_library_and_saved(&paths, capabilities, watch.genres());
                let scan = rescan::Scan {
                    revisions,
                    presets: rescan::presets_of(&saved),
                    lookup: rescan::lookup_of(&saved),
                    ..rescan::Scan::default()
                };
                (loaded.map_err(|e| Saying::top_of(&e)), saved.problem, scan)
            },
            move |result| {
                let (loaded, problem, scan) = match result {
                    Ok(read) => read,
                    Err(error) => return Message::LibraryReloaded(generation, Err(error)),
                };
                let library = match loaded {
                    Ok(Loaded { cards, discovery }) => {
                        Message::LibraryScanned(generation, Box::new(discovery), Ok(cards), problem)
                    }
                    Err(error) => Message::LibraryRead(generation, Err(error), problem),
                };
                Message::LibrarySaved(Box::new(scan), Box::new(library))
            },
        )
    }

    /// A library reload unless one is already in flight.
    pub(crate) fn reload_library_once(&mut self) -> Task<Message> {
        if self.refreshing {
            Task::none()
        } else {
            self.refreshing = true;
            self.reload_library()
        }
    }

    pub(crate) fn reload_badge(&mut self) -> Task<Message> {
        self.trash_generation = self.trash_generation.wrapping_add(1);
        self.shown.reloading_trash();
        let generation = self.trash_generation;
        Self::load_trash_badge(self.paths.clone(), move |badge| {
            Message::TrashReloaded(generation, badge)
        })
    }

    /// Applies what a periodic rescan found changed. An explicit reload in
    /// flight wins, and the next rescan compares against its result.
    pub(crate) fn rescanned(&mut self, scan: rescan::Scan) -> Task<Message> {
        let scan = self.shown.current(scan);
        // Loaded already reloads the open Art page.
        let art = match (&scan.library, &scan.art) {
            (None, Some(art)) if self.art_page.as_ref() == Some(&art.name) => {
                let cards = self.cards.clone();
                self.refresh_art(&cards)
            }
            _ => Task::none(),
        };
        if let Some(problem) = scan.problem {
            self.problem_read(problem);
        }
        // A reload that read before this can't put back what it had of them.
        if scan.lookup.is_some() || scan.presets.is_some() {
            self.shown.reloading_library();
        }
        self.saved_read(scan.lookup, scan.presets);
        let library = match scan.library {
            Some(result) if !self.refreshing => self.update(Message::Loaded(result)),
            _ => Task::none(),
        };
        let trash = match scan.trash {
            _ if self.trash_refreshing => Task::none(),
            Some(rescan::Trash::Page(snapshot)) if self.section == sidebar::Section::Trash => {
                trash_page::update(
                    self,
                    trash_page::Event::Loaded(self.trash_generation, snapshot),
                )
            }
            Some(rescan::Trash::Badge(badge)) if self.section != sidebar::Section::Trash => {
                self.update(Message::TrashBadgeLoaded(badge))
            }
            _ => Task::none(),
        };
        let recording = scan
            .discovery
            .map_or_else(Task::none, |discovery| self.discovery_read(discovery));
        let details = scan
            .details
            .map_or_else(Task::none, |details| self.details_rescanned(details));
        Task::batch([library, trash, art, recording, details])
    }

    /// Takes `[details]` and the presets from a read of `library.toml`.
    pub(crate) fn saved_read(
        &mut self,
        lookup: Option<saved::Details>,
        presets: Option<crate::presets::List>,
    ) {
        if let Some(details) = lookup {
            self.set_lookup(details);
        }
        if let Some(presets) = presets {
            self.presets_read(presets);
        }
    }

    /// Has the rescan compare against `discovery`, and records what it
    /// proposes: reads never write, so this is where the record catches up.
    /// A write already running leaves this one to the scan after it.
    pub(crate) fn discovery_read(&mut self, discovery: Discovery) -> Task<Message> {
        // Nothing to offer, import, or record where Steam isn't available.
        if !self.can(wineo_core::capabilities::Feature::Steam) {
            self.shown.show_discovery(discovery);
            return Task::none();
        }
        let proposed = discovery.proposed.clone();
        let auto_import = self.auto_import_read(&discovery);
        self.steam_nudge.show(discovery.pending.clone());
        self.shown.show_discovery(discovery);
        if proposed.is_empty() || self.steam_record.writing {
            return auto_import;
        }
        self.steam_record.writing = true;
        let (paths, watch) = (self.paths.clone(), self.shown.clone());
        let recording = task::blocking(
            move || write_steam_record(&paths, &watch, &proposed),
            Message::SteamRecorded,
        );
        Task::batch([recording, auto_import])
    }

    /// What's written can't be mistaken for an outside change, since reads
    /// from before it are dropped. A failure leaves everything as it was, and
    /// says so once however many scans it lasts.
    pub(crate) fn steam_recorded(&mut self, result: Result<(), Saying>) -> Task<Message> {
        self.steam_record.writing = false;
        self.shown.discovery_due();
        match result {
            Ok(()) => {
                self.steam_record.warned = false;
                self.steam_auto.recovered();
                self.outdate_reads()
            }
            Err(error) => {
                if !self.steam_record.warned {
                    self.steam_record.warned = true;
                    self.flag_notice(
                        error.framed(|error| tr!("steam-record-failed", error = error)),
                    );
                }
                Task::none()
            }
        }
    }

    /// Shows or clears the banner for `library.toml`, and has the rescan
    /// compare against it.
    pub(crate) fn problem_read(&mut self, problem: Option<wineo_core::library::Problem>) {
        self.shown.show_problem(problem.clone());
        self.library_problem = problem;
    }

    /// `merge_checked` for tests, which don't run the checks it schedules.
    #[cfg(test)]
    pub(crate) fn merge(&mut self, cards: Vec<Card>) {
        let _ = self.merge_checked(cards);
    }

    /// Shows `cards`, and checks again each GOG game whose own folder now
    /// says something new about it, and each Epic game whose record does:
    /// that is newer than anything asked of the store before, so the app
    /// forgets it, and the check puts the Update row back.
    pub(crate) fn merge_checked(&mut self, cards: Vec<Card>) -> Task<Message> {
        let changed = crate::gog_library::local_changes(&self.cards, &cards);
        let epic = crate::epic_library::local_changes(&self.cards, &cards);
        let settled = self.merge_cards(cards);
        let epic_rechecks = Task::batch(epic.into_iter().map(|name| {
            self.epic_updates.changed(&name);
            crate::epic_library::recheck(self, name)
        }));
        let rechecks = Task::batch(changed.into_iter().map(|(name, check)| {
            self.gog_updates.changed(&name);
            if check {
                crate::gog_library::recheck(self, name)
            } else {
                Task::none()
            }
        }));
        Task::batch([settled, rechecks, epic_rechecks, self.recheck_switch()])
    }

    /// Shows `cards`, and returns the scroll a motion it settled was
    /// waiting for.
    fn merge_cards(&mut self, mut cards: Vec<Card>) -> Task<Message> {
        self.lookup_cards_changed(&cards);
        self.tag_writes.reconcile(&mut cards);
        self.progress_writes.reconcile(&mut cards);
        self.order.carry(&self.cards, &cards);
        let filters = self.filters_holding_open(&cards);
        // A rescan that changed nothing the order reads keeps the order.
        let new_order = (filters != self.filters
            || self.cards.len() != cards.len()
            || !self
                .cards
                .iter()
                .zip(&cards)
                .all(|(old, new)| order::same_inputs(old, new, self.group)))
        .then(|| {
            order::Order::sorted(
                order::Of {
                    cards: &cards,
                    search: &self.search,
                    query: self.query,
                    filters: &filters,
                    group: self.group,
                    collapsed: &self.collapsed,
                },
                self.order.prepared(),
            )
        });
        let layout_changed = new_order.as_ref().is_some_and(|built| {
            let indices = built.indices();
            let old = self.filtered();
            old.len() != indices.len()
                || old.iter().zip(indices).any(|(old, &index)| {
                    old.name != cards[index].name || old.display_title != cards[index].display_title
                })
                // A game can change sections without moving in the flat
                // order, like a State section on a launch.
                || !built.same_sections(&self.order.sections(self.order_inputs()), &self.cards, &cards)
        });
        if self
            .selected
            .as_ref()
            .is_some_and(|name| !cards.iter().any(|card| &card.name == name))
        {
            self.selected = None;
            self.close_panel();
        }
        if let Some(card) = self
            .selected
            .as_ref()
            .and_then(|name| cards.iter().find(|card| &card.name == name))
            && self
                .target
                .as_ref()
                .is_some_and(|target| !card.targets.contains(target))
        {
            self.target = card.default_target.clone();
        }
        self.shown.show_library(Ok(cards.clone()));
        self.cards = cards;
        self.filters = filters;
        let of = order::Of {
            cards: &self.cards,
            search: &self.search,
            query: self.query,
            filters: &self.filters,
            group: self.group,
            collapsed: &self.collapsed,
        };
        match new_order {
            Some(built) => self.order.replace(built, of),
            None => self.order.keep(of),
        }
        self.prune_marks();
        self.refresh_facts();
        if layout_changed {
            // Settles a transition in flight too.
            self.snap_grid();
            self.collapse.reset();
        } else {
            let places = self.grid_places();
            self.grid_motion.scale_to(&places);
        }

        self.current_art = self
            .cards
            .iter()
            .flat_map(|card| {
                card.art.iter().chain(
                    card.panel_art
                        .values()
                        .flat_map(|art| art.hero.iter().chain(art.logo.iter())),
                )
            })
            .map(|art| (art.path.clone(), art.identity))
            .collect();
        self.images
            .retain(|(art, _)| self.current_art.get(&art.path) == Some(&art.identity));
        self.loading
            .retain(|((art, _), _)| self.current_art.get(&art.path) == Some(&art.identity));
        self.failed_images
            .retain(|(art, _)| self.current_art.get(&art.path) == Some(&art.identity));
        self.error = None;
        self.motion_ended(true)
    }

    pub(crate) fn refresh(&mut self) -> Task<Message> {
        self.steam_auto.try_again();
        let library = self.reload_library_once();
        let badge = if self.trash_refreshing {
            Task::none()
        } else {
            self.trash_refreshing = true;
            if self.section == sidebar::Section::Trash {
                self.reload_trash_page()
            } else {
                self.reload_badge()
            }
        };
        Task::batch([library, badge, self.settings_tick()])
    }

    pub(crate) fn cards_loaded(&mut self, cards: Vec<Card>) -> Task<Message> {
        // A full read is newer than what the tray's poll last saw.
        self.tray.polled = None;
        self.tray.played.clear();
        if self
            .tray
            .held_error
            .as_ref()
            .is_some_and(|(name, _)| !cards.iter().any(|card| &card.name == name))
        {
            self.tray.held_error = None;
        }
        self.runner_switch.drop_gone(&cards);
        self.reread_details();
        self.refreshing = false;
        self.loaded = true;
        if self.hook_stop_confirm.as_ref().is_some_and(|name| {
            !cards.iter().any(|card| {
                &card.name == name
                    && card.busy_holder
                        == Some(wineo_core::operation::Operation::Hook(
                            wineo_core::hooks::Phase::After,
                        ))
            })
        }) {
            self.hook_stop_confirm = None;
            self.hook_stop_identity = None;
        }
        self.import_toast.resolve(&cards);
        let art = self.refresh_art(&cards);
        let checks = self.merge_checked(cards);
        self.forget_stopped();
        let warning = self.recheck_start_warning();
        Task::batch([
            warning,
            art,
            checks,
            self.load_visible_art(),
            self.load_panel_art(),
        ])
    }
}

/// Where the record's writes stand.
#[derive(Debug, Default)]
pub(crate) struct SteamRecordWrites {
    writing: bool,
    /// The current run of failures has been shown.
    warned: bool,
}

impl SteamRecordWrites {
    #[cfg(test)]
    pub(crate) fn writing(&self) -> bool {
        self.writing
    }
}

/// One write of what a scan proposed, then the rescan's cache rereads the file.
pub(crate) fn write_steam_record(
    paths: &Paths,
    watch: &rescan::Watch,
    proposed: &RecordChanges,
) -> Result<(), Saying> {
    let result = saved::apply_changes(paths, proposed);
    watch.refresh_library(paths);
    result.map(|_| ()).map_err(|error| Saying::top(&error))
}
