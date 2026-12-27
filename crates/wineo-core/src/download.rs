//! Verified upstream downloads, staged on the destination filesystem.

use std::collections::{BTreeMap, VecDeque};
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt, symlink};
use std::path::{Component, Path, PathBuf};
use std::str::FromStr;
use std::time::Duration;

use anyhow::Result;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256, Sha512};

use crate::cancel::Token;
use crate::config::GlobalConfig;
use crate::error::Error;
use crate::paths::{Paths, resolve};
use crate::text::{Say, Text, count, fail, list, text};

pub const RECEIPT: &str = ".wineo-install.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Provider {
    GeProton,
    ProtonCachyos,
    Dxvk,
    Vkd3d,
}

impl Provider {
    pub const ALL: [Self; 4] = [Self::GeProton, Self::ProtonCachyos, Self::Dxvk, Self::Vkd3d];
    pub fn id(self) -> &'static str {
        match self {
            Self::GeProton => "ge-proton",
            Self::ProtonCachyos => "proton-cachyos",
            Self::Dxvk => "dxvk",
            Self::Vkd3d => "vkd3d",
        }
    }
    fn repo(self) -> &'static str {
        match self {
            Self::GeProton => "GloriousEggroll/proton-ge-custom",
            Self::ProtonCachyos => "CachyOS/proton-cachyos",
            Self::Dxvk => "doitsujin/dxvk",
            Self::Vkd3d => "HansKristian-Work/vkd3d-proton",
        }
    }
    fn variant(self) -> &'static str {
        if self == Self::ProtonCachyos {
            "slr"
        } else {
            "baseline"
        }
    }
    /// How the family is written in a message, as opposed to `id`.
    pub fn label(self) -> &'static str {
        match self {
            Self::GeProton => "GE-Proton",
            Self::ProtonCachyos => "Proton-CachyOS",
            Self::Dxvk => "DXVK",
            Self::Vkd3d => "vkd3d-proton",
        }
    }
    pub(crate) fn root(self, paths: &Paths, global: &GlobalConfig) -> Result<PathBuf> {
        Ok(match self {
            Self::GeProton | Self::ProtonCachyos => global.runner_root(paths)?,
            Self::Dxvk => match &global.defaults.dxvk_root {
                Some(p) => paths.config_path(p)?,
                None => paths.default_dxvk_root(),
            },
            Self::Vkd3d => match &global.defaults.vkd3d_root {
                Some(p) => paths.config_path(p)?,
                None => paths.default_vkd3d_root(),
            },
        })
    }
}
impl fmt::Display for Provider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}
impl FromStr for Provider {
    type Err = Text;
    fn from_str(s: &str) -> std::result::Result<Self, Text> {
        Self::ALL
            .into_iter()
            .find(|p| p.id() == s)
            .ok_or_else(|| text!("core-download-unknown-provider", provider = s))
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Asset {
    pub name: String,
    pub browser_download_url: String,
    pub size: u64,
    pub digest: Option<String>,
}
#[derive(Debug, Clone, Deserialize)]
pub struct UpstreamRelease {
    pub tag_name: String,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub prerelease: bool,
    pub assets: Vec<Asset>,
}
#[derive(Debug, Clone)]
pub struct Release {
    pub provider: Provider,
    pub tag: String,
    pub installed_name: String,
    pub asset_name: String,
    pub size: u64,
    asset: Asset,
    checksums: Vec<Asset>,
    stable: bool,
}
impl Release {
    pub fn destination(&self, paths: &Paths, global: &GlobalConfig) -> Result<PathBuf> {
        Ok(self
            .provider
            .root(paths, global)?
            .join(&self.installed_name))
    }
    pub fn verification(&self) -> Text {
        let mut methods: Vec<Text> = self
            .checksums
            .iter()
            .map(|asset| Text::plain(&asset.name))
            .collect();
        if self.asset.digest.is_some() {
            methods.push(text!("core-download-verified-by-github"));
        }
        if methods.is_empty() {
            return text!("core-download-unverified");
        }
        text!(
            "core-download-verified-by",
            methods = list(&methods, text!("core-list-plus"))
        )
    }
    /// Whether `install` has a checksum to verify the archive against, read
    /// from the release metadata without fetching anything.
    pub fn verifiable(&self) -> bool {
        self.asset.digest.is_some() || !self.checksums.is_empty()
    }
}
#[derive(Debug)]
pub struct Catalog {
    pub releases: Vec<Release>,
    pub has_more: bool,
}
#[derive(Debug)]
pub enum Progress {
    Downloading { received: u64, total: u64 },
    Verifying,
    Extracting,
    Installed(PathBuf),
    AlreadyInstalled(PathBuf),
}

/// A response whose status the caller reads for itself.
pub struct Response {
    pub status: u16,
    pub body: Box<dyn Read>,
}

/// An injectable streaming transport. Production requests and redirects are HTTPS only.
pub trait Transport {
    fn get(&self, url: &str) -> Result<Box<dyn Read>>;

    /// A GET whose status the caller reads, sending `bearer` as a bearer token
    /// when given, for APIs. Transports that never make one keep this refusal.
    fn request(&self, url: &str, bearer: Option<&str>) -> Result<Response> {
        let _ = bearer;
        fail!("core-download-no-api-requests", url)
    }

    /// Keeps header metadata available without changing the response shape.
    fn request_with_length(
        &self,
        url: &str,
        bearer: Option<&str>,
    ) -> Result<(Response, Option<u64>)> {
        self.request(url, bearer).map(|response| (response, None))
    }
}
/// Clones share one connection pool and its worker thread. The origin is
/// the one place plain HTTP may go, set only for a debug build's test catalog.
#[derive(Clone)]
pub struct Https(reqwest::blocking::Client, Option<Origin>);
impl Https {
    /// An HTTPS client for API requests.
    pub fn new() -> Result<Self> {
        Ok(Self(http_client(true, Duration::from_secs(10))?, None))
    }

    fn allows(&self, url: &str) -> Result<bool> {
        let url = reqwest::Url::parse(url)?;
        Ok(url.scheme() == "https"
            || url.scheme() == "http" && self.1.as_ref().is_some_and(|origin| origin.admits(&url)))
    }
}

/// GitHub's answer once the rate limit is used up. It travels inside
/// `Error::Network`, so it reads and classifies like any network error, and
/// a batch can still tell it apart and stop asking.
#[derive(Debug, Clone)]
pub struct RateLimited(Text);
impl fmt::Display for RateLimited {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
impl std::error::Error for RateLimited {}
impl RateLimited {
    pub(crate) fn status(status: reqwest::StatusCode) -> Self {
        Self(text!(
            "core-download-rate-limited",
            status = status.to_string()
        ))
    }

    pub(crate) fn text(&self) -> Text {
        self.0.clone()
    }

    /// The same answer again, for a request that was never sent.
    pub fn to_error(&self) -> anyhow::Error {
        Error::Network(Box::new(self.clone())).into()
    }
}

/// The rate-limit answer somewhere in `error`, if that is what it was.
pub fn rate_limited(error: &anyhow::Error) -> Option<RateLimited> {
    error
        .chain()
        .find_map(|cause| match cause.downcast_ref::<Error>() {
            Some(Error::Network(inner)) => inner.downcast_ref::<RateLimited>().cloned(),
            _ => cause.downcast_ref::<RateLimited>().cloned(),
        })
}

const GITHUB_API: &str = "https://api.github.com";

/// A host and port plain HTTP may reach.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Origin {
    host: String,
    port: u16,
}
impl Origin {
    fn admits(&self, url: &reqwest::Url) -> bool {
        url.host_str() == Some(self.host.as_str()) && url.port_or_known_default() == Some(self.port)
    }
}

/// Where the release catalog lives, and the one origin plain HTTP may reach.
#[derive(Debug, PartialEq, Eq)]
struct Endpoints {
    api: String,
    plain_http: Option<Origin>,
}

/// GitHub, except that a debug build given `WINEO_TEST_RELEASES_API` asks the
/// plain HTTP server it names, so CLI tests can stand in for GitHub. A
/// release build passes `debug` false and gets the constants whatever the
/// variable says.
fn endpoints(debug: bool, test_api: Option<&str>) -> Result<Endpoints> {
    let Some(base) = test_api.filter(|base| debug && !base.is_empty()) else {
        return Ok(Endpoints {
            api: GITHUB_API.into(),
            plain_http: None,
        });
    };
    let url = reqwest::Url::parse(base).say(|| text!("core-download-test-api-not-url"))?;
    if url.scheme() != "http" {
        fail!("core-download-test-api-not-http");
    }
    let origin = Origin {
        host: url
            .host_str()
            .say(|| text!("core-download-test-api-no-host"))?
            .to_owned(),
        port: url
            .port_or_known_default()
            .say(|| text!("core-download-test-api-no-port"))?,
    };
    Ok(Endpoints {
        api: base.trim_end_matches('/').into(),
        plain_http: Some(origin),
    })
}

/// Redirects that stay on the test catalog's host and port, as many as the
/// default policy allows. What it says is plain English, since only a debug
/// build has a test catalog.
fn redirects_within(origin: Origin) -> reqwest::redirect::Policy {
    reqwest::redirect::Policy::custom(move |attempt| {
        if attempt.previous().len() >= 10 {
            attempt.error("too many redirects")
        } else if origin.admits(attempt.url()) {
            attempt.follow()
        } else {
            let refused = format!("redirect outside the test catalog: {}", attempt.url());
            attempt.error(refused)
        }
    })
}

/// Something a batch builds once, when its first item needs it, instead of
/// once per item. A blocking HTTP client costs a thread and a TLS setup. A
/// failed build isn't kept, so each item that asks after a failure gets the
/// error it would have built for itself.
pub struct Lazy<T>(std::cell::OnceCell<T>);

impl<T> Default for Lazy<T> {
    fn default() -> Self {
        Self(std::cell::OnceCell::new())
    }
}

impl<T> Lazy<T> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get_or_try_init<E>(&self, build: impl FnOnce() -> Result<T, E>) -> Result<&T, E> {
        if let Some(value) = self.0.get() {
            return Ok(value);
        }
        let value = build()?;
        Ok(self.0.get_or_init(|| value))
    }
}

impl Lazy<Https> {
    /// The batch's client, built on first use.
    pub fn https(&self) -> Result<&Https> {
        self.get_or_try_init(Https::new)
    }
}
impl Transport for Https {
    fn request(&self, url: &str, bearer: Option<&str>) -> Result<Response> {
        self.request_with_length(url, bearer)
            .map(|(response, _)| response)
    }

