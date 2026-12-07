# cosmic-text (MIT OR Apache-2.0)

A copy of cosmic-text 0.15.0 from crates.io (upstream commit `c82ee1c5b5`),
<https://github.com/pop-os/cosmic-text>, with one fix. wineo reaches it through
iced's text editor, which the notes dialog uses.

`Buffer::shape_until_scroll` only keeps the bottom of the text in view once the
top of the view is past the first line (paragraph). While the top is inside the
first one, the mouse wheel scrolls on until that paragraph's last row reaches
the top, leaving empty space below the text. One long paragraph can scroll
almost entirely out of view. The patch in `src/buffer.rs` (marked `wineo:`)
also clamps when the first line is scrolled by any amount. Upstream 0.19.0
still has the bug.

The rest is unmodified: `src/` is upstream's, `LICENSE-APACHE` and
`LICENSE-MIT` are upstream's, and `Cargo.toml` is upstream's without the
benches, dev-dependencies, test profile, and examples workspace, whose files
aren't copied. The root `Cargo.toml` swaps it in with `[patch.crates-io]`.

Delete this directory and the patch line once upstream clamps scroll inside
the first paragraph. An iced upgrade that moves to another cosmic-text version
skips the patch, so re-check it then.
