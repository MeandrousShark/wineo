use std::cell::Cell;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use iced::window::raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle,
};
use iced_runtime::Action;
use iced_runtime::window::Action as WindowAction;

use super::native::{Answer, Dialog, show};
use super::*;

thread_local! {
    static PANEL: Cell<Option<&'static Panel>> = const { Cell::new(None) };
}

pub(super) fn panel() -> Option<&'static Panel> {
    PANEL.get()
}

/// Gives this thread's app one panel at a time, as on macOS, until dropped.
#[must_use]
pub(crate) struct OnePanel(());

pub(crate) fn one_panel() -> OnePanel {
    PANEL.set(Some(Box::leak(Box::new(Panel::new()))));
    OnePanel(())
}

impl Drop for OnePanel {
    fn drop(&mut self) {
        PANEL.set(None);
    }
}

/// Checks that a second `browse` on `page` asks for nothing and leaves
/// `sequence`, which the first one's answer has to match, while the first is
/// open, and that Browse works again after it.
pub(crate) fn browse_twice<P, M>(
    page: &mut P,
    browse: impl Fn(&mut P) -> Task<M>,
    sequence: impl Fn(&P) -> u64,
) {
    let _one = one_panel();
    let first = browse(page);
    assert!(first.units() > 0, "the first Browse opens a chooser");
    let waiting = sequence(page);
    let second = browse(page);
    assert_eq!(second.units(), 0, "a second one opens nothing");
    assert_eq!(sequence(page), waiting, "the first answer still lands");
    drop(first);
    assert!(browse(page).units() > 0, "Browse works again");
}

struct Pane;

impl HasWindowHandle for Pane {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        Err(HandleError::Unavailable)
    }
}

impl HasDisplayHandle for Pane {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Err(HandleError::Unavailable)
    }
}

/// A panel that answers with the kind it was opened as, and what else it was
/// told to do.
#[derive(Clone, Copy, PartialEq)]
enum Fake {
    Chooses,
    Cancels,
    PanicsOpening,
    PanicsAnswering,
    NeverAnswers,
}

impl Fake {
    fn opened_as(self, kind: &'static str) -> Answer {
        assert!(self != Self::PanicsOpening, "secret detail");
        Box::pin(async move {
            match self {
                Self::Cancels => None,
                Self::PanicsAnswering => panic!("secret detail"),
                Self::NeverAnswers => std::future::pending().await,
                _ => Some(PathBuf::from(kind)),
            }
        })
    }
}

impl Dialog for Fake {
    fn file(self) -> Answer {
        self.opened_as("a file")
    }

    fn folder(self) -> Answer {
        self.opened_as("a folder")
    }
}

/// What the page hears from `fake`, on a window or with none open.
fn answered(fake: Fake, directory: bool, window: bool) -> Vec<Picked> {
    let turn = turn().expect("no chooser is open");
    let mut heard = Vec::new();
    crate::test_tasks::each_action(
        show(turn, directory, move |_| fake),
        |action| match action {
            Action::Output(picked) => heard.push(picked),
            Action::Window(WindowAction::GetLatest(answer)) => {
                let _ = answer.send(window.then(iced::window::Id::unique));
            }
            Action::Window(WindowAction::Run(_, run)) => run(&Pane),
            _ => panic!("the chooser only asks for a window"),
        },
    );
    heard
}

const FAILED: &str = "File chooser unavailable. Enter a path instead.";

#[test]
fn a_folder_request_opens_the_folder_panel_and_a_file_request_the_file_one() {
    let chosen = |kind: &str| vec![Ok(Some(PathBuf::from(kind)))];
    assert_eq!(answered(Fake::Chooses, false, true), chosen("a file"));
    assert_eq!(answered(Fake::Chooses, true, true), chosen("a folder"));
}

#[test]
fn cancelling_is_not_an_error() {
    assert_eq!(answered(Fake::Cancels, false, true), [Ok(None)]);
}

#[test]
fn a_chooser_that_cant_open_leaves_the_path_field_message() {
    let _one = one_panel();
    for (fake, window) in [
        (Fake::PanicsOpening, true),
        (Fake::PanicsAnswering, true),
        (Fake::Chooses, false),
    ] {
        // Each answer gives the turn back, so the next one can be asked for.
        assert_eq!(answered(fake, false, window), [Err(FAILED.into())]);
    }
}

