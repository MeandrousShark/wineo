use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

#[cfg(target_os = "linux")]
use ashpd::desktop::ResponseError;
#[cfg(target_os = "linux")]
use ashpd::desktop::file_chooser::SelectedFiles;
use iced::Task;

use crate::language::{Saying, tr};

/// The path chosen, None for a cancel, or what to show beside the path field.
type Picked = Result<Option<PathBuf>, Saying>;

/// The app's one file panel: the number of the turn that has it, or 0.
struct Panel {
    open: AtomicU64,
    last: AtomicU64,
}

impl Panel {
    const fn new() -> Self {
        Self {
            open: AtomicU64::new(0),
            last: AtomicU64::new(0),
        }
    }
}

/// The panel to take turns on. None on Linux, where the portal's choosers
/// are windows of their own and any number can be open.
fn panel() -> Option<&'static Panel> {
    #[cfg(test)]
    {
        tests::panel()
    }
    #[cfg(not(test))]
    {
        static PANEL: Panel = Panel::new();
        cfg!(target_os = "macos").then_some(&PANEL)
    }
}

/// The right to show a chooser, held until it's answered.
#[derive(Debug)]
pub(crate) struct Turn(Option<(&'static Panel, u64)>);

impl std::fmt::Debug for Panel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Panel({})", self.open.load(Ordering::SeqCst))
    }
}

/// Asks for a chooser, or None while one is open. `pick` needs it, and a page
/// asks before it changes anything, so a second Browse leaves the page
/// waiting for the first one's answer.
pub(crate) fn turn() -> Option<Turn> {
    let Some(panel) = panel() else {
        return Some(Turn(None));
    };
    let turn = panel.last.fetch_add(1, Ordering::SeqCst) + 1;
    panel
        .open
        .compare_exchange(0, turn, Ordering::SeqCst, Ordering::SeqCst)
        .ok()
        .map(|_| Turn(Some((panel, turn))))
}

/// Takes the turn back from a chooser whose window is gone, which may never
/// answer.
pub(crate) fn forget() {
    if let Some(panel) = panel() {
        panel.open.store(0, Ordering::SeqCst);
    }
}

impl Turn {
    /// Whether it wasn't taken back.
    #[cfg(any(target_os = "macos", test))]
    fn is_current(&self) -> bool {
        self.0
            .is_none_or(|(panel, turn)| panel.open.load(Ordering::SeqCst) == turn)
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        if let Some((panel, turn)) = self.0 {
            // Not a later turn's, given out after `forget`.
            let _ = panel
                .open
                .compare_exchange(turn, 0, Ordering::SeqCst, Ordering::SeqCst);
        }
    }
}

/// Shows the desktop's chooser for a file, or for a folder.
#[cfg(target_os = "linux")]
pub(crate) fn pick(turn: Turn, title: String, directory: bool) -> Task<Picked> {
    Task::perform(
        async move {
            let _turn = turn;
            portal(title, directory).await
        },
        |picked| picked,
    )
}

#[cfg(target_os = "linux")]
async fn portal(title: String, directory: bool) -> Picked {
    let accept = tr!("pages-select");
    let result = SelectedFiles::open_file()
        .title(title.as_str())
        .accept_label(accept.as_str())
        .modal(true)
        .multiple(false)
        .directory(directory)
        .send()
        .await
        .and_then(|request| request.response());
    match result {
        Ok(files) => files
            .uris()
            .first()
            .map(|uri| {
                uri.to_file_path()
                    .map_err(|_| tr!("pages-picker-not-local").into())
            })
            .transpose(),
        Err(ashpd::Error::Response(ResponseError::Cancelled | ResponseError::Other)) => Ok(None),
        Err(error) => Err(unavailable(error).into()),
    }
}

/// The message every page shows beside its path field when no chooser opens.
#[cfg(any(target_os = "linux", test))]
fn unavailable(error: impl std::error::Error + 'static) -> String {
    crate::language::top(&error).within(|error| tr!("pages-picker-unavailable", error = error))
}

/// Shows the native open panel for a file, or for a folder.
#[cfg(target_os = "macos")]
pub(crate) fn pick(turn: Turn, title: String, directory: bool) -> Task<Picked> {
    native::show(turn, directory, move |window| {
        rfd::AsyncFileDialog::new()
            .set_title(title)
            .set_parent(window)
    })
}

/// The open panel's life, over any `Dialog` so tests can stand in for it.
#[cfg(any(target_os = "macos", test))]
mod native {
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::pin::Pin;

    use iced::window::{self, Window};

    use super::{PathBuf, Picked, Saying, Task, Turn, tr};

    /// What a panel answers with, None for Cancel.
    pub(super) type Answer = Pin<Box<dyn Future<Output = Option<PathBuf>> + Send>>;

    /// A panel ready to open.
    pub(super) trait Dialog {
        fn file(self) -> Answer;
        fn folder(self) -> Answer;
    }

    #[cfg(target_os = "macos")]
    impl Dialog for rfd::AsyncFileDialog {
        fn file(self) -> Answer {
            let file = self.pick_file();
            Box::pin(async { file.await.map(PathBuf::from) })
        }

        fn folder(self) -> Answer {
            let folder = self.pick_folder();
            Box::pin(async { folder.await.map(PathBuf::from) })
        }
    }

    /// Opens what `dialog` builds as a sheet on the window. iced runs the
    /// opening on the main thread, the only one that may touch AppKit, and
    /// the sheet's answer is awaited off it.
    pub(super) fn show<D: Dialog>(
        turn: Turn,
        directory: bool,
        dialog: impl FnOnce(&dyn Window) -> D + Send + 'static,
    ) -> Task<Picked> {
        let mut request = Some((turn, dialog));
        window::latest().then(move |window| {
            let Some((turn, dialog)) = request.take() else {
                return Task::none();
            };
            let Some(window) = window else {
                return Task::done(Err(failed("no window").into()));
            };
            window::run(window, move |window| {
                // Asked for on a window that closed before this ran, so it
                // doesn't open on the one that came after.
                if !turn.is_current() {
                    return None;
                }
                Some((turn, open(|| dialog(window), directory)))
            })
            .then(|opened| match opened {
                Some((turn, opened)) => Task::future(answer(turn, opened)),
                None => Task::done(Ok(None)),
            })
        })
    }

    /// Opens the panel. rfd panics where it can't, which here would take the
    /// app's event loop down.
    fn open<D: Dialog>(dialog: impl FnOnce() -> D, directory: bool) -> Result<Answer, Saying> {
        catch_unwind(AssertUnwindSafe(|| {
            let dialog = dialog();
            if directory {
                dialog.folder()
            } else {
                dialog.file()
            }
        }))
        .map_err(|_| failed("it panicked while opening").into())
    }

    /// Waits for the answer in a task of its own, so a panic there also ends
    /// as the message and the page doesn't wait forever.
    async fn answer(turn: Turn, opened: Result<Answer, Saying>) -> Picked {
        let opened = opened?;
        tokio::spawn(async move {
            let _turn = turn;
            opened.await
        })
        .await
        .map_err(|error| failed(error).into())
    }

    /// The message a page shows beside its path field. What went wrong only
    /// means something to a developer, so it goes to the log.
    fn failed(error: impl std::fmt::Display) -> String {
        eprintln!("wineo-gui: file chooser: {error}");
        tr!("pages-picker-failed")
    }
}

#[cfg(test)]
pub(crate) mod tests;
