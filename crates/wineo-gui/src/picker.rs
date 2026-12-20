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
        Err(error) => Err(tr!("pages-picker-unavailable", error = error.to_string())),
    }
}

/// No portal on macOS, so every picker offers its path field instead until
/// step 11 of plan 0078 brings the native dialog.
#[cfg(target_os = "macos")]
pub(crate) async fn pick(_title: String, _directory: bool) -> Result<Option<PathBuf>, String> {
    Err(tr!("pages-picker-unavailable", error = "not on macOS yet"))
}
