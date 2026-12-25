# Languages

wineo speaks English, English (Pirate), and English (Shakespearean), in the
desktop app and in the terminal (plan 0075). The words change; what wineo does, what it saves, and
what scripts read don't.

## Choosing a language

In the desktop app, **Settings**, **Appearance**, **Accessibility** has a
**Language** row. It starts on **Follow the system**; picking a language
switches the whole app at once, the way picking a theme does, so you can
look before you **Save**. **Revert**, or leaving and choosing **Discard**,
puts back what was saved. Save writes the choice to `library.toml` as
[`[appearance] language`](config-files.md#library-state), and Follow the
system removes it.

In the terminal, `wineo set --global language=en-x-pirate` writes the same
setting, and `wineo set --global --unset language` removes it, so the app
and the terminal always agree. It goes to `library.toml`, not
`config.toml`, so a broken or newer `config.toml` can't block it. Set with
other keys in one call, the `config.toml` change happens first and the
language is written only if that worked. A tag that isn't well formed, or an
empty one, is refused and nothing is written, even when a later
`language=` in the same call is fine; a well-formed tag wineo has no
catalog for is written with a warning, since a newer wineo may have it.
With `--portable` or `WINEO_PORTABLE_DIR`, the portable folder keeps its
own setting.

wineo picks the language in this order:

1. `WINEO_LANGUAGE`, if it names a language wineo has. Then the app's
   Language row is locked and says so; a value that matches nothing is
   ignored.
2. The saved setting.
3. The system: `LC_ALL`, `LC_MESSAGES`, then `LANG`, with a `LANGUAGE`
   list ahead of them, the way gettext reads them. A `C` or `POSIX` locale
   means English and ignores `LANGUAGE`, and a `C` entry in `LANGUAGE`
   ends the list in English. Locale names like `de_DE.UTF-8` are read as
   `de-DE`.
4. English.

A tag matches a language wineo has exactly, or by its language: `en-GB`
gets English, and so would `en` or `en-AU`. A tag wineo has no catalog for,
like `de`, falls through to the next step, and the Language row shows it as
"de (not in this version)" so the setting isn't lost. Tags use hyphens
(`en-US`), not underscores, and a value with an underscore or a space never
matches. The tags are:

| Tag | Language |
|---|---|
| `en-US` | English |
| `en-x-pirate` | English (Pirate) |
| `en-x-bard` | English (Shakespearean) |
| `en-x-pseudo` | Pseudo (unlisted, for testing) |

`en-x-pseudo` wraps every message in brackets and lengthens it, so text that
didn't come from a catalog, or that clips when it grows, stands out. It
isn't in the Language list; set it with `WINEO_LANGUAGE=en-x-pseudo`.

The list view's State column is as wide as the language's longest state
word in your font, and never narrower than its usual width, so a longer
language or a wider font doesn't cut it off. A width you've dragged it to
stays as you set it.

## What stays English

- Core's errors and warnings, and `wineo validate`'s messages. They appear
  after a translated sentence or prefix: in English (Pirate), the app says
  "Arr, couldn't load yer library: " and the terminal says "blunder: ",
  each followed by the error in English. A later plan gives core errors
  that wineo can phrase.
- Values core puts together itself, like the rows of a GOG update or
  migration review and Galaxy's progress lines; the labels beside them are
  translated.
- Logs and `--json` output, free text included. A warning the terminal
  prints and also puts in its JSON is translated on screen and English in
  the JSON.
- Validate codes, exit codes, commands, flags, and config keys.
- In `--help`, clap's own words ("Usage:", "Options:", "Print help",
  "[default: ]", "[possible values: ]", "[alias: ]"), value names like
  `<DIR>`, and the help for each possible value; each command's, option's,
  and argument's description is translated. clap's own errors, like
  `unexpected argument`, stay English too. Shell completion scripts and man
  pages stay English in any language.
- In questions, the menu letters, numbers, `q`, `b`, and `<`. A yes-or-no
  question shows the language's own letters (English (Pirate) asks
  `[A/n]` and takes "aye" and "nay"), and English `y`, `yes`, `n`, and `no`
  always work too.
- Anything wineo saves: the title it gives a game it knows nothing about
  (like "GOG game 1207658924", and the environment name made from it), a
  copied theme's name ("<Name> copy"), config values, desktop entries, and
  art records.
- Names: store, tool, and product names (GOG, Epic, Legendary, DXVK,
  GameMode), emulator names, the built-in themes' names, controller button
  labels, game titles, tags, paths, versions, and anything you typed.
- A message the app showed once, like a notice, keeps the language it was
  made in until it's replaced. Everything on screen that the app draws
  again (labels, buttons, menus, pages, the tray) switches right away.

## English (Pirate)

