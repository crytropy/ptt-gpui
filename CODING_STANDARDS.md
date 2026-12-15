# Coding standards

Read during review. `~/dev/index-home/docs/CODING_STANDARDS.md`, where present, applies too. Formatting, lints and banned dependencies are checked by CI.

Judge only what the diff adds:

1. **Names and tests carry the explanation.** Code has no comments; a decision that needs a reason goes in `docs/adr/`.
2. **Text measurements come from the bundled font file.** Platforms read different tables of the same font, so asking the platform for ascent or descent gives macOS and Windows different grids.
3. **A change to how something is drawn comes with a look at the picture.** The PR says which platform and scale were looked at. The plan tests check positions, not pixels.
