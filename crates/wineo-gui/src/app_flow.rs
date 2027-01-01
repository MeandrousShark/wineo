//! Hosting the Add flow: routing its events and landing in the library when it finishes.

use crate::language::Saying;
use std::ops::ControlFlow;
use std::time::Instant;

use iced::Task;

use crate::library::{Card, Loaded, load_library_and_problem_on};
use crate::{App, Early, Message, flow, sidebar, task};

impl App {
    /// Opens the update page for `name`'s GOG game: an update, or the end
    /// of an interrupted one, or with `options` what the Version picker
    /// chose. Callers decide whether it may start.
    pub(crate) fn open_gog_update(
        &mut self,
        name: String,
        options: Option<wineo_core::gog::update::Options>,
    ) -> Task<Message> {
        if self.settings.is_some() || self.art_page.is_some() || self.flow.is_some() {
            return Task::none();
        }
        self.close_log();
        self.action_menu = None;
        self.flow_generation = self.flow_generation.wrapping_add(1);
        let generation = self.flow_generation;
        // An interrupted Galaxy install is finished by installing the
        // game again, which the update page can't do.
        let galaxy_install = self
            .cards
            .iter()
            .find(|card| card.name == name)
            .filter(|card| options.is_none() && card.finish_update())
            .filter(|_| crate::gog_library::galaxy_install(&self.paths, &name))
            .and_then(|card| {
                Some(flow::Offer {
                    gog_id: card.gog.as_ref()?.gog_id.as_deref()?.parse().ok()?,
                    title: card.display_title.clone(),
                    linux: false,
                    windows: true,
                    unfinished: Some(name.clone()),
                })
            });
        let (page, task) = match (galaxy_install, options) {
            (Some(offer), _) => flow::Page::gog_finish_install(self.paths.clone(), offer),
            (None, Some(options)) => flow::Page::gog_update_with(self.paths.clone(), name, options),
            (None, None) => flow::Page::gog_update(self.paths.clone(), name),
        };
        self.flow = Some(page);
        Task::batch([
            task.map(move |event| Message::Flow(generation, event)),
            iced::advanced::widget::operate(iced::advanced::widget::operation::focusable::unfocus()),
        ])
    }

    pub(crate) fn flow_update(&mut self, generation: u64, event: flow::Event) -> Task<Message> {
        let before = self.flow.as_ref().and_then(flow::Page::rows);
        let task = self.flow_event(generation, event);
        let after = self.flow.as_ref().and_then(flow::Page::rows);
        match crate::focus_button::land(before.as_ref(), after.as_ref()) {
            Some(focus) => Task::batch([task, focus]),
            None => task,
        }
    }

    fn flow_event(&mut self, generation: u64, event: flow::Event) -> Task<Message> {
        if generation != self.flow_generation {
            return Task::none();
        }
        let Some(page) = &mut self.flow else {
            return Task::none();
        };
        let choose_back =
            matches!(page, flow::Page::Choose(_)) && matches!(event, flow::Event::Back);
        let task = page
            .update(event, self.steamgriddb_available)
            .map(move |event| Message::Flow(generation, event));
        // What changed is checked again, so the panel's Update and Version
        // rows say what the game has now.
        let task = match page.take_updated() {
            Some(name) => {
                self.gog_updates.changed(&name);
                Task::batch([task, crate::gog_library::recheck(self, name)])
            }
            None => task,
        };
        let task = match self.flow.as_mut().and_then(flow::Page::take_epic_updated) {
            Some(name) => {
                self.epic_updates.changed(&name);
                Task::batch([task, crate::epic_library::recheck(self, name)])
            }
            None => task,
        };
        let Some(page) = &mut self.flow else {
            return task;
        };
        if self.closing && !page.busy() {
            return task;
        }
        if choose_back {
            self.flow = None;
            return task;
        }
        if let Some(action) = page.take_action() {
            if matches!(action, flow::Action::Choose) {
                self.flow_generation = self.flow_generation.wrapping_add(1);
                self.flow = Some(flow::Page::choose_on(self.paths.clone(), self.capabilities));
                return Task::none();
            }
            self.flow = None;
            self.flow_generation = self.flow_generation.wrapping_add(1);
            if matches!(action, flow::Action::SteamKey) {
                return self.open_steam_key_settings();
            }
            let generation = self.flow_generation;
            let (paths, capabilities) = (self.paths.clone(), self.capabilities);
            let watch = self.shown.clone();
            // An explicit library reload like `reload_library`.
            self.shown.reloading_library();
            return task::blocking(
                move || {
                    load_library_and_problem_on(&paths, capabilities, watch.genres())
                        .0
                        .map_err(|e| Saying::top_of(&e))
                },
                move |read| match read {
                    Ok(Loaded { cards, discovery }) => Message::FlowRead(
                        generation,
                        action.clone(),
                        Box::new(discovery),
                        Ok(cards),
                    ),
                    Err(error) => Message::FlowReturned(generation, action.clone(), Err(error)),
                },
            );
        }
        task
    }

