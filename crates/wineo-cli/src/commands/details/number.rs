//! `wineo details NAME --app-id`: the Steam number someone gives a game.

use std::process::ExitCode;

use anyhow::{anyhow, bail};
use wineo_core::Error;
use wineo_core::details::{self, Asker, Found, NotAsked, Source};
use wineo_core::environment::Environment;
use wineo_core::library::{self, AppId, Guarded, NoAppId};
use wineo_core::paths::Paths;

use super::{language, stopped};
use crate::cancel;
use crate::commands::library_state;
use crate::commands::transfer::Cancellation;
use crate::language::{self as words, tr};
use crate::prompt;

/// What takes a given number back.
const AUTO: &str = "auto";

pub fn run(paths: &Paths, name: &str, number: &str, yes: bool) -> anyhow::Result<ExitCode> {
    let environment = Environment::load(paths, name)?;
    let library = library_state::strict(paths)?;
    let added = library.environments.get(name).and_then(|entry| entry.added);
    let save = |app_id| match library::set_app_id_for(paths, name, added, app_id)? {
        Guarded::Set(changed) => Ok(changed),
        Guarded::Gone => Err(anyhow!(tr!("details-app-id-gone", name = name))),
    };
    if number == AUTO {
        if save(None)? {
            println!("{}", tr!("details-app-id-cleared", name = name));
        } else {
            eprintln!("{}", tr!("details-app-id-none", name = name));
        }
        return Ok(ExitCode::SUCCESS);
    }
    // `check_number` refuses these too. They come before the word about --yes,
    // which wouldn't help.
    if let Some(why) = NoAppId::of(&environment.config) {
        return Err(Error::AppIdRefused(why).into());
    }
    if AppId::parse(number).is_none() {
        return Err(Error::AppIdInvalid(number.to_owned()).into());
    }
    if !yes && !prompt::interactive() {
        bail!(tr!("details-app-id-needs-yes"));
    }
    let cancellation = Cancellation::new()?;
    let check = details::check_number(
        Asker::Terminal,
        paths,
        &environment.config,
        number,
        language(),
        &mut |_| eprintln!("{}", tr!("details-waiting")),
        &cancellation.token,
    )?;
    // The question reads Ctrl+C itself.
    drop(cancellation);
    let (question, said) = match check.found {
        Found::Canceled => return Ok(cancel::exit_code()),
        Found::NotAGame => bail!(tr!("details-app-id-not-a-game", number = number)),
        Found::Game { title } => (
            Some(tr!("details-app-id-question", title = title.as_str())),
            tr!(
                "details-app-id-set",
                name = name,
                title = title,
                number = number
            ),
        ),
        Found::NotShown => (
            Some(tr!("details-app-id-not-shown", number = number)),
            tr!("details-app-id-set-not-shown", name = name, number = number),
        ),
        Found::NotAsked(why) => (None, unchecked(name, number, &why)),
    };
    if !yes
        && let Some(question) = question
        && !prompt::confirm_once(&question, false)?
    {
        println!("{}", tr!("details-app-id-canceled"));
        return Ok(cancel::exit_code());
    }
    save(Some(check.app_id))?;
    println!("{said}");
    Ok(ExitCode::SUCCESS)
}

fn unchecked(name: &str, number: &str, why: &NotAsked) -> String {
    let said = |reason: String| {
        tr!(
            "details-app-id-set-unchecked",
            name = name,
            number = number,
            reason = reason
        )
    };
    let failed = |reason: String| tr!("details-app-id-check-failed", reason = reason);
    words::as_one(|| {
        said(match why {
            NotAsked::Off => unreachable!("only the app's setting turns checks off"),
            NotAsked::Waiting(end) => stopped(Source::Steam, *end).unwrap_or_default(),
            NotAsked::Failed(reason) => failed(words::text(reason)),
            NotAsked::Stuck(reason) => failed(words::message(reason).whole()),
        })
    })
    .whole()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::testing_tests::{assert_all_english, unknown};

    #[test]
    fn why_a_number_wasnt_checked_is_in_one_language() {
        let why = NotAsked::Stuck(wineo_core::text::Message::of(&unknown()));
        assert_all_english(|| unchecked("hades", "7", &why));
    }
}
