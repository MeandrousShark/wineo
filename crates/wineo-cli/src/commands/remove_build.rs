use std::process::ExitCode;

use anyhow::bail;
use wineo_core::build_lock::{Kind, Lock};
use wineo_core::build_removal::{self, Removed};
use wineo_core::components::Component;
use wineo_core::paths::Paths;

use crate::cancel;
use crate::language::tr;
use crate::{prompt, style};

/// What's being removed.
#[derive(Clone, Copy)]
pub enum What {
    Runner,
    Build(Component),
}

impl What {
    /// For the confirmation, which the guided flows' conversion words.
    fn noun(self) -> String {
        match self {
            What::Runner => "runner".to_owned(),
            What::Build(component) => format!("{} build", component.label()),
        }
    }
}

pub fn run(
    paths: &Paths,
    name: &str,
    what: What,
    build_kind: Kind,
    yes: bool,
    size: impl FnOnce(&Paths, &str) -> anyhow::Result<u64>,
    remove: impl FnOnce(&Paths, &str) -> anyhow::Result<Removed>,
) -> anyhow::Result<ExitCode> {
    if !yes {
        if !prompt::interactive() {
            bail!(tr!("remove-build-needs-terminal"));
        }

        let size = size(paths, name)?;
        // Fail before the prompt, since confirming could not change the answer.
        // A build in use, by a reference or a held lock, still gets its usual
        // refusal from removal itself.
        let lock = Lock::new(paths, build_kind, name);
        let uses = build_removal::uses(paths, &lock)?;
        if uses.labels.is_empty() && lock.try_exclusive()?.is_some() {
            build_removal::refuse_unreadable(name, &uses.errors)?;
        }
        let question = format!("Remove {} {name} ({})?", what.noun(), style::size(size));
        if !prompt::confirm_once(&question, false)? {
            println!("{}", tr!("remove-build-canceled"));
            return Ok(cancel::exit_code());
        }
    }

    let removed = remove(paths, name)?;
    let freed = style::size(removed.bytes);
    let line = match what {
        What::Runner => tr!("remove-build-runner-removed", name = name, freed = freed),
        What::Build(component) => tr!(
            "remove-build-removed",
            component = component.label(),
            name = name,
            freed = freed
        ),
    };
    println!("{line}");
    Ok(ExitCode::SUCCESS)
}
