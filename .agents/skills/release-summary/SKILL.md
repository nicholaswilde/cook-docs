---
name: release-summary
description: Generates detailed GitHub release notes with per-feature/bug breakdowns and linked issues/PRs using scripts/release_summary.py, then updates the GitHub release via gh. Trigger: /release-summary, "release summary", "generate release notes".
---

# /release-summary [range]

Generates detailed, categorized GitHub release notes based on git logs, commit bodies, and GitHub issue/PR metadata, and updates the target GitHub release (draft, pre-release, or published) via `gh`.

## Description

This skill uses `scripts/release_summary.py` to:

- Inspect full commit messages (`subject` + `body`) across the target range rather than only one-line commit subjects.
- Expand wave or umbrella commits (e.g. commits referencing multiple issues or titled `Resolve open issues across waves ...`) into concrete, per-feature and per-bug bullets using GitHub issue titles/labels via `gh api graphql` (falling back to commit body bullets when offline or with `--no-gh`).
- Link every addressed GitHub issue inline (`[#N](https://github.com/<owner>/<repo>/issues/N)`) and list merged PRs in a dedicated **Pull Requests** section (`[#N](https://github.com/<owner>/<repo>/pull/N)`).
- Format notes into **New Features**, **Bug Fixes**, **Improvements**, **Documentation**, **Pull Requests**, optional **Special Thanks**, and **Full Changelog**.

## Protocol

1. **Preview and Audit First (`--dry-run`)**: Always generate and review the release notes before updating GitHub. If no range is provided, the script automatically detects the latest two tags.

   ```bash
   rtk uv run python3 scripts/release_summary.py [range] --dry-run
   # Offline fallback (expand commit body bullets without GraphQL lookup):
   rtk uv run python3 scripts/release_summary.py [range] --dry-run --no-gh
   ```

   Supported range formats: `v0.9.8..v0.10.0`, `v0.9.8 to v0.10.0`, `v0.10.0` (diff from previous tag), or omitted (latest two tags).

2. **Quality Gate**: Before publishing, verify the preview contains:

   - Concrete per-feature and per-bug descriptions — **never** vague umbrella summaries such as `Resolve open issues across waves 1-6`.
   - Clickable Markdown links for every addressed issue (`.../issues/<N>`) and merged PR (`.../pull/<N>`).
   - If a commit lacked issue references or had an overly terse description, inspect `rtk git log [range]` and associated PR details (`rtk gh pr view <N> | cat`), refine the Markdown notes in a temp file, and update via `gh release edit <tag> -F <file>`.

3. **Update GitHub Release**: Once the preview passes review, update the release (preserving its draft, pre-release, or published status; or creating a draft pre-release if none exists yet):

   ```bash
   rtk uv run python3 scripts/release_summary.py [range]
   # or
   task release:summary -- [range]
   ```

4. **Special Thanks (Optional)**: If the user asks to add special thanks (e.g. to a contributor or tester), pass `--thanks` (and optionally `--for` / reason):

   ```bash
   # Name and reason
   rtk uv run python3 scripts/release_summary.py [range] --thanks "<Name>" --for "<reason>"

   # Or full message
   rtk uv run python3 scripts/release_summary.py [range] --thanks "Huge thanks to **<Name>** for <reason>!"
   ```

   This generates the section:

   ```markdown
   ### 🙏 **Special Thanks**

   Huge thanks to **<Name>** for <reason>!
   ```

5. **Update Release State (Optional)**: By default, `gh release edit` updates notes in-place while preserving whether the release is a draft, pre-release, or published release. Pass `--draft` or `--prerelease` to explicitly set those flags on edit. If no GitHub release exists for the target tag yet, the script creates a draft pre-release (`gh release create --draft --prerelease`).