    fn request_with_length(
        &self,
        url: &str,
        bearer: Option<&str>,
    ) -> Result<(Response, Option<u64>)> {
        if !self.allows(url)? {
            fail!("core-download-api-not-https");
        }
        let mut request = self.0.get(url);
        if let Some(token) = bearer {
            request = request.bearer_auth(token);
        }
        let response = request
            .send()
            .map_err(|err| Error::Network(err.without_url().into()))
            .say(|| text!("core-download-request", url))?;
        let content_length = response.content_length();
        Ok((
            Response {
                status: response.status().as_u16(),
                body: Box::new(response),
            },
            content_length,
        ))
    }

    fn get(&self, url: &str) -> Result<Box<dyn Read>> {
        self.get_retrying(url, &RETRY_WAITS)
    }
}

/// Pauses before the second and third attempts at a download the server
/// answered with a 5xx, which is usually a hiccup that clears on its own.
const RETRY_WAITS: [Duration; 2] = [Duration::from_secs(1), Duration::from_secs(2)];

/// How one attempt at a download failed.
enum Attempt {
    /// A 5xx answer, worth asking again.
    Transient(anyhow::Error),
    Failed(anyhow::Error),
}

impl Https {
    /// Asks again after each of `waits` while the server answers 5xx. This is
    /// safe because the body hasn't been handed out yet, so a retry can't
    /// leave a half-read stream behind. Connect errors and timeouts aren't
    /// retried.
    fn get_retrying(&self, url: &str, waits: &[Duration]) -> Result<Box<dyn Read>> {
        let mut waits = waits.iter();
        loop {
            match self.get_once(url) {
                Ok(body) => return Ok(body),
                Err(Attempt::Transient(error)) => match waits.next() {
                    Some(wait) => std::thread::sleep(*wait),
                    None => return Err(error),
                },
                Err(Attempt::Failed(error)) => return Err(error),
            }
        }
    }

