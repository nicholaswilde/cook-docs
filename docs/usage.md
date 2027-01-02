# Usage

!!! warning
    The mode of operation of `cook-docs` is to process all recipes in the
    working directory and sub folders. See [Mode of Operation][3] for
    details.

There are two key parameters to know when running `cook-docs`:

- `--recipe-search-root` (`-c`) specifies the directory under which the tool recursively searches for `.cook` recipe files (default `.`).
- `--template-files` (`-t`) specifies a comma-separated list of Go-compatible template files used to render each recipe's Markdown output (default `recipe.md.gotmpl`).

If a template entry is a bare filename (like `recipe.md.gotmpl`), it is resolved starting in the recipe's directory and walking up parent directories to `recipe-search-root` (inclusive) before falling back to the built-in template. If it is a relative path starting with `.` (like `./_templates.gotmpl`), it is resolved relative to `recipe-search-root`.

## :runner: Generating Documentation

Generate Markdown files for all `.cook` recipes under the current directory:

```bash
cook-docs
```

Preview rendered Markdown on stdout without writing any files:

```bash
cook-docs --dry-run
```

Render recipes from a specific directory into a separate output folder (mirroring relative subdirectories):

```bash
cook-docs --recipe-search-root ./recipes --output-dir ./docs/recipes
```

Render one or more specific recipes while keeping `--recipe-search-root` as the base for mirrored output paths, and optionally copy companion images (`.webp`, `.jpg`, `.jpeg`, `.png`, `.heic`, any letter case) into an assets directory:

```bash
cook-docs -c ./cook -o ./docs --assets-dir ./docs/assets/images ./cook/breads/Bagels.cook
# Override Info.ImageSlug selectively by source extension (keeps .png untouched):
cook-docs -c ./cook -o ./docs --assets-dir ./docs/assets/images --image-ext-map jpg=webp,jpeg=webp ./cook/breads/Bagels.cook
# Convert .jpg/.jpeg assets directly to WebP on copy (skips up-to-date .webp unless --force; retries truncated JPEGs via pure-Rust decoder; falls back to .jpg/.jpeg if conversion still fails):
cook-docs -c ./cook -o ./docs --assets-dir ./docs/assets/images --convert-images webp --image-quality 80 ./cook/breads/Bagels.cook
# Optimize copied .png assets with oxipng when installed (skips up-to-date .png unless --force):
cook-docs -c ./cook -o ./docs --assets-dir ./docs/assets/images --optimize-png --optimize-png-level 4 ./cook/breads/Bagels.cook
# Enrich output with emojis, gram weights, and internal recipe cross-links (ingredients + step directions):
cook-docs -c ./cook -o ./docs --emoji-file ./includes/emoji.yaml --weights-file ./includes/weights.yaml --link-dirs sauces-and-dressings,ingredients --link-in-steps ./cook/mains/Tacos.cook
# Render Cooklang '>' block notes as admonitions (in bottom Notes or inline between steps):
cook-docs -c ./cook -o ./docs --note-style inline-admonition ./cook/mains/Tacos.cook
```

Inspect parsed recipe data as JSON on stdout (single object for one recipe by default; pass `--json-array` to always emit an array):

```bash
cook-docs --jsonify | jq .
cook-docs --jsonify --json-array | jq '.[]'
```

Override boolean config defaults or bound worker concurrency directly from the CLI:

```bash
cook-docs --no-dry-run --no-merge --no-link-in-steps --no-nav-sync --jobs 4
```

Use an explicit configuration file (TOML, YAML, or JSON):

```bash
cook-docs --config .cookdocs.toml
```

## :twisted_rightwards_arrows: Non-Destructive Merge Mode

By default, `cook-docs` overwrites existing Markdown files. Pass `--merge` (or set `merge = true` in `.cookdocs.toml`) to update generated recipe sections without clobbering manual edits:

```bash
# Merge freshly rendered content into existing Markdown files
cook-docs -c ./cook -o ./docs --merge ./cook/breads/Bagels.cook

# Safe live watch mode against manually enriched Markdown docs
cook-docs watch -c ./cook -o ./docs --merge

# Preview a merged result on stdout without modifying disk
cook-docs -c ./cook -o ./docs --merge --dry-run ./cook/breads/Bagels.cook

# Force a full overwrite even when `merge = true` in config
cook-docs -c ./cook -o ./docs --force ./cook/breads/Bagels.cook
```

`--merge` supports two modes automatically:

1. **HTML region markers**: if an existing Markdown file contains `<!-- cook-docs:begin -->` and `<!-- cook-docs:end -->`, only the content between those markers is replaced.
2. **Structure-aware merge**: when no markers are present, `cook-docs` merges YAML frontmatter (unioning `tags` and preserving manual keys such as `hero`), preserves manual H1 emojis and image embeds (dropping orphaned reference definitions such as `[1]:` when a compiled template switches a preamble image from reference-style to inline), preserves custom `##` sections in relative order, keeps manual `=== "..."` content tabs, merges `## Notes` paragraphs (normalizing plain `## Notes` and `## :memo: Notes` without duplicating headings or clobbering manual paragraphs), merges `## Source` bullets without duplicating URLs, and preserves manual admonitions (`!!!`/`???`), `mermaid` diagrams, reference links, and footnotes.

