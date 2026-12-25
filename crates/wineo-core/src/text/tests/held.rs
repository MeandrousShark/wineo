//! Sentences inside the errors that carry them.

use super::*;

const CARRIED: &str = "
core-library-create = CREATE { $path }
core-trash-config-missing = NO CONFIG
core-files-config-dangling = DANGLES TO { $path }
core-error-config-invalid = CONFIG { $path }: { $problem }
core-build-family-missing = NO { $family }
";

#[test]
fn a_sentence_inside_a_system_error_is_worded_once() {
    let error = Error::Io {
        context: text!("core-library-create", path = Path::new("/a")),
        source: io::Error::new(
            io::ErrorKind::InvalidData,
            text!("core-trash-config-missing"),
        ),
    };
    let message = Message::of_error(&error);
    assert_eq!(
        message.to_string(),
        "failed to create /a: it has no config payload"
    );
    assert_eq!(said(CARRIED, &message), "CREATE /a: NO CONFIG");
    let error = anyhow::Error::from(error);
    assert_eq!(said(CARRIED, &Message::of(&error)), "CREATE /a: NO CONFIG");
}

/// An error a system error holds has its own source, which is read after it.
#[test]
fn an_error_inside_a_system_error_keeps_its_source() {
    let error = io::Error::other(super::io("/a"));
    assert_eq!(chain(&error), format!("failed to create /a: {NOT_FOUND}"));
    assert_eq!(
        said(CARRIED, &Message::of_error(&error)),
        format!("CREATE /a: {NOT_FOUND}")
    );
}

#[test]
fn a_refused_config_write_is_worded() {
    let refused = || {
        crate::files::Refused(text!(
            "core-files-config-dangling",
            path = Path::new("/gone")
        ))
    };
    let english = "it's a symlink to /gone, which doesn't exist";
    let message = Message::of_error(&io::Error::other(refused()));
    assert_eq!(message, english);
    assert_eq!(said(CARRIED, &message), "DANGLES TO /gone");

    let root = tempfile::tempdir().unwrap();
    let (link, gone) = (root.path().join("a.toml"), root.path().join("gone"));
    std::os::unix::fs::symlink(&gone, &link).unwrap();
    let target = crate::paths::resolve(&link);
    let error = crate::files::write_config(&link, &target, "").unwrap_err();
    assert_eq!(
        said(CARRIED, &Message::of_error(&error)),
        format!("CONFIG {}: DANGLES TO {}", link.display(), gone.display())
    );
}

#[test]
fn a_family_that_isnt_installed_is_worded() {
    let error = crate::build_update::NotInstalled(crate::download::Provider::Dxvk);
    let message = Message::of(&error.into());
    assert_eq!(message, "DXVK isn't installed");
    assert_eq!(said(CARRIED, &message), "NO DXVK");
}
