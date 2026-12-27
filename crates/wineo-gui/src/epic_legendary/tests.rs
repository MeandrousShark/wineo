use std::path::PathBuf;

use wineo_core::epic::Version;

use super::*;
use crate::epic_fake::Epic;

fn missing(older: bool) -> Missing {
    Missing {
        older_on_path: older
            .then(|| (PathBuf::from("/usr/bin/legendary"), Version::new(0, 20, 34))),
    }
}

fn texts(offer: &Offer) -> Vec<String> {
    crate::layout_probe::texts(offer.view(Palette::DARK), iced::Size::new(600.0, 300.0))
}

#[test]
fn the_offer_asks_in_the_terminals_words_and_names_an_older_copy() {
    let offer = Offer::new(&missing(true));
    assert_eq!(
        texts(&offer),
        [
            "The legendary on PATH (/usr/bin/legendary) is 0.20.34, older than 0.21.1.",
            "Epic needs Legendary 0.21.1 (3 MB, from its GitHub releases). Download it?",
            "No",
            "Yes",
        ]
    );
    assert_eq!(
        texts(&Offer::new(&missing(false)))[0],
        "Epic needs Legendary 0.21.1 (3 MB, from its GitHub releases). Download it?"
    );
}

/// The app's en-US words are core's, which the terminal prints.
#[test]
fn the_offers_english_is_cores_word_for_word() {
    assert_eq!(question(), own_copy::question().to_string());
    let missing = missing(true);
    assert_eq!(
        Offer::new(&missing).older_line(),
        missing.older_line().map(|line| line.to_string())
    );
}

/// An offer made in one language shows in the next after a switch.
#[test]
fn an_offer_on_screen_follows_a_switch_of_language() {
    let offer = Offer::new(&missing(true));
    wineo_l10n::with_language("en-x-pirate", || {
        assert_eq!(
            texts(&offer)[0],
            "The legendary on PATH (/usr/bin/legendary) be 0.20.34, older'n 0.21.1."
        );
    });
}

#[test]
fn the_offer_and_its_download_speak_the_apps_language() {
    let epic = Epic::new();
    wineo_l10n::with_language("en-x-pirate", || {
        let mut offer = Offer::new(&missing(true));
        assert_eq!(
            texts(&offer),
            [
                "The legendary on PATH (/usr/bin/legendary) be 0.20.34, older'n 0.21.1.",
                "Epic be needin' Legendary 0.21.1 (3 MB, from its GitHub releases). Fetch it aboard?",
                "Nay",
                "Aye",
            ]
        );
        let _ = offer.update(&epic.paths, Event::Download);
        let _ = offer.update(&epic.paths, Event::Progress(1, 1_500_000, 3_093_622));
        assert_eq!(
            texts(&offer),
            ["Fetchin' Legendary 0.21.1: 1.4 MiB of 3 MiB", "Belay that"]
        );
        let _ = offer.update(&epic.paths, Event::Cancel);
        assert_eq!(texts(&offer), ["Belayin'...", "Belay that"]);
    });
}

#[test]
fn no_declines_and_yes_downloads_with_progress_and_cancel() {
    let epic = Epic::new();
    let mut offer = Offer::new(&missing(false));
    assert_eq!(
        offer.update(&epic.paths, Event::Decline).1,
        Outcome::Declined
    );

    let mut offer = Offer::new(&missing(false));
    let (_task, outcome) = offer.update(&epic.paths, Event::Download);
    // The task isn't run, so nothing is fetched.
    assert_eq!(outcome, Outcome::Pending);
    assert!(offer.token.is_some());
    assert_eq!(
        offer.stage(),
        Stage::Downloading {
            received: 0,
            size: own_copy::PINNED.size
        }
    );
    // A second yes while it downloads starts nothing.
    let _ = offer.update(&epic.paths, Event::Download);
    assert_eq!(offer.generation, 1);
    let _ = offer.update(&epic.paths, Event::Progress(1, 1_500_000, 3_093_622));
    assert_eq!(
        texts(&offer),
        ["Downloading Legendary 0.21.1: 1.4 MiB of 3 MiB", "Cancel"]
    );
    // A count from an earlier download is ignored.
    let _ = offer.update(&epic.paths, Event::Progress(0, 9, 10));
    assert_eq!(
        offer.stage(),
        Stage::Downloading {
            received: 1_500_000,
            size: 3_093_622
        }
    );
    let _ = offer.update(&epic.paths, Event::Cancel);
    assert!(offer.token.as_ref().unwrap().is_canceled());
    assert_eq!(texts(&offer), ["Canceling...", "Cancel"]);
    let (_, outcome) = offer.update(&epic.paths, Event::Done(1, Err(Failure::Canceled)));
    assert_eq!(outcome, Outcome::Declined);
    assert!(offer.token.is_none());
}