    fn get_once(&self, url: &str) -> std::result::Result<Box<dyn Read>, Attempt> {
        if !self.allows(url).map_err(Attempt::Failed)? {
            return Err(Attempt::Failed(text!("core-download-not-https").into()));
        }
        let response = self
            .0
            .get(url)
            .send()
            .map_err(|err| Error::Network(err.without_url().into()))
            .say(|| text!("core-download-request", url))
            .map_err(Attempt::Failed)?;
        let status = response.status();
        if status.as_u16() == 403 || status.as_u16() == 429 {
            return Err(Attempt::Failed(RateLimited::status(status).to_error()));
        }
        if status.is_client_error() || status.is_server_error() {
            // reqwest's own status error repeats the URL the context names.
            let answer = text!("core-download-answered", status = status.to_string());
            return Err(Error::Network(std::io::Error::other(answer).into()))
                .say(|| text!("core-download-request", url))
                .map_err(if status.is_server_error() {
                    Attempt::Transient
                } else {
                    Attempt::Failed
                });
        }
        Ok(Box::new(response))
    }
}
pub struct Client<T = Https> {
    transport: T,
    api: String,
}
impl Client<Https> {
    pub fn new() -> Result<Self> {
        if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
            fail!("core-download-unsupported-host");
        }
        #[cfg(debug_assertions)]
        let test_api = std::env::var("WINEO_TEST_RELEASES_API").ok();
        #[cfg(not(debug_assertions))]
        let test_api: Option<String> = None;
        let endpoints = endpoints(cfg!(debug_assertions), test_api.as_deref())?;
        let timeout = Duration::from_secs(5);
        let client = match &endpoints.plain_http {
            None => http_client(true, timeout)?,
            Some(origin) => {
                http_client_following(false, timeout, redirects_within(origin.clone()))?
            }
        };
        Ok(Self {
            transport: Https(client, endpoints.plain_http),
            api: endpoints.api,
        })
    }
}
fn http_client(https_only: bool, timeout: Duration) -> Result<reqwest::blocking::Client> {
    http_client_following(https_only, timeout, reqwest::redirect::Policy::limited(10))
}

/// The same client with its own redirect policy, for requests that carry a
/// secret in the URL and must not follow it anywhere.
pub(crate) fn http_client_following(
    https_only: bool,
    timeout: Duration,
    redirects: reqwest::redirect::Policy,
) -> Result<reqwest::blocking::Client> {
    // Blocking responses apply this timeout to each Read, not the entire archive.
    Ok(reqwest::blocking::Client::builder()
        .https_only(https_only)
        .connect_timeout(timeout)
        .timeout(timeout)
        .user_agent(concat!("wineo/", env!("CARGO_PKG_VERSION")))
        .redirect(redirects)
        .build()
        .map_err(|err| Error::Network(err.into()))?)
}

