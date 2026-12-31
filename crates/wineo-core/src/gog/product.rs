//! GOG product details, cached for an hour per product. They are the same
//! for every account, so they are fetched without a login and kept across
//! logouts.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use wineo_gog::{Client, Product};

use super::client_text;
use crate::files::write_unique;
use crate::paths::Paths;
use crate::text::{Message, Text, text};

/// How long fetched details are used before asking again.
const FRESH_SECONDS: i64 = 60 * 60;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Details {
    pub product: Product,
    /// `Couldn't refresh GOG product details: REASON` when old details stand
    /// in, or a note that the new ones couldn't be cached.
    pub warning: Option<Message>,
}

/// A failed fetch with nothing cached to fall back on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadError(pub wineo_gog::Error);

impl LoadError {
    pub(crate) fn text(&self) -> Text {
        text!(
            "core-gog-product-failed",
            error = client_text::error(&self.0)
        )
    }
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.text().fmt(f)
    }
}

impl std::error::Error for LoadError {}

#[derive(Serialize, Deserialize)]
struct Cache {
    fetched_at: i64,
    product: Product,
}

/// Loads a product's details. A cache under an hour old is used as is;
/// otherwise, or with `refresh`, they are fetched and cached. A failed fetch
/// falls back to the old cache with a warning.
pub fn load(paths: &Paths, client: &Client, id: u64, refresh: bool) -> Result<Details, LoadError> {
    load_with(paths, client, id, refresh, true)
}

/// Like `load`, but with `save` off nothing is written: fetched details are
/// used and not cached, for a dry run.
pub fn load_with(
    paths: &Paths,
    client: &Client,
    id: u64,
    refresh: bool,
    save: bool,
) -> Result<Details, LoadError> {
    load_at(
        paths,
        client,
        id,
        refresh,
        save,
        jiff::Timestamp::now().as_second(),
    )
}

/// The name a new environment for game `id` gets, from its title on GOG.
/// With `save` off the details are read and not cached, as `load_with` does.
pub fn environment_name(
    paths: &Paths,
    client: &Client,
    id: u64,
    save: bool,
) -> Result<String, LoadError> {
    let details = load_with(paths, client, id, false, save)?;
    let title = details.product.title.trim();
    Ok(if title.is_empty() {
        crate::name::from_title(&format!("GOG game {id}"))
    } else {
        crate::name::from_title(title)
    })
}

fn load_at(
    paths: &Paths,
    client: &Client,
    id: u64,
    refresh: bool,
    save: bool,
    now: i64,
) -> Result<Details, LoadError> {
    let path = paths.gog_product_cache(id);
    let cached = cached(paths, id);
    if !refresh
        && let Some(cache) = &cached
        && now
            .checked_sub(cache.fetched_at)
            .is_some_and(|age| (0..FRESH_SECONDS).contains(&age))
    {
        return Ok(Details {
            product: cache.product.clone(),
            warning: None,
        });
    }
    match client.product(id, None) {
        Ok(product) => {
            let cache = Cache {
                fetched_at: now,
                product,
            };
            let warning = if save {
                write_cache(&path, &cache)
                    .err()
                    .map(|error| text!("core-gog-product-unsaved", error).into())
            } else {
                None
            };
            Ok(Details {
                product: cache.product,
                warning,
            })
        }
        Err(error) => fallback(cached, error),
    }
}

fn fallback(cached: Option<Cache>, error: wineo_gog::Error) -> Result<Details, LoadError> {
    match cached {
        Some(cache) => Ok(Details {
            product: cache.product,
            warning: Some(text!("core-gog-product-old", error = client_text::error(&error)).into()),
        }),
        None => Err(LoadError(error)),
    }
}

/// The details saved for a product, however old. Never goes online.
pub fn saved(paths: &Paths, id: u64) -> Option<Product> {
    Some(cached(paths, id)?.product)
}

fn cached(paths: &Paths, id: u64) -> Option<Cache> {
    read_cache(&paths.gog_product_cache(id)).filter(|cache| cache.product.id == id)
}

/// A cache that is missing or unreadable is the same as none.
fn read_cache(path: &Path) -> Option<Cache> {
    serde_json::from_str(&fs::read_to_string(path).ok()?).ok()
}

fn write_cache(path: &Path, cache: &Cache) -> Result<(), Message> {
    let text = serde_json::to_string(cache).map_err(|error| Message::top_error(&error))?;
    write_unique(path, text.as_bytes()).map_err(|error| Message::top_error(&error))
}

#[cfg(test)]
mod tests;
