# Choosing and editing an environment's targets, in setup and the guided
# new. $name is the environment, $target a target's name, $targets several
# joined with commas, and $exe a target's program.

picker-enter-name = Enter a name.
# $reason is core's English.
picker-invalid-name = Invalid input: { $reason }.
picker-exe-native = Executable, as a path or a name on PATH
picker-exe-wine = Executable, as a Unix path or a Windows one
# $reason is core's English.
picker-skipped-shortcut = Skipped the shortcut { $shortcut }: { $reason }

## The list of programs to add.

picker-nothing-found = Nothing installed was found in { $name }.
picker-programs = Programs in { $name }:
# $count is how many programs were left off the list.
picker-show-all = show { $count } held back as noise, like uninstallers
picker-enter-path = enter a path
picker-skip = skip for now
picker-add-which = Add which, like 1 3
picker-row-target = { "  " }(target { $target })
picker-row-targets = { "  " }(targets { $targets })
# Where a program in the list was found: a Start Menu shortcut, or an exe
# found by looking.
picker-source-shortcut = shortcut
picker-source-exe = exe
picker-already-target = { $exe } is already target { $target }
picker-already-targets = { $exe } is already targets { $targets }
picker-add-again = Add it again as another target?
# $suggested is the name a target would have had.
picker-name-taken = `{ $suggested }` is taken, so this one is `{ $target }`.
picker-shortcut-arguments = Shortcut arguments aren't imported.

## Picking a target.

picker-edit-which = Edit which target?
picker-remove-which = Remove which target?
picker-target-label = Target
picker-default-label = Default
picker-no-targets = { $name } has no targets yet.
picker-remove-title = Remove { $target }?
# $name is the desktop entry's.
picker-remove-desktop = its entry "{ $name }" goes too
picker-remove-left-alone = The program's files and the prefix are left alone.
picker-remove-it = Remove it
picker-pick-new-default = { $target } was the default. Pick a new one:

## A target's card. The field labels are lined up in a column.

# $label is the program's name.
picker-adding = Adding "{ $label }":
picker-editing = Editing { $target }:
picker-field-target = target
picker-field-exe = exe
picker-field-args = arguments
picker-field-cwd = working dir
picker-field-desktop = desktop
picker-field-default = default
picker-yes = yes
picker-no = no
picker-none = none
picker-cwd-default = the executable's folder
# $name is the desktop entry's.
picker-desktop-named = yes, named "{ $name }"
picker-change-name = Change the target name
picker-change-exe = Change the executable
picker-change-args = Change the arguments
picker-change-cwd = Change the working directory
picker-change-desktop = Change the desktop entry
picker-make-default = Make it the default
# What Enter does on the card, after "Press Enter to".
picker-enter-add = add it
picker-enter-finish = finish editing
picker-target-name = Target name
picker-target-exists = There is already a target called `{ $target }`
picker-args-how = One argument per line, empty line to finish. Replaces the current ones.
# Numbered after it, like "argument 1".
picker-argument = argument
picker-cwd = Working directory, or empty for the executable's folder
picker-desktop-question = Desktop entry?
picker-desktop-name = Desktop entry name
picker-enter-desktop-name = Enter a name
picker-not-a-directory = `{ $path }` is not a directory

## The review of the changes, one line each.

# After a target's program. $name is its desktop entry's.
picker-review-desktop = , desktop entry "{ $name }"
# After a removed target's program.
picker-review-removed-desktop = , and its desktop entry
# $after is the new default target and $before the old one, either maybe
# picker-none.
picker-review-default = { "  " }default: { $after } (was { $before })
