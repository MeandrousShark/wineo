//! The button in a runner-not-found error that moves environments to the
//! other CrossOver (plan 0078 Q21), as `wineo runners switch` does, with the
//! terminal's terse result.

use std::collections::HashMap;

use iced::Task;
use wineo_core::capabilities::Capabilities;
use wineo_core::crossover;
use wineo_core::environment::Environment;
use wineo_core::paths::Paths;
use wineo_core::runners::switch::Switched;

use crate::language::{self, Saying, tr};
use crate::library::Card;
use crate::panel::PanelError;
use crate::{App, Message, task};

/// Moving `name`'s runner, and every other environment's on it, from one
/// CrossOver to the other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Offer {
    pub(crate) name: String,
    pub(crate) from: String,
    pub(crate) to: String,
}

/// An offer, and the environment's config as it was read for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Found {
    pub(crate) offer: Offer,
    pub(crate) config: String,
}

/// How a switch that didn't fail ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Done {
    /// What moved and what didn't.
    Moved(Saying),
    /// The offer no longer held when clicked, so nothing moved.
    Stale,
}

/// The app's side: the start error an offer answers, the offer once it's
/// found, a switch in flight, and results whose panel wasn't open.
#[derive(Debug, Default)]
pub(crate) struct Switch {
    /// Bumped by every lookup and whatever ends the offer, so a late lookup
    /// drops.
    generation: u64,
    /// The card and its start error. The offer goes when either does.
    asked: Option<(String, PanelError)>,
    found: Option<Found>,
    /// The card whose button is moving environments now.
    running: Option<String>,
    /// Results of cards whose panel wasn't open, shown when it opens.
    held: HashMap<String, Result<Done, Saying>>,
}

impl Switch {
    /// An offer for `name`, found for the error it already answers.
    #[cfg(test)]
    pub(crate) fn offer_for_test(&mut self, name: &str) {
        self.found = Some(Found {
            offer: Offer {
                name: name.to_owned(),
                from: "crossover-preview".to_owned(),
                to: "crossover".to_owned(),
            },
            config: String::new(),
        });
    }

    fn clear(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.asked = None;
        self.found = None;
    }

    /// Drops the results of cards that are gone.
    pub(crate) fn drop_gone(&mut self, cards: &[Card]) {
        self.held
            .retain(|name, _| cards.iter().any(|card| card.name == *name));
    }
}

/// The offer for an environment on `runner`: only on macOS, only for a
/// CrossOver name `usable` turns down while it takes the other one.
pub(crate) fn offer(
    capabilities: Capabilities,
    name: &str,
    runner: &str,
    usable: impl Fn(&str) -> bool,
) -> Option<Offer> {
    if !capabilities.is_macos() || !crossover::is_name(runner) {
        return None;
    }
    let other = crossover::NAMES
        .into_iter()
        .find(|other| *other != runner)?;
    (!usable(runner) && usable(other)).then(|| Offer {
        name: name.to_owned(),
        from: runner.to_owned(),
        to: other.to_owned(),
    })
}

/// Whether a CrossOver name's app can be used now.
fn usable(name: &str) -> bool {
    matches!(crossover::find(name), crossover::Found::Usable(_))
}

/// `offer` for `name` as its config and `usable` are now.
fn look(
    paths: &Paths,
    capabilities: Capabilities,
    name: &str,
    usable: impl Fn(&str) -> bool,
) -> Option<Found> {
    if !capabilities.is_macos() {
        return None;
    }
    let config = std::fs::read_to_string(paths.environment_config(name)).ok()?;
    let environment = Environment::load(paths, name).ok()?;
    let runner = environment.config.wine()?.runner.clone();
    let offer = offer(capabilities, name, &runner, usable)?;
    Some(Found { offer, config })
}

/// Runs the switch, if `offer` still holds.
fn run(
    paths: &Paths,
    capabilities: Capabilities,
    offer: &Offer,
    usable: impl Fn(&str) -> bool,
) -> Result<Done, Saying> {
    let now = look(paths, capabilities, &offer.name, usable);
    if now.is_none_or(|now| now.offer != *offer) {
        return Ok(Done::Stale);
    }
    let switched = wineo_core::runners::switch::switch(paths, &offer.from, &offer.to)
        .map_err(|error| Saying::of(&error))?;
    Ok(Done::Moved(note(switched, &offer.from, &offer.to)))
}

/// What a switch did, for the panel to word when it draws.
fn note(switched: Switched, from: &str, to: &str) -> Saying {
    let (from, to) = (from.to_owned(), to.to_owned());
    Saying::said(move || words(&switched, &from, &to))
}

/// Words what a switch did as the terminal does.
fn words(switched: &Switched, from: &str, to: &str) -> String {
    if switched.is_empty() {
        return tr!("runner-switch-none", from = from);
    }
    let mut first = tr!("runner-switch-moved", count = switched.moved.len(), to = to);
    if !switched.running.is_empty() {
        first.push(' ');
        first.push_str(&tr!(
            "runner-switch-running",
            count = switched.running.len(),
            names = language::list(&switched.running)
        ));
    }
    let mut lines = vec![first];
    lines.extend(
        switched
            .changed
            .iter()
            .map(|name| tr!("runner-switch-changed", name = name.as_str(), from = from)),
    );
    lines.extend(switched.warned.iter().map(|(name, error)| {
        language::error(error).within(|error| {
            tr!(
                "runner-switch-warned",
                name = name.as_str(),
                to = to,
                error = error
            )
        })
    }));
    lines.extend(switched.refused.iter().map(|(name, error)| {
        language::error(error).within(|error| {
            tr!(
                "runner-switch-refused",
                name = name.as_str(),
                from = from,
                error = error
            )
        })
    }));
    lines.join("\n")
}

