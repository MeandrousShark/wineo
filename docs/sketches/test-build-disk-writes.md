---
type: proposal
status: active
tags: [testing, build]
---
# Test build disk writes

Cut how much a debug test build writes to disk. On 2026-12-21, about 553 GB
were written in two hours, mostly by wineo's test builds while three agents
worked plan 0078 step 11 in parallel worktrees.

## Where the bytes go

Measured in a step 11 worktree (`target/debug`, about 41 GB):

- `crates/wineo-cli/tests/` has 64 files, and each becomes its own statically
  linked test binary: 69 binaries over 50 MB in `build/wineo-cli`, about
  17 GB in all.
- One of them, `gog_extras`, is 245 MB: 238 MB of debug sections and 7 MB of
  everything else. Most of that debug info comes from dependencies (iced,
  wgpu, and the rest), copied into every binary.
- Any change to `wineo-core` relinks all of them, so one rebuild writes about
  17 GB. A mutation check that rebuilds the workspace per mutant multiplies
  that: 30 core mutants come to about 500 GB.
- `incremental/` is about 12 GB per worktree on top of that.

## Measured options

The same `gog_extras` test binary (`cargo test -p wineo-cli --test gog_extras
--no-run`), each setting built in a fresh target folder in tmpfs:

| Dev profile setting | Test binary | 69 binaries relinked |
|---|---|---|
| Today (full debug info) | 245 MB | about 16.9 GB |
| `split-debuginfo = "unpacked"` | 59 MB | about 4.1 GB |
| `debug = "line-tables-only"` | 63 MB | about 4.3 GB |
| Line tables for wineo's crates, none for dependencies | 34 MB | about 2.3 GB |

A panic backtrace kept its `file:line` frames with both `split-debuginfo =
"unpacked"` and `debug = "line-tables-only"` (checked on a small crate).

## Recommendations

1. Trim debug info in the dev profile, which the test profile inherits.
   Release, `release-fast`, and `release-test` don't change:

   ```toml
   [profile.dev]
   debug = "line-tables-only"

   [profile.dev.package."*"]
   debug = false
   ```

   About 7 times fewer bytes per relink. Backtraces through wineo's code keep
   their line numbers; a debugger can still break on a line but can't show
   variables. CI builds get faster too.
2. Agent briefs: a mutation check builds only the test target it needs
   (`-p wineo-core --lib`, `--test lifecycle`), never the whole workspace, so
   a core mutant relinks one binary instead of 69 or more.
3. Later, maybe: merge `crates/wineo-cli/tests/*.rs` into one test binary,
   with a module per file. That cuts link writes about 60 times more on top
   of item 1. It changes the documented `--test lifecycle NAME --exact`
   workflow in `AGENTS.md`, and the tests would share one process, so any
   test that changes the environment or the working folder needs an audit
   first. Big enough for a plan.

## Not recommended

- sccache caches compiled objects but not linking, where most of these bytes
  are written, and it writes each object twice (to its cache and to the
  target folder).
- One shared `CARGO_TARGET_DIR` would save building the dependencies once per
  worktree (a few GB each), but cargo locks the target folder, so parallel
  agents would wait on each other's builds.

## Settled by the maintainer (2026-12-21)

- Item 1: yes. Losing variable inspection in dev builds is fine.
- Item 2: yes, as a standing rule for agent briefs.
- Item 3: gets a plan right after plan 0078, ahead of the rest of the queue.
