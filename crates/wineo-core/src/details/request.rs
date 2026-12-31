//! One request and its answer, without following a redirect.

use std::error::Error as _;
use std::future::{Future, poll_fn};
use std::pin::{Pin, pin};
use std::task::Poll;
use std::time::Duration;

use anyhow::Result;
use reqwest::header::{self, HeaderValue};
use reqwest::{Client, Response, StatusCode, Url, redirect};

use super::{Answer, Outcome, Request};
use crate::cancel::Token;
use crate::error::Error;
use crate::text::{Say, Text, fail, text};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Where requests go: where their URLs say, unless a test stands in for every
/// source.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Address(pub(super) Option<Url>);

impl Address {
    /// A debug build given `WINEO_TEST_DETAILS_API` asks the plain HTTP
    /// server it names. A release build passes `debug` false and goes online
    /// whatever the variable says.
    pub(super) fn select(debug: bool, test: Option<&str>) -> Result<Self> {
        let Some(base) = test.filter(|base| debug && !base.is_empty()) else {
            return Ok(Self(None));
        };
        let base = Url::parse(base)
            .ok()
            .filter(|base| base.scheme() == "http")
            .say(|| text!("core-details-test-address"))?;
        Ok(Self(Some(base)))
    }

    /// The URL to ask for `url`. The test server gets the real host as the
    /// first part of the path, so a test can check it.
    pub(super) fn place(&self, url: &str) -> Result<Url> {
        let url = Url::parse(url)?;
        if url.scheme() != "https" {
            fail!("core-details-not-https");
        }
        let Some(base) = &self.0 else {
            return Ok(url);
        };
        let mut placed = base.clone();
        let host = url.host_str().unwrap_or_default();
        placed.set_path(&format!("{host}{}", url.path()));
        placed.set_query(url.query());
        Ok(placed)
    }
}

pub(super) fn client(address: &Address) -> Result<Client> {
    Ok(Client::builder()
        .https_only(address.0.is_none())
        .connect_timeout(CONNECT_TIMEOUT)
        .user_agent(concat!("wineo/", env!("CARGO_PKG_VERSION")))
        // Each hop needs a turn of its own.
        .redirect(redirect::Policy::none())
        // A connection ends with the runtime that `fetch` made for it.
        .pool_max_idle_per_host(0)
        .build()
        .map_err(|error| Error::Network(error.into()))?)
}

pub(super) enum Fetched {
    Done(Outcome),
    Redirect(Url),
    SlowDown {
        /// The Retry-After header.
        said: Option<String>,
    },
    NoConnection,
}

/// The whole exchange within `time_limit`. A cancel or the limit closes the
/// connection before this returns, so nothing is still on its way when the
/// next request may start.
pub(super) fn fetch(
    client: &Client,
    url: &Url,
    request: &Request<'_>,
    time_limit: Duration,
    cancel: &Token,
) -> Result<Fetched> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let fetched = runtime.block_on(async {
        let exchange = tokio::time::timeout(time_limit, exchange(client, url, request));
        let mut exchange = pin!(exchange);
        let mut canceled = cancel.canceled();
        poll_fn(|context| {
            if Pin::new(&mut canceled).poll(context).is_ready() {
                return Poll::Ready(Fetched::Done(Outcome::Canceled));
            }
            exchange
                .as_mut()
                .poll(context)
                .map(|result| result.unwrap_or_else(|_| failed(text!("core-details-too-slow"))))
        })
        .await
    });
    // Dropping it would wait for a name lookup, which can't be stopped.
    runtime.shutdown_background();
    Ok(fetched)
}

async fn exchange(client: &Client, url: &Url, request: &Request<'_>) -> Fetched {
    let mut get = client.get(url.clone());
    // A damaged one from a saved file only costs the shortcut.
    let etag = request
        .etag
        .and_then(|etag| HeaderValue::from_str(etag).ok());
    let conditional = etag.is_some();
    if let Some(etag) = etag {
        get = get.header(header::IF_NONE_MATCH, etag);
    }
    let response = match get.send().await {
        Ok(response) => response,
        Err(error) if error.is_connect() => return Fetched::NoConnection,
        Err(error) => return cut_off(&error),
    };
    let status = response.status();
    if request.source.says_slow_down(status.as_u16()) {
        return Fetched::SlowDown {
            said: header_text(&response, header::RETRY_AFTER),
        };
    }
    match status {
        StatusCode::OK => body(response, request.size_limit).await,
        StatusCode::NOT_MODIFIED if conditional => Fetched::Done(Outcome::Unchanged),
        StatusCode::NOT_FOUND => Fetched::Done(Outcome::Unknown),
        StatusCode::MOVED_PERMANENTLY
        | StatusCode::FOUND
        | StatusCode::SEE_OTHER
        | StatusCode::TEMPORARY_REDIRECT
        | StatusCode::PERMANENT_REDIRECT => header_text(&response, header::LOCATION)
            .and_then(|location| url.join(&location).ok())
            .map_or_else(|| answered(status), Fetched::Redirect),
        _ => answered(status),
    }
}

async fn body(mut response: Response, limit: usize) -> Fetched {
    let etag = header_text(&response, header::ETAG);
    let mut body = Vec::new();
    loop {
        match response.chunk().await {
            Ok(Some(chunk)) if body.len() + chunk.len() > limit => {
                return failed(text!("core-details-too-large"));
            }
            Ok(Some(chunk)) => body.extend_from_slice(&chunk),
            Ok(None) => return Fetched::Done(Outcome::Answer(Answer { body, etag })),
            Err(error) => return cut_off(&error),
        }
    }
}

fn header_text(response: &Response, name: header::HeaderName) -> Option<String> {
    let value = response.headers().get(name)?.to_str().ok()?;
    Some(value.to_owned())
}

fn answered(status: StatusCode) -> Fetched {
    failed(text!("core-details-answered", status = status.to_string()))
}

/// The innermost reason, since reqwest's own words only repeat that the
/// request failed.
fn cut_off(error: &reqwest::Error) -> Fetched {
    let mut reason = error.to_string();
    let mut source = error.source();
    while let Some(inner) = source {
        reason = inner.to_string();
        source = inner.source();
    }
    failed(text!("core-details-cut-off", reason))
}

fn failed(reason: Text) -> Fetched {
    Fetched::Done(Outcome::Failed(reason))
}
