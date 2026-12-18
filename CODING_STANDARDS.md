# Coding standards

Read during review. `~/dev/index-home/docs/CODING_STANDARDS.md`, where present, applies too. Formatting, lints, banned dependencies and new comments are checked by `scripts/check.sh`.

Judge only what the diff adds:

1. **Names and tests carry the explanation.** A decision that needs a reason goes in `docs/adr/`; code has no comments.
2. **Text measurements come from the bundled font file.** Platforms read different tables of the same font, so asking the platform for ascent or descent gives macOS and Windows different grids.
3. **A change to how something is drawn comes with a look at the picture.** The PR says which platform and scale were looked at. The plan tests check positions, not pixels.

For changes to `docs/validation-report.md`:

4. **A conclusion names where it was verified.** Each `V-xx` conclusion says which platform the evidence comes from: a real Windows computer, the Parallels VM, the CI runner, or macOS/Linux. A VM or CI result does not settle a performance question (AGENTS.md), so such a conclusion is marked provisional and comes with steps for the person.
5. **Every number traces to its run.** A figure in a summary table matches the detail rows it comes from: the same mode (`--fake-page` or connected), the same machine, the same commit. A range covers exactly those rows.
6. **Steps for the person paste whole.** They name the machine and the terminal, start from `cd`, fetch what they need themselves (no `<run-id>` placeholders), and end with what success looks like. Steps that depend on an unmerged change say so.
