---
type: proposal
status: parked
tags: [core, config]
---
# Launch variables

Variables like `{install_dir}` and `{prefix}` in a target's `exe`, `args`,
and `cwd`, so a path in a target works wherever the game lives. Backlog
row in [features.md](../features.md): Core, priority 4, depends on 0046.
The row keeps its priority and status; this page keeps the detail.

Parked by the maintainer on 2026-12-02 until something needs them. They
were drafted beside the `started` hook (plan 0077) and taken out after
two reviewers found the design below unworkable as written. Game folders
never move in wineo, and the copies that do move, a clone or a portable
folder, lose the store id the variable would need.

## The design that was reviewed

`{prefix}` and `{install_dir}` in a target's `exe`, `args`, and `cwd`,
with `{{` and `}}` for literal braces. Variables change what an existing
value means, so under plan 0053's version rule they'd be the first
`schema_version = 2`: only files that use them get stamped.

## What review found

File and line references are as of `5570dfb4` (1.11.0).

- **Clones and portable copies remove `gog_id` and `epic_id`**
  (`clone.rs:344`, `:389`; `portable.rs:191`, `:374`), so a copy's
  `{install_dir}` has no value and it won't launch, where docs/clone.md
  promises a clone of a GOG game still runs from the original folder.
- **Writers, not only readers.** Every core path that stores a literal
  path into a target would need escaping in a version 2 file:
  `targets.rs:320` (`write_spec`, used by `setup`, the wizard, and two
  app flows), `gog/update/windows.rs:773`, `targets.rs:450`
  (`refresh_epic_program`, which would also overwrite a user's variable
  with an absolute path), and the app's Browse. Real paths have braces
  (`C:\ProgramData\{GUID}\...`, GOG titles).
- **Readers the draft missed:** `settings::check_native`
  (`settings.rs:486`) and `check_desktop` (`:436`), which run on the raw
  value before saving; the app's Add target and `wineo setup`
  (`target_path.rs:25`, `picker.rs:470`, `:652`); the app's second path
  rule (`settings/load.rs:346`); `gog/update.rs:325`;
  `heroic_import/library.rs:134`; `gog/migrate.rs:1214`;
  `targets.rs:173`, `:420`; `validate.rs:1722`; `launch.rs:444`
  (`check_target`, which runs before the prefix exists).
- **`{prefix}` expands to a Unix path**, but a Wine target's arguments go
  to the Windows program as they are, and a Wine target's exe and cwd can
  already be `C:\` paths. It's refused for native environments. So it has
  almost no working use.
- **`{install_dir}` is circular for a GOG folder with no owner:** wineo
  finds such a folder through the paths its targets name
  (`gog/folder/protect.rs:207`).
- **Upgrading a file on `set`** left cases undefined (several values in
  one save, `{{prefix}}` typed into a version 1 file, a typo like
  `{installdir}` stored as literal text with no warning, no notice in the
  app before a file becomes unreadable to older releases). Both reviewers
  preferred an explicit opt-in.
- **`validate`:** a config that fails to parse is reported as
  `environment_config_invalid` and nothing else (`validate.rs:1453`), so
  a dedicated code for bad variable syntax needs its own parse; target
  `args` aren't inspected today.
- **The version check** (`check_schema`, `config.rs:1144`) has no notion
  of which kind of file it's reading and serves environments, templates,
  and `art.toml`. `EnvironmentConfig` already carries its version
  (`config.rs:281`). `environment/tests.rs:276` asserts version 2 is
  refused.
- **Departing from plan 0053's `validate --fix` sketch** was judged
  sound by both: a version 1 file is never read by version 2 rules, so
  there's nothing to fix. Plan 0053's line about 2.0 pointing at
  `validate --fix` would need amending.

## Before this comes back

- A use that needs it: which games or companions can't be set up today.
- A rule for clones and portable copies, which have no store id.
- An explicit opt-in for the version 2 stamp, with a notice in the app.
- One helper that every writer of a target path goes through, so
  literal braces are escaped in one place.
