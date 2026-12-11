use std::process::{Command, ExitCode, Stdio};

use wineo_core::gog::account;
use wineo_core::gog::api::{Client, Endpoints};
use wineo_core::key_store::Saved;
use wineo_core::paths::Paths;

use crate::commands::gog_support::Account;
use crate::language::tr;
use crate::prompt;
use crate::style;

/// Opens GOG's login page and logs in with the address of the page the
/// browser lands on. The address holds the one-time login code, so it is
/// read without echo and never printed or kept.
pub(super) fn login(paths: &Paths) -> anyhow::Result<ExitCode> {
    anyhow::ensure!(prompt::interactive(), tr!("gog-login-needs-terminal"));
    let client = wineo_core::gog::client_from_env()?;
    let url = client.login_url();
    println!("{}", tr!("gog-login-browser"));
    println!("{url}");
    open_browser(&client, &url);
    println!("{}", tr!("gog-login-copy-address"));
    let Some(pasted) = prompt::secret(&format!("{}: ", tr!("gog-login-address")))?
        .filter(|pasted| !pasted.is_empty())
    else {
        anyhow::bail!(tr!("gog-login-no-address"));
    };
    let account = Account::new();
    let logged_in = account::login(paths, account.keyring(), client, &pasted)?;
    match &logged_in.username {
        Some(name) => println!("{}", tr!("gog-logged-in", name = name.as_str())),
        None => println!(
            "{}",
            tr!("gog-logged-in-account", id = logged_in.user_id.to_string())
        ),
    }
    if let Saved::File(path) = &logged_in.saved {
        eprintln!(
            "{}",
            style::warning_stderr(tr!(
                "warning-line",
                message = tr!("gog-login-plain-text", path = path.display().to_string())
            ))
        );
    }
    Ok(ExitCode::SUCCESS)
}

/// Best effort: the address is printed too, for a terminal over SSH.
fn open_browser(client: &Client, url: &str) {
    // A fake server in a test isn't GOG, and a browser on it is just noise.
    if client.endpoints() != &Endpoints::production() {
        return;
    }
    let _ = Command::new("xdg-open")
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

pub(super) fn logout(paths: &Paths) -> anyhow::Result<ExitCode> {
    let account = Account::new();
    let out = account::logout(paths, account.keyring())?;
    if !(out.removed.keyring || out.removed.file) {
        println!("{}", tr!("gog-logout-none"));
        return Ok(ExitCode::SUCCESS);
    }
    println!("{}", tr!("gog-logout-removed"));
    if out.cache_removed
        && let Some(user_id) = out.user_id
    {
        println!(
            "{}",
            tr!("gog-logout-owned-removed", id = user_id.to_string())
        );
    }
    Ok(ExitCode::SUCCESS)
}
