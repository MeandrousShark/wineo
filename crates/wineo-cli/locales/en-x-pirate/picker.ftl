# Choosing and editing an environment's targets, in setup and the guided
# new. $name is the environment, $target a target's name, $targets several
# joined with commas, and $exe a target's program.

picker-enter-name = Give it a name.
# $reason is core's English.
picker-invalid-name = That won't do: { $reason }.
picker-exe-native = Executable, as a path or a name on yer PATH
picker-exe-wine = Executable, as a Unix path or a Windows one, either'll do
# $reason is core's English.
picker-skipped-shortcut = Passed over the shortcut { $shortcut }: { $reason }

## The list of programs to add.

picker-nothing-found = Nothin' installed turned up in { $name }.
picker-programs = Programs aboard { $name }:
# $count is how many programs were left off the list.
picker-show-all = show { $count } kept below as bilge, like uninstallers
picker-enter-path = give a path
picker-skip = leave it for now
picker-add-which = Add which ones, like 1 3
picker-row-target = { "  " }(already target { $target })
picker-row-targets = { "  " }(already targets { $targets })
# Where a program in the list was found: a Start Menu shortcut, or an exe
# found by looking.
picker-source-shortcut = signpost
picker-source-exe = loose exe
picker-already-target = { $exe } be target { $target } already
picker-already-targets = { $exe } be targets { $targets } already
picker-add-again = Add it again as one more target?
# $suggested is the name a target would have had.
picker-name-taken = `{ $suggested }` be spoken for, so this one be `{ $target }`.
picker-shortcut-arguments = A shortcut's arguments don't come along.

## Picking a target.

picker-edit-which = Change which target?
picker-remove-which = Cast off which target?
picker-target-label = Which target
picker-default-label = Standard
picker-no-targets = { $name } has no targets as yet.
picker-remove-title = Cast off { $target }?
# $name is the desktop entry's.
picker-remove-desktop = its entry "{ $name }" goes overboard too
picker-remove-left-alone = The program's files and the prefix be left be.
picker-remove-it = Cast off
picker-pick-new-default = { $target } were the standard one. Pick a new one:

## A target's card. The field labels are lined up in a column.

# $label is the program's name.
picker-adding = Addin' "{ $label }":
picker-editing = Changin' { $target }:
picker-field-target = target
picker-field-exe = exe
picker-field-args = arguments
picker-field-cwd = working dir
picker-field-desktop = desktop
picker-field-default = standard
picker-yes = aye
picker-no = nay
picker-none = nary a one
picker-cwd-default = the executable's own folder
# $name is the desktop entry's.
picker-desktop-named = aye, named "{ $name }"
picker-change-name = Change the target's name
picker-change-exe = Change the executable it runs
picker-change-args = Change its arguments
picker-change-cwd = Change its working directory
picker-change-desktop = Change its desktop entry
picker-make-default = Make it the standard one
# What Enter does on the card, after "Press Enter to".
picker-enter-add = add it aboard
picker-enter-finish = be done changin'
picker-target-name = Target's name
picker-target-exists = There be a target called `{ $target }` already
picker-args-how = One argument to a line, an empty line when ye're done. These replace the ones there now.
# Numbered after it, like "argument 1".
picker-argument = argument no.
picker-cwd = Working directory, or nothin' for the executable's own folder
picker-desktop-question = A desktop entry?
picker-desktop-name = The desktop entry's name
picker-enter-desktop-name = Give it a name
picker-not-a-directory = `{ $path }` ain't a directory

## The review of the changes, one line each.

# After a target's program. $name is its desktop entry's.
picker-review-desktop = , with desktop entry "{ $name }"
# After a removed target's program.
picker-review-removed-desktop = , and its desktop entry with it
# $after is the new default target and $before the old one, either maybe
# picker-none.
picker-review-default = { "  " }standard: { $after } (were { $before })