#[test]
fn a_finished_download_is_ready_and_a_failure_says_why() {
    let epic = Epic::new();
    let mut offer = Offer::new(&missing(false));
    let _ = offer.update(&epic.paths, Event::Download);
    assert_eq!(
        offer.update(&epic.paths, Event::Done(0, Ok(()))).1,
        Outcome::Pending,
        "an earlier download's end is ignored"
    );
    assert_eq!(
        offer.update(&epic.paths, Event::Done(1, Ok(()))).1,
        Outcome::Ready
    );

    let mut offer = Offer::new(&missing(false));
    let _ = offer.update(&epic.paths, Event::Download);
    let message = wineo_core::epic::Error::Mismatch {
        version: "0.21.1".to_owned(),
    }
    .to_string();
    assert_eq!(
        offer
            .update(
                &epic.paths,
                Event::Done(1, Err(Failure::Failed(message.clone().into())))
            )
            .1,
        Outcome::Failed(message.into())
    );
}

#[test]
fn finding_uses_the_setting_and_says_which_legendary_is_in_use() {
    let epic = Epic::new();
    let found = find(&epic.paths, &Token::new()).unwrap();
    let Found::Usable(legendary) = found else {
        panic!("{found:?}");
    };
    // Read in one language and shown in the next, as after a switch.
    let in_use = in_use(&epic.paths, &legendary);
    assert_eq!(
        in_use.label(),
        "Legendary 0.21.1, from [epic] legendary (~/bin/legendary)"
    );
    wineo_l10n::with_language("en-x-pirate", || {
        assert_eq!(
            in_use.label(),
            "Legendary 0.21.1, as [epic] legendary charts it (~/bin/legendary)"
        );
    });
    assert!(epic.sweep().is_empty());
}

#[test]
fn a_setting_that_is_too_old_is_the_error_and_nothing_is_offered() {
    let epic = Epic::version("0.20.34");
    let error = find(&epic.paths, &Token::new()).unwrap_err();
    assert_eq!(
        error,
        "[epic] legendary is set to ~/bin/legendary, which is Legendary 0.20.34. wineo needs 0.21.1 or newer."
    );
    assert!(epic.sweep().is_empty());
}

#[test]
fn without_python_nothing_is_offered_and_the_terminals_reason_shows() {
    let found = offerable(missing(false), Err(wineo_core::epic::Error::Python));
    let Found::Unusable(why) = found else {
        panic!("{found:?}");
    };
    assert_eq!(why, "Epic needs Python 3.10 or newer to run Legendary.");
    let found = offerable(missing(true), Ok(PathBuf::from("/usr/bin/python3")));
    assert!(matches!(found, Found::Offer(missing) if missing.older_on_path.is_some()));
}

#[test]
fn the_buttons_take_keys_but_no_ring_from_a_click_and_leave_ctrl_enter() {
    use crate::focus_button::press_key;
    use iced::keyboard::{Key, Modifiers, key::Named};
    use iced::mouse::{self, Button};
    let epic = Epic::new();
    let mut offer = Offer::new(&missing(false));
    let size = iced::Size::new(600.0, 300.0);
    for ids in [&[NO_ID, YES_ID][..], &[CANCEL_ID]] {
        for id in ids {
            let mut laid = crate::layout_probe::lay_out(offer.view(Palette::DARK), size);
            laid.run(Box::new(
                iced::advanced::widget::operation::focusable::focus::<()>((*id).into()),
            ));
            assert_eq!(laid.focused(), [(*id).into()]);
            let enter = Key::Named(Named::Enter);
            let (sent, status) = press_key(&mut laid, enter.clone(), Modifiers::COMMAND);
            assert!(sent.is_empty(), "{id}");
            assert_eq!(status, iced::event::Status::Ignored, "{id}");
            let (sent, _) = press_key(&mut laid, enter, Modifiers::empty());
            assert_eq!(sent.len(), 1, "{id}");
        }
        // Clicks everywhere reach each button and ring none.
        let mut laid = crate::layout_probe::lay_out(offer.view(Palette::DARK), size);
        let mut clicked = std::collections::HashSet::new();
        for (x, y) in (0..60).flat_map(|x| (0..30).map(move |y| (x, y))) {
            let at = iced::Point::new(x as f32 * 10.0, y as f32 * 10.0);
            for event in [
                mouse::Event::ButtonPressed(Button::Left),
                mouse::Event::ButtonReleased(Button::Left),
            ] {
                let cursor = mouse::Cursor::Available(at);
                let sent = laid.event_at(&iced::Event::Mouse(event), cursor);
                clicked.extend(sent.iter().map(|event| format!("{event:?}")));
            }
            assert!(laid.focused().is_empty(), "{at:?}");
        }
        assert_eq!(clicked.len(), ids.len(), "{clicked:?}");
        drop(laid);
        let _ = offer.update(&epic.paths, Event::Download);
    }
    // One that is canceling can't be canceled again.
    let _ = offer.update(&epic.paths, Event::Cancel);
    let mut laid = crate::layout_probe::lay_out(offer.view(Palette::DARK), size);
    assert!(crate::focus_button::focusables(&mut laid).is_empty());
}
