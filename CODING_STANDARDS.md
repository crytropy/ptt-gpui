# Coding standards

Read during review. `~/dev/index-home/docs/CODING_STANDARDS.md`, where present, applies too. Formatting, lints, banned dependencies and new comments are checked by `scripts/check.sh`.

Judge only what the diff adds:

1. **Names and tests carry the explanation.** A decision that needs a reason goes in `docs/adr/`; code has no comments.
2. **Text measurements come from the bundled font file.** Platforms read different tables of the same font, so asking the platform for ascent or descent gives macOS and Windows different grids.
3. **A change to how something is drawn comes with a look at the picture.** The PR says which platform and scale were looked at. The plan tests check positions, not pixels.

For changes to `docs/validation-report.md` and `docs/validation-report/`:

4. **A conclusion names where it was verified.** Each `V-xx` conclusion says which platform the evidence comes from: a real Windows computer (FS024 is one), the Parallels VM used until December 2026, the CI runner, or macOS/Linux. A VM or CI result does not settle a performance question (AGENTS.md), so such a conclusion is marked provisional and comes with steps for the person.
5. **Every number traces to its run.** A figure in a summary table matches the detail rows it comes from: the same mode (`--fake-page` or connected), the same machine, the same commit. A range covers exactly those rows.
6. **Steps for the person paste whole.** They name the machine and the terminal, start from `cd`, fetch what they need themselves (no `<run-id>` placeholders), and end with what success looks like. Steps that depend on an unmerged change say so.

For changes to any Markdown file:

7. **A domain concept goes by its `GLOSSARY.md` term.** Text that means the 80×24 data, its drawing, a PTT page, a connection setting or a validation attempt uses **畫面模型**, **格子畫面**, **頁面**（登入頁、看板列表）, **站台** or **輪**. The same characters in another sense stay as they are: a physical 螢幕, an SSH 主機金鑰. That split takes judgement, so it is a review rule, not a check in `scripts/check.sh`.
