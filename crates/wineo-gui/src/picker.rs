use std::path::PathBuf;

use ashpd::desktop::ResponseError;
use ashpd::desktop::file_chooser::SelectedFiles;

use crate::language::tr;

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
