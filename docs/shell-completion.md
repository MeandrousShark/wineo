# Shell completion

Wineo provides dynamic completion for Bash, Zsh, and Fish. The generated
initialization snippet asks the installed `wineo` binary for its current
completion registration when the shell loads it.

On Arch, the repository's `wineo-git` PKGBUILD installs the binary and all
three completion files together. After pushing changes to Gitea `main`, run
`makepkg -si` from the repository directory to build and install the update.
No separate completion setup is needed. An older file at
`~/.config/fish/completions/wineo.fish` takes priority over the packaged Fish
file and should be removed after the package is installed.

For a manual binary install, add the Bash or Zsh output to the corresponding
startup file once:

```sh
wineo completions bash >> ~/.bashrc
wineo completions zsh >> ~/.zshrc
```

For Fish, save the output as a completion file:

```fish
wineo completions fish > ~/.config/fish/completions/wineo.fish
```

Completion offers configured environment names in the environment arguments
for `setup`, `config`, `start`, `stop`, `restart`, `programs`, `rm`, `status`,
`logs`, `run`, and `exec`. It also offers the environment argument for `set`
unless `--global` is present, and the first environment value passed to
`winetricks`. `update` offers only environments that track a GOG or Epic game. For example, `wineo start <Tab>` offers environments.

`tag add` and `tag remove` (or `rm`) offer the tags already in use first,
then environment names, and keep offering names after each one. `remove`
offers only environments that have the tag, and `add` only those that don't.
After `--`, a word that starts with `-` counts as a tag or name:

```sh
wineo tag rm co-op <Tab>
wineo tag remove -- -beta <Tab>
```

`progress set` offers the six values first (`playing`, `on-hold`,
`plan-to-play`, `beaten`, `completed`, `abandoned`), then environment names.
`progress clear` offers only environments that have a value, and
`notes clear` only those that have notes. `list --progress` offers the six
values and `none`, `list --source` the stores and platforms, `list --genre` the genre keys and
`none`, and
`list --sort` its keys, as does `set --global list.sort=`:

```sh
wineo progress set <Tab>
wineo notes clear <Tab>
wineo list --progress <Tab>
wineo list --source <Tab>
```

For `start`, `run`, and `restart`, `--target` offers targets from the selected
environment only:

```sh
wineo run hades --target <Tab>
```

`import roms` offers emulator ids for `--emulator`, the systems of the
emulator given (or every system wineo knows) for `--system`, and for
`--core` the cores of the RetroArch it would use (`--exe`'s, or the first
one found), each id once:

```sh
wineo import roms ~/Games/roms/snes --emulator retroarch --core <Tab>
```

Wineo reads configuration to build candidates. It does not launch Wine or
modify files. If configuration cannot be read, completion quietly returns no
candidates. A broken environment config can still be completed by name, but
its targets cannot be loaded.

Elvish and PowerShell continue to receive static command and flag scripts from
`wineo completions elvish` and `wineo completions powershell`. These scripts
do not include live environment or target names.
