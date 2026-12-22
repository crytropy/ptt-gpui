# ptt-gpui

## Platforms

Development happens on a Mac, where agents may run in a Linux Docker container; the product targets Windows 11.

- Input method, custom title bar, screenshots and performance count as verified only on real Windows. A result from macOS or Linux does not settle a `V-xx` question in the validation report.
- The validation report starts at `docs/validation-report.md`: the summary and the table of results. Each `V-xx` goes in its chapter under `docs/validation-report/`; a changed conclusion also goes in that table.
- Run `scripts/check.sh` before every push, from the tree being pushed. It is the whole CI `check` job, and off Windows it also lints `#[cfg(windows)]` code. Linking and running that code happens in CI and on the test machine below.
- When a change could behave differently on Windows, push the branch and run `scripts/windows-test.sh`. It runs the tests on FS024, a Windows 11 computer next to the Mac kept for tests; pass a PowerShell command to run that instead. The output comes at the end. Runs from different sessions share one clone there and queue by themselves. It is real x64 Windows with a slow processor and Intel UHD Graphics: say so with every performance number. How it is set up and what must not change: `~/dev/index-home/docs/agents/windows-test-machine.md`.
- To look at a picture drawn on Windows, push the branch and run `scripts/windows-screenshot.sh OUT.png`, followed by any options of `ptt-screenshot` (`docs/recording.md`, 「重播成 PNG」).
- Inside the Docker container `windows-test.sh` and `windows-screenshot.sh` cannot run: only the Mac may connect to FS024. Push the branch and have an agent on the Mac run them.
- When a change affects how something is drawn, run CI on the branch before writing up the result: only the CI `screenshots` job compares the pictures with `bbs-app.exe` on a desktop at several display scales.
- Before merging a change to keys or the input method, run `scripts/windows-test.sh`: the CI runner cannot open Microsoft Bopomofo, so CI stays green with those tests skipped.
- To run CI on a branch that has no PR: `gh workflow run ci.yml --ref <branch>`.
- To try a build on Windows, download the `bbs-app-windows` artifact from the CI run: `gh run download <run-id> -n bbs-app-windows`.
- Before adding a keyboard shortcut, pick a key from the reserved-key list in `README.md` (「保留鍵清單」) and update that list.
- Only a person may connect to the real PTT. Start `bbs-app` as `bbs-app --fake-page`; `bbs_net::connect` refuses other machines when `CLAUDECODE`, `AI_AGENT` or `CI` is set.

## Working folders

This repo skips `~/dev/CLAUDE.md` and `index-home` (`.claude/settings.json`); these are the parts that still apply:

- Reports and handoff notes go in `~/dev/_temp/`, which survives a reboot.
- herdr worktrees live in `~/dev/_worktrees/<repo>/<branch>`. Work only in your own; the others belong to other sessions.
- Keep `~/dev/*-secrets` closed.

## Merging pull requests

`main` has required checks and no merge queue.

- Door is two-way: once the PR is open, run `gh pr merge <n> --repo crytropy/ptt-gpui --squash --auto`. GitHub merges it when the checks pass and deletes the branch.
- Door is one-way or unclear: leave `--auto` off and ask the user.
- After `--auto`, run `bash ~/dev/index-home/tools/watch-pr.sh crytropy/ptt-gpui <n>` in the background, as the whole command: with anything before or after it, it stays in the Mac sandbox and only ever prints `還沒結果`. The work is finished when it prints `MERGED`.
  - `紅了：<check>`: fix it, push, run the script again.
  - `CONFLICTING`: merge `origin/main`, resolve, run `scripts/check.sh`, push, run the script again.
  - `CLOSED`: stop and ask the user.
  - `還沒結果`: run the script again.

## Dependabot

The user merges Dependabot PRs by hand. Before that, report on each: who publishes it, breaking changes in a major version, CI result, and any CI step that got much slower.

## Agent skills

### Issue tracker

Issues are tracked in GitHub Issues for crytropy/ptt-gpui, via the `gh` CLI. See `docs/agents/issue-tracker.md`.

### Triage labels

Uses the five default triage labels (needs-triage, needs-info, ready-for-agent, ready-for-human, wontfix). See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: one `GLOSSARY.md` and `docs/adr/` at the repo root. See `docs/agents/domain.md`.