impl<T: Transport> Client<T> {
    pub fn with_transport(transport: T) -> Self {
        Self {
            transport,
            api: GITHUB_API.into(),
        }
    }
    fn metadata<U: serde::de::DeserializeOwned>(&self, url: &str) -> Result<U> {
        let mut data = Vec::new();
        self.transport
            .get(url)?
            .take(8 * 1024 * 1024 + 1)
            .read_to_end(&mut data)
            .map_err(|err| Error::Network(err.into()))?;
        if data.len() > 8 * 1024 * 1024 {
            fail!("core-download-metadata-too-large");
        }
        serde_json::from_slice(&data).say(|| text!("core-download-metadata-invalid"))
    }
    pub fn list(&self, provider: Provider, page: u32) -> Result<Catalog> {
        if page == 0 {
            fail!("core-download-page-zero");
        }
        let releases: Vec<UpstreamRelease> = self.metadata(&format!(
            "{}/repos/{}/releases?per_page=30&page={page}",
            self.api,
            provider.repo()
        ))?;
        let has_more = releases.len() == 30;
        let mut selected = Vec::new();
        for release in releases {
            if !release.draft
                && !release.prerelease
                && let Some(release) = select_asset(provider, release)?
            {
                selected.push(release);
            }
        }
        Ok(Catalog {
            releases: selected,
            has_more,
        })
    }
    pub fn select(&self, provider: Provider, tag: Option<&str>) -> Result<Release> {
        if let Some(tag) = tag {
            let mut url = reqwest::Url::parse(&format!(
                "{}/repos/{}/releases/tags/",
                self.api,
                provider.repo()
            ))?;
            url.path_segments_mut()
                .ok()
                .say(|| text!("core-download-release-url"))?
                .pop_if_empty()
                .push(tag);
            let upstream: UpstreamRelease = self.metadata(url.as_str())?;
            if upstream.tag_name != tag {
                fail!("core-download-other-tag");
            }
            if upstream.draft {
                fail!("core-download-draft");
            }
            return select_asset(provider, upstream)?.say(|| text!("core-download-no-archive"));
        }
        for page in 1..=1000 {
            let catalog = self.list(provider, page)?;
            if let Some(release) = catalog.releases.into_iter().next() {
                return Ok(release);
            }
            if !catalog.has_more {
                break;
            }
        }
        fail!("core-download-no-stable", provider = provider.id())
    }

