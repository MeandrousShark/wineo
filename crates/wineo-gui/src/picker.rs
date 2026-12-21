use std::path::PathBuf;

#[cfg(target_os = "linux")]
use ashpd::desktop::ResponseError;
#[cfg(target_os = "linux")]
use ashpd::desktop::file_chooser::SelectedFiles;

use crate::language::tr;

#[cfg(target_os = "linux")]
pub(crate) async fn pick(title: String, directory: bool) -> Result<Option<PathBuf>, String> {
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
                    .map_err(|_| tr!("pages-picker-not-local"))
            })
            .transpose(),
        Err(ashpd::Error::Response(ResponseError::Cancelled | ResponseError::Other)) => Ok(None),
        Err(error) => Err(unavailable(error)),
    }
}

/// The native open panel.
#[cfg(target_os = "macos")]
pub(crate) async fn pick(title: String, directory: bool) -> Result<Option<PathBuf>, String> {
    pick_with(title, directory, native).await
}

/// `pick` over any way of showing the request, so what is asked for and how a
/// failure lands are testable without a window.
#[cfg(any(target_os = "macos", test))]
async fn pick_with<F, Fut>(
    title: String,
    directory: bool,
    show: F,
) -> Result<Option<PathBuf>, String>
where
    F: FnOnce(Request) -> Fut,
    Fut: Future<Output = Result<Option<PathBuf>, String>>,
{
    show(Request { title, directory }).await
}

/// The panel runs in its own task: rfd panics when there's no running app to
/// host it, and that must land in the "enter a path instead" message like a
/// missing portal does, not leave the page waiting.
#[cfg(target_os = "macos")]
async fn native(request: Request) -> Result<Option<PathBuf>, String> {
    tokio::spawn(async move {
        let dialog = rfd::AsyncFileDialog::new().set_title(request.title);
        let chosen = if request.directory {
            dialog.pick_folder().await
        } else {
            dialog.pick_file().await
        };
        chosen.map(PathBuf::from)
    })
    .await
    .map_err(unavailable)
}

/// What the chooser is asked for, apart from the toolkit that shows it.
#[cfg(any(target_os = "macos", test))]
#[derive(Debug, PartialEq, Eq)]
struct Request {
    title: String,
    directory: bool,
}

/// The message every page shows beside its path field when no chooser opens.
fn unavailable(error: impl std::fmt::Display) -> String {
    tr!("pages-picker-unavailable", error = error.to_string())
}

#[cfg(test)]
mod tests;
