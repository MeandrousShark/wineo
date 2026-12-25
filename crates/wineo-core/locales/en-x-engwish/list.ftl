# What goes between the items of a list inside another sentence, spaces
# included, which the quotes keep. A list has the same one between every two
# items, unless it takes one of the last- messages.

# a, b, c
core-list-comma = { ", " }
# A list on its own. $items has core-list-comma between its items.
core-list-items = { $items }
# a; b; c
core-list-semicolon = { "; " }
# A list on its own, of phrases that may have commas in them. $items has
# core-list-semicolon between its items.
core-list-phrases = { $items }
# a + b + c
core-list-plus = { " + " }
# a and b and c
core-list-and = { " and " }
# a or b or c
core-list-or = { " or " }
# Between whole sentences.
core-list-sentences = { " " }

## Before the last item when there are three or more: "a, b, and c". The others
## have core-list-comma, and a list of only two has core-list-and or core-list-or.

core-list-last-and = { ", and " }
core-list-last-or = { ", or " }
