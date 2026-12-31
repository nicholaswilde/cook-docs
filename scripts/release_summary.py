#!/usr/bin/env python3
"""Generate detailed GitHub release notes with issue and PR links."""

import argparse
import json
import os
import re
import subprocess
import tempfile

COMMIT_PREFIX_RE = re.compile(r"^(\w+)(?:\(([^)]+)\))?!?:\s*(.*)$")
BRACKET_PREFIX_RE = re.compile(r"^\[([a-zA-Z_-]+)\]\s*:?\s*(.*)$")
ISSUE_REF_RE = re.compile(r"(?<!\[)#(\d+)\b")
CLOSING_REF_RE = re.compile(r"(?i)\b(?:fix(?:es|ed)?|close[sd]?|resolve[sd]?)\s+#(\d+)\b")
MERGE_PR_RE = re.compile(r"^Merge pull request #(\d+)\b")
SQUASH_PR_RE = re.compile(r"\(#(\d+)\)\s*$")
UMBRELLA_SUBJECT_RE = re.compile(r"(?i)\b(?:waves?\s+\d|open issues)\b")
TRAILER_LINE_RE = re.compile(
    r"(?i)^(?:(?:fix(?:es|ed)?|close[sd]?|resolve[sd]?)\s+#\d+|signed-off-by:|co-authored-by:|reviewed-by:)"
)

TYPE_TO_SECTION = {
    "feat": "feat",
    "feature": "feat",
    "enhancement": "feat",
    "fix": "fix",
    "bug": "fix",
    "refactor": "improve",
    "perf": "improve",
    "performance": "improve",
    "style": "improve",
    "docs": "docs",
    "doc": "docs",
    "documentation": "docs",
}

LABEL_TO_SECTION = {
    "bug": "fix",
    "documentation": "docs",
    "docs": "docs",
    "perf": "improve",
    "performance": "improve",
    "refactor": "improve",
    "enhancement": "feat",
    "feature": "feat",
}


def run_cmd(args: list[str]) -> str:
    """Run a command without a shell and return trimmed stdout."""
    return subprocess.check_output(args, text=True).strip()


def get_repo_slug() -> str:
    """Resolve owner/repo slug from origin remote, defaulting to cook-docs."""
    try:
        url = run_cmd(["git", "remote", "get-url", "origin"])
        match = re.search(r"github\.com[:/]([^/]+/[^/.]+)(?:\.git)?", url)
        if match:
            return match.group(1)
    except Exception:
        pass
    return "nicholaswilde/cook-docs"


def capitalize_msg(msg: str) -> str:
    """Uppercase first character when plain lowercase prose, preserving identifiers."""
    msg = msg.strip()
    if not msg or not msg[0].islower():
        return msg
    first_word = msg.split(maxsplit=1)[0]
    if "_" in first_word or any(ch.isupper() for ch in first_word[1:]):
        return msg
    return msg[0].upper() + msg[1:]


def format_special_thanks(thanks: str | None, reason: str | None = None) -> str | None:
    """Format an optional Special Thanks section."""
    if not thanks:
        return None
    thanks = thanks.strip()
    if thanks.startswith("###") or thanks.startswith("Huge thanks") or "\n" in thanks:
        return thanks
    name = thanks.strip("*")
    if reason:
        reason = reason.strip()
        if not reason.endswith("!"):
            reason += "!"
        return f"Huge thanks to **{name}** for {reason}"
    return f"Huge thanks to **{name}**!"


def resolve_git_range(raw_range: str | None) -> tuple[str, str]:
    """Return (git_range, target_tag) from CLI range argument or latest tags."""
    all_tags = [t for t in run_cmd(["git", "tag", "--sort=-v:refname"]).splitlines() if t]

    if raw_range:
        if " to " in raw_range:
            left, right = raw_range.split(" to ", 1)
            git_range = f"{left.strip()}..{right.strip()}"
        else:
            git_range = raw_range.replace("...", "..")

        parts = git_range.split("..")
        if len(parts) == 2:
            return git_range, parts[1]

        target = parts[0]
        if target in all_tags:
            idx = all_tags.index(target)
            if idx + 1 < len(all_tags):
                return f"{all_tags[idx + 1]}..{target}", target
            return target, target
        return git_range, (all_tags[0] if all_tags else "HEAD")

    if len(all_tags) < 2:
        latest = all_tags[0] if all_tags else "HEAD"
        return "HEAD", latest

    return f"{all_tags[1]}..{all_tags[0]}", all_tags[0]


