# Game details, ratings, and anti-cheat

```sh
wineo details hades
wineo details hades --refresh
wineo details --missing
wineo details my-old-disc --app-id 1145360
wineo details my-old-disc --app-id auto
wineo details hades --json
```

Wineo can show what a game is about: a description, its developer and
publisher, genres, a release date, and links to its store page and
PCGamingWiki. For Windows games on Linux it also shows ProtonDB's rating, and
warns about games whose anti-cheat doesn't work on Linux.

None of it is needed to play. It comes from other people's servers, so this
page also says exactly [what wineo sends where](#what-wineo-sends-where).

## Which games get what

| Game | Details from | ProtonDB rating | Anti-cheat warning |
|---|---|---|---|
| Steam, Windows build through Proton | Steam | yes | yes |
| Steam, native Linux build | Steam | no | no |
| GOG or Epic, through Wine or Proton | GOG's GamesDB | yes, when wineo finds its Steam number | yes |
| Any other Wine or Proton game | Steam, once you [give it a number](#a-steam-number-you-give-a-game) | yes, with a number | yes, by number or by title |
| A native game from GOG | GOG's GamesDB | no | no |
| Other native games, and emulated games | none | no | no |
| Anything on macOS | as above | no | no |

A rating and a warning are about running a Windows game on Linux, so a native
Linux game and a Mac never get one.

GOG and Epic games have no Steam number of their own. GOG's GamesDB often
names the matching Steam game, and wineo uses that match for the rating. When
it names none, or several that disagree, there's no rating until you give the
game a number yourself.

Details are in English. Genres are wineo's own short list (`action`, `rpg`,
`puzzle`, and so on), so they filter the same way whichever store a game came
from: see `wineo list --genre` and the Genre filter in the
[desktop app](gui.md).

## In the terminal

`wineo details NAME` prints what's saved for a game, and looks it up first when
nothing is saved:

```text
Hades
Defy the god of the dead as you hack and slash out of the Underworld.

  developer     Supergiant Games
  publisher     Supergiant Games
  genres        Action, Role-playing, Indie, Hack and slash
  on Steam      since 2019-12-10
  ProtonDB      Platinum, 2,839 reports
  store page    https://store.steampowered.com/app/1145360
  PCGamingWiki  https://www.pcgamingwiki.com/...
```

Most Steam games show `on Steam  since DATE`, the day they came to Steam,
early access included. `released` is for a game whose store gives a release
day of its own. A game with a known anti-cheat problem has an `anti-cheat` row:
`Doesn't work on Linux (Easy Anti-Cheat), according to AreWeAntiCheatYet`.

The ProtonDB row reads `Gold, lately Platinum` when recent reports differ from
the overall tier, `Not enough reports yet` while ProtonDB is still collecting
them, and `No reports` when it has none.

- A saved copy is used however old it is. `--refresh` asks again now, for the
  details and the rating.
- `--missing` looks up every game that has details or a rating missing, one
  after another, and prints how many it looked up. It takes no name.
- `wineo status NAME` shows an `about` line and the same rows from what's
  saved. It never goes online. Plain `wineo status` and `wineo list` show
  none of it.
- `--json` is described in [JSON output](json-output.md#details).

Only one wineo on the computer goes online for details at a time, a couple of
seconds apart, so a second one prints `Waiting for a turn to go online...`.

## A Steam number you give a game

A Windows game wineo didn't get from a store has no id to look up. Give it the
number from the address of its Steam page, and it gets details, a rating, and
a warning like any other:

```sh
wineo details my-old-disc --app-id 1145360
```

Wineo asks Steam what that number is and then asks you, `Use Hades for this
game?`, before saving anything. Saying no changes nothing.

- If Steam shows no game with that number, wineo asks `Steam doesn't show a
  game with number 91310. Use it anyway?`. A game that has left the store can
  still have a rating, so this is allowed.
- A number for DLC or a demo is refused.
- If Steam can't be asked at all, the number is saved and the line says it
  wasn't checked.
- Without a terminal, add `--yes`. Without it, wineo stops before going online.
- `--app-id auto` takes the number back.
- The number is digits only, with no `0` in front.

A GOG or Epic game can be given one too, which then replaces the match wineo
found. Steam games have their own number and refuse one, and so do native and
emulated games.

`--app-id` only saves the number. The next `wineo details NAME` brings the
rating. In the desktop app the same field is **Steam number** on the game's
Settings page.

The number is saved as `app_id` in
[`library.toml`](config-files.md#library-state). It goes with the game into
the trash and back, and into a portable copy. A clone starts without one.

## The anti-cheat warning

Some multiplayer games use anti-cheat that refuses to run under Wine or
Proton. [AreWeAntiCheatYet](https://areweanticheatyet.com/) keeps a public
list of them, and wineo warns about a game the list marks as broken or denied.
Wineo finds a game in the list by its Steam number when it has one, and
otherwise by its title.

It never stops a game from starting, and never waits for the network to decide:
it uses the list it has saved, or nothing.

- `wineo start`, `restart`, and `run` print one line on stderr and start the
  game: `warning: Apex Legends may not work online. Its anti-cheat (Easy
  Anti-Cheat) doesn't work on Linux, according to AreWeAntiCheatYet.` They
  never ask, so scripts, menu entries, and Steam shortcuts work as before.
- The desktop app asks once before the first start, with **Start anyway** and
  **Cancel**. After **Start anyway** it doesn't ask about that game again,
  unless the game leaves the list and later comes back.
- `details` and `status` show the `anti-cheat` row.

Parts of a game that don't use the anti-cheat, like a story mode, may still
run. The list is other people's reports, so it can be out of date either way.

## What wineo sends where

Wineo talks to four servers for all of this. It sends no login, key, or
cookie, and identifies itself only as `wineo/VERSION`.

| Server | What wineo sends | What for |
|---|---|---|
| `api.steampowered.com` | Steam numbers, up to 50 at a time, and the language | Details for Steam games and games with a number you gave; the title of a number you're giving; checking GamesDB's matches |
| `gamesdb.gog.com` | A GOG game's id, or an Epic game's app name | Details for GOG and Epic games, and their matching Steam numbers |
| `www.protondb.com` | One Steam number | That game's rating |
| `raw.githubusercontent.com` | Nothing about your games | The whole anti-cheat list, `games.json` from AreWeAntiCheatYet, at most once a week |

A game's title is never sent to any of them. The anti-cheat list is downloaded
whole and searched on your computer, so GitHub never learns which games you
have. Titles only appear in links you click yourself, which open in your
browser.

When it happens:

- **The desktop app asks first.** It looks nothing up until you say yes, and
  **Look up game details** in Settings turns it off again. It never looks
  anything up for a [portable folder](portable.md), though it shows what is
  already saved on that computer.
- **In the terminal, you asked.** `wineo details`, `details --missing`, and
  `details --app-id` go online whatever the app's setting says, and in a
  portable folder too.
- **Nothing else does.** `status`, `list`, `start`, `restart`, and `run` only
  read what's saved.

Requests go out one at a time for the whole computer, two seconds apart. When
a server says to slow down, wineo stops asking it for an hour, or for as long
as the server says, up to a day.

This page covers game details only. Logging in to GOG or Epic, update checks,
artwork from SteamGridDB, and runner downloads are described on their own
pages.

## Where it's saved

Answers are saved in wineo's cache on the computer, never in a portable
folder: `~/.cache/wineo/details/` on Linux and
`~/Library/Caches/wineo/details/` on macOS. Deleting that folder is safe.
Everything is looked up again when it's next wanted.

How long an answer is good for:

| Answer | Asked again after |
|---|---|
| Details | 30 days, when the app's panel next opens on the game |
| "This store doesn't know the game" | 30 days, by itself, in the app and with `details --missing` |
| A rating | 7 days, when the app's panel next opens on the game |
| The anti-cheat list | 7 days |
| A failed request | 1 hour, doubling up to 1 day |

A failure never replaces a good saved copy. In the terminal, `wineo details
NAME` keeps using a saved copy until you pass `--refresh`.

Your own choices are in [`library.toml`](config-files.md#library-state): the
answer to the app's question, a number you gave a game, and the games you
chose **Start anyway** for.

## Credits

Ratings come from [ProtonDB](https://www.protondb.com/). The anti-cheat list
comes from [AreWeAntiCheatYet](https://areweanticheatyet.com/), under the MIT
license. Wineo isn't affiliated with either, or with Valve, GOG, or Epic.
