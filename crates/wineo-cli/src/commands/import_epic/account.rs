use std::process::{Command, ExitCode, Stdio};

use wineo_core::config::GlobalConfig;
use wineo_core::epic::account::{self, LOGIN_URL, LoginCode};
use wineo_core::paths::Paths;

use super::setup::{self, Found};
use super::{Args, HOST_ONLY};
use crate::commands::transfer::Cancellation;
use crate::language::tr;
use crate::prompt;

/// Opens Epic's login page and logs in with what the page shows. That holds
/// a one-time login code, so it is read without echo and never printed.
pub(super) fn login(paths: &Paths, args: &Args) -> anyhow::Result<ExitCode> {
    anyhow::ensure!(
        args.dry_run || prompt::interactive(),
        tr!("epic-login-needs-terminal")
    );
    let global = GlobalConfig::load(paths)?;
    let Some(legendary) = setup::obtain(paths, &global, args)? else {
        return Ok(ExitCode::SUCCESS);
    };
    if args.dry_run {
        println!("{}", tr!("epic-dry-run-unchanged"));
        return Ok(ExitCode::SUCCESS);
    }
    println!("{}", tr!("epic-login-browser"));
    println!("{LOGIN_URL}");
    open_browser(LOGIN_URL);
    println!("{}", tr!("epic-login-paste"));
    let Some(pasted) = prompt::secret(&format!("{}: ", tr!("epic-login-code")))?
        .filter(|pasted| !pasted.is_empty())
    else {
        anyhow::bail!(tr!("epic-login-no-code"));
    };
    let code = LoginCode::parse(&pasted)?;
    let cancellation = Cancellation::new()?;
    let logged_in = account::login(&legendary, &code, &cancellation.token);
    let name = cancellation.result(logged_in.map_err(anyhow::Error::from))?;
    println!("{}", tr!("epic-logged-in", name = name.as_str()));
    Ok(ExitCode::SUCCESS)
}

/// Best effort: the address is printed too, for a terminal over SSH.
fn open_browser(url: &str) {
    let _ = Command::new("xdg-open")
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

/// Never asks to download Legendary. Without one to run, wineo removes
/// Legendary's saved login itself, which is all Legendary's logout does.
pub(super) fn logout(paths: &Paths) -> anyhow::Result<ExitCode> {
    anyhow::ensure!(paths.portable_root().is_none(), HOST_ONLY);
    let global = GlobalConfig::load(paths)?;
    let was = match setup::find(paths, &global)? {
        Found::Usable(legendary) => {
            let cancellation = Cancellation::new()?;
            let out = account::logout(&legendary, &cancellation.token);
            cancellation.result(out.map_err(anyhow::Error::from))?
        }
        Found::Unusable { .. } => account::logout_without_legendary(paths)?,
    };
    println!(
        "{}",
        if was {
            tr!("epic-logout-removed")
        } else {
            tr!("epic-logout-none")
        }
    );
    Ok(ExitCode::SUCCESS)
}