def parse_commits(git_range: str) -> list[dict[str, str]]:
    """Return list of commits (hash, subject, body) in git_range."""
    raw = run_cmd(["git", "log", "--format=%H%x1f%s%x1f%b%x1e", git_range])
    commits: list[dict[str, str]] = []
    for record in raw.split("\x1e"):
        record = record.strip("\r\n")
        if not record:
            continue
        parts = record.split("\x1f", 2)
        if len(parts) < 3:
            continue
        commits.append(
            {
                "hash": parts[0].strip(),
                "subject": parts[1].strip(),
                "body": parts[2].strip(),
            }
        )
    return commits


def extract_pr_numbers(subject: str) -> list[int]:
    """Extract PR numbers from merge commits or squash-merge subjects."""
    nums: list[int] = []
    merge_match = MERGE_PR_RE.match(subject)
    if merge_match:
        nums.append(int(merge_match.group(1)))
    squash_match = SQUASH_PR_RE.search(subject)
    if squash_match:
        num = int(squash_match.group(1))
        if num not in nums:
            nums.append(num)
    return nums


def extract_issue_numbers(subject: str, body: str, pr_numbers: set[int]) -> list[int]:
    """Collect unique issue numbers referenced in commit subject/body, excluding PRs."""
    seen: set[int] = set()
    ordered: list[int] = []
    combined = f"{subject}\n{body}"
    for pattern in (CLOSING_REF_RE, ISSUE_REF_RE):
        for match in pattern.finditer(combined):
            num = int(match.group(1))
            if num in pr_numbers or num in seen:
                continue
            seen.add(num)
            ordered.append(num)
    return ordered


def fetch_github_items(repo_slug: str, numbers: list[int]) -> dict[int, dict]:
    """Batch-fetch GitHub issue and PR metadata via gh api graphql."""
    if not numbers or "/" not in repo_slug:
        return {}
    owner, name = repo_slug.split("/", 1)
    unique_nums = sorted(set(numbers))
    items: dict[int, dict] = {}
    chunk_size = 50
    for idx in range(0, len(unique_nums), chunk_size):
        chunk = unique_nums[idx : idx + chunk_size]
        fields = [
            (
                f"n{num}: issueOrPullRequest(number: {num}) {{ "
                "__typename "
                "... on Issue { number title url labels(first: 10) { nodes { name } } } "
                "... on PullRequest { number title url } "
                "}"
            )
            for num in chunk
        ]
        query = (
            f'query {{ repository(owner: "{owner}", name: "{name}") {{ '
            + " ".join(fields)
            + " } }"
        )
        try:
            output = run_cmd(["gh", "api", "graphql", "-f", f"query={query}"])
            payload = json.loads(output)
            repo_data = payload.get("data", {}).get("repository", {})
            for node in repo_data.values():
                if not node or "number" not in node:
                    continue
                items[int(node["number"])] = node
        except Exception:
            return {}
    return items


def item_url(
    num: int,
    repo_slug: str,
    gh_items: dict[int, dict],
    pr_numbers: set[int],
) -> str:
    """Return canonical GitHub URL for an issue or pull request number."""
    node = gh_items.get(num)
    if node and node.get("url"):
        return str(node["url"])
    kind = "pull" if num in pr_numbers else "issues"
    return f"https://github.com/{repo_slug}/{kind}/{num}"


def linkify_refs(
    text: str,
    repo_slug: str,
    gh_items: dict[int, dict],
    pr_numbers: set[int],
) -> str:
    """Replace unlinked #N references with clickable Markdown links."""

    def repl(match: re.Match[str]) -> str:
        num = int(match.group(1))
        url = item_url(num, repo_slug, gh_items, pr_numbers)
        return f"[#{num}]({url})"

    return ISSUE_REF_RE.sub(repl, text)


def classify_issue(issue: dict, fallback_section: str) -> tuple[str, str | None, str]:
    """Return (section, scope, description) for a GitHub issue node."""
    title = str(issue.get("title", "")).strip()
    section: str | None = None
    scope: str | None = None
    desc = title

    bracket_match = BRACKET_PREFIX_RE.match(title)
    if bracket_match:
        tag = bracket_match.group(1).lower()
        if tag in TYPE_TO_SECTION:
            section = TYPE_TO_SECTION[tag]
            desc = bracket_match.group(2).strip()
    else:
        conv_match = COMMIT_PREFIX_RE.match(title)
        if conv_match:
            type_str, conv_scope, rest = conv_match.groups()
            mapped = TYPE_TO_SECTION.get(type_str.lower())
            if mapped:
                section = mapped
                scope = conv_scope.strip() if conv_scope else None
                desc = rest.strip()

    if section is None:
        labels = [
            str(n.get("name", "")).lower()
            for n in issue.get("labels", {}).get("nodes", [])
        ]
        for label in labels:
            if label in LABEL_TO_SECTION:
                section = LABEL_TO_SECTION[label]
                break

    if section is None:
        section = fallback_section

    return section, scope, capitalize_msg(desc)


