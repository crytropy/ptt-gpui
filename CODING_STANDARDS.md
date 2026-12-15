# Coding standards

Read during review. `~/dev/index-home/docs/CODING_STANDARDS.md`, where present, applies too. Formatting, lints, banned dependencies and new comments are checked by `scripts/check.sh`.

Judge only what the diff adds:

1. **Names and tests carry the explanation.** A decision that needs a reason goes in `docs/adr/`; code has no comments.
2. **Text measurements come from the bundled font file.** Platforms read different tables of the same font, so asking the platform for ascent or descent gives macOS and Windows different grids.
3. **A change to how something is drawn comes with a look at the picture.** The PR says which platform and scale were looked at. The plan tests check positions, not pixels.
