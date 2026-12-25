# Choosing and editing an environment's targets, in setup and the guided
# new. $name is the environment, $target a target's name, $targets several
# joined with commas, and $exe a target's program.

picker-enter-name = Enter a name, pwease.
# $reason is core's English.
picker-invalid-name = Invawid input: { $reason }.
picker-exe-native = Executabwe, as a path or a name on PATH
picker-exe-wine = Executabwe, as a Unix path or a Windows one
# $reason is core's English.
picker-skipped-shortcut = Skipped the showtcut { $shortcut }: { $reason }

## The list of programs to add.

picker-nothing-found = Nothing instawwed was found in { $name }.
picker-programs = Pwogwams in { $name }:
# $count is how many programs were left off the list.
picker-show-all = show { $count } hewd back as noise, wike uninstawwers
picker-enter-path = enter a path
picker-skip = skip for now
picker-add-which = Add which, wike 1 3
picker-row-target = { "  " }(tawget { $target })
picker-row-targets = { "  " }(tawgets { $targets })
# Where a program in the list was found: a Start Menu shortcut, or an exe
# found by looking.
picker-source-shortcut = showtcut
picker-source-exe = exe
picker-already-target = { $exe } is awweady tawget { $target }
picker-already-targets = { $exe } is awweady tawgets { $targets }
picker-add-again = Add it again as another tawget?
# $suggested is the name a target would have had.
picker-name-taken = `{ $suggested }` is taken, so this one is `{ $target }`.
picker-shortcut-arguments = Showtcut awguments aren't impowted owo

## Picking a target.

picker-edit-which = Edit which tawget?
picker-remove-which = Wemove which tawget?
picker-target-label = Tawget
picker-default-label = Defauwt
picker-no-targets = { $name } has no tawgets yet owo
picker-remove-title = Wemove { $target }?
# $name is the desktop entry's.
picker-remove-desktop = its entwy "{ $name }" goes too
picker-remove-left-alone = The pwogwam's fiwes and the pwefix are left awone.
picker-remove-it = Wemove it
picker-pick-new-default = { $target } was the defauwt. Pick a new one:

## A target's card. The field labels are lined up in a column.

# $label is the program's name.
picker-adding = Adding "{ $label }":
picker-editing = Editing { $target }:
picker-field-target = tawget
picker-field-exe = exe
picker-field-args = awguments
picker-field-cwd = wowking dir
picker-field-desktop = desktop
picker-field-default = defauwt
picker-yes = yes
picker-no = no
picker-none = none
picker-cwd-default = the executabwe's fowder
# $name is the desktop entry's.
picker-desktop-named = yes, named "{ $name }"
picker-change-name = Change the tawget name
picker-change-exe = Change the executabwe
picker-change-args = Change the awguments
picker-change-cwd = Change the wowking diwectowy
picker-change-desktop = Change the desktop entwy
picker-make-default = Make it the defauwt
# What Enter does on the card, after "Press Enter to".
picker-enter-add = add it
picker-enter-finish = finish editing
picker-target-name = Tawget name
picker-target-exists = There is awweady a tawget cawwed `{ $target }`
picker-args-how = One awgument per line, empty line to finish. Wepwaces the cuwwent ones.
# Numbered after it, like "argument 1".
picker-argument = awgument
picker-cwd = Wowking diwectowy, or empty for the executabwe's fowder
picker-desktop-question = Desktop entwy?
picker-desktop-name = Desktop entwy name
picker-enter-desktop-name = Enter a name
picker-not-a-directory = Oh noes, `{ $path }` is not a diwectowy >w<

## The review of the changes, one line each.

# After a target's program. $name is its desktop entry's.
picker-review-desktop = , desktop entwy "{ $name }"
# After a removed target's program.
picker-review-removed-desktop = , and its desktop entwy
# $after is the new default target and $before the old one, either maybe
# picker-none.
picker-review-default = { "  " }defauwt: { $after } (was { $before })