def format_entry(scope: str | None, desc: str) -> str:
    """Format a Markdown bullet with optional inline scope."""
    if scope:
        return f"- `{scope}`: {desc}"
    return f"- {desc}"


def extract_body_bullets(body: str) -> list[str]:
    """Extract descriptive bullet lines from a commit body, skipping trailers."""
    bullets: list[str] = []
    for raw_line in body.splitlines():
        line = raw_line.strip()
        if not line or TRAILER_LINE_RE.match(line):
            continue
        if line.startswith("- ") or line.startswith("* "):
            content = line[2:].strip()
            if content and not TRAILER_LINE_RE.match(content):
                bullets.append(content)
    return bullets


def build_release_notes(
    git_range: str,
    repo_slug: str,
    thanks: str | None = None,
    thanks_reason: str | None = None,
    use_gh: bool = True,
) -> str:
    """Categorize commits, issues, and PRs in git_range into detailed Markdown release notes."""
    commits = parse_commits(git_range)

    pr_numbers: set[int] = set()
    all_numbers: list[int] = []
    commit_meta: list[tuple[dict[str, str], list[int], list[int]]] = []

    for commit in commits:
        subject = commit["subject"]
        body = commit["body"]
        prs = extract_pr_numbers(subject)
        pr_numbers.update(prs)
        issues = extract_issue_numbers(subject, body, pr_numbers)
        all_numbers.extend(prs)
        all_numbers.extend(issues)
        commit_meta.append((commit, prs, issues))

    # Re-filter any issue number that turned out to be a PR in another commit
    commit_meta = [
        (c, prs, [n for n in issues if n not in pr_numbers])
        for c, prs, issues in commit_meta
    ]

    gh_items = fetch_github_items(repo_slug, all_numbers) if use_gh else {}
    for num, node in gh_items.items():
        if node.get("__typename") == "PullRequest":
            pr_numbers.add(num)

    sections: dict[str, list[str]] = {
        "feat": [],
        "fix": [],
        "improve": [],
        "docs": [],
    }
    emitted_issues: set[int] = set()

    for commit, _prs, issues in commit_meta:
        subject = commit["subject"]
        body = commit["body"]
        if MERGE_PR_RE.match(subject):
            continue
        if "conductor" in subject.lower() or "checkpoint" in subject.lower():
            continue

        match = COMMIT_PREFIX_RE.match(subject)
        if not match:
            continue

        type_str, scope, msg = match.groups()
        fallback_section = TYPE_TO_SECTION.get(type_str.lower())
        if not fallback_section:
            continue

        real_issues = [n for n in issues if n not in pr_numbers]
        body_bullets = extract_body_bullets(body)
        is_umbrella = len(real_issues) >= 2 or (
            bool(UMBRELLA_SUBJECT_RE.search(subject)) and (real_issues or body_bullets)
        )

        if is_umbrella:
            resolved = [
                gh_items[n]
                for n in sorted(set(real_issues))
                if n in gh_items and gh_items[n].get("__typename") == "Issue"
            ]
            if resolved:
                for issue in resolved:
                    num = int(issue["number"])
                    if num in emitted_issues:
                        continue
                    emitted_issues.add(num)
                    sec, i_scope, i_desc = classify_issue(issue, fallback_section)
                    url = item_url(num, repo_slug, gh_items, pr_numbers)
                    sections[sec].append(
                        format_entry(i_scope, f"{i_desc} ([#{num}]({url}))")
                    )
                continue

            if body_bullets:
                for bullet in body_bullets:
                    linked = linkify_refs(bullet, repo_slug, gh_items, pr_numbers)
                    sections[fallback_section].append(
                        format_entry(scope, capitalize_msg(linked))
                    )
                continue

        desc = linkify_refs(capitalize_msg(msg), repo_slug, gh_items, pr_numbers)
        for num in real_issues:
            if num in emitted_issues:
                continue
            if f"[#{num}](" not in desc:
                url = item_url(num, repo_slug, gh_items, pr_numbers)
                desc = f"{desc} ([#{num}]({url}))"
            emitted_issues.add(num)

        sections[fallback_section].append(format_entry(scope, desc))

    summary: list[str] = []
    headers = [
        ("feat", "### 🚀 **New Features**"),
        ("fix", "### 🐛 **Bug Fixes**"),
        ("improve", "### ✨ **Improvements**"),
        ("docs", "### 📝 **Documentation**"),
    ]
    for key, header in headers:
        if sections[key]:
            summary.append(f"{header}\n\n" + "\n".join(sections[key]) + "\n")

    if pr_numbers:
        pr_lines: list[str] = []
        for num in sorted(pr_numbers):
            url = item_url(num, repo_slug, gh_items, pr_numbers)
            node = gh_items.get(num)
            if node and node.get("title"):
                pr_lines.append(f"- [#{num}]({url}): {str(node['title']).strip()}")
            else:
                pr_lines.append(f"- [#{num}]({url})")
        summary.append("### 🔀 **Pull Requests**\n\n" + "\n".join(pr_lines) + "\n")

    thanks_entry = format_special_thanks(thanks, thanks_reason)
    if thanks_entry:
        summary.append(f"### 🙏 **Special Thanks**\n\n{thanks_entry}\n")

    if ".." in git_range:
        url_range = git_range.replace("..", "...")
        summary.append(
            f"**Full Changelog**: https://github.com/{repo_slug}/compare/{url_range}\n"
        )
    else:
        summary.append(
            f"**Full Changelog**: https://github.com/{repo_slug}/commits/{git_range}\n"
        )

    return "\n".join(summary)