    pub(crate) fn flow_returned(
        &mut self,
        action: flow::Action,
        result: Result<Vec<Card>, Saying>,
    ) -> Task<Message> {
        if self.closing {
            return if self.exit_waits() {
                Task::none()
            } else {
                self.close_window()
            };
        }
        let checks = match result {
            Ok(cards) => self.merge_checked(cards),
            Err(error) => {
                self.shown.show_library(Err(error.clone()));
                self.error = Some(error);
                return Task::none();
            }
        };
        let (name, launch, settings, art) = match action {
            flow::Action::Choose | flow::Action::SteamKey => return checks,
            flow::Action::Library { name, launch } => (name, launch, false, false),
            flow::Action::Settings { name, launch } => (Some(name), launch, true, false),
            flow::Action::Art { name } => (Some(name), false, false, true),
        };
        let Some(name) = name else {
            return checks;
        };
        // An import can start from Checkup, and what it made is in the Library.
        let shown = if self.section == sidebar::Section::Library {
            Task::none()
        } else {
            self.switch_section(sidebar::Section::Library)
        };
        self.search.clear();
        self.reorder();
        // The flow covered the grid, so its cards go straight to their slots.
        self.snap_grid();
        if self.selected.as_deref() != Some(&name) {
            self.close_checkup();
        }
        self.select_game(name.clone());
        let was_open = self.panel_open;
        self.panel_open = true;
        if !was_open {
            self.panel_motion.open(Instant::now());
        }
        self.target = self
            .cards
            .iter()
            .find(|card| card.name == name)
            .and_then(|card| card.default_target.clone());
        self.panel_error = None;
        self.panel_note = None;
        self.show_held_error(&name);
        let mut tasks = vec![
            shown,
            checks,
            self.load_visible_art(),
            self.load_panel_art(),
        ];
        if launch {
            tasks.push(self.start_selected());
        }
        if settings {
            tasks.push(self.open_settings());
            if self
                .cards
                .iter()
                .find(|card| card.name == name)
                .is_some_and(|card| card.targets.is_empty())
                && let Some(page) = &mut self.settings
            {
                page.open_add_after_load = true;
            }
        }
        // Something opened while the library loaded makes this refuse,
        // which leaves the card selected with its panel open.
        if art {
            tasks.push(self.open_art(name));
        }
        Task::batch(tasks)
    }

    pub(crate) fn add_environment(&mut self) -> Early {
        if self.management_busy()
            || self.operation.is_some()
            || self.settings.is_some()
            || self.art_page.is_some()
            || self.flow.is_some()
            || self.section != sidebar::Section::Library
        {
            return ControlFlow::Break(Task::none());
        }
        self.close_log();
        self.action_menu = None;
        self.flow_generation = self.flow_generation.wrapping_add(1);
        self.flow = Some(flow::Page::choose_on(self.paths.clone(), self.capabilities));
        let rows = self.flow.as_ref().and_then(flow::Page::rows);
        ControlFlow::Continue(
            crate::focus_button::land(None, rows.as_ref()).unwrap_or_else(|| {
                iced::advanced::widget::operate(
                    iced::advanced::widget::operation::focusable::unfocus(),
                )
            }),
        )
    }

    pub(crate) fn gog_update_requested(&mut self, name: String) -> Early {
        let enabled = self
            .cards
            .iter()
            .find(|card| card.name == name)
            .is_some_and(|card| {
                (card.finish_update() || self.gog_update_action(&name))
                    && self.gog_update_enabled(card)
            });
        if !enabled {
            return ControlFlow::Break(Task::none());
        }
        ControlFlow::Continue(self.open_gog_update(name, None))
    }

    /// Update or Finish update on an Epic game's card.
    pub(crate) fn epic_update_requested(&mut self, name: String) -> Early {
        let Some(card) = self.cards.iter().find(|card| card.name == name) else {
            return ControlFlow::Break(Task::none());
        };
        let enabled = (card.epic_unfinished() || self.epic_update_action(&name))
            && self.gog_update_enabled(card);
        if !enabled || self.settings.is_some() || self.art_page.is_some() || self.flow.is_some() {
            return ControlFlow::Break(Task::none());
        }
        // An install that stopped after its environment was made is
        // finished by installing again, on the install page.
        let install = card
            .epic
            .as_ref()
            .filter(|epic| epic.unfinished == Some(wineo_core::epic::game::Work::Install))
            .map(|epic| flow::epic_install::Game {
                app: epic.app.clone(),
                title: card.display_title.clone(),
                unfinished: true,
            });
        self.close_log();
        self.action_menu = None;
        self.flow_generation = self.flow_generation.wrapping_add(1);
        let generation = self.flow_generation;
        let (page, task) = match install {
            Some(game) => flow::Page::epic_finish_install(self.paths.clone(), name, game),
            None => flow::Page::epic_update(self.paths.clone(), name),
        };
        self.flow = Some(page);
        ControlFlow::Continue(Task::batch([
            task.map(move |event| Message::Flow(generation, event)),
            iced::advanced::widget::operate(iced::advanced::widget::operation::focusable::unfocus()),
        ]))
    }

    pub(crate) fn clone_environment(&mut self, name: String) -> Early {
        if self.management_busy()
            || !self.transfer_actions(&name)
            || self.operation.is_some()
            || self.remove_reason(&name).is_some()
            || self.settings.is_some()
            || self.art_page.is_some()
            || self.flow.is_some()
        {
            return ControlFlow::Break(Task::none());
        }
        self.close_log();
        self.action_menu = None;
        self.flow_generation = self.flow_generation.wrapping_add(1);
        let generation = self.flow_generation;
        let (page, task) = flow::Page::clone(self.paths.clone(), name);
        self.flow = Some(page);
        ControlFlow::Continue(Task::batch([
            task.map(move |event| Message::Flow(generation, event)),
            iced::advanced::widget::operate(iced::advanced::widget::operation::focusable::unfocus()),
        ]))
    }
}