impl App {
    /// A start of `name` failed on a CrossOver that isn't usable while the
    /// other one is: shows the error, and looks for the switch to offer.
    pub(crate) fn start_needs_switch(&mut self, name: String, error: PanelError) -> Task<Message> {
        self.runner_switch.clear();
        let finished = self.start_finished(name.clone(), Err(error.clone()));
        // Canceled, or another card is shown.
        if self.selected.as_deref() != Some(&name) || self.panel_error.as_ref() != Some(&error) {
            return finished;
        }
        self.runner_switch.asked = Some((name, error));
        Task::batch([finished, self.recheck_switch()])
    }

    /// Looks again at the offer for the error the panel shows, which a
    /// reloaded library may have outdated.
    pub(crate) fn recheck_switch(&mut self) -> Task<Message> {
        if !self.capabilities.is_macos() || self.runner_switch.running.is_some() {
            return Task::none();
        }
        let Some((name, _)) = self.runner_switch.asked.clone() else {
            return Task::none();
        };
        self.runner_switch.generation = self.runner_switch.generation.wrapping_add(1);
        let generation = self.runner_switch.generation;
        let (paths, capabilities) = (self.paths.clone(), self.capabilities);
        task::blocking_value(
            move || look(&paths, capabilities, &name, usable),
            move |result| Message::SwitchOffered(generation, result.ok().flatten()),
        )
    }

    /// Takes a lookup's answer. One that finds nothing to offer, or a config
    /// that changed since the offer was made, ends the offer for good.
    pub(crate) fn switch_offered(&mut self, generation: u64, found: Option<Found>) {
        let switch = &mut self.runner_switch;
        if generation != switch.generation {
            return;
        }
        let same = match (&switch.found, &found) {
            (_, None) => false,
            (None, Some(_)) => true,
            (Some(before), Some(now)) => before == now,
        };
        if same {
            switch.found = found;
        } else {
            switch.clear();
        }
    }

    /// Ends the offer once the panel no longer shows the error it answers.
    pub(crate) fn settle_switch(&mut self) {
        let gone = self
            .runner_switch
            .asked
            .as_ref()
            .is_some_and(|(name, error)| {
                self.selected.as_deref() != Some(name) || self.panel_error.as_ref() != Some(error)
            });
        if gone {
            self.runner_switch.clear();
        }
    }

    /// The offer the panel shows beside its error.
    pub(crate) fn switch_shown(&self) -> Option<&Offer> {
        self.runner_switch.found.as_ref().map(|found| &found.offer)
    }

    pub(crate) fn runner_switch_running(&self) -> bool {
        self.runner_switch.running.is_some()
    }

    /// The button: moves every environment on the offer's runner.
    pub(crate) fn switch_runner(&mut self) -> Task<Message> {
        if self.management_busy() || self.operation.is_some() {
            return Task::none();
        }
        let Some(offer) = self.switch_shown().cloned() else {
            return Task::none();
        };
        // A lookup still out is older than the check the switch makes.
        self.runner_switch.generation = self.runner_switch.generation.wrapping_add(1);
        self.runner_switch.running = Some(offer.name.clone());
        let (paths, capabilities) = (self.paths.clone(), self.capabilities);
        task::blocking(
            move || run(&paths, capabilities, &offer, usable),
            Message::RunnerSwitched,
        )
    }

    /// Shows what the switch did in the panel of the card that started it,
    /// or holds it until that panel opens.
    pub(crate) fn runner_switched(&mut self, result: Result<Done, Saying>) -> Task<Message> {
        let Some(name) = self.runner_switch.running.take() else {
            return Task::none();
        };
        let answered = self.runner_switch.asked.take().map(|(_, error)| error);
        self.runner_switch.clear();
        if self.selected.as_deref() == Some(&name) && self.panel_open {
            self.show_switched(answered, result);
        } else {
            self.runner_switch.held.insert(name, result);
        }
        self.reload_library_once()
    }

    /// Shows a result held for `name`, whose panel just opened.
    pub(crate) fn show_held_switch(&mut self, name: &str) {
        if let Some(result) = self.runner_switch.held.remove(name) {
            self.show_switched(None, result);
        }
    }

    /// Puts a result in the shown panel. Only the start error the switch
    /// `answered` is replaced; any other stays.
    fn show_switched(&mut self, answered: Option<PanelError>, result: Result<Done, Saying>) {
        let answers = answered.is_some() && self.panel_error == answered;
        match result {
            Ok(Done::Moved(note)) => {
                if answers {
                    self.panel_error = None;
                }
                self.panel_note = Some(note);
            }
            Ok(Done::Stale) => self.panel_note = Some(Saying::said(|| tr!("runner-switch-stale"))),
            Err(text) => match &mut self.panel_error {
                Some(shown) if !answers => {
                    let first = std::mem::take(&mut shown.text);
                    shown.text = Saying::lines(vec![first, text]);
                }
                shown => {
                    *shown = Some(PanelError {
                        text,
                        cleanup: false,
                        output: None,
                    });
                }
            },
        }
    }
}

#[cfg(test)]
mod tests;
