# Agent Guidelines

`docs/workflow.md` and `docs/plans/` are the maintainer's private files and
aren't in this repository. If you're contributing, use your own workflow:
the code boundaries, build and verification checks, and rules below still
apply to every change.

The primary session reads `docs/workflow.md` at the start of each session.

## Code boundaries

- `crates/wineo-core` owns environment/config/process logic; `crates/wineo-cli` owns clap commands and interactive UI, and its binary is `wineo`; `crates/wineo-gui` owns the iced desktop app, calls core directly, and its binary is `wineo-gui`.
- `crates/wineo-gog` owns the GOG API client (login, owned list, products, links, builds) and knows tokens and URLs, never environments, prefixes, configs, or runners; core owns what happens to games and where logins are stored.
- `crates/wineo-macos` owns the desktop app's AppKit delegate methods (the Dock menu, reopen, and quit with its reply). It's the only crate that allows `unsafe`, each block says why it holds, and the app reaches it only through `crates/wineo-gui/src/dock.rs`.
- What a platform can't do is one list, `crates/wineo-core/src/capabilities.rs`. Refusals and what the app hides both read it.
- `crates/wineo-l10n` owns translation: the language tag table, choosing the active language, `tr!`, the shared size and time words, and the catalog guard checks (behind its `check` feature). It knows nothing about environments. Core and both front ends depend on it, and each keeps its catalogs in `locales/<tag>/*.ftl` beside its source; the front ends write `en-US` and `en-x-pirate` together. `en-GB` holds only what British spelling changes, so a message with an American spelling gets a copy there too.
- Core's own text is `Text` and `Message` (`crates/wineo-core/src/text.rs`). They print and serialize as English, and a front end words one with its `language::message`. Core never registers a catalog or reads the active language. A sentence that holds core's text is worded in one go (`Worded` in `text/message.rs`, and each front end's `language::as_one`), never turned into a `String` first, so it can't come out half in one language. Core hands sizes and big counts on as numbers (`text::size`, `text::grouped`), never as finished text.
- Core's `epic` module (`crates/wineo-core/src/epic/`) is the only code that runs Legendary or reads what it prints, and owns wineo's Epic game records, their locks, and the pinned download of Legendary. The CLI and the app call it and never start Legendary themselves. There is no Epic crate: wineo holds no Epic tokens, and Legendary's folder is wineo's own, never the user's `~/.config/legendary`.
- `crates/wineo-cli/src/main.rs` handles the private supervisor entrypoint and dynamic completion before clap parsing. Background `start` re-enters the binary through `wineo-core::supervisor`.
- Root `src/`, `pkg/`, and `wineo/` are ignored Arch packaging work directories, not workspace source.
- Use core `Paths` for storage resolution: `--portable` overrides `WINEO_PORTABLE_DIR`; portable run state and cross-root locks still live in host XDG state.
- Config edits preserve TOML comments/formatting through `toml_edit`. Reads and no-op edits must not rewrite legacy files; see `docs/config-files.md` for schema rules.
- GUI changes follow `docs/gui-style.md` for layout, palette roles, controls, motion, and review behavior.

## Build and verification

- Build on Linux with stable Rust supporting edition 2024, `pkg-config`, and the udev headers (`libudev-dev`, `systemd-devel`, or Arch's `systemd-libs`), which gilrs links for controllers.
- Build: `cargo build --release -p wineo-cli`. For a quicker optimized local build, use `--profile release-fast` (output in `target/release-fast`). Run locally: `cargo run -p wineo-cli -- <args>`.
- Checks: `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, `cargo clippy --release --workspace -- -D warnings`, `cargo test`. Both crates inherit `unsafe_code = "forbid"`.
- Focused tests: `cargo test -p wineo-core <filter>` or `cargo test -p wineo-cli --test integration lifecycle::<test_name> -- --exact`. The CLI's integration tests are one binary, with a module per file.
- A new CLI test file needs its `mod` line in `crates/wineo-cli/tests/main.rs`, or it's never compiled; a test there names a file that's missing. A file's submodules go in a folder beside it (`foo.rs`, `foo/bar.rs`), never in a `mod.rs`. These tests share a process, so one never changes the environment, the working folder, or another process-wide setting, and it uses `common::pty` for a terminal and `common::closed_pipe()` for a pipe nobody reads.
- Tests that create an executable they then run use `write_script` or `write_executable` (`crates/wineo-core/tests/common/test_script.rs`, shared through `#[path]`), never `fs::write` plus `set_permissions`: another test thread forking mid-write makes running it fail with "Text file busy". A test that spawns a long-lived child wraps it in `KillOnDrop` from the same file (`KillOnDrop::group` when the child starts processes of its own), so a failed assertion can't leave it running, and fake scripts' wait loops stay bounded.
- CLI integration tests reuse `crates/wineo-cli/tests/common/mod.rs`: fake Wine/umu runners, temporary XDG roots, isolated keyring access, and process cleanup on fixture drop.
- Epic tests never run a real Legendary: they use the fake built from the probe's scrubbed fixtures (`crates/wineo-core/tests/common/epic_install.rs`, `crates/wineo-cli/tests/common/epic.rs`), with a PATH that can't find a real `legendary`.
- `cargo test -- --ignored` uses real programs and temporary prefixes. Some tests open windows; others require winetricks, `umu-run` plus `WINEO_TEST_PROTON` (directory containing `proton`), or `WINEO_TEST_DXVK` (directory containing `x64` and `x32`). The GameCube adapter test needs `WINEO_TEST_GC_ADAPTER=1`, the real adapter with a controller in port 1, and a person at the pad to follow its prompts; nothing else may hold the adapter. umu may download the Steam Linux Runtime on first use. The real bind-mount snapshot tests need `unshare` and unprivileged user namespaces, but not root. Select individual ignored tests when only some prerequisites are available.
- To try the desktop app by hand, `scripts/acceptance-library.sh DIR` writes a fixed library of test games into a new or empty folder; run `env WINEO_PORTABLE_DIR=DIR wineo-gui`. Each game says in the script which case it covers, and a change that adds something visible adds the games that show it.
- `no_press_in_many_walks_does_what_wasnt_highlighted` (ignored, `wineo-gui`) presses a game panel's buttons at random. `WINEO_TEST_WALK_SEEDS` takes `7` or `1-100`, and `WINEO_TEST_WALK_STEPS` a number.
- `WINEO_TEST_PLATFORM=macos|linux` picks either capability list on any OS, in debug builds. `WINEO_TEST_CROSSOVER` names the one CrossOver app tests may use; point it at a real one only with an `--ignored` filter. On a Mac, the suite runs with that set to a missing folder, `WINEO_TEST_LINUX_RUNNERS=1`, and `WINEO_TEST_NO_KEYRING=1`, as in `ci.yml`'s `macos` job.
- Snapshot and some portable tests probe reflink support and return early if unavailable. Their fixtures live under the crate directory, so coverage depends on the checkout filesystem, not just `/tmp`.
- `PKGBUILD` checks use `TERM=xterm-256color cargo test --workspace --frozen -- --test-threads=1` after `cargo fetch --locked`. `makepkg` builds remote `main` from its own checkout, not local uncommitted edits; see README for the `pkgver` Git filter setup.

## Rules

- Never use unicode dashes (em dash or en dash) in code, comments, docs, or commit messages. Use a plain hyphen (`-`).
- Commit every logical change with a short message and no attribution trailers.
- Comments should explain why, not what.
- Plan heavyweight features before implementing. Draft a plan in `docs/plans/` and get it approved by the project maintainer before writing any implementation code. Plans are for work where design decisions matter.
- Patch fixes and hotfixes need no plan. The primary session may implement them directly. If a fix turns up a design question, ask the maintainer or write a plan.
- Design decisions belong to the maintainer. When something is ambiguous or unspecified, ask instead of guessing.

## Releases

- Up to one feature (minor) release a week, with no deadlines and no promise of a weekly release. wineo is a hobby project, so weeks or months can pass without one. A bigger release takes as long as it takes, and isn't cut down to fit a week. Patch releases come out whenever they're needed.
- Coding subagents may stage and commit their own logical changes. Only the primary session handles release work: pushes, merges, version bumps, changelogs, tags, releases, publishing, and deployments. Never delegate it.
- The version lives in `[workspace.package]` in `Cargo.toml`, and wineo stays on `0.x` until the maintainer calls it stable.
- Marking a plan `Status: done` bumps the minor version (`0.2.0` to `0.3.0`). Fixes that land between plans bump the patch version.
- A plan ships without a release only when the maintainer says so for that plan, and its "Settled by the maintainer" section records it. It lands on main when it's done, with no version bump, tag, or changelog section. A plan that touches release or packaging scripts, or anything a user installs, doesn't qualify.
- A plan released in parts bumps the minor version for each part; the last part marks it done.
- Each bump gets a section in `CHANGELOG.md` with the date and a short list of changes, linking the plan when there is one, and an annotated `vX.Y.Z` tag.
- Push tags with the commits.

## Plans

- One file per plan: `docs/plans/NNNN-short-name.md`, numbered in order.
- Each plan has a status line at the top, after any frontmatter: `Status: draft`, `Status: approved`, `Status: built`, or `Status: done`. Built means every build step has landed and only the maintainer's acceptance is left. A plan with frontmatter keeps its `status` key in step with that line: `draft`, `active` for both approved and built, or `done`.
- Only the maintainer approves a plan. Feature work beyond an approved plan needs a new or amended plan.