    pub fn select_pinned(&self, provider: Provider, installed_name: &str) -> Result<Release> {
        let tag = pinned_tag(provider, installed_name)?;
        let release = self.select(provider, Some(&tag))?;
        if release.installed_name != installed_name {
            fail!(
                "core-download-other-build",
                tag = release.tag,
                build = release.installed_name,
                wanted = installed_name
            );
        }
        Ok(release)
    }
    pub fn install(
        &self,
        paths: &Paths,
        global: &GlobalConfig,
        release: &Release,
        cancelled: &Token,
        progress: impl FnMut(Progress),
    ) -> Result<PathBuf> {
        self.install_with_phase(paths, global, release, cancelled, progress, |_| {})
    }
    fn install_with_phase(
        &self,
        paths: &Paths,
        global: &GlobalConfig,
        release: &Release,
        cancelled: &Token,
        mut progress: impl FnMut(Progress),
        mut phase: impl FnMut(InstallPhase),
    ) -> Result<PathBuf> {
        check_cancel(cancelled)?;
        let destination = destination_identity(&release.destination(paths, global)?)?;
        let _lock = InstallLock::acquire(&destination)?;
        let kind = match release.provider {
            Provider::GeProton | Provider::ProtonCachyos => crate::build_lock::Kind::Runner,
            Provider::Dxvk => crate::build_lock::Kind::Dxvk,
            Provider::Vkd3d => crate::build_lock::Kind::Vkd3d,
        };
        let name = destination
            .file_name()
            .and_then(|name| name.to_str())
            .say(|| text!("core-download-destination-invalid"))?;
        let _build_guard = crate::build_lock::shared(paths, kind, name)?;
        remove_abandoned_stages(&destination)?;
        let expected = self.expected_digests(release)?;
        check_cancel(cancelled)?;
        let receipt_base = Receipt {
            provider: release.provider,
            version: release.tag.clone(),
            architecture: "x86_64".into(),
            variant: release.provider.variant().into(),
            stable: release.stable,
            asset: release.asset_name.clone(),
            digest: String::new(),
            verified_digests: Vec::new(),
        };
        if destination.symlink_metadata().is_ok() {
            if destination.symlink_metadata()?.file_type().is_symlink() {
                fail!("core-download-destination-link", path = destination);
            }
            let receipt: Receipt = serde_json::from_slice(
                &fs::read(destination.join(RECEIPT))
                    .say(|| text!("core-download-destination-untracked"))?,
            )?;
            let mut matching = receipt.clone();
            matching.digest.clear();
            matching.verified_digests.clear();
            if matching != receipt_base
                || !expected
                    .iter()
                    .all(|d| receipt.verified_digests.contains(d))
            {
                fail!("core-download-destination-differs", path = destination);
            }
            validate_layout(release.provider, &destination)?;
            progress(Progress::AlreadyInstalled(destination.clone()));
            return Ok(destination);
        }
        let parent = destination
            .parent()
            .say(|| text!("core-download-no-parent"))?;
        let stage = tempfile::Builder::new()
            .prefix(&stage_prefix(&destination))
            .tempdir_in(parent)?;
        let archive_path = stage.path().join("archive");
        let mut output = File::create(&archive_path)?;
        let mut response = self.transport.get(&release.asset.browser_download_url)?;
        let mut sha256 = Sha256::new();
        let mut sha512 = Sha512::new();
        let mut received = 0u64;
        let mut buffer = [0; 128 * 1024];
        loop {
            check_cancel(cancelled)?;
            let count = response
                .read(&mut buffer)
                .map_err(|err| Error::Network(err.into()))
                .say(|| text!("core-download-interrupted"))?;
            if count == 0 {
                break;
            }
            received += count as u64;
            if received > release.size {
                fail!("core-download-archive-too-large");
            }
            output.write_all(&buffer[..count])?;
            sha256.update(&buffer[..count]);
            sha512.update(&buffer[..count]);
            progress(Progress::Downloading {
                received,
                total: release.size,
            });
        }
        if received != release.size {
            fail!(
                "core-download-archive-short",
                expected = release.size,
                count = count(release.size),
                received
            );
        }
        output.sync_all()?;
        drop(output);
        progress(Progress::Verifying);
        let digests = [
            format!("sha256:{:x}", sha256.finalize()),
            format!("sha512:{:x}", sha512.finalize()),
        ];
        for digest in &expected {
            if !digests.contains(digest) {
                fail!("core-download-checksum-mismatch", digest);
            }
        }
        progress(Progress::Extracting);
        let unpacked = stage.path().join("unpacked");
        fs::create_dir(&unpacked)?;
        extract(&archive_path, &release.asset_name, &unpacked, cancelled)?;
        let build = locate_build(release.provider, &unpacked)?;
        if build.join(RECEIPT).try_exists()? {
            fail!("core-download-receipt-in-build");
        }
        let receipt = Receipt {
            digest: digests[0].clone(),
            verified_digests: expected,
            ..receipt_base
        };
        fs::write(build.join(RECEIPT), serde_json::to_vec_pretty(&receipt)?)?;
        phase(InstallPhase::BeforePublication);
        check_cancel(cancelled)?;
        publish(&build, &destination)?;
        phase(InstallPhase::AfterPublication);
        progress(Progress::Installed(destination.clone()));
        Ok(destination)
    }
    fn expected_digests(&self, release: &Release) -> Result<Vec<String>> {
        let mut digests = Vec::new();
        if let Some(digest) = &release.asset.digest {
            validate_digest(digest, "sha256")?;
            digests.push(digest.to_lowercase());
        }
        for asset in &release.checksums {
            let mut data = String::new();
            self.transport
                .get(&asset.browser_download_url)?
                .take(1024 * 1024 + 1)
                .read_to_string(&mut data)
                .map_err(|err| Error::Network(err.into()))?;
            if data.len() > 1024 * 1024 {
                fail!("core-download-checksum-too-large");
            }
            digests.push(parse_checksum(&data, &release.asset_name, &asset.name)?);
        }
        if digests.is_empty() {
            fail!("core-download-no-checksum", asset = release.asset_name);
        }
        Ok(digests)
    }
}

enum InstallPhase {
    BeforePublication,
    AfterPublication,
}

fn stage_prefix(destination: &Path) -> String {
    format!(
        ".wineo-stage-{:x}-",
        Sha256::digest(destination.as_os_str().as_encoded_bytes())
    )
}