## :eyes: Watch Mode

Monitor `recipe-search-root` and configured `template-files` and automatically re-render affected recipes on save:

```bash
cook-docs watch
# OR
cook-docs --watch
```

Customize the debounce delay (default `300` ms) and combine with standard flags:

```bash
cook-docs watch --recipe-search-root ./recipes --output-dir ./docs --debounce 500
```

Editing a single `.cook` file or its companion image (`.jpg`, `.jpeg`, `.png`, `.webp`, `.heic`) re-renders only that recipe; editing a template file re-renders recipes in that directory and nested subdirectories; editing a shared/external template, enrichment file (`emoji_file`, `weights_file`, `ignored_ingredients_file`), or the active config file reloads settings and re-renders all discovered recipes. Press `Ctrl+C` to stop.

## :compass: Navigation Sync

Automatically insert and alphabetically maintain rendered recipes in Zensical (`zensical.toml`) or MkDocs (`mkdocs.yml` / `mkdocs.yaml`) navigation trees using `--nav-file` (or `nav_file` in `.cookdocs.toml` / `COOK_DOCS_NAV_FILE`):

```bash
# Sync rendered recipes into zensical.toml
cook-docs -c ./cook -o ./docs --nav-file ./zensical.toml ./cook/cookies-and-bars/Date\ Brownies.cook

# Sync rendered recipes into mkdocs.yml
cook-docs -c ./cook -o ./docs --nav-file ./mkdocs.yml

# Preview planned nav changes without modifying the nav file or writing Markdown
cook-docs -c ./cook -o ./docs --nav-file ./zensical.toml --dry-run

# Sync and prune broken local Markdown entries from zensical.toml
cook-docs -c ./cook -o ./docs --nav-file ./zensical.toml --prune-nav

# Keep navigation synchronized automatically in watch mode
cook-docs watch -c ./cook -o ./docs --nav-file ./zensical.toml

# Standalone navigation operations (no recipe render pass required):
cook-docs -c ./cook -o ./docs --nav-file ./zensical.toml nav audit --strict --include-unbacked-docs --json
cook-docs -c ./cook --nav-file /tmp/zensical.toml nav audit --docs-dir ./docs --ignore-rule nav_missing --strict-only nav_duplicate --include-unbacked-docs --ignore-unbacked "notes/**" --json
cook-docs --nav-file ./zensical.toml --dry-run nav dedupe
cook-docs --nav-file ./zensical.toml nav prune --include-index --json
cook-docs -c ./cook -o ./docs --nav-file ./zensical.toml nav sync --prune --include-index
```

`cook-docs` locates the most specific matching category or subcategory list (matching existing leaf paths first, then section names, then parent categories), cleans up stale entries when recipes move across sections, optionally removes broken local links with `--prune-nav` (or standalone `nav prune`), deduplicates repeated entries (`nav dedupe`), leaves untouched sections in their existing order (so `--dry-run` matches apply output), sorts modified sections with diacritic-folding alphabetical collation, and preserves comments and unrelated configuration sections. `nav` subcommands resolve the effective documentation root in order: `--docs-dir <PATH>` > `-o` / `output_dir` > `docs_dir` in `nav_file` (relative to `nav_file.parent()`) > `docs` (relative to `nav_file.parent()`). `nav sync`, `nav audit`, and `doctor --only nav` skip `.cook` files without a rendered Markdown file in the effective docs root, preserve curated display titles when `rel_path` matches, and never replace an existing working `rel_path` on disk with a nonexistent derived path. During `nav prune` / `nav sync --prune`, broken non-index root entries are pruned normally while broken `index.md` landing-page entries are preserved by default and explicitly reported (`preserved_broken` in JSON); pass `--include-index` to prune broken `index.md` entries as well. Standalone `nav audit` supports `--ignore-rule`, `--strict-only` (`nav_broken`, `nav_duplicate`, `nav_missing`, `nav_unbacked`), and `--ignore-unbacked` globs (merged with `nav_ignore`; `README.md` is ignored by default).

## :stethoscope: Doctor Diagnostics

Validate configuration files, `recipe-search-root`, templates, emoji/weights files, and output directory permissions:

```bash
cook-docs doctor
# Alias:
cook-docs doc
# Machine-readable JSON output:
cook-docs doctor --json
```

Pass `--check-recipes` (with optional positional `.cook` files or directories) to run recipe-level validation checks, `--only <CATEGORIES>` to filter specific check categories (`syntax`, `images`, `metadata`, `emojis`, `ignored`, `references`, `nav`), `--strict` to exit non-zero on all warnings, `--strict-only <SELECTORS>` to fail only on warnings matching specific categories, rules, or nav sub-kinds, `--ignore-warnings` to drop warning checks, `--ignore-rule <RULES>` to suppress specific categories, rules, or nav sub-kinds, or `--include-unbacked-docs` to warn on Markdown files in `output_dir` absent from `nav_file`:

```bash
# Validate Cooklang syntax, companion images, required metadata, emoji mappings, ignored ingredients, and nav:
cook-docs -c ./cook --emoji-file ./includes/emoji.yaml --required-metadata source,serves --nav-file ./zensical.toml doctor --check-recipes
# Run only syntax and ignored-ingredient checks in strict CI mode:
cook-docs -c ./cook --ignored-ingredients-file ./cook/config/ignored_ingredients.yaml doctor --check-recipes --only syntax,ignored --strict
# Ignore legacy >> deprecation or unsupported metadata value warnings while keeping emoji warnings strict:
cook-docs -c ./cook --emoji-file ./includes/emoji.yaml doctor --only syntax,emojis --ignore-rule deprecated_metadata_syntax,unsupported_metadata_value --strict-only emojis --json
# Audit nav integrity (broken, duplicate, missing, unbacked), ignoring missing legacy entries while failing on duplicates:
cook-docs -c ./cook -o ./docs --nav-file ./zensical.toml doctor --only nav --ignore-rule nav_missing --strict-only nav_duplicate --include-unbacked-docs --json
# Disable image conversion/PNG optimization checks in doctor-only CI without installing cwebp/oxipng:
cook-docs -c ./cook --no-convert-images --no-optimize-png doctor --strict
```

Recipe and nav checks cover:

- **Cooklang syntax (`recipe_syntax`)**: strict parse errors (`[ERROR]`) and parser warnings (`[WARN]`) with structured `details` (`line`, distinct `rule` names such as `deprecated_metadata_syntax`, `unsupported_metadata_value`, `empty_quantity_unit`, `empty_quantity_value`, `invalid_single_word_name`, `invalid_timer_quantity`, `invalid_component_note`, `incompatible_units`, etc.)
- **Companion images (`recipe_images`)**: warns when no matching `.webp`, `.jpg`, `.jpeg`, `.png`, or `.heic` image (any letter case) exists alongside a recipe and no `http(s)` URL is provided in `image`, `images`, `picture`, or `pictures` metadata
- **Required metadata (`recipe_metadata`)**: errors when any key listed in `required_metadata` / `--required-metadata` is missing or empty (`details.missing_keys`)
- **Unmapped emojis (`recipe_emojis`)**: warns about ingredients or cookware missing from `emoji_file` / inline `emoji` (`details.unmapped_ingredients`, `details.unmapped_cookware`)
- **Ignored ingredients (`recipe_ignored`)**: warns when a `.cook` file tags an ingredient listed in `ignored_ingredients_file` or `ignored_ingredients` with `@` (`details.ignored_ingredients`)
- **Recipe references (`recipe_references`)**: errors when a file-based recipe reference (`@./path/to/recipe`, `@../path/to/recipe`) is missing or escapes `recipe_search_root` (`details.reference`)
- **Navigation integrity (`nav`)**: errors on broken local links and warns on duplicate, missing, or (with `--include-unbacked-docs`) unbacked Markdown files in `zensical.toml` / `mkdocs.yml` (`details.kind`, `details.rule`: `nav_broken`, `nav_duplicate`, `nav_missing`, `nav_unbacked`, `section`, `title`, `rel_path`)

Passing `--only` implies `--check-recipes`. Exits non-zero when errors are detected (or on warnings with `--strict` / matching `--strict-only`).

## :arrow_up: Self-Update

Check for or install the latest release from GitHub:

```bash
# Check only without installing
cook-docs self-update --check

# Update interactively (or skip prompt with -y/--yes)
cook-docs self-update --yes

# Pin a specific release tag/version
cook-docs self-update --version 0.9.3 --yes
```

Alias: `cook-docs update`.

## :shell: Completions & Man Page

```bash
# Generate shell completions (bash, zsh, fish, powershell, elvish)
cook-docs completions bash

# Generate UNIX roff man page
cook-docs man
```

## :file_folder: Ignoring Recipe Directories

`cook-docs` supports a `.cookdocsignore` file (`.gitignore` syntax) to exclude directories or specific `.cook` files from discovery. Parent directories listed in `.cookdocsignore` skip all recipes underneath them. Use `-i, --ignore-file` to specify an alternate ignore filename.

## :grey_question: Help

Use `--help` on the root command or any subcommand:

```bash
cook-docs --help
cook-docs watch --help
```

## :robot: Task

[go-task][1] automates development workflows (`test`, `fmt`, `lint`, `lint:md`, `coverage`, `completions`, `man`, `serve`, `release`).

Run `task` to list all available tasks:

```bash
task
```

## :material-git: pre-commit

[pre-commit][2] may also be used on this project:

```bash
pre-commit install
pre-commit install-hooks
```

[1]: https://taskfile.dev/#/
[2]: https://pre-commit.com/
[3]: ./about.md#mode-of-operation
