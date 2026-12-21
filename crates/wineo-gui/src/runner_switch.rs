//! The button in a runner-not-found error that moves environments to the
//! other CrossOver (plan 0078 Q21), as `wineo runners switch` does, with the
//! terminal's terse result.

use iced::Task;
use wineo_core::capabilities::Capabilities;
use wineo_core::crossover::{self, Found};
use wineo_core::environment::Environment;
use wineo_core::paths::Paths;

use crate::language::tr;
use crate::{App, Message, task};

/// Moving `name`'s runner, and every other environment's on it, from one
/// CrossOver to the other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Offer {
    pub(crate) name: String,
    pub(crate) from: String,
    pub(crate) to: String,
}

/// The app's side: the offer the panel shows, and a switch in flight.
#[derive(Debug, Default)]
pub(crate) struct Switch {
    pub(crate) offer: Option<Offer>,
    pub(crate) running: bool,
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
    let other = crossover::NAMES.into_iter().find(|other| *other != runner)?;
    (!usable(runner) && usable(other)).then(|| Offer {
        name: name.to_owned(),
        from: runner.to_owned(),
        to: other.to_owned(),
    })
}

/// `offer` for `name` as its config and the Applications folders are now.
fn offer_for(paths: &Paths, capabilities: Capabilities, name: &str) -> Option<Offer> {
    if !capabilities.is_macos() {
        return None;
    }
    let environment = Environment::load(paths, name).ok()?;
    let runner = environment.config.wine()?.runner.clone();
    offer(capabilities, name, &runner, |name| {
        matches!(crossover::find(name), Found::Usable(_))
    })
}

/// Runs the switch and words what it did as the terminal does.
pub(crate) fn run(paths: &Paths, from: &str, to: &str) -> Result<String, String> {
    let switched = wineo_core::runners::switch::switch(paths, from, to)
        .map_err(|error| format!("{error:#}"))?;
    if switched.is_empty() {
        return Ok(tr!("runner-switch-none", from = from));
    }
    let mut first = tr!(
        "runner-switch-moved",
        count = switched.moved.len(),
        to = to
    );
    if !switched.running.is_empty() {
        first.push(' ');
        first.push_str(&tr!(
            "runner-switch-running",
            count = switched.running.len(),
            names = switched.running.join(", ")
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
        tr!(
            "runner-switch-warned",
            name = name.as_str(),
            to = to,
            error = format!("{error:#}")
        )
    }));
    lines.extend(switched.refused.iter().map(|(name, error)| {
        tr!(
            "runner-switch-refused",
            name = name.as_str(),
            from = from,
            error = format!("{error:#}")
        )
    }));
    Ok(lines.join("\n"))
}

impl App {
    /// A start of `name` failed: looks for the other CrossOver to offer.
    pub(crate) fn look_for_switch(&mut self, name: &str) -> Task<Message> {
        self.runner_switch.offer = None;
        if !self.capabilities.is_macos() {
            return Task::none();
        }
        let (paths, capabilities, name) = (self.paths.clone(), self.capabilities, name.to_owned());
        task::blocking_value(
            move || offer_for(&paths, capabilities, &name),
            |result| Message::SwitchOffered(result.ok().flatten()),
        )
    }

    /// The offer for the card the panel shows, while its error does.
    pub(crate) fn switch_shown(&self) -> Option<&Offer> {
        self.runner_switch.offer.as_ref().filter(|offer| {
            self.panel_error.is_some() && self.selected.as_deref() == Some(offer.name.as_str())
        })
    }

    pub(crate) fn runner_switch_running(&self) -> bool {
        self.runner_switch.running
    }

    pub(crate) fn switch_offered(&mut self, offer: Option<Offer>) {
        self.runner_switch.offer = offer;
    }

    /// The button: moves every environment on the offer's runner.
    pub(crate) fn switch_runner(&mut self) -> Task<Message> {
        if self.runner_switch.running || self.operation.is_some() {
            return Task::none();
        }
        let Some(offer) = self.switch_shown().cloned() else {
            return Task::none();
        };
        self.runner_switch.running = true;
        let paths = self.paths.clone();
        task::blocking(
            move || run(&paths, &offer.from, &offer.to),
            Message::RunnerSwitched,
        )
    }

    /// Shows what the switch did in the panel, in place of the error.
    pub(crate) fn runner_switched(&mut self, result: Result<String, String>) -> Task<Message> {
        self.runner_switch.running = false;
        self.runner_switch.offer = None;
        match result {
            Ok(note) => {
                self.panel_error = None;
                self.panel_note = Some(note);
            }
            Err(error) => {
                if let Some(panel_error) = &mut self.panel_error {
                    panel_error.text = error;
                }
            }
        }
        self.reload_library_once()
    }
}

#[cfg(test)]
mod tests;