Pirate English is a full second catalog, and it's how wineo keeps itself
honest: a string that skipped the catalogs shows up as plain English among
the pirate. Page, tab, section, and field names stay recognizable
(**Library**, **Trash**, **Playtime**, and **Settin's**), and so do state
words and product names. The flavor goes into verbs, sentences, buttons,
and progress values: **Belay that** cancels, **Bring aboard** installs,
**Haul down** downloads, and an abandoned game is **Marooned**. Each
control has one pirate label everywhere, and a message that points at a
control uses that label.

## English (Shakespearean)

Shakespearean English follows the same rules as Pirate, and keeps a few more
names plain: field labels, like **Runner** and **Architecture**, stay as they
are. **Forbear** cancels, **Bring hither** installs, **Fetch** downloads,
**Mend** updates, and **Slay it** force stops. A finished game gets its
**Curtain call**, and an abandoned one is **Exeunt**.

Its tag is `en-x-bard` because each part of a private-use tag holds at most
eight letters.

## Adding a language

Catalogs ship inside wineo; there's no folder to drop one into.

1. Add a row to the table in `crates/wineo-l10n/src/languages.rs`: its
   tag, its name in itself, whether the Language list shows it, and the
   base language whose plural rules it follows. A real language uses its
   plain tag (`de`, `pt-BR`) as both; a made-up one uses a private-use tag
   (`en-x-...`, at most eight letters a part), which only ever matches
   exactly, and borrows a real base.
2. Copy each `locales/en-US/` folder to `locales/<tag>/` and translate the
   messages: the shared words (sizes, times, yes and no) in
   `crates/wineo-l10n/locales/`, the desktop app's catalogs in
   `crates/wineo-gui/locales/`, and the terminal's in
   `crates/wineo-cli/locales/`. The terminal's `help.ftl` names each
   message after its command path (`help-rm`, `help-rm--force`, and
   `-long` for a long description). Keep every message id and every
   `{ $argument }` name; reorder arguments freely, and write plurals and
   other forms with Fluent's selectors rather than splitting sentences.
3. Register the files: the shared one in `SHARED` in
   `crates/wineo-l10n/src/lib.rs`, the app's in `CATALOGS` in
   `crates/wineo-gui/src/language.rs`, and the terminal's in `CATALOGS`
   in `crates/wineo-cli/src/language.rs`.
4. Run `cargo test`. The guard tests check that:
   - every catalog parses, has every `en-US` message with the same argument
     names and no others, and every `en-US` message is used by the code;
   - the desktop app's pages, flows, dialogs, menus, banners, and toasts,
     in the states the tests can reach, render under `en-x-pseudo` with no
     text that skipped the catalogs (the tests named `all_from_catalogs`
     and `under_pseudo`). The sweep reads labels, tooltips, placeholders,
     pick-list choices, and text the app draws itself, like Coverflow's
     captions. It lets through test data, matched as whole words; core's
     errors, which stay English inside a translated sentence; and core's
     composed values, only as whole texts taken from the core call that
     makes them. It can't reach states that only real work makes:
     the GOG import's inspection, the Steam client's update phases, and
     Legendary's live output. The tray menu has a Pirate English test of
     its own;
   - the terminal's output, in a slice of commands that shows each kind of
     it (tables, summaries and plurals, warnings, errors with core's text,
     a dry run, `set --global language`, a guided flow and its review, and
     `--help`), has no text that skipped the catalogs under `en-x-pseudo`,
     and its `--json` output is the same as in English
     (`crates/wineo-cli/tests/pseudo.rs`). It can't see the GOG, Epic,
     Steam, and Heroic flows that need the network, progress lines, or
     other programs' output;
   - the terminal's `--help` has a message for every command and argument
     and none left over, and the `en-US` messages read exactly as the
     derived help does;
   - no code decides anything by comparing display text. Comparisons the
     scan allows (core's English, file names, ids, config keys) are listed
     with a reason in `compared_text.txt`, in
     `crates/wineo-gui/src/language/` for the app and
     `crates/wineo-cli/src/language/` for the terminal;
   - no error or message of core's is made into a plain string on its way to
     a screen, where it would stay English. The places that may, like logs and
     `--json`, are listed with a reason in `plain_errors.txt`, beside
     `compared_text.txt`. The scan goes by names, so an error in an oddly
     named variable gets past it;
   - core's messages are all in its catalogs, each with the arguments the code
     gives it, and every error type is known to `text/layers.rs`.

   English (Pirate) has one more check: a message that reads the same as
   English must be a bare name listed in `same_as_english.txt`, beside
   the app's or the terminal's `compared_text.txt`, a change that only
   adds ", arr" or "matey" counts as the same, and the list stays under a
   quarter of the messages. Messages made only of `{ $arguments }` and
   punctuation don't count. English (Shakespearean) has the same check, with
   the extra names it keeps plain in `same_as_english_bard.txt`.

A language in a script Noto Sans doesn't cover needs a font first, and
right-to-left languages aren't supported yet.