def main() -> None:
    """CLI entrypoint for release summary generation."""
    parser = argparse.ArgumentParser(description="Generate release summary")
    parser.add_argument(
        "range",
        nargs="*",
        default=None,
        help="Git commit or tag range (e.g. v0.9.0..v0.9.1 or 'v0.9.0 to v0.9.1')",
    )
    parser.add_argument(
        "--thanks",
        "--special-thanks",
        dest="thanks",
        default=None,
        help="Person to thank or full thanks message",
    )
    parser.add_argument(
        "--for",
        "--reason",
        dest="thanks_reason",
        default=None,
        help="Reason or contribution to thank the person for",
    )
    parser.add_argument(
        "--dry-run",
        action="store_true",
        help="Print summary without updating GitHub release",
    )
    parser.add_argument(
        "--no-gh",
        action="store_true",
        help="Skip GitHub GraphQL lookup and build notes from git commit bodies only",
    )
    parser.add_argument(
        "--draft",
        action="store_true",
        help="Explicitly mark the release as a draft when editing",
    )
    parser.add_argument(
        "--prerelease",
        action="store_true",
        help="Explicitly mark the release as a pre-release when editing",
    )
    args = parser.parse_args()

    repo_slug = get_repo_slug()
    raw_range = " ".join(args.range).strip() if args.range else None
    git_range, latest = resolve_git_range(raw_range)

    print(f"Using range: {git_range}")
    notes = build_release_notes(
        git_range,
        repo_slug,
        args.thanks,
        args.thanks_reason,
        use_gh=not args.no_gh,
    )

    if args.dry_run:
        print("Dry run summary output:\n")
        print(notes)
        return

    tmp_path = None
    try:
        with tempfile.NamedTemporaryFile(
            mode="w", suffix=".md", encoding="utf-8", delete=False
        ) as tmp_file:
            tmp_file.write(notes)
            tmp_path = tmp_file.name

        print(f"Updating GitHub release for {latest}...")
        edit_cmd = ["gh", "release", "edit", latest, "-F", tmp_path]
        if args.draft:
            edit_cmd.append("--draft")
        if args.prerelease:
            edit_cmd.append("--prerelease")
        try:
            url = run_cmd(edit_cmd)
            print(f"Release updated: {url}")
        except Exception as err:
            print(
                f"Failed to edit release ({err}), attempting to create draft pre-release..."
            )
            try:
                title = latest.lstrip("v")
                url = run_cmd(
                    [
                        "gh",
                        "release",
                        "create",
                        latest,
                        "--draft",
                        "--prerelease",
                        "--title",
                        title,
                        "-F",
                        tmp_path,
                    ]
                )
                print(f"Draft pre-release created: {url}")
            except Exception as err_create:
                print(f"Failed to create release: {err_create}")
    finally:
        if tmp_path and os.path.exists(tmp_path):
            os.remove(tmp_path)


if __name__ == "__main__":
    main()
