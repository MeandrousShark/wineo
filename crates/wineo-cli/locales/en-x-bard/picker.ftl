# Choosing and editing an environment's targets, in setup and the guided
# new. $name is the environment, $target a target's name, $targets several
# joined with commas, and $exe a target's program.

picker-enter-name = Give a name.
# $reason is core's English.
picker-invalid-name = Unfit input: { $reason }.
picker-exe-native = Executable, as a path or a name upon PATH
picker-exe-wine = Executable, be it a Unix path or a Windows one
# $reason is core's English.
picker-skipped-shortcut = Passed by the shortcut { $shortcut }: { $reason }

## The list of programs to add.

picker-nothing-found = Nought installed was found in { $name }.
picker-programs = Programs in { $name }:
# $count is how many programs were left off the list.
picker-show-all = reveal { $count } held back as noise, like uninstallers
picker-enter-path = give a path
picker-skip = pass by for now
picker-add-which = Add which, say 1 3
picker-row-target = { "  " }(target { $target })
picker-row-targets = { "  " }(targets { $targets })
# Where a program in the list was found: a Start Menu shortcut, or an exe
# found by looking.
picker-source-shortcut = shortcut
picker-source-exe = exe
picker-already-target = { $exe } is target { $target } already
picker-already-targets = { $exe } is targets { $targets } already
picker-add-again = Wilt thou add it once more as another target?
# $suggested is the name a target would have had.
picker-name-taken = `{ $suggested }` is already taken, so this one is `{ $target }`.
picker-shortcut-arguments = Shortcut arguments are not welcomed in.

## Picking a target.

picker-edit-which = Which target shall be amended?
picker-remove-which = Which target shall be banished?
picker-target-label = Target
picker-default-label = Customary
picker-no-targets = { $name } hath no targets as yet.
picker-remove-title = Banish { $target }?
# $name is the desktop entry's.
picker-remove-desktop = its entry "{ $name }" goeth too
picker-remove-left-alone = The program's files and the prefix abide untouched.
picker-remove-it = Banish it
picker-pick-new-default = { $target } was the customary one. Choose a new one:

## A target's card. The field labels are lined up in a column.

# $label is the program's name.
picker-adding = Now adding "{ $label }":
picker-editing = Amending { $target }:
picker-field-target = target
picker-field-exe = exe
picker-field-args = arguments
picker-field-cwd = working dir
picker-field-desktop = desktop
picker-field-default = customary
picker-yes = yea
picker-no = nay
picker-none = nought
picker-cwd-default = the folder where the executable dwelleth
# $name is the desktop entry's.
picker-desktop-named = yea, named "{ $name }"
picker-change-name = Exchange target name
picker-change-exe = Exchange the executable
picker-change-args = Exchange the arguments
picker-change-cwd = Exchange the working directory
picker-change-desktop = Exchange the desktop entry
picker-make-default = Make it the customary one
# What Enter does on the card, after "Press Enter to".
picker-enter-add = add it so
picker-enter-finish = end the amending
picker-target-name = Target name
picker-target-exists = There standeth already a target called `{ $target }`
picker-args-how = One argument per line, an empty line to end. These replace the current ones.
# Numbered after it, like "argument 1".
picker-argument = argument
picker-cwd = Working directory, or empty for the folder where the executable dwelleth
picker-desktop-question = Wilt thou have a desktop entry?
picker-desktop-name = Desktop entry name
picker-enter-desktop-name = Give a name
picker-not-a-directory = `{ $path }` is no directory

## The review of the changes, one line each.

# After a target's program. $name is its desktop entry's.
picker-review-desktop = , with desktop entry "{ $name }"
# After a removed target's program.
picker-review-removed-desktop = , and with it its desktop entry
# $after is the new default target and $before the old one, either maybe
# picker-none.
picker-review-default = { "  " }customary: { $after } (was { $before })