fn remove_abandoned_stages(destination: &Path) -> Result<()> {
    let parent = destination
        .parent()
        .say(|| text!("core-download-no-parent"))?;
    let prefix = stage_prefix(destination);
    // The destination lock excludes another install from actively using this prefix.
    for entry in fs::read_dir(parent)? {
        let entry = entry?;
        if entry.file_name().to_string_lossy().starts_with(&prefix) && entry.file_type()?.is_dir() {
            fs::remove_dir_all(entry.path())?;
        }
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Receipt {
    pub provider: Provider,
    pub version: String,
    pub architecture: String,
    pub variant: String,
    pub stable: bool,
    pub asset: String,
    pub digest: String,
    #[serde(default)]
    pub verified_digests: Vec<String>,
}

fn archive_stem(name: &str) -> Option<&str> {
    [".tar.gz", ".tar.xz", ".tar.zst"]
        .into_iter()
        .find_map(|ext| name.strip_suffix(ext))
}
fn supported(provider: Provider, name: &str, tag: &str) -> bool {
    let Some(stem) = archive_stem(name) else {
        return false;
    };
    match provider {
        Provider::GeProton => {
            stem == tag || stem == format!("{tag}-x86_64") || stem == format!("{tag}-x86-64")
        }
        Provider::Dxvk => [
            format!("dxvk-{}", tag.trim_start_matches('v')),
            format!("dxvk-{}-x86_64", tag.trim_start_matches('v')),
        ]
        .contains(&stem.to_string()),
        Provider::Vkd3d => [
            format!("vkd3d-proton-{}", tag.trim_start_matches('v')),
            format!("vkd3d-proton-{}-x86_64", tag.trim_start_matches('v')),
        ]
        .contains(&stem.to_string()),
        Provider::ProtonCachyos => {
            let stem = stem.to_ascii_lowercase();
            stem.starts_with("proton-cachyos-")
                && stem.contains("-slr-")
                && (stem.ends_with("-x86_64") || stem.ends_with("-x86-64"))
                && !["-v3", "-v4", "-avx", "aarch64", "arm64", "-native"]
                    .iter()
                    .any(|s| stem.contains(s))
        }
    }
}
/// Select by provider conventions, never by the first filename in the response.
pub fn select_asset(provider: Provider, upstream: UpstreamRelease) -> Result<Option<Release>> {
    let mut matches: Vec<_> = upstream
        .assets
        .iter()
        .filter(|a| supported(provider, &a.name, &upstream.tag_name))
        .collect();
    // GE's transition releases publish gzip and zstd for the same build, but
    // the upstream SHA512 manifest covers its conventional gzip package only.
    if provider == Provider::GeProton && matches.len() > 1 {
        let gzip: Vec<_> = matches
            .iter()
            .filter(|asset| asset.name.ends_with(".tar.gz"))
            .copied()
            .collect();
        if gzip.len() == 1
            && matches
                .iter()
                .all(|asset| archive_stem(&asset.name) == archive_stem(&gzip[0].name))
        {
            matches = gzip;
        }
    }
    if matches.len() > 1 {
        fail!(
            "core-download-archives-ambiguous",
            provider = provider.id(),
            tag = upstream.tag_name
        );
    }
    let Some(asset) = matches.first() else {
        return Ok(None);
    };
    if !crate::name::is_valid_runner(&upstream.tag_name) {
        fail!("core-download-tag-unusable");
    }
    let installed_name = match provider {
        Provider::GeProton => upstream.tag_name.clone(),
        Provider::ProtonCachyos => archive_stem(&asset.name).unwrap().to_owned(),
        Provider::Dxvk => format!("dxvk-{}", upstream.tag_name.trim_start_matches('v')),
        Provider::Vkd3d => format!("vkd3d-proton-{}", upstream.tag_name.trim_start_matches('v')),
    };
    if !crate::name::is_valid_runner(&installed_name) {
        fail!("core-download-build-name-invalid");
    }
    let stem = archive_stem(&asset.name).unwrap();
    let checksums = upstream
        .assets
        .iter()
        .filter(|a| {
            let lower = a.name.to_ascii_lowercase();
            ["sha256sum", "sha512sum", "sha256", "sha512"]
                .into_iter()
                .any(|suffix| {
                    a.name == format!("{stem}.{suffix}")
                        || a.name == format!("{}.{suffix}", asset.name)
                })
                || [
                    "sha256sums",
                    "sha512sums",
                    "sha256sums.txt",
                    "sha512sums.txt",
                    "checksums.txt",
                ]
                .contains(&lower.as_str())
        })
        .cloned()
        .collect();
    Ok(Some(Release {
        provider,
        tag: upstream.tag_name,
        installed_name,
        asset_name: asset.name.clone(),
        size: asset.size,
        asset: (*asset).clone(),
        checksums,
        stable: !upstream.draft && !upstream.prerelease,
    }))
}
fn validate_digest(digest: &str, algorithm: &str) -> Result<()> {
    let (kind, hex) = digest
        .split_once(':')
        .say(|| text!("core-download-checksum-malformed"))?;
    if kind != algorithm
        || hex.len() != if kind == "sha256" { 64 } else { 128 }
        || !hex.bytes().all(|b| b.is_ascii_hexdigit())
    {
        fail!("core-download-checksum-unusable", algorithm);
    }
    Ok(())
}
fn parse_checksum(text: &str, asset: &str, document: &str) -> Result<String> {
    let mut matches = Vec::new();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let Some(hash) = parts.next() else {
            continue;
        };
        let Some(name) = parts.next() else {
            continue;
        };
        if name
            .trim_start_matches('*')
            .strip_prefix("./")
            .unwrap_or(name.trim_start_matches('*'))
            != asset
        {
            continue;
        }
        if parts.next().is_some() {
            fail!("core-download-checksum-entry", asset);
        }
        let algorithm = match hash.len() {
            64 => "sha256",
            128 => "sha512",
            _ => fail!("core-download-checksum-unknown", document),
        };
        let digest = format!("{algorithm}:{}", hash.to_ascii_lowercase());
        validate_digest(&digest, algorithm)?;
        matches.push(digest);
    }
    if matches.len() != 1 {
        fail!("core-download-checksum-count", document, asset);
    }
    Ok(matches.remove(0))
}
fn check_cancel(cancelled: &Token) -> Result<()> {
    if cancelled.is_canceled() {
        return Err(Error::Canceled(crate::error::Work::Download).into());
    }
    Ok(())
}

pub fn pinned_tag(provider: Provider, installed_name: &str) -> Result<String> {
    let prefix = match provider {
        Provider::Dxvk => "dxvk-",
        Provider::Vkd3d => "vkd3d-proton-",
        _ => fail!("core-download-not-component"),
    };
    let version = installed_name
        .strip_prefix(prefix)
        .filter(|v| !v.is_empty());
    let version = version.say(|| {
        text!(
            "core-download-not-upstream-build",
            build = installed_name,
            provider = provider.id()
        )
    })?;
    Ok(format!("v{version}"))
}

fn destination_identity(destination: &Path) -> Result<PathBuf> {
    let parent = destination
        .parent()
        .say(|| text!("core-download-no-parent"))?;
    let leaf = destination
        .file_name()
        .say(|| text!("core-download-no-file-name"))?;
    Ok(resolve(parent).join(leaf))
}

/// The lock file stays in place so another process cannot acquire a new inode.
pub struct InstallLock {
    file: File,
}
impl InstallLock {
    pub fn acquire(destination: &Path) -> Result<Self> {
        let file = Self::open(destination)?;
        match rustix::fs::flock(&file, rustix::fs::FlockOperation::NonBlockingLockExclusive) {
            Ok(()) => {}
            Err(rustix::io::Errno::WOULDBLOCK) => {
                let name = destination.file_name().unwrap_or_default();
                fail!(
                    "core-download-running",
                    name = name.to_string_lossy().as_ref()
                );
            }
            Err(error) => return Err(error).say(|| text!("core-download-lock")),
        }
        Ok(Self { file })
    }

    /// The same lock, waiting for another holder to finish instead of
    /// failing, so the second of two downloads finds the first one's file.
    /// A cancel stops the wait.
    pub(crate) fn acquire_waiting(destination: &Path, cancelled: &Token) -> Result<Self> {
        let file = Self::open(destination)?;
        loop {
            match rustix::fs::flock(&file, rustix::fs::FlockOperation::NonBlockingLockExclusive) {
                Ok(()) => return Ok(Self { file }),
                Err(rustix::io::Errno::WOULDBLOCK) => {
                    check_cancel(cancelled)?;
                    cancelled.wait_timeout(Duration::from_millis(50));
                }
                Err(error) => {
                    return Err(std::io::Error::from(error))
                        .say(|| text!("core-download-lock-waiting"));
                }
            }
        }
    }

    fn open(destination: &Path) -> Result<File> {
        let destination = destination_identity(destination)?;
        let parent = destination
            .parent()
            .say(|| text!("core-download-no-parent"))?;
        fs::create_dir_all(parent)?;
        let key = format!(
            "{:x}",
            Sha256::digest(destination.as_os_str().as_encoded_bytes())
        );
        Ok(OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32)
            .open(parent.join(format!(".wineo-lock-{key}")))?)
    }
}
impl Drop for InstallLock {
    fn drop(&mut self) {
        // A forked child inherits a copy of the fd, which keeps the flock held
        // on the open file description until it exits or execs. An explicit
        // unlock frees the lock the moment this holder is done with it.
        let _ = rustix::fs::flock(&self.file, rustix::fs::FlockOperation::Unlock);
    }
}
pub fn publish(staging: &Path, destination: &Path) -> Result<()> {
    rustix::fs::renameat_with(
        rustix::fs::CWD,
        staging,
        rustix::fs::CWD,
        destination,
        rustix::fs::RenameFlags::NOREPLACE,
    )
    .say(|| text!("core-download-publish", path = destination))?;
    Ok(())
}

