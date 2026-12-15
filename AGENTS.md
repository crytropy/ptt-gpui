# ptt-gpui

## Platforms

Development happens on macOS; the product targets Windows 11.

- Input method, custom title bar, screenshots and performance count as verified only on real Windows. A result from macOS does not settle a `V-xx` question in `docs/validation-report.md`.
- `#[cfg(windows)]` code is not compiled on macOS. CI runs on Windows and is the check for it.
- To try a build on Windows, download the `bbs-app-windows` artifact from the CI run: `gh run download <run-id> -n bbs-app-windows`.

## Agent skills

### Issue tracker

Issues are tracked in GitHub Issues for crytropy/ptt-gpui, via the `gh` CLI. See `docs/agents/issue-tracker.md`.

### Triage labels

Uses the five default triage labels (needs-triage, needs-info, ready-for-agent, ready-for-human, wontfix). See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: one `GLOSSARY.md` and `docs/adr/` at the repo root. See `docs/agents/domain.md`.
