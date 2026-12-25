//! Reading an error's layers, from the outside in.

use std::error::Error as StdError;

use super::message::{Layer, Shared};
use super::{Message, Text};
use crate::Error;
use crate::epic::Error as EpicError;
use crate::epic::game::GameError;
use crate::gog::account::{AccountError, CallError};
use crate::gog::client_text;
use crate::gog::covers::CoverError;
use crate::gog::folder::FolderError;
use crate::gog::owned::LoadError as GogOwnedError;
use crate::gog::update::galaxy::GalaxyError;
use crate::heroic_import::PlanError;
use crate::steam::appinfo::ReadError;
use crate::steam::owned::OwnedError;

/// How one error in a chain reads. Whatever its source is comes after it.
enum Says<'a> {
    /// A sentence of its own.
    Text(Text),
    /// A sentence with its source printed in it already, so what's read next
    /// is that source's own.
    Once(Text),
    /// A message it holds.
    Message(&'a Message),
    /// Nothing of its own: it prints the error it stands for, whose source it
    /// gives as its own.
    Inner(&'a (dyn StdError + 'static)),
    /// Nothing of its own: it prints its source, which is read next.
    Source,
    /// A whole error, printed in its place.
    Whole(&'a anyhow::Error),
}

/// Every layer of `error`.
pub(super) fn of(error: &anyhow::Error) -> Vec<Layer> {
    read(error, false)
}

/// What the outermost error in `error` shows.
pub(super) fn top(error: &anyhow::Error) -> Vec<Layer> {
    read(error, true)
}