fn safe_path(path: &Path) -> Result<PathBuf> {
    let mut result = PathBuf::new();
    for part in path.components() {
        match part {
            Component::Normal(s) => result.push(s),
            Component::CurDir => {}
            _ => fail!("core-download-path-unsafe", path),
        }
    }
    if result.as_os_str().is_empty() {
        fail!("core-download-path-empty");
    }
    Ok(result)
}
fn parents_are_directories(root: &Path, path: &Path) -> Result<()> {
    let mut parent = root.to_owned();
    for component in path.parent().unwrap_or(Path::new("")).components() {
        parent.push(component);
        match fs::symlink_metadata(&parent) {
            Ok(meta) => {
                if !meta.is_dir() || meta.file_type().is_symlink() {
                    fail!("core-download-parent-not-directory", path = parent);
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => fs::create_dir(&parent)?,
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}
fn validate_link(path: &Path, links: &BTreeMap<PathBuf, PathBuf>) -> Result<()> {
    let mut todo: VecDeque<_> = path
        .components()
        .map(|p| p.as_os_str().to_owned())
        .collect();
    let mut resolved = PathBuf::new();
    let mut followed = 0;
    while let Some(part) = todo.pop_front() {
        if part == "." {
            continue;
        }
        if part == ".." {
            if !resolved.pop() {
                fail!("core-download-link-escapes");
            }
            continue;
        }
        resolved.push(part);
        if let Some(target) = links.get(&resolved) {
            followed += 1;
            if followed > 40 {
                fail!("core-download-link-cycle");
            }
            if target.is_absolute() {
                fail!("core-download-link-absolute");
            }
            resolved.pop();
            let components: Vec<_> = target
                .components()
                .map(|p| p.as_os_str().to_owned())
                .collect();
            for component in components.into_iter().rev() {
                todo.push_front(component);
            }
        }
    }
    Ok(())
}
fn extract(archive: &Path, name: &str, root: &Path, cancelled: &Token) -> Result<()> {
    let file = File::open(archive)?;
    let reader: Box<dyn Read> = if name.ends_with(".tar.gz") {
        Box::new(flate2::read::GzDecoder::new(file))
    } else if name.ends_with(".tar.xz") {
        Box::new(xz2::read::XzDecoder::new(file))
    } else if name.ends_with(".tar.zst") {
        Box::new(zstd::stream::read::Decoder::new(file)?)
    } else {
        fail!("core-download-compression")
    };
    let mut archive = tar::Archive::new(reader);
    let mut symlinks = BTreeMap::new();
    let mut hardlinks = Vec::new();
    let mut seen = BTreeMap::new();
    for entry in archive.entries()? {
        check_cancel(cancelled)?;
        let mut entry = entry?;
        let path = safe_path(&entry.path()?)?;
        if path.file_name().is_some_and(|s| s == RECEIPT) {
            fail!("core-download-receipt-in-archive");
        }
        let kind = entry.header().entry_type();
        if let Some(previous) = seen.insert(path.clone(), kind)
            && !(kind.is_dir() && previous.is_dir())
        {
            fail!("core-download-path-twice", path);
        }
        parents_are_directories(root, &path)?;
        let target = root.join(&path);
        if kind.is_dir() {
            fs::create_dir_all(&target)?;
        } else if kind.is_file() {
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&target)?;
            let mut buffer = [0; 128 * 1024];
            loop {
                check_cancel(cancelled)?;
                let n = entry.read(&mut buffer)?;
                if n == 0 {
                    break;
                }
                file.write_all(&buffer[..n])?;
            }
            fs::set_permissions(
                &target,
                fs::Permissions::from_mode(entry.header().mode()? & 0o777),
            )?;
        } else if kind.is_symlink() || kind.is_hard_link() {
            let link = entry
                .link_name()?
                .say(|| text!("core-download-link-no-target"))?
                .into_owned();
            if kind.is_symlink() {
                if link.is_absolute() {
                    fail!("core-download-symlink-absolute");
                }
                symlinks.insert(path, link);
            } else {
                hardlinks.push((path, safe_path(&link)?));
            }
        } else {
            fail!("core-download-special-entry", path);
        }
    }
    for path in symlinks.keys() {
        validate_link(path, &symlinks)?;
    }
    // Hardlinks can only reference extracted regular files, never symlinks.
    while !hardlinks.is_empty() {
        let before = hardlinks.len();
        let mut pending = Vec::new();
        for (path, target) in hardlinks {
            match fs::symlink_metadata(root.join(&target)) {
                Ok(meta) => {
                    if !meta.is_file() {
                        fail!("core-download-hardlink-not-file");
                    }
                    fs::hard_link(root.join(target), root.join(path))?;
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => pending.push((path, target)),
                Err(e) => return Err(e.into()),
            }
        }
        if pending.len() >= before {
            fail!("core-download-hardlink-missing");
        }
        hardlinks = pending;
    }
    for (path, target) in symlinks {
        if root.join(&path).try_exists()? {
            fail!("core-download-symlink-conflict");
        }
        symlink(target, root.join(path))?;
    }
    Ok(())
}
fn validate_layout(provider: Provider, root: &Path) -> Result<()> {
    match provider {
        Provider::GeProton | Provider::ProtonCachyos => {
            let metadata =
                fs::metadata(root.join("proton")).say(|| text!("core-download-no-proton"))?;
            if !metadata.is_file() || metadata.permissions().mode() & 0o111 == 0 {
                fail!("core-download-proton-not-executable");
            }
            if !["files", "dist"].into_iter().any(|d| {
                ["wine", "wineserver"].iter().all(|name| {
                    fs::metadata(root.join(d).join("bin").join(name))
                        .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
                })
            }) {
                fail!("core-download-no-wine");
            }
        }
        Provider::Dxvk | Provider::Vkd3d => {
            let (narrow, marker) = if provider == Provider::Dxvk {
                ("x32", "dxgi.dll")
            } else {
                ("x86", "d3d12.dll")
            };
            if !root.join("x64").join(marker).is_file() || !root.join(narrow).join(marker).is_file()
            {
                fail!("core-download-no-dlls");
            }
        }
    }
    Ok(())
}
fn locate_build(provider: Provider, root: &Path) -> Result<PathBuf> {
    if validate_layout(provider, root).is_ok() {
        return Ok(root.to_owned());
    }
    let entries: Vec<_> = fs::read_dir(root)?.collect::<std::io::Result<_>>()?;
    if entries.len() != 1 || !entries[0].file_type()?.is_dir() {
        fail!("core-download-several-builds");
    }
    let build = entries[0].path();
    validate_layout(provider, &build)?;
    Ok(build)
}

#[cfg(test)]
mod tests;