#[test]
fn a_failure_says_to_enter_a_path() {
    let message = unavailable(std::io::Error::other("boom"));
    assert!(message.contains("boom"), "{message}");
    assert!(message.ends_with("Enter a path instead."), "{message}");
}

#[test]
fn an_open_panel_keeps_its_turn_until_it_answers() {
    let _one = one_panel();
    assert_eq!(answered(Fake::Chooses, false, true).len(), 1);
    let first = turn().expect("an answered panel gave its turn back");
    assert!(turn().is_none());
    drop(first);
    assert!(turn().is_some());

    let asked = turn().unwrap();
    let opened = Arc::new(AtomicBool::new(false));
    let seen = opened.clone();
    let task = show(asked, false, move |_| {
        seen.store(true, Ordering::SeqCst);
        Fake::NeverAnswers
    });
    crate::test_tasks::each_action(task, |action| match action {
        Action::Output(_) => panic!("it never answers"),
        Action::Window(WindowAction::GetLatest(answer)) => {
            let _ = answer.send(Some(iced::window::Id::unique()));
        }
        Action::Window(WindowAction::Run(_, run)) => {
            run(&Pane);
            assert!(turn().is_none(), "still open");
        }
        _ => {}
    });
    assert!(opened.load(Ordering::SeqCst));
}

#[test]
fn a_window_that_closes_gives_the_turn_back_once() {
    let _one = one_panel();
    let lost = turn().unwrap();
    assert!(turn().is_none());
    forget();
    let next = turn().expect("the closed window's panel is forgotten");
    // The old panel answering late doesn't free the new one's turn.
    drop(lost);
    assert!(turn().is_none());
    drop(next);
    assert!(turn().is_some());
}

/// The window closed with the request still queued, and the next window
/// has a panel of its own by the time it runs.
#[test]
fn a_forgotten_request_opens_nothing_and_leaves_the_next_turn() {
    let _one = one_panel();
    let opened = Arc::new(AtomicBool::new(false));
    let seen = opened.clone();
    let queued = show(turn().unwrap(), false, move |_| {
        seen.store(true, Ordering::SeqCst);
        Fake::Chooses
    });
    forget();
    let next = turn().unwrap();
    let mut heard = Vec::new();
    crate::test_tasks::each_action(queued, |action| match action {
        Action::Output(picked) => heard.push(picked),
        Action::Window(WindowAction::GetLatest(answer)) => {
            let _ = answer.send(Some(iced::window::Id::unique()));
        }
        Action::Window(WindowAction::Run(_, run)) => run(&Pane),
        _ => {}
    });
    assert!(!opened.load(Ordering::SeqCst));
    assert_eq!(heard, [Ok(None)], "as a cancel");
    assert!(turn().is_none(), "the next panel still has its turn");
    drop(next);
    assert!(turn().is_some());
}

#[test]
fn hiding_the_window_forgets_its_panel() {
    let _one = one_panel();
    let (_root, mut app) = crate::more_menu::tests::library(100);
    let _lost = turn().unwrap();
    let _ = app.update(crate::Message::Refresh);
    assert!(turn().is_none(), "the window is still there");
    app.main_window = None;
    let _ = app.update(crate::Message::Refresh);
    assert!(turn().is_some());
}

/// The portal's choosers are their own windows, so Linux lets each Browse
/// open one, as it always has.
#[test]
fn without_a_panel_every_browse_gets_a_turn() {
    let first = turn();
    assert!(first.is_some());
    assert!(turn().is_some());
}

/// The file chooser's answer comes from another thread, and its page words
/// it.
#[test]
fn a_file_chooser_that_cant_open_is_worded_by_the_page() {
    let error = std::io::Error::from_raw_os_error(2);
    crate::language::redraw_tests::redrawn(
        &unavailable(error),
        &wineo_l10n::with_language("en-US", || {
            tr!(
                "pages-picker-unavailable",
                error = "No such file or directory (os error 2)"
            )
        }),
        &["No such file or directory (os error 2)"],
    );
}