/// Every layer of an error that isn't anyhow's.
pub(super) fn of_error(error: &(dyn StdError + 'static)) -> Vec<Layer> {
    read_plain(error, false)
}

pub(super) fn top_error(error: &(dyn StdError + 'static)) -> Vec<Layer> {
    read_plain(error, true)
}

fn read(error: &anyhow::Error, top: bool) -> Vec<Layer> {
    let mut layers = Vec::new();
    let mut attached = error
        .downcast_ref::<Shared>()
        .map(|shared| shared.0.as_ref());
    let mut below = error.chain().count();
    let mut printed = false;
    for link in error.chain() {
        below -= 1;
        if std::mem::take(&mut printed) {
            continue;
        }
        match attached {
            Some(said) if said.below == below => {
                layers.push(Layer::Message(said.message.parts().clone()));
                attached = said.next.as_deref();
            }
            _ => printed = push(link, &mut layers),
        }
        if top && !layers.is_empty() {
            break;
        }
    }
    layers
}

fn read_plain(error: &(dyn StdError + 'static), top: bool) -> Vec<Layer> {
    let mut layers = Vec::new();
    let mut next = Some(error);
    while let Some(link) = next {
        let printed = push(link, &mut layers);
        if top && !layers.is_empty() {
            break;
        }
        next = link.source();
        if printed {
            next = next.and_then(StdError::source);
        }
    }
    layers
}

/// Adds what `error` itself says. True when its source is in there too.
fn push(error: &(dyn StdError + 'static), layers: &mut Vec<Layer>) -> bool {
    match known(error)
        .or_else(|| held(error))
        // One wineo doesn't know is somebody else's, and stays as it is.
        .unwrap_or_else(|| plain(error))
    {
        Says::Text(text) => layers.push(Layer::Text(*text.0)),
        Says::Once(text) => {
            layers.push(Layer::Text(*text.0));
            return true;
        }
        Says::Message(message) => layers.push(Layer::Message(message.parts().clone())),
        Says::Inner(inner) => return push(inner, layers),
        Says::Source => {}
        Says::Whole(error) => layers.extend(of(error)),
    }
    false
}

/// What a system error was made to hold, which may be wineo's own sentence.
/// The chain never shows it, since the system error prints it as its own.
fn held<'a>(error: &'a (dyn StdError + 'static)) -> Option<Says<'a>> {
    let held = error.downcast_ref::<std::io::Error>()?.get_ref()?;
    Some(Says::Inner(held))
}

fn plain<'a>(error: &(dyn StdError + 'static)) -> Says<'a> {
    Says::Text(Text::plain(error.to_string()))
}

/// Every error type core returns, with how it reads. One with nothing beside
/// it isn't in the catalogs yet, and reads as its plain English. A test
/// compares this with the types the source declares.
macro_rules! known {
    ($($type:ty $(=> $says:expr)?),+ $(,)?) => {
        fn known<'a>(error: &'a (dyn StdError + 'static)) -> Option<Says<'a>> {
            $(if let Some(error) = error.downcast_ref::<$type>() {
                return Some(known!(@says error $(, $says)?));
            })+
            None
        }

        #[cfg(test)]
        /// Each by the path it's declared at.
        pub(super) fn known_types() -> Vec<&'static str> {
            vec![$(std::any::type_name::<$type>()),+]
        }
    };
    (@says $error:ident) => { plain($error) };
    (@says $error:ident, $says:expr) => { $says($error) };
}

known! {
    Text => |text: &Text| Says::Text(text.clone()),
    Message => Says::Message,
    Error => core,
    EpicError => |error: &'a EpicError| match error {
        EpicError::Core(error) => Says::Inner(error),
        error => Says::Text(error.text()),
    },
    AccountError => |error: &'a AccountError| match error {
        AccountError::Store(error) => Says::Inner(error),
        AccountError::Temporary(error) | AccountError::Gog(error) => Says::Inner(error),
        AccountError::Paste(error) => Says::Inner(error),
        error => Says::Text(error.text()),
    },
    CallError => |error: &'a CallError| match error {
        CallError::Account(error) => Says::Inner(error),
        CallError::Request(error) => Says::Inner(error),
    },
    GogOwnedError => |error: &'a GogOwnedError| match error {
        GogOwnedError::Account(error) => Says::Inner(error),
        error => Says::Text(error.text()),
    },
    GalaxyError => |error: &GalaxyError| Says::Text(error.text()),
    PlanError => |error: &'a PlanError| match error {
        PlanError::Config(error) => Says::Inner(error),
        PlanError::Blocked(reason) => Says::Message(reason),
        error => Says::Text(error.text()),
    },
    CoverError => |error: &'a CoverError| match error {
        CoverError::Unavailable(error) | CoverError::Skipped(error) => Says::Whole(error),
    },
    OwnedError => |error: &OwnedError| match error {
        OwnedError::Api(_) => Says::Source,
        error => Says::Text(error.text()),
    },
    ReadError => |error: &ReadError| match error {
        ReadError::Io(_) => Says::Once(error.text()),
        error => Says::Text(error.text()),
    },
    crate::build_update::NotInstalled => |error: &crate::build_update::NotInstalled| {
        Says::Text(error.text())
    },
    crate::download::RateLimited => |error: &crate::download::RateLimited| {
        Says::Text(error.text())
    },
    crate::edit::EditError => |error: &crate::edit::EditError| Says::Text(error.text()),
    crate::epic::art::ArtError => |error: &crate::epic::art::ArtError| Says::Text(error.text()),
    GameError => |error: &'a GameError| match error {
        GameError::Invalid { detail } => Says::Message(detail),
        error => Says::Text(error.text()),
    },
    crate::epic::install::InstallError => |error: &crate::epic::install::InstallError| {
        Says::Text(error.text())
    },
    crate::epic::install::Unavailable => |why: &crate::epic::install::Unavailable| {
        Says::Text(why.text())
    },
    crate::epic::launch::LaunchError => |error: &crate::epic::launch::LaunchError| {
        Says::Text(error.text())
    },
    crate::epic::update::UpdateError => |error: &crate::epic::update::UpdateError| {
        Says::Text(error.text())
    },
    crate::files::Refused => |error: &crate::files::Refused| Says::Text(error.0.clone()),
    crate::gog::extras::ExtrasError => |error: &crate::gog::extras::ExtrasError| {
        Says::Text(error.text())
    },
    FolderError => |error: &FolderError| Says::Text(error.text()),
    crate::gog::migrate::MigrateError => |error: &crate::gog::migrate::MigrateError| {
        Says::Text(error.text())
    },
    crate::gog::package::PackageError => |error: &crate::gog::package::PackageError| {
        Says::Text(error.text())
    },
    crate::gog::product::LoadError => |error: &crate::gog::product::LoadError| {
        Says::Text(error.text())
    },
    crate::gog::update::UpdateError => |error: &crate::gog::update::UpdateError| Says::Text(error.text()),
    crate::gog::update::galaxy::LayoutError => |error: &crate::gog::update::galaxy::LayoutError| {
        Says::Text(error.text())
    },
    crate::gog::update::install::InstallError => |error: &crate::gog::update::install::InstallError| Says::Text(error.text()),
    crate::gog::update::windows::SetupError => |error: &crate::gog::update::windows::SetupError| Says::Text(error.text()),
    crate::heroic_import::ApplyError => |error: &crate::heroic_import::ApplyError| {
        Says::Text(error.text())
    },
    crate::import::ArchUnknown => |error: &crate::import::ArchUnknown| Says::Text(error.text()),
    crate::import::Cancelled => |error: &crate::import::Cancelled| Says::Text(error.text()),
    crate::import::Unregistered => |error: &crate::import::Unregistered| {
        Says::Text(error.message.clone())
    },
    crate::settings::CheckError => |error: &crate::settings::CheckError| Says::Text(error.text()),
    crate::settings::RunnerChanged => |error: &crate::settings::RunnerChanged| {
        Says::Text(error.text())
    },
    crate::steam::api::ApiError => |error: &crate::steam::api::ApiError| Says::Text(error.text()),
    crate::steam::owned::LoadError => |error: &crate::steam::owned::LoadError| {
        Says::Text(error.text())
    },
    crate::steam::vdf::ParseError => |error: &crate::steam::vdf::ParseError| {
        Says::Text(error.text())
    },
    crate::steamgriddb::DownloadRead => |error: &crate::steamgriddb::DownloadRead| {
        Says::Text(error.text())
    },
    crate::steamgriddb::DownloadStatus => |error: &crate::steamgriddb::DownloadStatus| {
        Says::Text(error.text())
    },
    crate::targets::Refused => |error: &crate::targets::Refused| Says::Text(error.text()),
    crate::trash::Unverifiable => |error: &crate::trash::Unverifiable| Says::Text(error.text()),
    wineo_gog::Error => |error: &wineo_gog::Error| Says::Text(client_text::error(error)),
    wineo_gog::ErrorKind => |kind: &wineo_gog::ErrorKind| Says::Text(client_text::reason(*kind)),
    wineo_gog::PasteError => |error: &wineo_gog::PasteError| {
        Says::Text(client_text::paste(*error))
    },
}

fn core(error: &Error) -> Says<'_> {
    match error {
        Error::Edit(error) => Says::Inner(error),
        Error::Network(error) => Says::Inner(&**error),
        Error::StartFailed(message) | Error::Unsettled(message) => Says::Message(message),
        // Heroic's invalid JSON has its problem in its sentence already.
        Error::Io { context, source }
            if source
                .get_ref()
                .and_then(|held| held.downcast_ref::<Text>())
                .is_some_and(|problem| context.quotes(problem)) =>
        {
            Says::Once(context.clone())
        }
        error => Says::Text(error.text()),
    }
}
