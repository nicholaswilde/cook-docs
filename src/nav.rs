use serde::Serialize;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::types::Recipe;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NavEntry {
    pub title: String,
    pub rel_path: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum NavActionKind {
    Added,
    Updated,
    Deduplicated,
    Removed,
}

impl NavActionKind {
    pub fn verb(self) -> &'static str {
        match self {
            NavActionKind::Added => "add",
            NavActionKind::Updated => "update",
            NavActionKind::Deduplicated => "dedupe",
            NavActionKind::Removed => "remove",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NavEntryLocation {
    pub section: String,
    pub title: String,
    pub rel_path: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct NavAuditReport {
    pub sections_count: usize,
    pub total_entries: usize,
    pub broken_entries: Vec<NavEntryLocation>,
    pub duplicate_entries: Vec<NavEntryLocation>,
    pub missing_entries: Vec<NavEntry>,
    pub unbacked_docs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NavChange {
    pub section: String,
    pub title: String,
    pub rel_path: String,
    pub kind: NavActionKind,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct NavSyncReport {
    pub changes: Vec<NavChange>,
    pub unmatched: Vec<NavEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub preserved_broken: Vec<NavEntryLocation>,
    pub modified: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NavFormat {
    Toml,
    Yaml,
}

fn detect_nav_format(path: &Path) -> Result<NavFormat, String> {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("toml") => Ok(NavFormat::Toml),
        Some("yml") | Some("yaml") => Ok(NavFormat::Yaml),
        _ => Err(format!(
            "Unsupported nav file extension for '{}': expected .toml, .yml, or .yaml",
            path.display()
        )),
    }
}

/// Validate a Zensical (`zensical.toml`) or MkDocs (`mkdocs.yml`) nav file.
/// Returns the number of discovered nav sections/lists on success.
pub fn validate_nav_file(nav_file: &Path) -> Result<usize, String> {
    let format = detect_nav_format(nav_file)?;
    let content = fs::read_to_string(nav_file)
        .map_err(|e| format!("Could not read nav file '{}': {}", nav_file.display(), e))?;
    match format {
        NavFormat::Toml => {
            let doc: toml_edit::DocumentMut = content.parse().map_err(|e| {
                format!(
                    "Failed to parse TOML nav file '{}': {}",
                    nav_file.display(),
                    e
                )
            })?;
            let (sections, has_nav) = collect_toml_sections(&doc);
            if !has_nav {
                return Err(format!(
                    "Nav file '{}' does not define [project].nav or nav",
                    nav_file.display()
                ));
            }
            Ok(sections.len())
        }
        NavFormat::Yaml => {
            let parsed = parse_yaml_nav_doc(&content)
                .map_err(|e| format!("Invalid YAML nav file '{}': {}", nav_file.display(), e))?;
            let mut sections = Vec::new();
            collect_yaml_sections(&parsed.items, &mut Vec::new(), &mut sections);
            Ok(sections.len())
        }
    }
}

fn is_external_url(rel_path: &str) -> bool {
    let lc = rel_path.trim().to_ascii_lowercase();
    lc.starts_with("http://") || lc.starts_with("https://")
}

fn docs_root_override(output_dir: &str) -> Option<&Path> {
    let trimmed = output_dir.trim();
    (!trimmed.is_empty()).then(|| Path::new(trimmed))
}

/// Resolve the documentation root directory relative to `nav_file` and optional `docs_dir` hint.
pub fn resolve_nav_docs_root(nav_file: &Path, docs_dir_hint: Option<&str>) -> PathBuf {
    let nav_dir = nav_file
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let docs_dir_name = docs_dir_hint
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("docs");
    if Path::new(docs_dir_name).is_absolute() {
        PathBuf::from(docs_dir_name)
    } else {
        nav_dir.join(docs_dir_name)
    }
}

/// Resolve the documentation root directory, honoring an explicit `output_dir` override when present.
pub fn resolve_nav_docs_root_with_override(
    nav_file: &Path,
    docs_dir_hint: Option<&str>,
    docs_root_override: Option<&Path>,
) -> PathBuf {
    match docs_root_override {
        Some(root) => root.to_path_buf(),
        None => resolve_nav_docs_root(nav_file, docs_dir_hint),
    }
}

/// Derive deduplicated expected nav entries from discovered `.cook` recipe paths
/// whose rendered Markdown file exists in the effective documentation root.
pub fn expected_nav_entries(
    recipes: &[PathBuf],
    config: &crate::types::Config,
    nav_file: &Path,
) -> Vec<NavEntry> {
    let docs_dir_hint = read_nav_docs_dir(nav_file);
    let docs_root = resolve_nav_docs_root_with_override(
        nav_file,
        docs_dir_hint.as_deref(),
        docs_root_override(&config.output_dir),
    );
    let mut seen_paths = HashSet::new();
    let mut entries = Vec::with_capacity(recipes.len());
    for p in recipes {
        let p_str = p.to_string_lossy();
        let title = crate::cook::get_recipe_name(&p_str);
        let out_path = crate::cook::get_new_recipe_path(&p_str, &title, config);
        let entry = derive_nav_entry_from_paths(
            &title,
            Path::new(&out_path),
            &config.output_dir,
            &config.recipe_search_root,
            nav_file,
            docs_dir_hint.as_deref(),
        );
        if !entry.title.is_empty()
            && !entry.rel_path.is_empty()
            && docs_root.join(&entry.rel_path).exists()
            && seen_paths.insert(entry.rel_path.to_ascii_lowercase())
        {
            entries.push(entry);
        }
    }
    entries
}

/// Sync rendered recipes into a Zensical (`zensical.toml`) or MkDocs (`mkdocs.yml`) nav file.
/// Respects `dry_run` by computing planned changes without writing to disk.
pub fn sync_nav_file(
    nav_file: &Path,
    recipes: &[Recipe],
    dry_run: bool,
) -> Result<NavSyncReport, String> {
    sync_nav_file_with_options(nav_file, recipes, dry_run, false)
}

/// Sync rendered recipes into a nav file with cross-section move cleanup and optional broken-entry pruning.
pub fn sync_nav_file_with_options(
    nav_file: &Path,
    recipes: &[Recipe],
    dry_run: bool,
    prune_nav: bool,
) -> Result<NavSyncReport, String> {
    let override_root = recipes
        .first()
        .and_then(|r| docs_root_override(&r.config.output_dir));
    sync_nav_file_with_docs_root(nav_file, recipes, dry_run, prune_nav, override_root)
}

/// Sync rendered recipes into a nav file using an optional explicit documentation root override.
pub fn sync_nav_file_with_docs_root(
    nav_file: &Path,
    recipes: &[Recipe],
    dry_run: bool,
    prune_nav: bool,
    docs_root_override: Option<&Path>,
) -> Result<NavSyncReport, String> {
    if recipes.is_empty() && !prune_nav {
        return Ok(NavSyncReport::default());
    }
    let docs_dir_hint = read_nav_docs_dir(nav_file);
    let mut seen_paths = HashSet::new();
    let mut entries = Vec::with_capacity(recipes.len());
    for recipe in recipes {
        let entry = derive_nav_entry(recipe, nav_file, docs_dir_hint.as_deref());
        if !entry.title.is_empty()
            && !entry.rel_path.is_empty()
            && seen_paths.insert(entry.rel_path.clone())
        {
            entries.push(entry);
        }
    }
    sync_nav_entries_with_docs_root(nav_file, &entries, dry_run, prune_nav, docs_root_override)
}

/// Sync pre-derived `NavEntry` items into a nav file with optional broken-entry pruning.
pub fn sync_nav_entries(
    nav_file: &Path,
    entries: &[NavEntry],
    dry_run: bool,
    prune_nav: bool,
) -> Result<NavSyncReport, String> {
    sync_nav_entries_with_docs_root(nav_file, entries, dry_run, prune_nav, None)
}

/// Sync pre-derived `NavEntry` items into a nav file using an optional explicit documentation root override.
pub fn sync_nav_entries_with_docs_root(
    nav_file: &Path,
    entries: &[NavEntry],
    dry_run: bool,
    prune_nav: bool,
    docs_root_override: Option<&Path>,
) -> Result<NavSyncReport, String> {
    sync_nav_entries_with_options(
        nav_file,
        entries,
        dry_run,
        prune_nav,
        false,
        docs_root_override,
    )
}

/// Sync pre-derived `NavEntry` items into a nav file with full prune and docs-root options.
pub fn sync_nav_entries_with_options(
    nav_file: &Path,
    entries: &[NavEntry],
    dry_run: bool,
    prune_nav: bool,
    prune_index: bool,
    docs_root_override: Option<&Path>,
) -> Result<NavSyncReport, String> {
    if entries.is_empty() && !prune_nav {
        return Ok(NavSyncReport::default());
    }

    let format = detect_nav_format(nav_file)?;
    let content = fs::read_to_string(nav_file)
        .map_err(|e| format!("Could not read nav file '{}': {}", nav_file.display(), e))?;

    let docs_dir_hint = match format {
        NavFormat::Toml => extract_toml_docs_dir(&content),
        NavFormat::Yaml => extract_yaml_docs_dir(&content),
    };
    let docs_root =
        resolve_nav_docs_root_with_override(nav_file, docs_dir_hint.as_deref(), docs_root_override);

    let (updated, report) = match format {
        NavFormat::Toml => sync_toml_nav_str_with_prune_options(
            &content,
            entries,
            Some(&docs_root),
            prune_nav,
            prune_index,
        )?,
        NavFormat::Yaml => sync_yaml_nav_str_with_prune_options(
            &content,
            entries,
            Some(&docs_root),
            prune_nav,
            prune_index,
        )?,
    };

    if !dry_run && report.modified {
        fs::write(nav_file, updated)
            .map_err(|e| format!("Could not write nav file '{}': {}", nav_file.display(), e))?;
    }

    Ok(report)
}

/// Remove broken local Markdown links from a nav file without requiring a recipe render pass.
pub fn prune_nav_file(nav_file: &Path, dry_run: bool) -> Result<NavSyncReport, String> {
    prune_nav_file_with_docs_root(nav_file, dry_run, None)
}

/// Remove broken local Markdown links from a nav file using an optional explicit documentation root override.
pub fn prune_nav_file_with_docs_root(
    nav_file: &Path,
    dry_run: bool,
    docs_root_override: Option<&Path>,
) -> Result<NavSyncReport, String> {
    prune_nav_file_with_options(nav_file, dry_run, false, docs_root_override)
}

/// Remove broken local Markdown links from a nav file with optional `index.md` pruning and docs-root override.
pub fn prune_nav_file_with_options(
    nav_file: &Path,
    dry_run: bool,
    prune_index: bool,
    docs_root_override: Option<&Path>,
) -> Result<NavSyncReport, String> {
    sync_nav_entries_with_options(
        nav_file,
        &[],
        dry_run,
        true,
        prune_index,
        docs_root_override,
    )
}

/// Remove duplicate nav entries (duplicate paths across all sections or duplicate titles within a section).
pub fn dedupe_nav_file(nav_file: &Path, dry_run: bool) -> Result<NavSyncReport, String> {
    let format = detect_nav_format(nav_file)?;
    let content = fs::read_to_string(nav_file)
        .map_err(|e| format!("Could not read nav file '{}': {}", nav_file.display(), e))?;

    let (updated, report) = match format {
        NavFormat::Toml => dedupe_toml_nav_str(&content)?,
        NavFormat::Yaml => dedupe_yaml_nav_str(&content)?,
    };

    if !dry_run && report.modified {
        fs::write(nav_file, updated)
            .map_err(|e| format!("Could not write nav file '{}': {}", nav_file.display(), e))?;
    }

    Ok(report)
}

/// Derive a nav entry from explicit output path, search root, and output dir (used by `doctor --only nav`).
pub fn derive_nav_entry_from_paths(
    title: &str,
    output_path: &Path,
    output_dir: &str,
    recipe_search_root: &str,
    nav_file: &Path,
    docs_dir_hint: Option<&str>,
) -> NavEntry {
    let out_resolved = resolve_path_best_effort(output_path);
    let docs_root = resolve_nav_docs_root_with_override(
        nav_file,
        docs_dir_hint,
        docs_root_override(output_dir),
    );

    let rel_from_docs = strip_resolved_prefix(&out_resolved, &docs_root);
    let rel_from_output = if !output_dir.trim().is_empty() {
        strip_resolved_prefix(&out_resolved, Path::new(output_dir))
    } else {
        None
    };
    let rel_from_search = strip_resolved_prefix(
        &out_resolved,
        &crate::resolve_search_root(recipe_search_root),
    );

    let rel_path = rel_from_docs
        .or(rel_from_output)
        .or(rel_from_search)
        .unwrap_or_default();

    NavEntry {
        title: title.trim().to_string(),
        rel_path: normalize_rel_path(&rel_path),
    }
}

/// Read a nav file's configured `docs_dir` hint (TOML or YAML), if any.
pub fn read_nav_docs_dir(nav_file: &Path) -> Option<String> {
    let format = detect_nav_format(nav_file).ok()?;
    let content = fs::read_to_string(nav_file).ok()?;
    match format {
        NavFormat::Toml => extract_toml_docs_dir(&content),
        NavFormat::Yaml => extract_yaml_docs_dir(&content),
    }
}

/// Audit a nav file for broken local links, duplicate paths, and missing expected entries.
pub fn audit_nav_file(
    nav_file: &Path,
    expected_entries: &[NavEntry],
) -> Result<NavAuditReport, String> {
    audit_nav_file_with_options(nav_file, expected_entries, None)
}

/// Audit a nav file with optional scanning of `unbacked_scan_dir` for Markdown files absent from nav.
pub fn audit_nav_file_with_options(
    nav_file: &Path,
    expected_entries: &[NavEntry],
    unbacked_scan_dir: Option<&Path>,
) -> Result<NavAuditReport, String> {
    audit_nav_file_with_ignore(nav_file, expected_entries, unbacked_scan_dir, &[])
}

/// Audit a nav file with optional unbacked-doc scanning and glob ignore patterns.
pub fn audit_nav_file_with_ignore(
    nav_file: &Path,
    expected_entries: &[NavEntry],
    unbacked_scan_dir: Option<&Path>,
    ignore_globs: &[String],
) -> Result<NavAuditReport, String> {
    audit_nav_file_with_root(
        nav_file,
        expected_entries,
        None,
        unbacked_scan_dir,
        ignore_globs,
    )
}

/// Audit a nav file with an optional explicit documentation root override, unbacked-doc scanning,
/// and glob ignore patterns.
pub fn audit_nav_file_with_root(
    nav_file: &Path,
    expected_entries: &[NavEntry],
    docs_root_override: Option<&Path>,
    unbacked_scan_dir: Option<&Path>,
    ignore_globs: &[String],
) -> Result<NavAuditReport, String> {
    let format = detect_nav_format(nav_file)?;
    let content = fs::read_to_string(nav_file)
        .map_err(|e| format!("Could not read nav file '{}': {}", nav_file.display(), e))?;
    let docs_dir_hint = match format {
        NavFormat::Toml => extract_toml_docs_dir(&content),
        NavFormat::Yaml => extract_yaml_docs_dir(&content),
    };
    let docs_root =
        resolve_nav_docs_root_with_override(nav_file, docs_dir_hint.as_deref(), docs_root_override);

    let (sections_count, leaves) = match format {
        NavFormat::Toml => {
            let doc: toml_edit::DocumentMut = content.parse().map_err(|e| {
                format!(
                    "Failed to parse TOML nav file '{}': {}",
                    nav_file.display(),
                    e
                )
            })?;
            let (sections, has_nav) = collect_toml_sections(&doc);
            if !has_nav {
                return Err(format!(
                    "Nav file '{}' does not define [project].nav or nav",
                    nav_file.display()
                ));
            }
            let mut leaves = Vec::new();
            for sec in &sections {
                let sec_name = format_section_display(&sec.meta.display_path);
                match sec.root {
                    TomlNavRoot::ProjectArrayOfTablesRoot | TomlNavRoot::TopArrayOfTablesRoot => {
                        let aot = if matches!(sec.root, TomlNavRoot::ProjectArrayOfTablesRoot) {
                            doc.get("project")
                                .and_then(|p| p.as_table_like())
                                .and_then(|p| p.get("nav"))
                                .and_then(|n| n.as_array_of_tables())
                        } else {
                            doc.get("nav").and_then(|n| n.as_array_of_tables())
                        };
                        if let Some(aot) = aot {
                            for table in aot.iter() {
                                if table.len() == 1
                                    && let Some((k, item)) = table.iter().next()
                                    && let Some(p) = item.as_str()
                                {
                                    leaves.push(NavEntryLocation {
                                        section: "(root)".to_string(),
                                        title: k.to_string(),
                                        rel_path: normalize_rel_path(p),
                                    });
                                }
                            }
                        }
                    }
                    _ => {
                        let mut doc_clone = doc.clone();
                        if let Some(arr) = resolve_toml_array_mut(&mut doc_clone, sec) {
                            for val in arr.iter() {
                                if let Some((title, rel_path)) = extract_toml_leaf(val) {
                                    leaves.push(NavEntryLocation {
                                        section: sec_name.clone(),
                                        title,
                                        rel_path,
                                    });
                                }
                            }
                        }
                    }
                }
            }
            (sections.len(), leaves)
        }
        NavFormat::Yaml => {
            let parsed = parse_yaml_nav_doc(&content)
                .map_err(|e| format!("Invalid YAML nav file '{}': {}", nav_file.display(), e))?;
            let mut sections = Vec::new();
            collect_yaml_sections(&parsed.items, &mut Vec::new(), &mut sections);
            let mut leaves = Vec::new();
            collect_yaml_leaf_locations(&parsed.items, &mut Vec::new(), &mut leaves);
            (sections.len(), leaves)
        }
    };

    let mut seen_paths: HashSet<String> = HashSet::new();
    let mut broken_entries = Vec::new();
    let mut duplicate_entries = Vec::new();
    for leaf in &leaves {
        if is_external_url(&leaf.rel_path) {
            continue;
        }
        let lc = leaf.rel_path.to_ascii_lowercase();
        if !seen_paths.insert(lc) {
            duplicate_entries.push(leaf.clone());
        }
        if !docs_root.join(&leaf.rel_path).exists() {
            broken_entries.push(leaf.clone());
        }
    }

    let mut missing_entries = Vec::new();
    let mut expected_paths_lc = HashSet::new();
    for expected in expected_entries {
        let lc = normalize_rel_path(&expected.rel_path).to_ascii_lowercase();
        if !lc.is_empty() {
            expected_paths_lc.insert(lc.clone());
            if !seen_paths.contains(&lc) {
                missing_entries.push(expected.clone());
            }
        }
    }

    let mut unbacked_docs = Vec::new();
    if let Some(scan_dir) = unbacked_scan_dir
        && scan_dir.is_dir()
    {
        let ignore_matcher = if ignore_globs.iter().any(|g| !g.trim().is_empty()) {
            let mut builder = ignore::gitignore::GitignoreBuilder::new("");
            builder
                .case_insensitive(true)
                .map_err(|e| format!("Failed to configure nav ignore matcher: {e}"))?;
            for raw_glob in ignore_globs {
                let pat = raw_glob.trim();
                if pat.is_empty() {
                    continue;
                }
                builder
                    .add_line(None, pat)
                    .map_err(|e| format!("Invalid nav_ignore glob '{}': {}", pat, e))?;
            }
            Some(
                builder
                    .build()
                    .map_err(|e| format!("Invalid nav_ignore patterns: {e}"))?,
            )
        } else {
            None
        };
        let scan_resolved = resolve_path_best_effort(scan_dir);
        for entry in walkdir::WalkDir::new(scan_dir)
            .follow_links(false)
            .into_iter()
            .filter_entry(|e| {
                if e.depth() == 0 {
                    return true;
                }
                !e.file_name()
                    .to_str()
                    .is_some_and(|name| name.starts_with('.'))
            })
            .filter_map(Result::ok)
        {
            if !entry.file_type().is_file() {
                continue;
            }
            let is_md = entry
                .path()
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("md"));
            if !is_md {
                continue;
            }
            let resolved = resolve_path_best_effort(entry.path());
            let Some(rel_raw) = strip_resolved_prefix(&resolved, &docs_root)
                .or_else(|| strip_resolved_prefix(&resolved, &scan_resolved))
            else {
                continue;
            };
            let rel_norm = normalize_rel_path(&rel_raw);
            let rel_lc = rel_norm.to_ascii_lowercase();
            let ignored = is_default_ignored_unbacked(&rel_norm)
                || ignore_matcher.as_ref().is_some_and(|m| {
                    m.matched_path_or_any_parents(Path::new(&rel_norm), false)
                        .is_ignore()
                });
            if !rel_lc.is_empty()
                && !ignored
                && !seen_paths.contains(&rel_lc)
                && !expected_paths_lc.contains(&rel_lc)
            {
                unbacked_docs.push(rel_norm);
            }
        }
        unbacked_docs.sort();
        unbacked_docs.dedup();
    }

    Ok(NavAuditReport {
        sections_count,
        total_entries: leaves.len(),
        broken_entries,
        duplicate_entries,
        missing_entries,
        unbacked_docs,
    })
}

/// Derive a nav entry `(Recipe Name, rel/path.md)` for a rendered recipe relative to `nav_file`.
pub fn derive_nav_entry(recipe: &Recipe, nav_file: &Path, docs_dir_hint: Option<&str>) -> NavEntry {
    let title = recipe.info.recipe_name.trim().to_string();
    let out_resolved = resolve_path_best_effort(Path::new(&recipe.info.new_recipe_file_path));

    let docs_root = resolve_nav_docs_root_with_override(
        nav_file,
        docs_dir_hint,
        docs_root_override(&recipe.config.output_dir),
    );

    let rel_from_docs = strip_resolved_prefix(&out_resolved, &docs_root);
    let rel_from_output = if !recipe.config.output_dir.trim().is_empty() {
        strip_resolved_prefix(&out_resolved, Path::new(&recipe.config.output_dir))
    } else {
        None
    };
    let rel_from_search = strip_resolved_prefix(
        &out_resolved,
        &crate::resolve_search_root(&recipe.config.recipe_search_root),
    );

    let rel_path = rel_from_docs
        .or(rel_from_output)
        .or(rel_from_search)
        .unwrap_or_else(|| {
            let slug = if !recipe.info.recipe_slug.is_empty() {
                recipe.info.recipe_slug.clone()
            } else {
                crate::cook::slugify_filename(&recipe.info.recipe_name)
            };
            if recipe.info.categories.is_empty() {
                format!("{slug}.md")
            } else {
                format!("{}/{slug}.md", recipe.info.categories.join("/"))
            }
        });

    NavEntry {
        title,
        rel_path: normalize_rel_path(&rel_path),
    }
}

fn strip_resolved_prefix(target: &Path, base: &Path) -> Option<String> {
    let base_resolved = resolve_path_best_effort(base);
    let rel = target.strip_prefix(&base_resolved).ok()?;
    let posix = path_to_posix(rel);
    (!posix.is_empty()).then_some(posix)
}

/// Resolve a path against CWD and canonicalize its longest existing ancestor
/// so comparisons work identically on existing files, non-existent `--dry-run` outputs,
/// and symlinked temp dirs (e.g. macOS `/var` -> `/private/var`).
fn resolve_path_best_effort(path: &Path) -> PathBuf {
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(path)
    };
    let normalized = normalize_lexical(&abs);

    // Canonicalize the longest existing prefix so symlinks match.
    let mut existing = normalized.as_path();
    let mut suffix_parts = Vec::new();
    while !existing.exists() {
        if let Some(name) = existing.file_name() {
            suffix_parts.push(name.to_os_string());
        } else {
            break;
        }
        match existing.parent() {
            Some(parent) => existing = parent,
            None => break,
        }
    }

    let mut base = existing
        .canonicalize()
        .unwrap_or_else(|_| existing.to_path_buf());
    for part in suffix_parts.into_iter().rev() {
        base.push(part);
    }
    normalize_lexical(&base)
}

fn normalize_lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn path_to_posix(path: &Path) -> String {
    let parts: Vec<String> = path
        .components()
        .filter_map(|c| match c {
            Component::Normal(s) => Some(s.to_string_lossy().to_string()),
            _ => None,
        })
        .collect();
    parts.join("/")
}

fn normalize_rel_path(raw: &str) -> String {
    let replaced = raw.trim().replace('\\', "/");
    let mut s = replaced.as_str();
    while let Some(stripped) = s.strip_prefix("./") {
        s = stripped;
    }
    s.trim_start_matches('/').to_string()
}

fn parent_dir(rel_path: &str) -> &str {
    match rel_path.rfind('/') {
        Some(idx) => &rel_path[..idx],
        None => "",
    }
}

fn format_section_display(display_path: &[String]) -> String {
    if display_path.is_empty() {
        "(root)".to_string()
    } else {
        display_path.join(" > ")
    }
}

fn is_index_page(rel_path: &str) -> bool {
    let norm = normalize_rel_path(rel_path).to_ascii_lowercase();
    norm == "index.md" || norm.ends_with("/index.md")
}

fn is_default_ignored_unbacked(rel_path: &str) -> bool {
    let norm = normalize_rel_path(rel_path).to_ascii_lowercase();
    norm == "readme.md" || norm.ends_with("/readme.md")
}

fn nav_rule_matches_selector(rule: &str, kind: &str, selector: &str) -> bool {
    let sel = selector.trim().to_ascii_lowercase();
    !sel.is_empty()
        && (sel == "nav"
            || sel == "nav_file"
            || rule.eq_ignore_ascii_case(&sel)
            || kind.eq_ignore_ascii_case(&sel))
}

/// Produce slug variants for a nav section segment (e.g. "Cookies & Bars" -> ["cookies-and-bars", "cookies-bars"]).
fn segment_slugs(segment: &str) -> Vec<String> {
    let slug_with_and = slugify_segment(&segment.replace('&', " and "));
    let slug_without_and = slugify_segment(segment);
    if slug_with_and == slug_without_and {
        vec![slug_with_and]
    } else {
        vec![slug_with_and, slug_without_and]
    }
}

fn slugify_segment(raw: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in raw.chars() {
        if ch.is_alphanumeric() {
            for lc in ch.to_lowercase() {
                out.push(lc);
            }
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out
}

fn section_path_matches_dir(display_path: &[String], target_dir: &str) -> bool {
    if display_path.is_empty() || target_dir.is_empty() {
        return false;
    }
    let dir_parts: Vec<&str> = target_dir.split('/').collect();
    if display_path.len() != dir_parts.len() {
        return false;
    }
    display_path
        .iter()
        .zip(dir_parts.iter())
        .all(|(seg, dir_part)| {
            let dir_lc = dir_part.to_ascii_lowercase();
            segment_slugs(seg)
                .into_iter()
                .any(|candidate| candidate == dir_lc)
        })
}

#[derive(Debug, Clone)]
struct SectionMeta {
    display_path: Vec<String>,
    leaf_paths: Vec<String>,
}

/// Find the best matching nav section index for `entry` using:
/// 0. Exact existing `rel_path` in any section (idempotent / respects manual placement)
/// 1. Root-level recipe (`dir == ""`) -> root nav list
/// 2. Exact `dir` match against direct leaves in a section
/// 3. Exact `dir` match against section title slug path (handles empty sections)
/// 4. Ancestor directory walk (longest to shortest) against direct leaves or section slugs
fn find_target_section(sections: &[SectionMeta], entry: &NavEntry) -> Option<usize> {
    let rel_path = normalize_rel_path(&entry.rel_path);
    let rel_lc = rel_path.to_ascii_lowercase();
    let dir = parent_dir(&rel_path);
    let dir_lc = dir.to_ascii_lowercase();

    // Step 0: Existing entry with exact same rel_path (prefer deepest section if duplicated)
    let mut existing_best: Option<(usize, usize)> = None;
    for (idx, sec) in sections.iter().enumerate() {
        if sec
            .leaf_paths
            .iter()
            .any(|p| p == &rel_path || p.to_ascii_lowercase() == rel_lc)
        {
            let depth = sec.display_path.len();
            if existing_best.is_none_or(|(_, best_depth)| depth > best_depth) {
                existing_best = Some((idx, depth));
            }
        }
    }
    if let Some((idx, _)) = existing_best {
        return Some(idx);
    }

    // Step 1: Root-level recipe (no subdirectory)
    if dir.is_empty() {
        return sections.iter().position(|s| s.display_path.is_empty());
    }

    // Step 2: Exact directory match on direct leaves (prefer deepest section, then most matches)
    let mut exact_leaf_best: Option<(usize, usize, usize)> = None;
    for (idx, sec) in sections.iter().enumerate() {
        if sec.display_path.is_empty() {
            continue;
        }
        let matches = sec
            .leaf_paths
            .iter()
            .filter(|p| parent_dir(p).to_ascii_lowercase() == dir_lc)
            .count();
        if matches > 0 {
            let depth = sec.display_path.len();
            if exact_leaf_best
                .is_none_or(|(_, best_depth, best_cnt)| (depth, matches) > (best_depth, best_cnt))
            {
                exact_leaf_best = Some((idx, depth, matches));
            }
        }
    }
    if let Some((idx, _, _)) = exact_leaf_best {
        return Some(idx);
    }

    // Step 3: Exact directory match against section title slug path
    if let Some(idx) = sections
        .iter()
        .position(|s| section_path_matches_dir(&s.display_path, &dir_lc))
    {
        return Some(idx);
    }

    // Step 4: Ancestor walk from longest to shortest
    let mut ancestor = dir;
    loop {
        let ancestor_lc = ancestor.to_ascii_lowercase();
        let ancestor_prefix = format!("{ancestor_lc}/");
        let ancestor_depth = ancestor.split('/').count();

        // 4a: Direct leaves in `ancestor` OR section at depth <= ancestor_depth with leaves under `ancestor/`
        let mut ancestor_leaf_best: Option<(usize, usize, usize)> = None;
        for (idx, sec) in sections.iter().enumerate() {
            if sec.display_path.is_empty() {
                continue;
            }
            let direct_matches = sec
                .leaf_paths
                .iter()
                .filter(|p| parent_dir(p).to_ascii_lowercase() == ancestor_lc)
                .count();
            let prefix_matches = if sec.display_path.len() <= ancestor_depth {
                sec.leaf_paths
                    .iter()
                    .filter(|p| p.to_ascii_lowercase().starts_with(&ancestor_prefix))
                    .count()
            } else {
                0
            };
            let score = direct_matches * 10 + prefix_matches;
            if score > 0 {
                let depth = sec.display_path.len();
                if ancestor_leaf_best.is_none_or(|(_, best_depth, best_score)| {
                    (depth, score) > (best_depth, best_score)
                }) {
                    ancestor_leaf_best = Some((idx, depth, score));
                }
            }
        }
        if let Some((idx, _, _)) = ancestor_leaf_best {
            return Some(idx);
        }

        // 4b: Section slug path matches `ancestor`
        if let Some(idx) = sections
            .iter()
            .position(|s| section_path_matches_dir(&s.display_path, &ancestor_lc))
        {
            return Some(idx);
        }

        match ancestor.rfind('/') {
            Some(pos) => ancestor = &ancestor[..pos],
            None => break,
        }
    }

    None
}

// =============================================================================
// TOML (`zensical.toml`) implementation using `toml_edit`
// =============================================================================

#[derive(Debug, Clone)]
enum TomlNavRoot {
    ProjectArrayOfTables {
        table_idx: usize,
        key: String,
    },
    ProjectInlineArray,
    TopArrayOfTables {
        table_idx: usize,
        key: String,
    },
    TopInlineArray,
    /// Root `[[project.nav]]` or `[[nav]]` array-of-tables container itself (for root-level recipes)
    ProjectArrayOfTablesRoot,
    TopArrayOfTablesRoot,
}

#[derive(Debug, Clone)]
struct TomlSection {
    meta: SectionMeta,
    root: TomlNavRoot,
    nested_keys: Vec<String>,
}

fn extract_toml_docs_dir(content: &str) -> Option<String> {
    let doc: toml_edit::DocumentMut = content.parse().ok()?;
    doc.get("project")
        .and_then(|p| p.get("docs_dir"))
        .and_then(|v| v.as_str())
        .or_else(|| doc.get("docs_dir").and_then(|v| v.as_str()))
        .map(ToString::to_string)
}

fn collect_toml_sections(doc: &toml_edit::DocumentMut) -> (Vec<TomlSection>, bool) {
    let mut sections = Vec::new();

    if let Some(project) = doc.get("project").and_then(|item| item.as_table_like())
        && let Some(nav_item) = project.get("nav")
    {
        collect_toml_nav_item(nav_item, true, &mut sections);
        return (sections, true);
    }

    if let Some(nav_item) = doc.get("nav") {
        collect_toml_nav_item(nav_item, false, &mut sections);
        return (sections, true);
    }

    (sections, false)
}

fn collect_toml_nav_item(
    nav_item: &toml_edit::Item,
    under_project: bool,
    sections: &mut Vec<TomlSection>,
) {
    match nav_item {
        toml_edit::Item::ArrayOfTables(aot) => {
            let mut root_leaf_paths = Vec::new();
            for (table_idx, table) in aot.iter().enumerate() {
                for (key, item) in table.iter() {
                    if let Some(path) = item.as_str() {
                        root_leaf_paths.push(normalize_rel_path(path));
                    } else if let Some(arr) = item.as_array() {
                        let root = if under_project {
                            TomlNavRoot::ProjectArrayOfTables {
                                table_idx,
                                key: key.to_string(),
                            }
                        } else {
                            TomlNavRoot::TopArrayOfTables {
                                table_idx,
                                key: key.to_string(),
                            }
                        };
                        collect_toml_array_sections(arr, &root, &[key.to_string()], &[], sections);
                    }
                }
            }
            sections.push(TomlSection {
                meta: SectionMeta {
                    display_path: Vec::new(),
                    leaf_paths: root_leaf_paths,
                },
                root: if under_project {
                    TomlNavRoot::ProjectArrayOfTablesRoot
                } else {
                    TomlNavRoot::TopArrayOfTablesRoot
                },
                nested_keys: Vec::new(),
            });
        }
        toml_edit::Item::Value(toml_edit::Value::Array(arr)) => {
            let root = if under_project {
                TomlNavRoot::ProjectInlineArray
            } else {
                TomlNavRoot::TopInlineArray
            };
            collect_toml_array_sections(arr, &root, &[], &[], sections);
        }
        _ => {}
    }
}

fn collect_toml_array_sections(
    arr: &toml_edit::Array,
    root: &TomlNavRoot,
    display_path: &[String],
    nested_keys: &[String],
    sections: &mut Vec<TomlSection>,
) {
    let mut direct_leaves = Vec::new();
    let mut sub_arrays: Vec<(String, &toml_edit::Array)> = Vec::new();

    for val in arr.iter() {
        match val {
            toml_edit::Value::String(s) => {
                direct_leaves.push(normalize_rel_path(s.value()));
            }
            toml_edit::Value::InlineTable(tbl) if tbl.len() == 1 => {
                if let Some((k, v)) = tbl.iter().next() {
                    match v {
                        toml_edit::Value::String(s) => {
                            direct_leaves.push(normalize_rel_path(s.value()));
                        }
                        toml_edit::Value::Array(sub) => {
                            sub_arrays.push((k.to_string(), sub));
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

    sections.push(TomlSection {
        meta: SectionMeta {
            display_path: display_path.to_vec(),
            leaf_paths: direct_leaves,
        },
        root: root.clone(),
        nested_keys: nested_keys.to_vec(),
    });

    for (sub_key, sub_arr) in sub_arrays {
        let mut next_display = display_path.to_vec();
        next_display.push(sub_key.clone());
        let mut next_nested = nested_keys.to_vec();
        next_nested.push(sub_key);
        collect_toml_array_sections(sub_arr, root, &next_display, &next_nested, sections);
    }
}

fn resolve_toml_array_mut<'a>(
    doc: &'a mut toml_edit::DocumentMut,
    sec: &TomlSection,
) -> Option<&'a mut toml_edit::Array> {
    let mut arr = match &sec.root {
        TomlNavRoot::ProjectArrayOfTables { table_idx, key } => doc
            .get_mut("project")?
            .as_table_like_mut()?
            .get_mut("nav")?
            .as_array_of_tables_mut()?
            .get_mut(*table_idx)?
            .get_mut(key)?
            .as_array_mut()?,
        TomlNavRoot::TopArrayOfTables { table_idx, key } => doc
            .get_mut("nav")?
            .as_array_of_tables_mut()?
            .get_mut(*table_idx)?
            .get_mut(key)?
            .as_array_mut()?,
        TomlNavRoot::ProjectInlineArray => doc
            .get_mut("project")?
            .as_table_like_mut()?
            .get_mut("nav")?
            .as_array_mut()?,
        TomlNavRoot::TopInlineArray => doc.get_mut("nav")?.as_array_mut()?,
        TomlNavRoot::ProjectArrayOfTablesRoot | TomlNavRoot::TopArrayOfTablesRoot => {
            return None;
        }
    };

    for key in &sec.nested_keys {
        let mut next_arr = None;
        for val in arr.iter_mut() {
            if let toml_edit::Value::InlineTable(tbl) = val
                && tbl.len() == 1
                && tbl.contains_key(key)
                && let Some(sub) = tbl.get_mut(key).and_then(|v| v.as_array_mut())
            {
                next_arr = Some(sub);
                break;
            }
        }
        arr = next_arr?;
    }

    Some(arr)
}

fn detect_toml_indent_unit(content: &str) -> usize {
    for line in content.lines() {
        let trimmed = line.trim_start_matches(' ');
        if trimmed.starts_with('{') {
            let spaces = line.len() - trimmed.len();
            if spaces > 0 {
                return spaces;
            }
        }
    }
    2
}

fn detect_toml_array_indent(
    arr: &toml_edit::Array,
    depth: usize,
    indent_unit: usize,
) -> (String, String) {
    for val in arr.iter() {
        if let Some(prefix) = val.decor().prefix().and_then(|p| p.as_str())
            && let Some(nl) = prefix.rfind('\n')
        {
            let elem_indent = prefix[nl + 1..].to_string();
            let closing_indent = arr
                .trailing()
                .as_str()
                .and_then(|t| t.rfind('\n').map(|pos| t[pos + 1..].to_string()))
                .unwrap_or_else(|| " ".repeat(elem_indent.len().saturating_sub(indent_unit)));
            return (elem_indent, closing_indent);
        }
    }
    let elem_indent = " ".repeat((depth + 1) * indent_unit);
    let closing_indent = " ".repeat(depth * indent_unit);
    (elem_indent, closing_indent)
}

fn build_toml_leaf_table(title: &str, rel_path: &str, elem_indent: &str) -> toml_edit::Value {
    let raw = format!(
        "{{ {} = {} }}",
        toml_edit::Value::from(title),
        toml_edit::Value::from(rel_path)
    );
    let mut val = raw.parse::<toml_edit::Value>().unwrap_or_else(|_| {
        let mut tbl = toml_edit::InlineTable::new();
        tbl.insert(title, toml_edit::Value::from(rel_path));
        toml_edit::Value::InlineTable(tbl)
    });
    val.decor_mut().set_prefix(format!("\n{elem_indent}"));
    val.decor_mut().set_suffix("");
    val
}

// ponytail: Latin + combining-mark fold table covers culinary diacritics without adding a
// collation crate; swap for `icu_collator` if locale-specific non-Latin sorting is needed.
fn nav_sort_key(title: &str) -> String {
    let mut out = String::with_capacity(title.len());
    for ch in title.chars().flat_map(char::to_lowercase) {
        match ch {
            '\u{0300}'..='\u{036F}'
            | '\u{1AB0}'..='\u{1AFF}'
            | '\u{1DC0}'..='\u{1DFF}'
            | '\u{20D0}'..='\u{20FF}'
            | '\u{FE20}'..='\u{FE2F}' => {}
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' | 'ǎ' | 'ȁ' | 'ȃ' | 'ȧ' | 'ạ'
            | 'ả' | 'ấ' | 'ầ' | 'ẩ' | 'ẫ' | 'ậ' | 'ắ' | 'ằ' | 'ẳ' | 'ẵ' | 'ặ' => {
                out.push('a')
            }
            'æ' => out.push_str("ae"),
            'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => out.push('c'),
            'ď' | 'đ' | 'ð' => out.push('d'),
            'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' | 'ȅ' | 'ȇ' | 'ẹ' | 'ẻ' | 'ẽ'
            | 'ế' | 'ề' | 'ể' | 'ễ' | 'ệ' => out.push('e'),
            'ĝ' | 'ğ' | 'ġ' | 'ģ' => out.push('g'),
            'ĥ' | 'ħ' => out.push('h'),
            'ì' | 'í' | 'î' | 'ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' | 'ǐ' | 'ȉ' | 'ȋ' | 'ỉ' | 'ị' => {
                out.push('i')
            }
            'ĵ' => out.push('j'),
            'ķ' => out.push('k'),
            'ĺ' | 'ļ' | 'ľ' | 'ŀ' | 'ł' => out.push('l'),
            'ñ' | 'ń' | 'ņ' | 'ň' | 'ŉ' => out.push('n'),
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ŏ' | 'ő' | 'ơ' | 'ǒ' | 'ȍ' | 'ȏ' | 'ọ'
            | 'ỏ' | 'ố' | 'ồ' | 'ổ' | 'ỗ' | 'ộ' | 'ớ' | 'ờ' | 'ở' | 'ỡ' | 'ợ' => {
                out.push('o')
            }
            'œ' => out.push_str("oe"),
            'ŕ' | 'ŗ' | 'ř' => out.push('r'),
            'ś' | 'ŝ' | 'ş' | 'š' | 'ș' => out.push('s'),
            'ß' => out.push_str("ss"),
            'ţ' | 'ť' | 'ŧ' | 'ț' => out.push('t'),
            'þ' => out.push_str("th"),
            'ù' | 'ú' | 'û' | 'ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' | 'ư' | 'ǔ' | 'ȕ' | 'ȗ'
            | 'ụ' | 'ủ' | 'ứ' | 'ừ' | 'ử' | 'ữ' | 'ự' => out.push('u'),
            'ŵ' => out.push('w'),
            'ý' | 'ÿ' | 'ŷ' | 'ỳ' | 'ỵ' | 'ỷ' | 'ỹ' => out.push('y'),
            'ź' | 'ż' | 'ž' => out.push('z'),
            other => out.push(other),
        }
    }
    out
}

struct TomlLeafItem {
    title: String,
    rel_path: String,
    value: toml_edit::Value,
}

fn extract_toml_leaf(val: &toml_edit::Value) -> Option<(String, String)> {
    if let toml_edit::Value::InlineTable(tbl) = val
        && tbl.len() == 1
        && let Some((k, toml_edit::Value::String(s))) = tbl.iter().next()
    {
        return Some((k.to_string(), normalize_rel_path(s.value())));
    }
    None
}

fn apply_entries_to_toml_array(
    arr: &mut toml_edit::Array,
    section_name: &str,
    entries: &[NavEntry],
    depth: usize,
    indent_unit: usize,
    docs_root: Option<&Path>,
    changes: &mut Vec<NavChange>,
) -> bool {
    let was_empty = arr.is_empty();
    let (elem_indent, closing_indent) = detect_toml_array_indent(arr, depth, indent_unit);
    let preserve_trailing_comma = if was_empty {
        true
    } else {
        arr.trailing_comma()
    };

    let mut pinned: Vec<toml_edit::Value> = Vec::new();
    let mut leaves: Vec<TomlLeafItem> = Vec::new();
    let mut saw_change = false;

    for val in arr.iter() {
        if let Some((title, rel_path)) = extract_toml_leaf(val) {
            if is_index_page(&rel_path) {
                pinned.push(val.clone());
                continue;
            }
            let title_lc = title.to_ascii_lowercase();
            let path_lc = rel_path.to_ascii_lowercase();
            let dup = leaves.iter().any(|existing| {
                existing.rel_path.to_ascii_lowercase() == path_lc
                    || existing.title.to_ascii_lowercase() == title_lc
            });
            if dup {
                saw_change = true;
                changes.push(NavChange {
                    section: section_name.to_string(),
                    title,
                    rel_path,
                    kind: NavActionKind::Deduplicated,
                });
            } else {
                let mut cloned = val.clone();
                if cloned
                    .decor()
                    .prefix()
                    .and_then(|p| p.as_str())
                    .is_none_or(|p| !p.contains('\n'))
                {
                    cloned.decor_mut().set_prefix(format!("\n{elem_indent}"));
                }
                leaves.push(TomlLeafItem {
                    title,
                    rel_path,
                    value: cloned,
                });
            }
        } else {
            pinned.push(val.clone());
        }
    }

    for entry in entries {
        let norm_path = normalize_rel_path(&entry.rel_path);
        let path_lc = norm_path.to_ascii_lowercase();
        let title_lc = entry.title.to_ascii_lowercase();

        // Check existing by rel_path first, then by case-insensitive title.
        let pos_by_path = leaves
            .iter()
            .position(|l| l.rel_path.to_ascii_lowercase() == path_lc);
        let pos_by_title = leaves
            .iter()
            .position(|l| l.title.to_ascii_lowercase() == title_lc);

        if let Some(idx) = pos_by_path {
            if leaves[idx].rel_path != norm_path {
                let kept_title = leaves[idx].title.clone();
                leaves[idx].rel_path = norm_path.clone();
                leaves[idx].value = build_toml_leaf_table(&kept_title, &norm_path, &elem_indent);
                saw_change = true;
                changes.push(NavChange {
                    section: section_name.to_string(),
                    title: kept_title,
                    rel_path: norm_path,
                    kind: NavActionKind::Updated,
                });
            }
            // If another leaf had the same title (different path), remove duplicate unless it points to a live file
            if let Some(t_idx) = pos_by_title
                && t_idx != idx
                && !docs_root.is_some_and(|root| root.join(&leaves[t_idx].rel_path).exists())
            {
                let removed = leaves.remove(t_idx);
                saw_change = true;
                changes.push(NavChange {
                    section: section_name.to_string(),
                    title: removed.title,
                    rel_path: removed.rel_path,
                    kind: NavActionKind::Deduplicated,
                });
            }
        } else if let Some(idx) = pos_by_title {
            if !should_preserve_existing_path(docs_root, &leaves[idx].rel_path, &norm_path)
                && leaves[idx].rel_path != norm_path
            {
                let kept_title = leaves[idx].title.clone();
                leaves[idx].rel_path = norm_path.clone();
                leaves[idx].value = build_toml_leaf_table(&kept_title, &norm_path, &elem_indent);
                saw_change = true;
                changes.push(NavChange {
                    section: section_name.to_string(),
                    title: kept_title,
                    rel_path: norm_path,
                    kind: NavActionKind::Updated,
                });
            }
        } else {
            leaves.push(TomlLeafItem {
                title: entry.title.clone(),
                rel_path: norm_path.clone(),
                value: build_toml_leaf_table(&entry.title, &norm_path, &elem_indent),
            });
            saw_change = true;
            changes.push(NavChange {
                section: section_name.to_string(),
                title: entry.title.clone(),
                rel_path: norm_path,
                kind: NavActionKind::Added,
            });
        }
    }

    if !saw_change {
        return false;
    }

    leaves.sort_by_cached_key(|l| {
        (
            nav_sort_key(&l.title),
            l.title.to_lowercase(),
            l.title.clone(),
            l.rel_path.clone(),
        )
    });

    arr.clear();
    for val in pinned {
        arr.push_formatted(val);
    }
    for leaf in leaves {
        arr.push_formatted(leaf.value);
    }
    arr.set_trailing_comma(preserve_trailing_comma);
    if was_empty || arr.trailing().as_str().is_none_or(|t| !t.contains('\n')) {
        arr.set_trailing(format!("\n{closing_indent}"));
    }

    true
}

fn apply_entries_to_toml_root_aot(
    doc: &mut toml_edit::DocumentMut,
    under_project: bool,
    entries: &[NavEntry],
    docs_root: Option<&Path>,
    changes: &mut Vec<NavChange>,
) -> bool {
    let aot = if under_project {
        doc.get_mut("project")
            .and_then(|p| p.as_table_like_mut())
            .and_then(|p| p.get_mut("nav"))
            .and_then(|n| n.as_array_of_tables_mut())
    } else {
        doc.get_mut("nav").and_then(|n| n.as_array_of_tables_mut())
    };
    let Some(aot) = aot else {
        return false;
    };

    let mut modified = false;
    for entry in entries {
        let norm_path = normalize_rel_path(&entry.rel_path);
        let path_lc = norm_path.to_ascii_lowercase();
        let title_lc = entry.title.to_ascii_lowercase();

        let mut matched_by_path = None;
        let mut matched_by_title = None;
        for (i, table) in aot.iter().enumerate() {
            if table.len() == 1
                && let Some((k, item)) = table.iter().next()
                && let Some(existing_path) = item.as_str()
            {
                let ep_norm = normalize_rel_path(existing_path);
                if matched_by_path.is_none() && ep_norm.to_ascii_lowercase() == path_lc {
                    matched_by_path = Some((i, k.to_string(), ep_norm));
                    break;
                }
                if matched_by_title.is_none() && k.to_ascii_lowercase() == title_lc {
                    matched_by_title = Some((i, k.to_string(), ep_norm));
                }
            }
        }

        if let Some((idx, existing_key, existing_path)) = matched_by_path {
            if existing_path != norm_path {
                if let Some(table) = aot.get_mut(idx) {
                    table.insert(&existing_key, toml_edit::value(norm_path.clone()));
                }
                modified = true;
                changes.push(NavChange {
                    section: "(root)".to_string(),
                    title: existing_key,
                    rel_path: norm_path,
                    kind: NavActionKind::Updated,
                });
            }
        } else if let Some((idx, existing_key, existing_path)) = matched_by_title {
            if !should_preserve_existing_path(docs_root, &existing_path, &norm_path)
                && existing_path != norm_path
            {
                if let Some(table) = aot.get_mut(idx) {
                    table.insert(&existing_key, toml_edit::value(norm_path.clone()));
                }
                modified = true;
                changes.push(NavChange {
                    section: "(root)".to_string(),
                    title: existing_key,
                    rel_path: norm_path,
                    kind: NavActionKind::Updated,
                });
            }
        } else {
            let mut table = toml_edit::Table::new();
            table.insert(&entry.title, toml_edit::value(norm_path.clone()));
            aot.push(table);
            modified = true;
            changes.push(NavChange {
                section: "(root)".to_string(),
                title: entry.title.clone(),
                rel_path: norm_path,
                kind: NavActionKind::Added,
            });
        }
    }
    modified
}

/// Sync `entries` into a Zensical TOML document string while preserving formatting & comments.
pub fn sync_toml_nav_str(
    content: &str,
    entries: &[NavEntry],
) -> Result<(String, NavSyncReport), String> {
    sync_toml_nav_str_with_options(content, entries, None, false)
}

/// Return true when an existing nav target exists on disk while a proposed replacement does not.
fn should_preserve_existing_path(
    docs_root: Option<&Path>,
    existing_rel_path: &str,
    proposed_rel_path: &str,
) -> bool {
    docs_root.is_some_and(|root| {
        root.join(existing_rel_path).exists() && !root.join(proposed_rel_path).exists()
    })
}

#[derive(Clone, Copy)]
struct PruneTarget<'a> {
    docs_root: Option<&'a Path>,
    prune_broken: bool,
    prune_index: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PruneDecision {
    Keep,
    Remove,
    PreserveBrokenIndex,
}

fn classify_prune_entry(
    title: &str,
    rel_path: &str,
    is_target_section: bool,
    target_entries: &[NavEntry],
    all_synced_paths_lc: &HashSet<String>,
    prune: PruneTarget<'_>,
) -> PruneDecision {
    if is_external_url(rel_path) {
        return PruneDecision::Keep;
    }
    let index_page = is_index_page(rel_path);
    let path_lc = rel_path.to_ascii_lowercase();
    let title_lc = title.to_ascii_lowercase();
    if !index_page && !is_target_section {
        for e in target_entries {
            let same_path = e.rel_path.to_ascii_lowercase() == path_lc;
            let same_title_move = e.title.to_ascii_lowercase() == title_lc
                && !all_synced_paths_lc.contains(&path_lc)
                && !should_preserve_existing_path(prune.docs_root, rel_path, &e.rel_path);
            if same_path || same_title_move {
                return PruneDecision::Remove;
            }
        }
    }
    if prune.prune_broken
        && let Some(root) = prune.docs_root
        && !root.join(rel_path).exists()
    {
        return if index_page && !prune.prune_index {
            PruneDecision::PreserveBrokenIndex
        } else {
            PruneDecision::Remove
        };
    }
    PruneDecision::Keep
}

#[allow(clippy::too_many_arguments)]
fn prune_toml_array_leaves(
    arr: &mut toml_edit::Array,
    section_name: &str,
    target_entries: &[NavEntry],
    all_synced_paths_lc: &HashSet<String>,
    prune: PruneTarget<'_>,
    is_target_section: bool,
    changes: &mut Vec<NavChange>,
    preserved_broken: &mut Vec<NavEntryLocation>,
) -> bool {
    let mut keep_indices = Vec::new();
    let mut removed = false;
    for (idx, val) in arr.iter().enumerate() {
        if let Some((title, rel_path)) = extract_toml_leaf(val) {
            match classify_prune_entry(
                &title,
                &rel_path,
                is_target_section,
                target_entries,
                all_synced_paths_lc,
                prune,
            ) {
                PruneDecision::Remove => {
                    changes.push(NavChange {
                        section: section_name.to_string(),
                        title,
                        rel_path,
                        kind: NavActionKind::Removed,
                    });
                    removed = true;
                    continue;
                }
                PruneDecision::PreserveBrokenIndex => {
                    preserved_broken.push(NavEntryLocation {
                        section: section_name.to_string(),
                        title,
                        rel_path,
                    });
                }
                PruneDecision::Keep => {}
            }
        }
        keep_indices.push(idx);
    }
    if removed {
        let kept: Vec<toml_edit::Value> = keep_indices
            .into_iter()
            .filter_map(|i| arr.get(i).cloned())
            .collect();
        let trailing = arr.trailing().clone();
        let trailing_comma = arr.trailing_comma();
        arr.clear();
        for v in kept {
            arr.push_formatted(v);
        }
        arr.set_trailing_comma(trailing_comma);
        arr.set_trailing(trailing);
    }
    removed
}

fn sync_toml_nav_str_with_options(
    content: &str,
    entries: &[NavEntry],
    docs_root: Option<&Path>,
    prune_broken: bool,
) -> Result<(String, NavSyncReport), String> {
    sync_toml_nav_str_with_prune_options(content, entries, docs_root, prune_broken, false)
}

fn sync_toml_nav_str_with_prune_options(
    content: &str,
    entries: &[NavEntry],
    docs_root: Option<&Path>,
    prune_broken: bool,
    prune_index: bool,
) -> Result<(String, NavSyncReport), String> {
    let mut doc: toml_edit::DocumentMut = content
        .parse()
        .map_err(|e| format!("Failed to parse TOML nav file: {e}"))?;

    let (mut sections, has_nav) = collect_toml_sections(&doc);
    if !has_nav {
        return Err("TOML nav file does not define [project].nav or nav".to_string());
    }

    let metas: Vec<SectionMeta> = sections.iter().map(|s| s.meta.clone()).collect();
    let mut grouped: BTreeMap<usize, Vec<NavEntry>> = BTreeMap::new();
    let mut report = NavSyncReport::default();

    for entry in entries {
        match find_target_section(&metas, entry) {
            Some(sec_idx) => grouped.entry(sec_idx).or_default().push(entry.clone()),
            None => report.unmatched.push(entry.clone()),
        }
    }

    let all_synced_paths_lc: HashSet<String> = entries
        .iter()
        .map(|e| normalize_rel_path(&e.rel_path).to_ascii_lowercase())
        .collect();
    let indent_unit = detect_toml_indent_unit(content);
    let mut modified = false;

    // 1. Cross-section move/duplicate cleanup and optional broken-link pruning
    let all_assigned_entries: Vec<NavEntry> =
        grouped.values().flat_map(|v| v.iter().cloned()).collect();
    for sec_idx in 0..sections.len() {
        let sec = sections[sec_idx].clone();
        let section_name = format_section_display(&sec.meta.display_path);
        let assigned_here: HashSet<String> = grouped
            .get(&sec_idx)
            .map(|v| {
                v.iter()
                    .map(|e| normalize_rel_path(&e.rel_path).to_ascii_lowercase())
                    .collect()
            })
            .unwrap_or_default();
        let other_entries: Vec<NavEntry> = all_assigned_entries
            .iter()
            .filter(|e| {
                !assigned_here.contains(&normalize_rel_path(&e.rel_path).to_ascii_lowercase())
            })
            .cloned()
            .collect();
        match sec.root {
            TomlNavRoot::ProjectArrayOfTablesRoot | TomlNavRoot::TopArrayOfTablesRoot => {
                let under_project = matches!(sec.root, TomlNavRoot::ProjectArrayOfTablesRoot);
                let aot = if under_project {
                    doc.get_mut("project")
                        .and_then(|p| p.as_table_like_mut())
                        .and_then(|p| p.get_mut("nav"))
                        .and_then(|n| n.as_array_of_tables_mut())
                } else {
                    doc.get_mut("nav").and_then(|n| n.as_array_of_tables_mut())
                };
                if let Some(aot) = aot {
                    let mut idx = 0;
                    while idx < aot.len() {
                        let decision = aot.get(idx).and_then(|t| {
                            if t.len() == 1
                                && let Some((k, item)) = t.iter().next()
                                && let Some(p) = item.as_str()
                            {
                                let rel_path = normalize_rel_path(p);
                                let d = classify_prune_entry(
                                    k,
                                    &rel_path,
                                    other_entries.is_empty(),
                                    &other_entries,
                                    &all_synced_paths_lc,
                                    PruneTarget {
                                        docs_root,
                                        prune_broken,
                                        prune_index,
                                    },
                                );
                                return Some((d, k.to_string(), rel_path));
                            }
                            None
                        });
                        match decision {
                            Some((PruneDecision::Remove, title, rel_path)) => {
                                aot.remove(idx);
                                report.changes.push(NavChange {
                                    section: "(root)".to_string(),
                                    title,
                                    rel_path,
                                    kind: NavActionKind::Removed,
                                });
                                modified = true;
                                for s in &mut sections {
                                    match &mut s.root {
                                        TomlNavRoot::ProjectArrayOfTables { table_idx, .. }
                                            if under_project && *table_idx > idx =>
                                        {
                                            *table_idx -= 1;
                                        }
                                        TomlNavRoot::TopArrayOfTables { table_idx, .. }
                                            if !under_project && *table_idx > idx =>
                                        {
                                            *table_idx -= 1;
                                        }
                                        _ => {}
                                    }
                                }
                            }
                            Some((PruneDecision::PreserveBrokenIndex, title, rel_path)) => {
                                report.preserved_broken.push(NavEntryLocation {
                                    section: "(root)".to_string(),
                                    title,
                                    rel_path,
                                });
                                idx += 1;
                            }
                            _ => {
                                idx += 1;
                            }
                        }
                    }
                }
            }
            _ => {
                if let Some(arr) = resolve_toml_array_mut(&mut doc, &sec)
                    && prune_toml_array_leaves(
                        arr,
                        &section_name,
                        &other_entries,
                        &all_synced_paths_lc,
                        PruneTarget {
                            docs_root,
                            prune_broken,
                            prune_index,
                        },
                        other_entries.is_empty(),
                        &mut report.changes,
                        &mut report.preserved_broken,
                    )
                {
                    modified = true;
                }
            }
        }
    }

    // 2. Apply additions, updates, deduplication, and sorting
    for (sec_idx, sec_entries) in grouped {
        let sec = &sections[sec_idx];
        let section_name = format_section_display(&sec.meta.display_path);
        match sec.root {
            TomlNavRoot::ProjectArrayOfTablesRoot => {
                if apply_entries_to_toml_root_aot(
                    &mut doc,
                    true,
                    &sec_entries,
                    docs_root,
                    &mut report.changes,
                ) {
                    modified = true;
                }
            }
            TomlNavRoot::TopArrayOfTablesRoot => {
                if apply_entries_to_toml_root_aot(
                    &mut doc,
                    false,
                    &sec_entries,
                    docs_root,
                    &mut report.changes,
                ) {
                    modified = true;
                }
            }
            _ => {
                let depth = match sec.root {
                    TomlNavRoot::ProjectArrayOfTables { .. }
                    | TomlNavRoot::TopArrayOfTables { .. } => sec.nested_keys.len(),
                    TomlNavRoot::ProjectInlineArray | TomlNavRoot::TopInlineArray => {
                        sec.nested_keys.len()
                    }
                    _ => 0,
                };
                if let Some(arr) = resolve_toml_array_mut(&mut doc, sec)
                    && apply_entries_to_toml_array(
                        arr,
                        &section_name,
                        &sec_entries,
                        depth,
                        indent_unit,
                        docs_root,
                        &mut report.changes,
                    )
                {
                    modified = true;
                }
            }
        }
    }

    report.modified = modified;
    if modified {
        Ok((doc.to_string(), report))
    } else {
        Ok((content.to_string(), report))
    }
}

// =============================================================================
// YAML (`mkdocs.yml` / `mkdocs.yaml`) comment- and tag-preserving implementation
// =============================================================================

#[derive(Debug, Clone)]
enum YamlNavItem {
    Raw(String),
    BareLeaf {
        indent: usize,
        path: String,
        raw_line: String,
    },
    Leaf {
        indent: usize,
        title: String,
        path: String,
        raw_line: String,
    },
    Section {
        indent: usize,
        title: String,
        header_line: String,
        was_inline_empty: bool,
        children: Vec<YamlNavItem>,
    },
}

struct ParsedYamlNavDoc {
    before_nav: Vec<String>,
    nav_header_line: String,
    nav_was_inline_empty: bool,
    items: Vec<YamlNavItem>,
    after_nav: Vec<String>,
    line_ending: &'static str,
    trailing_newline: bool,
    indent_step: usize,
}

fn extract_yaml_docs_dir(content: &str) -> Option<String> {
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("docs_dir:") {
            let cleaned = strip_yaml_inline_comment(rest).trim();
            if !cleaned.is_empty() {
                return Some(unquote_yaml_scalar(cleaned));
            }
        }
    }
    None
}

fn leading_spaces(line: &str) -> usize {
    line.bytes().take_while(|&b| b == b' ').count()
}

fn is_blank_or_comment(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed.is_empty() || trimmed.starts_with('#')
}

fn strip_yaml_inline_comment(s: &str) -> &str {
    let bytes = s.as_bytes();
    let mut in_single = false;
    let mut in_double = false;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if in_single {
            if b == b'\'' {
                if i + 1 < bytes.len() && bytes[i + 1] == b'\'' {
                    i += 2;
                    continue;
                }
                in_single = false;
            }
        } else if in_double {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == b'"' {
                in_double = false;
            }
        } else {
            match b {
                b'\'' => in_single = true,
                b'"' => in_double = true,
                b'#' if i == 0 || bytes[i - 1].is_ascii_whitespace() => {
                    return &s[..i];
                }
                _ => {}
            }
        }
        i += 1;
    }
    s
}

fn unquote_yaml_scalar(raw: &str) -> String {
    let s = raw.trim();
    if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') {
        let inner = &s[1..s.len() - 1];
        let mut out = String::with_capacity(inner.len());
        let mut chars = inner.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some('"') => out.push('"'),
                    Some('\\') => out.push('\\'),
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    Some('r') => out.push('\r'),
                    Some(other) => {
                        out.push('\\');
                        out.push(other);
                    }
                    None => out.push('\\'),
                }
            } else {
                out.push(c);
            }
        }
        return out;
    }
    if s.len() >= 2 && s.starts_with('\'') && s.ends_with('\'') {
        return s[1..s.len() - 1].replace("''", "'");
    }
    s.to_string()
}

fn needs_yaml_quotes(s: &str) -> bool {
    if s.is_empty() || s.trim() != s {
        return true;
    }
    let lc = s.to_ascii_lowercase();
    if matches!(
        lc.as_str(),
        "true" | "false" | "null" | "~" | "yes" | "no" | "on" | "off"
    ) {
        return true;
    }
    if let Some(first) = s.chars().next()
        && matches!(
            first,
            '-' | '?'
                | ':'
                | ','
                | '['
                | ']'
                | '{'
                | '}'
                | '#'
                | '&'
                | '*'
                | '!'
                | '|'
                | '>'
                | '\''
                | '"'
                | '%'
                | '@'
                | '`'
        )
    {
        return true;
    }
    s.contains(": ")
        || s.ends_with(':')
        || s.contains(" #")
        || s.contains('"')
        || s.contains('\\')
        || s.contains('\n')
        || s.contains('\r')
        || s.contains('\t')
}

fn format_yaml_scalar(s: &str, force_double_quotes: bool) -> String {
    if force_double_quotes || needs_yaml_quotes(s) {
        let escaped = s
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', "\\n")
            .replace('\r', "\\r")
            .replace('\t', "\\t");
        format!("\"{escaped}\"")
    } else {
        s.to_string()
    }
}

/// Split a YAML mapping item after `- ` into `(raw_key, Option<raw_value>)`.
/// Returns `None` if there is no unquoted key-value separator `:` (i.e. bare leaf path).
fn split_yaml_mapping(after_dash: &str) -> Option<(String, Option<String>)> {
    let no_comment = strip_yaml_inline_comment(after_dash).trim();
    if no_comment.is_empty() {
        return None;
    }

    let bytes = no_comment.as_bytes();
    let mut in_single = false;
    let mut in_double = false;
    let mut i = 0;
    let mut colon_idx = None;
    while i < bytes.len() {
        let b = bytes[i];
        if in_single {
            if b == b'\'' {
                if i + 1 < bytes.len() && bytes[i + 1] == b'\'' {
                    i += 2;
                    continue;
                }
                in_single = false;
            }
        } else if in_double {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == b'"' {
                in_double = false;
            }
        } else {
            match b {
                b'\'' => in_single = true,
                b'"' => in_double = true,
                b':' if i + 1 == bytes.len() || bytes[i + 1].is_ascii_whitespace() => {
                    colon_idx = Some(i);
                    break;
                }
                _ => {}
            }
        }
        i += 1;
    }

    let pos = colon_idx?;
    let key = unquote_yaml_scalar(&no_comment[..pos]);
    let rest = no_comment[pos + 1..].trim();
    if rest.is_empty() {
        Some((key, None))
    } else {
        Some((key, Some(rest.to_string())))
    }
}

fn parse_yaml_nav_doc(content: &str) -> Result<ParsedYamlNavDoc, String> {
    let line_ending = if content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let trailing_newline = content.ends_with('\n');
    let lines: Vec<String> = content
        .split('\n')
        .map(|l| l.strip_suffix('\r').unwrap_or(l).to_string())
        .collect();
    let lines = if trailing_newline && lines.last().is_some_and(String::is_empty) {
        lines[..lines.len() - 1].to_vec()
    } else {
        lines
    };

    let nav_idx = lines
        .iter()
        .position(|line| {
            if let Some(rest) = line.strip_prefix("nav:") {
                let cleaned = strip_yaml_inline_comment(rest).trim();
                cleaned.is_empty() || cleaned == "[]"
            } else {
                false
            }
        })
        .ok_or_else(|| "YAML nav file does not define a top-level 'nav:' key".to_string())?;

    let nav_header_line = lines[nav_idx].clone();
    let nav_rest = strip_yaml_inline_comment(nav_header_line.strip_prefix("nav:").unwrap()).trim();
    let nav_was_inline_empty = nav_rest == "[]";

    let mut nav_end = nav_idx + 1;
    while nav_end < lines.len() {
        let line = &lines[nav_end];
        if !is_blank_or_comment(line) {
            let indent = leading_spaces(line);
            let trimmed = line.trim_start();
            if indent == 0 && !trimmed.starts_with("- ") && trimmed != "-" {
                break;
            }
        }
        nav_end += 1;
    }

    // Keep trailing blank lines / column-0 comments outside the nav block (before next top-level key)
    let mut trimmed_nav_end = nav_end;
    while trimmed_nav_end > nav_idx + 1 {
        let line = &lines[trimmed_nav_end - 1];
        if line.trim().is_empty() || line.starts_with('#') {
            trimmed_nav_end -= 1;
        } else {
            break;
        }
    }

    let before_nav = lines[..nav_idx].to_vec();
    let nav_body = &lines[nav_idx + 1..trimmed_nav_end];
    let after_nav = lines[trimmed_nav_end..].to_vec();

    let (items, _) = parse_yaml_list(nav_body, 0, None);
    let indent_step = detect_yaml_indent_step(&items).unwrap_or(2);

    Ok(ParsedYamlNavDoc {
        before_nav,
        nav_header_line,
        nav_was_inline_empty,
        items,
        after_nav,
        line_ending,
        trailing_newline,
        indent_step,
    })
}

fn parse_yaml_list(
    lines: &[String],
    mut idx: usize,
    expected_indent: Option<usize>,
) -> (Vec<YamlNavItem>, usize) {
    let mut items = Vec::new();
    let mut list_indent = expected_indent;

    while idx < lines.len() {
        let line = &lines[idx];
        if is_blank_or_comment(line) {
            // Only keep blank/comment lines inside this list if they belong at >= list_indent
            // and a sibling at >= list_indent follows.
            if let Some(li) = list_indent {
                if !line.trim().is_empty() && leading_spaces(line) < li {
                    break;
                }
                let next_non_blank =
                    (idx + 1..lines.len()).find(|&j| !is_blank_or_comment(&lines[j]));
                if let Some(next_idx) = next_non_blank
                    && leading_spaces(&lines[next_idx]) < li
                {
                    break;
                }
            }
            items.push(YamlNavItem::Raw(line.clone()));
            idx += 1;
            continue;
        }

        let indent = leading_spaces(line);
        let trimmed = &line[indent..];

        if let Some(li) = list_indent {
            if indent < li {
                break;
            }
            if indent > li {
                items.push(YamlNavItem::Raw(line.clone()));
                idx += 1;
                continue;
            }
        } else {
            if !trimmed.starts_with("- ") {
                items.push(YamlNavItem::Raw(line.clone()));
                idx += 1;
                continue;
            }
            list_indent = Some(indent);
        }

        let Some(after_dash) = trimmed.strip_prefix("- ") else {
            items.push(YamlNavItem::Raw(line.clone()));
            idx += 1;
            continue;
        };

        match split_yaml_mapping(after_dash) {
            None => {
                let raw_val = strip_yaml_inline_comment(after_dash).trim();
                items.push(YamlNavItem::BareLeaf {
                    indent,
                    path: normalize_rel_path(&unquote_yaml_scalar(raw_val)),
                    raw_line: line.clone(),
                });
                idx += 1;
            }
            Some((title, Some(raw_val))) if raw_val == "[]" => {
                items.push(YamlNavItem::Section {
                    indent,
                    title,
                    header_line: line.clone(),
                    was_inline_empty: true,
                    children: Vec::new(),
                });
                idx += 1;
            }
            Some((title, Some(raw_val))) => {
                items.push(YamlNavItem::Leaf {
                    indent,
                    title,
                    path: normalize_rel_path(&unquote_yaml_scalar(&raw_val)),
                    raw_line: line.clone(),
                });
                idx += 1;
            }
            Some((title, None)) => {
                let header_line = line.clone();
                idx += 1;
                // Find child block end: all following lines that belong to indent > `indent`
                let next_non_blank = (idx..lines.len()).find(|&j| !is_blank_or_comment(&lines[j]));
                let children = if let Some(first_child) = next_non_blank
                    && leading_spaces(&lines[first_child]) > indent
                {
                    let child_indent = leading_spaces(&lines[first_child]);
                    let (parsed_children, next_idx) =
                        parse_yaml_list(lines, idx, Some(child_indent));
                    idx = next_idx;
                    parsed_children
                } else {
                    Vec::new()
                };
                items.push(YamlNavItem::Section {
                    indent,
                    title,
                    header_line,
                    was_inline_empty: false,
                    children,
                });
            }
        }
    }

    (items, idx)
}

fn detect_yaml_indent_step(items: &[YamlNavItem]) -> Option<usize> {
    for item in items {
        if let YamlNavItem::Section {
            indent, children, ..
        } = item
        {
            for child in children {
                let child_indent = match child {
                    YamlNavItem::Leaf { indent, .. }
                    | YamlNavItem::BareLeaf { indent, .. }
                    | YamlNavItem::Section { indent, .. } => Some(*indent),
                    YamlNavItem::Raw(_) => None,
                };
                if let Some(ci) = child_indent
                    && ci > *indent
                {
                    return Some(ci - *indent);
                }
            }
            if let Some(step) = detect_yaml_indent_step(children) {
                return Some(step);
            }
        }
    }
    None
}

fn collect_yaml_sections(
    items: &[YamlNavItem],
    display_path: &mut Vec<String>,
    out: &mut Vec<SectionMeta>,
) {
    let mut direct_leaves = Vec::new();
    for item in items {
        match item {
            YamlNavItem::Leaf { path, .. } | YamlNavItem::BareLeaf { path, .. } => {
                direct_leaves.push(path.clone());
            }
            _ => {}
        }
    }
    out.push(SectionMeta {
        display_path: display_path.clone(),
        leaf_paths: direct_leaves,
    });

    for item in items {
        if let YamlNavItem::Section {
            title, children, ..
        } = item
        {
            display_path.push(title.clone());
            collect_yaml_sections(children, display_path, out);
            display_path.pop();
        }
    }
}

fn yaml_list_uses_quoted_keys(items: &[YamlNavItem]) -> bool {
    let mut quoted = 0usize;
    let mut unquoted = 0usize;
    for item in items {
        if let YamlNavItem::Leaf { raw_line, .. } = item {
            let trimmed = raw_line.trim_start();
            if let Some(after_dash) = trimmed.strip_prefix("- ") {
                if after_dash.starts_with('"') {
                    quoted += 1;
                } else {
                    unquoted += 1;
                }
            }
        }
    }
    quoted > 0 && unquoted == 0
}

fn yaml_list_uses_quoted_paths(items: &[YamlNavItem]) -> bool {
    let mut quoted = 0usize;
    let mut unquoted = 0usize;
    for item in items {
        if let YamlNavItem::Leaf { raw_line, .. } = item
            && let Some(after_dash) = raw_line.trim_start().strip_prefix("- ")
            && let Some((_, Some(raw_val))) = split_yaml_mapping(after_dash)
        {
            if raw_val.starts_with('"') {
                quoted += 1;
            } else {
                unquoted += 1;
            }
        }
    }
    quoted > 0 && unquoted == 0
}

fn format_yaml_leaf_line(
    indent: usize,
    title: &str,
    rel_path: &str,
    quote_key: bool,
    quote_path: bool,
) -> String {
    format!(
        "{}- {}: {}",
        " ".repeat(indent),
        format_yaml_scalar(title, quote_key),
        format_yaml_scalar(rel_path, quote_path)
    )
}

fn apply_entries_to_yaml_list(
    items: &mut Vec<YamlNavItem>,
    section_name: &str,
    entries: &[NavEntry],
    default_child_indent: usize,
    docs_root: Option<&Path>,
    changes: &mut Vec<NavChange>,
) -> bool {
    let child_indent = items
        .iter()
        .find_map(|item| match item {
            YamlNavItem::Leaf { indent, .. }
            | YamlNavItem::BareLeaf { indent, .. }
            | YamlNavItem::Section { indent, .. } => Some(*indent),
            YamlNavItem::Raw(_) => None,
        })
        .unwrap_or(default_child_indent);

    let quote_key = yaml_list_uses_quoted_keys(items);
    let quote_path = yaml_list_uses_quoted_paths(items);

    let mut pinned: Vec<YamlNavItem> = Vec::new();
    let mut leaves: Vec<(String, String, String)> = Vec::new();
    let mut saw_change = false;

    for item in items.iter() {
        match item {
            YamlNavItem::Leaf {
                title,
                path,
                raw_line,
                ..
            } => {
                if is_index_page(path) {
                    pinned.push(YamlNavItem::Leaf {
                        indent: child_indent,
                        title: title.clone(),
                        path: path.clone(),
                        raw_line: raw_line.clone(),
                    });
                    continue;
                }
                let title_lc = title.to_ascii_lowercase();
                let path_lc = path.to_ascii_lowercase();
                let dup = leaves.iter().any(|(et, ep, _)| {
                    ep.to_ascii_lowercase() == path_lc || et.to_ascii_lowercase() == title_lc
                });
                if dup {
                    saw_change = true;
                    changes.push(NavChange {
                        section: section_name.to_string(),
                        title: title.clone(),
                        rel_path: path.clone(),
                        kind: NavActionKind::Deduplicated,
                    });
                } else {
                    leaves.push((title.clone(), path.clone(), raw_line.clone()));
                }
            }
            other => pinned.push(other.clone()),
        }
    }

    for entry in entries {
        let norm_path = normalize_rel_path(&entry.rel_path);
        let path_lc = norm_path.to_ascii_lowercase();
        let title_lc = entry.title.to_ascii_lowercase();

        let pos_by_path = leaves
            .iter()
            .position(|(_, ep, _)| ep.to_ascii_lowercase() == path_lc);
        let pos_by_title = leaves
            .iter()
            .position(|(et, _, _)| et.to_ascii_lowercase() == title_lc);

        if let Some(idx) = pos_by_path {
            if leaves[idx].1 != norm_path {
                let kept_title = leaves[idx].0.clone();
                leaves[idx] = (
                    kept_title.clone(),
                    norm_path.clone(),
                    format_yaml_leaf_line(
                        child_indent,
                        &kept_title,
                        &norm_path,
                        quote_key,
                        quote_path,
                    ),
                );
                saw_change = true;
                changes.push(NavChange {
                    section: section_name.to_string(),
                    title: kept_title,
                    rel_path: norm_path,
                    kind: NavActionKind::Updated,
                });
            }
            if let Some(t_idx) = pos_by_title
                && t_idx != idx
                && !docs_root.is_some_and(|root| root.join(&leaves[t_idx].1).exists())
            {
                let (rt, rp, _) = leaves.remove(t_idx);
                saw_change = true;
                changes.push(NavChange {
                    section: section_name.to_string(),
                    title: rt,
                    rel_path: rp,
                    kind: NavActionKind::Deduplicated,
                });
            }
        } else if let Some(idx) = pos_by_title {
            if !should_preserve_existing_path(docs_root, &leaves[idx].1, &norm_path)
                && leaves[idx].1 != norm_path
            {
                let kept_title = leaves[idx].0.clone();
                leaves[idx] = (
                    kept_title.clone(),
                    norm_path.clone(),
                    format_yaml_leaf_line(
                        child_indent,
                        &kept_title,
                        &norm_path,
                        quote_key,
                        quote_path,
                    ),
                );
                saw_change = true;
                changes.push(NavChange {
                    section: section_name.to_string(),
                    title: kept_title,
                    rel_path: norm_path,
                    kind: NavActionKind::Updated,
                });
            }
        } else {
            leaves.push((
                entry.title.clone(),
                norm_path.clone(),
                format_yaml_leaf_line(
                    child_indent,
                    &entry.title,
                    &norm_path,
                    quote_key,
                    quote_path,
                ),
            ));
            saw_change = true;
            changes.push(NavChange {
                section: section_name.to_string(),
                title: entry.title.clone(),
                rel_path: norm_path,
                kind: NavActionKind::Added,
            });
        }
    }

    if !saw_change {
        return false;
    }

    leaves
        .sort_by_cached_key(|(t, p, _)| (nav_sort_key(t), t.to_lowercase(), t.clone(), p.clone()));

    items.clear();
    items.extend(pinned);
    for (title, path, raw_line) in leaves {
        items.push(YamlNavItem::Leaf {
            indent: child_indent,
            title,
            path,
            raw_line,
        });
    }

    true
}

fn apply_yaml_updates_recursive(
    items: &mut Vec<YamlNavItem>,
    target_path: &[String],
    entries: &[NavEntry],
    parent_indent: Option<usize>,
    indent_step: usize,
    docs_root: Option<&Path>,
    changes: &mut Vec<NavChange>,
) -> bool {
    if target_path.is_empty() {
        let default_indent = parent_indent
            .map(|i| i + indent_step)
            .unwrap_or(indent_step);
        return apply_entries_to_yaml_list(
            items,
            "(root)",
            entries,
            default_indent,
            docs_root,
            changes,
        );
    }

    let head = &target_path[0];
    let tail = &target_path[1..];
    for item in items.iter_mut() {
        if let YamlNavItem::Section {
            indent,
            title,
            header_line,
            was_inline_empty,
            children,
        } = item
            && title == head
        {
            let modified = if tail.is_empty() {
                let default_child_indent = *indent + indent_step;
                let section_name = target_path.join(" > ");
                let ch = apply_entries_to_yaml_list(
                    children,
                    &section_name,
                    entries,
                    default_child_indent,
                    docs_root,
                    changes,
                );
                if ch && *was_inline_empty && !children.is_empty() {
                    *header_line = strip_inline_empty_brackets(header_line);
                    *was_inline_empty = false;
                }
                ch
            } else {
                // Pass full display path via leaf call below
                apply_yaml_updates_with_full_name(
                    children,
                    target_path,
                    1,
                    indent_step,
                    entries,
                    docs_root,
                    changes,
                )
            };
            return modified;
        }
    }
    false
}

fn apply_yaml_updates_with_full_name(
    items: &mut [YamlNavItem],
    full_path: &[String],
    depth: usize,
    indent_step: usize,
    entries: &[NavEntry],
    docs_root: Option<&Path>,
    changes: &mut Vec<NavChange>,
) -> bool {
    let Some((head, tail)) = full_path[depth..].split_first() else {
        return false;
    };
    for item in items.iter_mut() {
        if let YamlNavItem::Section {
            indent,
            title,
            header_line,
            was_inline_empty,
            children,
        } = item
            && title == head
        {
            if tail.is_empty() {
                let ch = apply_entries_to_yaml_list(
                    children,
                    &full_path.join(" > "),
                    entries,
                    *indent + indent_step,
                    docs_root,
                    changes,
                );
                if ch && *was_inline_empty && !children.is_empty() {
                    *header_line = strip_inline_empty_brackets(header_line);
                    *was_inline_empty = false;
                }
                return ch;
            }
            return apply_yaml_updates_with_full_name(
                children,
                full_path,
                depth + 1,
                indent_step,
                entries,
                docs_root,
                changes,
            );
        }
    }
    false
}

fn strip_inline_empty_brackets(header_line: &str) -> String {
    if let Some(pos) = header_line.find(": []") {
        let mut out = String::with_capacity(header_line.len());
        out.push_str(&header_line[..pos + 1]);
        out.push_str(&header_line[pos + 4..]);
        out.trim_end().to_string()
    } else {
        header_line.to_string()
    }
}

fn render_yaml_items(items: &[YamlNavItem], out: &mut Vec<String>) {
    for item in items {
        match item {
            YamlNavItem::Raw(line)
            | YamlNavItem::BareLeaf { raw_line: line, .. }
            | YamlNavItem::Leaf { raw_line: line, .. } => out.push(line.clone()),
            YamlNavItem::Section {
                header_line,
                children,
                ..
            } => {
                out.push(header_line.clone());
                render_yaml_items(children, out);
            }
        }
    }
}

fn collect_yaml_leaf_locations(
    items: &[YamlNavItem],
    path_prefix: &mut Vec<String>,
    out: &mut Vec<NavEntryLocation>,
) {
    let section_name = if path_prefix.is_empty() {
        "(root)".to_string()
    } else {
        path_prefix.join(" > ")
    };
    for item in items {
        match item {
            YamlNavItem::Leaf { title, path, .. } => {
                out.push(NavEntryLocation {
                    section: section_name.clone(),
                    title: title.clone(),
                    rel_path: normalize_rel_path(path),
                });
            }
            YamlNavItem::BareLeaf { path, .. } => {
                out.push(NavEntryLocation {
                    section: section_name.clone(),
                    title: String::new(),
                    rel_path: normalize_rel_path(path),
                });
            }
            YamlNavItem::Section {
                title, children, ..
            } => {
                path_prefix.push(title.clone());
                collect_yaml_leaf_locations(children, path_prefix, out);
                path_prefix.pop();
            }
            YamlNavItem::Raw(_) => {}
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn prune_yaml_items(
    items: &mut Vec<YamlNavItem>,
    cur_path: &mut Vec<String>,
    assigned_by_path: &BTreeMap<Vec<String>, HashSet<String>>,
    all_assigned_entries: &[NavEntry],
    all_synced_paths_lc: &HashSet<String>,
    prune: PruneTarget<'_>,
    changes: &mut Vec<NavChange>,
    preserved_broken: &mut Vec<NavEntryLocation>,
) -> bool {
    let section_name = if cur_path.is_empty() {
        "(root)".to_string()
    } else {
        cur_path.join(" > ")
    };
    let assigned_here = assigned_by_path.get(cur_path);
    let other_entries: Vec<NavEntry> = all_assigned_entries
        .iter()
        .filter(|e| {
            let lc = normalize_rel_path(&e.rel_path).to_ascii_lowercase();
            assigned_here.is_none_or(|set| !set.contains(&lc))
        })
        .cloned()
        .collect();

    let mut modified = false;
    let mut kept = Vec::with_capacity(items.len());
    for item in items.drain(..) {
        match item {
            YamlNavItem::Leaf {
                indent,
                title,
                path,
                raw_line,
            } => {
                let norm = normalize_rel_path(&path);
                match classify_prune_entry(
                    &title,
                    &norm,
                    other_entries.is_empty(),
                    &other_entries,
                    all_synced_paths_lc,
                    prune,
                ) {
                    PruneDecision::Remove => {
                        changes.push(NavChange {
                            section: section_name.clone(),
                            title,
                            rel_path: norm,
                            kind: NavActionKind::Removed,
                        });
                        modified = true;
                        continue;
                    }
                    PruneDecision::PreserveBrokenIndex => {
                        preserved_broken.push(NavEntryLocation {
                            section: section_name.clone(),
                            title: title.clone(),
                            rel_path: norm,
                        });
                    }
                    PruneDecision::Keep => {}
                }
                kept.push(YamlNavItem::Leaf {
                    indent,
                    title,
                    path,
                    raw_line,
                });
            }
            YamlNavItem::BareLeaf {
                indent,
                path,
                raw_line,
            } => {
                let norm = normalize_rel_path(&path);
                match classify_prune_entry(
                    "",
                    &norm,
                    other_entries.is_empty(),
                    &other_entries,
                    all_synced_paths_lc,
                    prune,
                ) {
                    PruneDecision::Remove => {
                        changes.push(NavChange {
                            section: section_name.clone(),
                            title: String::new(),
                            rel_path: norm,
                            kind: NavActionKind::Removed,
                        });
                        modified = true;
                        continue;
                    }
                    PruneDecision::PreserveBrokenIndex => {
                        preserved_broken.push(NavEntryLocation {
                            section: section_name.clone(),
                            title: String::new(),
                            rel_path: norm,
                        });
                    }
                    PruneDecision::Keep => {}
                }
                kept.push(YamlNavItem::BareLeaf {
                    indent,
                    path,
                    raw_line,
                });
            }
            YamlNavItem::Section {
                indent,
                title,
                header_line,
                was_inline_empty,
                mut children,
            } => {
                cur_path.push(title.clone());
                if prune_yaml_items(
                    &mut children,
                    cur_path,
                    assigned_by_path,
                    all_assigned_entries,
                    all_synced_paths_lc,
                    prune,
                    changes,
                    preserved_broken,
                ) {
                    modified = true;
                }
                cur_path.pop();
                kept.push(YamlNavItem::Section {
                    indent,
                    title,
                    header_line,
                    was_inline_empty,
                    children,
                });
            }
            other => kept.push(other),
        }
    }
    *items = kept;
    modified
}

/// Sync `entries` into a MkDocs YAML document string while preserving comments, formatting,
/// and non-standard YAML tags (e.g. `!!python/name:...`) outside `nav:`.
pub fn sync_yaml_nav_str(
    content: &str,
    entries: &[NavEntry],
) -> Result<(String, NavSyncReport), String> {
    sync_yaml_nav_str_with_options(content, entries, None, false)
}

fn sync_yaml_nav_str_with_options(
    content: &str,
    entries: &[NavEntry],
    docs_root: Option<&Path>,
    prune_broken: bool,
) -> Result<(String, NavSyncReport), String> {
    sync_yaml_nav_str_with_prune_options(content, entries, docs_root, prune_broken, false)
}

fn sync_yaml_nav_str_with_prune_options(
    content: &str,
    entries: &[NavEntry],
    docs_root: Option<&Path>,
    prune_broken: bool,
    prune_index: bool,
) -> Result<(String, NavSyncReport), String> {
    let mut parsed = parse_yaml_nav_doc(content)?;
    let mut sections = Vec::new();
    collect_yaml_sections(&parsed.items, &mut Vec::new(), &mut sections);

    let mut grouped: BTreeMap<usize, Vec<NavEntry>> = BTreeMap::new();
    let mut report = NavSyncReport::default();

    for entry in entries {
        match find_target_section(&sections, entry) {
            Some(sec_idx) => grouped.entry(sec_idx).or_default().push(entry.clone()),
            None => report.unmatched.push(entry.clone()),
        }
    }

    let all_synced_paths_lc: HashSet<String> = entries
        .iter()
        .map(|e| normalize_rel_path(&e.rel_path).to_ascii_lowercase())
        .collect();
    let all_assigned_entries: Vec<NavEntry> =
        grouped.values().flat_map(|v| v.iter().cloned()).collect();
    let mut assigned_by_path: BTreeMap<Vec<String>, HashSet<String>> = BTreeMap::new();
    for (sec_idx, sec_entries) in &grouped {
        let path_key = sections[*sec_idx].display_path.clone();
        let entry_set = assigned_by_path.entry(path_key).or_default();
        for e in sec_entries {
            entry_set.insert(normalize_rel_path(&e.rel_path).to_ascii_lowercase());
        }
    }

    let mut modified = prune_yaml_items(
        &mut parsed.items,
        &mut Vec::new(),
        &assigned_by_path,
        &all_assigned_entries,
        &all_synced_paths_lc,
        PruneTarget {
            docs_root,
            prune_broken,
            prune_index,
        },
        &mut report.changes,
        &mut report.preserved_broken,
    );

    for (sec_idx, sec_entries) in grouped {
        let target_path = &sections[sec_idx].display_path;
        if apply_yaml_updates_recursive(
            &mut parsed.items,
            target_path,
            &sec_entries,
            None,
            parsed.indent_step,
            docs_root,
            &mut report.changes,
        ) {
            modified = true;
        }
    }

    report.modified = modified;
    if !modified {
        return Ok((content.to_string(), report));
    }

    if parsed.nav_was_inline_empty && !parsed.items.is_empty() {
        parsed.nav_header_line = strip_inline_empty_brackets(&parsed.nav_header_line);
    }

    let mut out_lines = Vec::new();
    out_lines.extend(parsed.before_nav);
    out_lines.push(parsed.nav_header_line);
    render_yaml_items(&parsed.items, &mut out_lines);
    out_lines.extend(parsed.after_nav);

    let mut rendered = out_lines.join(parsed.line_ending);
    if parsed.trailing_newline {
        rendered.push_str(parsed.line_ending);
    }

    Ok((rendered, report))
}

fn dedupe_toml_nav_str(content: &str) -> Result<(String, NavSyncReport), String> {
    let mut doc: toml_edit::DocumentMut = content
        .parse()
        .map_err(|e| format!("Failed to parse TOML nav file: {e}"))?;

    let (sections, has_nav) = collect_toml_sections(&doc);
    if !has_nav {
        return Err("TOML nav file does not define [project].nav or nav".to_string());
    }

    let mut report = NavSyncReport::default();
    let mut seen_paths: HashSet<String> = HashSet::new();

    for sec in &sections {
        let section_name = format_section_display(&sec.meta.display_path);
        let mut seen_titles: HashSet<String> = HashSet::new();
        match sec.root {
            TomlNavRoot::ProjectArrayOfTablesRoot | TomlNavRoot::TopArrayOfTablesRoot => {
                let under_project = matches!(sec.root, TomlNavRoot::ProjectArrayOfTablesRoot);
                let aot = if under_project {
                    doc.get_mut("project")
                        .and_then(|p| p.as_table_like_mut())
                        .and_then(|p| p.get_mut("nav"))
                        .and_then(|n| n.as_array_of_tables_mut())
                } else {
                    doc.get_mut("nav").and_then(|n| n.as_array_of_tables_mut())
                };
                if let Some(aot) = aot {
                    let mut idx = 0;
                    while idx < aot.len() {
                        let leaf = aot.get(idx).and_then(|t| {
                            if t.len() == 1
                                && let Some((k, item)) = t.iter().next()
                                && let Some(p) = item.as_str()
                            {
                                return Some((k.to_string(), normalize_rel_path(p)));
                            }
                            None
                        });
                        if let Some((title, rel_path)) = leaf {
                            let path_dup = !is_external_url(&rel_path)
                                && !seen_paths.insert(rel_path.to_ascii_lowercase());
                            let title_dup = !seen_titles.insert(title.to_ascii_lowercase());
                            if path_dup || title_dup {
                                aot.remove(idx);
                                report.changes.push(NavChange {
                                    section: "(root)".to_string(),
                                    title,
                                    rel_path,
                                    kind: NavActionKind::Deduplicated,
                                });
                                continue;
                            }
                        }
                        idx += 1;
                    }
                }
            }
            _ => {
                if let Some(arr) = resolve_toml_array_mut(&mut doc, sec) {
                    let mut keep_indices = Vec::new();
                    let mut removed = false;
                    for (idx, val) in arr.iter().enumerate() {
                        if let Some((title, rel_path)) = extract_toml_leaf(val) {
                            let path_dup = !is_external_url(&rel_path)
                                && !seen_paths.insert(rel_path.to_ascii_lowercase());
                            let title_dup = !seen_titles.insert(title.to_ascii_lowercase());
                            if path_dup || title_dup {
                                report.changes.push(NavChange {
                                    section: section_name.clone(),
                                    title,
                                    rel_path,
                                    kind: NavActionKind::Deduplicated,
                                });
                                removed = true;
                                continue;
                            }
                        }
                        keep_indices.push(idx);
                    }
                    if removed {
                        let kept: Vec<toml_edit::Value> = keep_indices
                            .into_iter()
                            .filter_map(|i| arr.get(i).cloned())
                            .collect();
                        let trailing = arr.trailing().clone();
                        let trailing_comma = arr.trailing_comma();
                        arr.clear();
                        for v in kept {
                            arr.push_formatted(v);
                        }
                        arr.set_trailing_comma(trailing_comma);
                        arr.set_trailing(trailing);
                    }
                }
            }
        }
    }

    report.modified = !report.changes.is_empty();
    if !report.modified {
        return Ok((content.to_string(), report));
    }
    Ok((doc.to_string(), report))
}

fn dedupe_yaml_items(
    items: &mut Vec<YamlNavItem>,
    cur_path: &mut Vec<String>,
    seen_paths: &mut HashSet<String>,
    changes: &mut Vec<NavChange>,
) {
    let section_name = if cur_path.is_empty() {
        "(root)".to_string()
    } else {
        cur_path.join(" > ")
    };
    let mut seen_titles: HashSet<String> = HashSet::new();
    let mut kept = Vec::with_capacity(items.len());
    for item in items.drain(..) {
        match item {
            YamlNavItem::Leaf {
                indent,
                title,
                path,
                raw_line,
            } => {
                let norm = normalize_rel_path(&path);
                let path_dup =
                    !is_external_url(&norm) && !seen_paths.insert(norm.to_ascii_lowercase());
                let title_dup = !seen_titles.insert(title.to_ascii_lowercase());
                if path_dup || title_dup {
                    changes.push(NavChange {
                        section: section_name.clone(),
                        title,
                        rel_path: norm,
                        kind: NavActionKind::Deduplicated,
                    });
                    continue;
                }
                kept.push(YamlNavItem::Leaf {
                    indent,
                    title,
                    path,
                    raw_line,
                });
            }
            YamlNavItem::Section {
                indent,
                title,
                header_line,
                was_inline_empty,
                mut children,
            } => {
                cur_path.push(title.clone());
                dedupe_yaml_items(&mut children, cur_path, seen_paths, changes);
                cur_path.pop();
                kept.push(YamlNavItem::Section {
                    indent,
                    title,
                    header_line,
                    was_inline_empty,
                    children,
                });
            }
            other => kept.push(other),
        }
    }
    *items = kept;
}

fn dedupe_yaml_nav_str(content: &str) -> Result<(String, NavSyncReport), String> {
    let mut parsed = parse_yaml_nav_doc(content)?;
    let mut report = NavSyncReport::default();
    let mut seen_paths: HashSet<String> = HashSet::new();
    dedupe_yaml_items(
        &mut parsed.items,
        &mut Vec::new(),
        &mut seen_paths,
        &mut report.changes,
    );
    report.modified = !report.changes.is_empty();
    if !report.modified {
        return Ok((content.to_string(), report));
    }

    let mut out_lines = Vec::new();
    out_lines.extend(parsed.before_nav);
    out_lines.push(parsed.nav_header_line);
    render_yaml_items(&parsed.items, &mut out_lines);
    out_lines.extend(parsed.after_nav);

    let mut rendered = out_lines.join(parsed.line_ending);
    if parsed.trailing_newline {
        rendered.push_str(parsed.line_ending);
    }
    Ok((rendered, report))
}

/// Run the standalone `cook-docs nav <audit|prune|dedupe|sync>` CLI subcommand.
/// Returns `Ok(true)` when healthy/successful, `Ok(false)` when `audit` fails health checks.
pub fn run_nav_command(
    action: crate::config::NavSubcommand,
    config: &crate::types::Config,
    json: bool,
    writer: &mut dyn std::io::Write,
) -> Result<bool, String> {
    if config.nav_file.trim().is_empty() {
        return Err(
            "No nav_file configured (pass --nav-file <PATH> or set nav_file in config)".to_string(),
        );
    }
    let nav_path = PathBuf::from(config.nav_file.trim());
    let output_dir_override = docs_root_override(&config.output_dir);
    let discover_recipes = |require_dir: bool| -> Result<Vec<PathBuf>, String> {
        let search_root = crate::resolve_search_root(&config.recipe_search_root);
        if !config.recipe_files.is_empty() {
            crate::cook::resolve_recipe_paths(&search_root, config)
        } else if search_root.is_dir() {
            Ok(crate::cook::find_recipe_file_paths(
                &search_root.to_string_lossy(),
                &config.ignore_file,
            ))
        } else if require_dir {
            Err(format!(
                "Recipe search root does not exist or is not a directory: {}",
                search_root.display()
            ))
        } else {
            Ok(Vec::new())
        }
    };

    match action {
        crate::config::NavSubcommand::Audit {
            strict,
            include_unbacked_docs,
            ignore_rules,
            strict_only,
            ignore_unbacked,
        } => {
            let recipes = discover_recipes(false)?;
            let expected = expected_nav_entries(&recipes, config, &nav_path);
            let docs_dir_hint = read_nav_docs_dir(&nav_path);
            let scan_dir = include_unbacked_docs.then(|| {
                resolve_nav_docs_root_with_override(
                    &nav_path,
                    docs_dir_hint.as_deref(),
                    output_dir_override,
                )
            });
            let mut combined_ignore = config.nav_ignore.clone();
            combined_ignore.extend(ignore_unbacked);
            let mut audit = audit_nav_file_with_root(
                &nav_path,
                &expected,
                output_dir_override,
                scan_dir.as_deref(),
                &combined_ignore,
            )?;
            let rule_ignored = |rule: &str, kind: &str| {
                ignore_rules
                    .iter()
                    .any(|sel| nav_rule_matches_selector(rule, kind, sel))
            };
            if rule_ignored("nav_broken", "broken") {
                audit.broken_entries.clear();
            }
            if rule_ignored("nav_duplicate", "duplicate") {
                audit.duplicate_entries.clear();
            }
            if rule_ignored("nav_missing", "missing") {
                audit.missing_entries.clear();
            }
            if rule_ignored("nav_unbacked", "unbacked") {
                audit.unbacked_docs.clear();
            }
            let rule_strict = |rule: &str, kind: &str| {
                strict
                    || strict_only
                        .iter()
                        .any(|sel| nav_rule_matches_selector(rule, kind, sel))
            };
            let healthy = audit.broken_entries.is_empty()
                && !(rule_strict("nav_duplicate", "duplicate")
                    && !audit.duplicate_entries.is_empty())
                && !(rule_strict("nav_missing", "missing") && !audit.missing_entries.is_empty())
                && !(rule_strict("nav_unbacked", "unbacked") && !audit.unbacked_docs.is_empty());
            if json {
                let payload = serde_json::json!({
                    "action": "audit",
                    "nav_file": nav_path,
                    "healthy": healthy,
                    "sections_count": audit.sections_count,
                    "total_entries": audit.total_entries,
                    "broken_entries": audit.broken_entries,
                    "duplicate_entries": audit.duplicate_entries,
                    "missing_entries": audit.missing_entries,
                    "unbacked_docs": audit.unbacked_docs,
                });
                let rendered = serde_json::to_string_pretty(&payload)
                    .map_err(|e| format!("Failed to serialize nav audit report: {e}"))?;
                writeln!(writer, "{rendered}")
                    .map_err(|e| format!("Failed to write output: {e}"))?;
            } else {
                writeln!(
                    writer,
                    "Nav audit: {} ({} entries, {} sections, {} broken, {} duplicate, {} missing, {} unbacked)",
                    nav_path.display(),
                    audit.total_entries,
                    audit.sections_count,
                    audit.broken_entries.len(),
                    audit.duplicate_entries.len(),
                    audit.missing_entries.len(),
                    audit.unbacked_docs.len()
                )
                .map_err(|e| format!("Failed to write output: {e}"))?;
                for b in &audit.broken_entries {
                    writeln!(
                        writer,
                        "  [ERROR] broken: '{}' -> '{}' ({})",
                        b.title, b.rel_path, b.section
                    )
                    .map_err(|e| format!("Failed to write output: {e}"))?;
                }
                for d in &audit.duplicate_entries {
                    writeln!(
                        writer,
                        "  [WARN] duplicate: '{}' -> '{}' ({})",
                        d.title, d.rel_path, d.section
                    )
                    .map_err(|e| format!("Failed to write output: {e}"))?;
                }
                for m in &audit.missing_entries {
                    writeln!(
                        writer,
                        "  [WARN] missing: '{}' -> '{}'",
                        m.title, m.rel_path
                    )
                    .map_err(|e| format!("Failed to write output: {e}"))?;
                }
                for u in &audit.unbacked_docs {
                    writeln!(writer, "  [WARN] unbacked: '{}'", u)
                        .map_err(|e| format!("Failed to write output: {e}"))?;
                }
            }
            Ok(healthy)
        }
        crate::config::NavSubcommand::Prune { .. }
        | crate::config::NavSubcommand::Dedupe
        | crate::config::NavSubcommand::Sync { .. } => {
            let (action_name, report) = match action {
                crate::config::NavSubcommand::Prune { include_index } => (
                    "prune",
                    prune_nav_file_with_options(
                        &nav_path,
                        config.dry_run,
                        include_index,
                        output_dir_override,
                    )?,
                ),
                crate::config::NavSubcommand::Dedupe => {
                    ("dedupe", dedupe_nav_file(&nav_path, config.dry_run)?)
                }
                crate::config::NavSubcommand::Sync {
                    prune,
                    include_index,
                } => {
                    let recipes = discover_recipes(true)?;
                    let expected = expected_nav_entries(&recipes, config, &nav_path);
                    (
                        "sync",
                        sync_nav_entries_with_options(
                            &nav_path,
                            &expected,
                            config.dry_run,
                            prune || config.prune_nav,
                            include_index,
                            output_dir_override,
                        )?,
                    )
                }
                crate::config::NavSubcommand::Audit { .. } => unreachable!(),
            };
            if json {
                let payload = serde_json::json!({
                    "action": action_name,
                    "nav_file": nav_path,
                    "dry_run": config.dry_run,
                    "modified": report.modified,
                    "changes": report.changes,
                    "unmatched": report.unmatched,
                    "preserved_broken": report.preserved_broken,
                });
                let rendered = serde_json::to_string_pretty(&payload)
                    .map_err(|e| format!("Failed to serialize nav report: {e}"))?;
                writeln!(writer, "{rendered}")
                    .map_err(|e| format!("Failed to write output: {e}"))?;
            } else {
                let prefix = if config.dry_run { "[dry-run] " } else { "" };
                for c in &report.changes {
                    writeln!(
                        writer,
                        "{prefix}{}: '{}' -> '{}' ({})",
                        c.kind.verb(),
                        c.title,
                        c.rel_path,
                        c.section
                    )
                    .map_err(|e| format!("Failed to write output: {e}"))?;
                }
                for p in &report.preserved_broken {
                    writeln!(
                        writer,
                        "{prefix}preserved (index page; pass --include-index to prune): '{}' -> '{}' ({})",
                        p.title, p.rel_path, p.section
                    )
                    .map_err(|e| format!("Failed to write output: {e}"))?;
                }
                if report.preserved_broken.is_empty() {
                    writeln!(
                        writer,
                        "{prefix}nav {action_name}: {} change(s), {} unmatched (modified: {})",
                        report.changes.len(),
                        report.unmatched.len(),
                        report.modified
                    )
                    .map_err(|e| format!("Failed to write output: {e}"))?;
                } else {
                    writeln!(
                        writer,
                        "{prefix}nav {action_name}: {} change(s), {} unmatched, {} preserved (modified: {})",
                        report.changes.len(),
                        report.unmatched.len(),
                        report.preserved_broken.len(),
                        report.modified
                    )
                    .map_err(|e| format!("Failed to write output: {e}"))?;
                }
            }
            Ok(true)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_toml_array_of_tables_insert_sort_and_preserve_comments() {
        let input = r#"[project]
site_name = "Recipes"

# Top navigation comment
[[project.nav]]
Home = "index.md"

[[project.nav]]
"Cookies & Bars" = [
  { "Almond Biscotti" = "cookies-and-bars/almond-biscotti.md" },
  { "Snickerdoodles" = "cookies-and-bars/snickerdoodles.md" },
]

[project.theme]
name = "material"
"#;

        let entries = vec![NavEntry {
            title: "Date Brownies".to_string(),
            rel_path: "cookies-and-bars/date-brownies.md".to_string(),
        }];

        let (out, report) = sync_toml_nav_str(input, &entries).unwrap();
        assert!(report.modified);
        assert!(report.unmatched.is_empty());
        assert_eq!(report.changes.len(), 1);
        assert_eq!(report.changes[0].kind, NavActionKind::Added);
        assert_eq!(report.changes[0].section, "Cookies & Bars");

        let expected = r#"[project]
site_name = "Recipes"

# Top navigation comment
[[project.nav]]
Home = "index.md"

[[project.nav]]
"Cookies & Bars" = [
  { "Almond Biscotti" = "cookies-and-bars/almond-biscotti.md" },
  { "Date Brownies" = "cookies-and-bars/date-brownies.md" },
  { "Snickerdoodles" = "cookies-and-bars/snickerdoodles.md" },
]

[project.theme]
name = "material"
"#;
        assert_eq!(out, expected);

        // Idempotent second run
        let (out2, report2) = sync_toml_nav_str(&out, &entries).unwrap();
        assert!(!report2.modified);
        assert!(report2.changes.is_empty());
        assert_eq!(out2, out);
    }

    #[test]
    fn test_toml_nested_subcategories_and_flattened_parent() {
        let input = r#"[project]
site_name = "Recipes"

[[project.nav]]
Desserts = [
  { "Apple Cake" = "desserts/cake/apple-cake.md" },
  { "Banana Pudding" = "desserts/banana-pudding.md" },
]

[[project.nav]]
Ingredients = [
  { "Butter" = [
    { "Almond Butter" = "ingredients/butter/almond-butter.md" },
    { "Ghee" = "ingredients/butter/ghee.md" },
  ] },
  { "Pastry Dough" = [] },
  { "Apple Butter" = "ingredients/apple-butter.md" },
  { "Yogurt" = "ingredients/yogurt.md" },
]
"#;

        let entries = vec![
            NavEntry {
                title: "Clarified Butter".to_string(),
                rel_path: "ingredients/butter/clarified-butter.md".to_string(),
            },
            NavEntry {
                title: "All-Butter Pie Crust".to_string(),
                rel_path: "ingredients/pastry-dough/all-butter-pie-crust.md".to_string(),
            },
            NavEntry {
                title: "Buttermilk".to_string(),
                rel_path: "ingredients/buttermilk.md".to_string(),
            },
            NavEntry {
                title: "Key Lime Pie".to_string(),
                rel_path: "desserts/pie/key-lime-pie.md".to_string(),
            },
        ];

        let (out, report) = sync_toml_nav_str(input, &entries).unwrap();
        assert!(report.modified);
        assert!(report.unmatched.is_empty());
        assert_eq!(report.changes.len(), 4);

        // Verify exact placements and preserved sub-sections
        assert!(out.contains(
            "  { \"Butter\" = [\n    { \"Almond Butter\" = \"ingredients/butter/almond-butter.md\" },\n    { \"Clarified Butter\" = \"ingredients/butter/clarified-butter.md\" },\n    { \"Ghee\" = \"ingredients/butter/ghee.md\" },\n  ] },"
        ));
        assert!(out.contains(
            "  { \"Pastry Dough\" = [\n    { \"All-Butter Pie Crust\" = \"ingredients/pastry-dough/all-butter-pie-crust.md\" },\n  ] },"
        ));
        let idx_butter_sec = out.find("{ \"Butter\" = [").unwrap();
        let idx_apple = out.find("{ \"Apple Butter\"").unwrap();
        let idx_buttermilk = out.find("{ \"Buttermilk\"").unwrap();
        let idx_yogurt = out.find("{ \"Yogurt\"").unwrap();
        assert!(
            idx_butter_sec < idx_apple && idx_apple < idx_buttermilk && idx_buttermilk < idx_yogurt
        );
        assert!(out.contains("{ \"Key Lime Pie\" = \"desserts/pie/key-lime-pie.md\" },"));

        // Must remain valid TOML
        assert!(out.parse::<toml_edit::DocumentMut>().is_ok());
    }

    #[test]
    fn test_toml_inline_project_nav_and_deduplication() {
        let input = r#"[project]
site_name = "Recipes"
nav = [
    { "Home" = "index.md" },
    { "Breads" = [
        { "Sourdough" = "breads/sourdough.md" },
        { "Bagels" = "breads/bagels.md" },
        { "Bagels" = "breads/bagels.md" },
    ] },
]
"#;

        let entries = vec![NavEntry {
            title: "Brioche".to_string(),
            rel_path: "breads/brioche.md".to_string(),
        }];

        let (out, report) = sync_toml_nav_str(input, &entries).unwrap();
        assert!(report.modified);
        assert_eq!(out.matches("breads/bagels.md").count(), 1);
        assert!(
            report
                .changes
                .iter()
                .any(|c| c.kind == NavActionKind::Deduplicated && c.title == "Bagels")
        );
        assert!(
            report
                .changes
                .iter()
                .any(|c| c.kind == NavActionKind::Added && c.title == "Brioche")
        );
        let idx_bagels = out.find("Bagels").unwrap();
        let idx_brioche = out.find("Brioche").unwrap();
        let idx_sourdough = out.find("Sourdough").unwrap();
        assert!(idx_bagels < idx_brioche && idx_brioche < idx_sourdough);
    }

    #[test]
    fn test_yaml_mkdocs_nested_comments_python_tags_dedupe_and_idempotency() {
        let input = r#"site_name: My Recipes
markdown_extensions:
  - pymdownx.emoji:
      emoji_index: !!python/name:material.extensions.emoji.twemoji

# Main Navigation
nav:
  - Home: index.md
  - Breads:
      - Sourdough: breads/sourdough.md
      - Bagels: breads/bagels.md
      - Bagels: breads/bagels.md
  - Ingredients:
      - Butter:
          - Almond Butter: ingredients/butter/almond-butter.md
          - Ghee: ingredients/butter/ghee.md
      - Pastry Dough: []
      - Apple Butter: ingredients/apple-butter.md

# Theme settings
theme:
  name: material
"#;

        let entries = vec![
            NavEntry {
                title: "Brioche".to_string(),
                rel_path: "breads/brioche.md".to_string(),
            },
            NavEntry {
                title: "Clarified Butter".to_string(),
                rel_path: "ingredients/butter/clarified-butter.md".to_string(),
            },
            NavEntry {
                title: "Pie Crust: Flaky".to_string(),
                rel_path: "ingredients/pastry-dough/pie-crust-flaky.md".to_string(),
            },
            NavEntry {
                title: "Buttermilk".to_string(),
                rel_path: "ingredients/buttermilk.md".to_string(),
            },
        ];

        let (out, report) = sync_yaml_nav_str(input, &entries).unwrap();
        assert!(report.modified);
        assert!(report.unmatched.is_empty());
        assert!(out.contains("!!python/name:material.extensions.emoji.twemoji"));
        assert!(out.contains("# Main Navigation"));
        assert!(out.contains("# Theme settings"));
        assert_eq!(out.matches("breads/bagels.md").count(), 1);
        assert!(out.contains("      - Bagels: breads/bagels.md\n      - Brioche: breads/brioche.md\n      - Sourdough: breads/sourdough.md"));
        assert!(out.contains("          - Almond Butter: ingredients/butter/almond-butter.md\n          - Clarified Butter: ingredients/butter/clarified-butter.md\n          - Ghee: ingredients/butter/ghee.md"));
        assert!(out.contains("      - Pastry Dough:\n          - \"Pie Crust: Flaky\": ingredients/pastry-dough/pie-crust-flaky.md"));
        assert!(out.contains("      - Apple Butter: ingredients/apple-butter.md\n      - Buttermilk: ingredients/buttermilk.md"));

        // Second run is completely idempotent
        let (out2, report2) = sync_yaml_nav_str(&out, &entries).unwrap();
        assert!(!report2.modified);
        assert!(report2.changes.is_empty());
        assert_eq!(out2, out);
    }

    #[test]
    fn test_sibling_subcategory_does_not_steal_unknown_subcategory() {
        let input = r#"[project]
site_name = "Recipes"

[[project.nav]]
Ingredients = [
  { "Butter" = [
    { "Almond Butter" = "ingredients/butter/almond-butter.md" },
  ] },
]
"#;
        let entries = vec![NavEntry {
            title: "Ricotta".to_string(),
            rel_path: "ingredients/cheese/ricotta.md".to_string(),
        }];
        let (out, report) = sync_toml_nav_str(input, &entries).unwrap();
        assert!(report.modified);
        assert_eq!(report.changes[0].section, "Ingredients");
        assert!(out.contains("  { \"Ricotta\" = \"ingredients/cheese/ricotta.md\" },"));
    }

    #[test]
    fn test_unmatched_category_is_reported_without_modifying_file() {
        let input = r#"[project]
site_name = "Recipes"

[[project.nav]]
Breads = [
  { "Bagels" = "breads/bagels.md" },
]
"#;
        let entries = vec![NavEntry {
            title: "Popcorn".to_string(),
            rel_path: "snacks/popcorn.md".to_string(),
        }];
        let (out, report) = sync_toml_nav_str(input, &entries).unwrap();
        assert!(!report.modified);
        assert_eq!(report.unmatched.len(), 1);
        assert_eq!(report.unmatched[0].title, "Popcorn");
        assert_eq!(out, input);
    }

    #[test]
    fn test_sync_nav_file_dry_run_does_not_modify_disk() {
        let dir = std::env::temp_dir().join(format!(
            "cook_docs_nav_dry_run_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(dir.join("docs/breads")).unwrap();
        let nav_path = dir.join("zensical.toml");
        let original = r#"[project]
site_name = "Test"

[[project.nav]]
Breads = [
  { "Bagels" = "breads/bagels.md" },
]
"#;
        fs::write(&nav_path, original).unwrap();

        let mut recipe = Recipe {
            steps: Vec::new(),
            sections: Vec::new(),
            notes: Vec::new(),
            ingredients: Vec::new(),
            cookware: Vec::new(),
            metadata: std::collections::HashMap::new(),
            frontmatter: BTreeMap::new(),
            config: crate::types::Config {
                output_dir: dir.join("docs").to_string_lossy().to_string(),
                nav_file: nav_path.to_string_lossy().to_string(),
                dry_run: true,
                ..crate::types::Config::default()
            },
            info: crate::types::Info {
                image_file_name: String::new(),
                image_file_path: String::new(),
                image_slug: String::new(),
                image_url: String::new(),
                new_recipe_file_path: dir
                    .join("docs/breads/brioche.md")
                    .to_string_lossy()
                    .to_string(),
                recipe_name: "Brioche".to_string(),
                recipe_slug: "brioche".to_string(),
                recipe_file_path: dir
                    .join("cook/breads/Brioche.cook")
                    .to_string_lossy()
                    .to_string(),
                rel_root: "..".to_string(),
                categories: vec!["breads".to_string()],
                default_tags: Vec::new(),
                tags: Vec::new(),
            },
        };

        let dry_report = sync_nav_file(&nav_path, std::slice::from_ref(&recipe), true).unwrap();
        assert!(dry_report.modified);
        assert_eq!(dry_report.changes.len(), 1);
        assert_eq!(fs::read_to_string(&nav_path).unwrap(), original);

        recipe.config.dry_run = false;
        let real_report = sync_nav_file(&nav_path, std::slice::from_ref(&recipe), false).unwrap();
        assert!(real_report.modified);
        let updated = fs::read_to_string(&nav_path).unwrap();
        assert!(updated.contains("{ \"Brioche\" = \"breads/brioche.md\" },"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_cross_section_move_prune_and_audit_toml_and_yaml() {
        let dir = std::env::temp_dir().join(format!("cook_docs_nav_wave5_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let docs = dir.join("docs");
        fs::create_dir_all(docs.join("breads")).unwrap();
        fs::create_dir_all(docs.join("pastries")).unwrap();
        fs::write(docs.join("index.md"), "# Home\n").unwrap();
        fs::write(docs.join("pastries/brioche.md"), "# Brioche\n").unwrap();
        fs::write(docs.join("breads/sourdough.md"), "# Sourdough\n").unwrap();

        // TOML nav with stale moved Brioche, broken deleted entry, and duplicate sourdough
        let toml_path = dir.join("zensical.toml");
        fs::write(
            &toml_path,
            r#"[project]
name = "Recipes"
docs_dir = "docs"
nav = [
  { "Home" = "index.md" },
  { "Breads" = [
    { "Brioche" = "breads/brioche.md" },
    { "Ghost" = "breads/ghost.md" },
    { "Sourdough" = "breads/sourdough.md" },
  ] },
  { "Pastries" = [
    { "Sourdough" = "breads/sourdough.md" },
  ] },
  { "External" = "https://example.com" },
]
"#,
        )
        .unwrap();

        let audit = audit_nav_file(
            &toml_path,
            &[
                NavEntry {
                    title: "Brioche".into(),
                    rel_path: "pastries/brioche.md".into(),
                },
                NavEntry {
                    title: "Missing".into(),
                    rel_path: "pastries/missing.md".into(),
                },
            ],
        )
        .unwrap();
        assert_eq!(audit.broken_entries.len(), 2);
        assert_eq!(audit.duplicate_entries.len(), 1);
        assert_eq!(audit.missing_entries.len(), 2);

        let moved_recipe = vec![NavEntry {
            title: "Brioche".into(),
            rel_path: "pastries/brioche.md".into(),
        }];
        let (synced, rep) = sync_toml_nav_str_with_options(
            &fs::read_to_string(&toml_path).unwrap(),
            &moved_recipe,
            Some(&docs),
            true,
        )
        .unwrap();
        assert!(rep.modified);
        assert!(!synced.contains("breads/brioche.md"), "synced:\n{synced}");
        assert!(!synced.contains("breads/ghost.md"), "synced:\n{synced}");
        assert!(synced.contains("pastries/brioche.md"), "synced:\n{synced}");
        assert!(synced.contains("index.md"), "synced:\n{synced}");
        assert!(synced.contains("https://example.com"), "synced:\n{synced}");

        // YAML equivalent check
        let yaml_path = dir.join("mkdocs.yml");
        fs::write(
            &yaml_path,
            "\
site_name: Recipes
docs_dir: docs
nav:
  - Home: index.md
  - Breads:
      - Brioche: breads/brioche.md
      - Ghost: breads/ghost.md
  - Pastries:
      - Tart: pastries/tart.md
",
        )
        .unwrap();
        let (yaml_synced, yaml_rep) = sync_yaml_nav_str_with_options(
            &fs::read_to_string(&yaml_path).unwrap(),
            &moved_recipe,
            Some(&docs),
            true,
        )
        .unwrap();
        assert!(yaml_rep.modified);
        assert!(!yaml_synced.contains("breads/brioche.md"), "{yaml_synced}");
        assert!(!yaml_synced.contains("breads/ghost.md"), "{yaml_synced}");
        assert!(!yaml_synced.contains("pastries/tart.md"), "{yaml_synced}");
        assert!(yaml_synced.contains("pastries/brioche.md"), "{yaml_synced}");

        let yaml_audit = audit_nav_file(&yaml_path, &moved_recipe).unwrap();
        assert_eq!(yaml_audit.broken_entries.len(), 3);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_wave3_dedupe_prune_and_unbacked_audit_toml_and_yaml() {
        let dir = std::env::temp_dir().join(format!("cook_docs_nav_wave3_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let docs = dir.join("docs");
        fs::create_dir_all(docs.join("breads")).unwrap();
        fs::create_dir_all(docs.join("pastries")).unwrap();
        fs::create_dir_all(docs.join("notes")).unwrap();
        fs::write(docs.join("index.md"), "# Home\n").unwrap();
        fs::write(docs.join("breads/sourdough.md"), "# Sourdough\n").unwrap();
        fs::write(docs.join("pastries/tart.md"), "# Tart\n").unwrap();
        fs::write(docs.join("notes/unlinked.md"), "# Unlinked\n").unwrap();

        // TOML: within-section dup, cross-section dup, broken entry, unbacked doc
        let toml_path = dir.join("zensical.toml");
        let toml_src = "\
[project]
docs_dir = \"docs\"
nav = [
  { Home = \"index.md\" },
  { Breads = [
    { Sourdough = \"breads/sourdough.md\" },
    { Sourdough = \"breads/sourdough.md\" },
    { Ghost = \"breads/ghost.md\" },
  ] },
  { Pastries = [
    { \"Sourdough Copy\" = \"breads/sourdough.md\" },
    { Tart = \"pastries/tart.md\" },
  ] },
]
";
        fs::write(&toml_path, toml_src).unwrap();

        let audit_unbacked = audit_nav_file_with_options(&toml_path, &[], Some(&docs)).unwrap();
        assert_eq!(audit_unbacked.duplicate_entries.len(), 2);
        assert_eq!(audit_unbacked.broken_entries.len(), 1);
        assert_eq!(audit_unbacked.unbacked_docs, vec!["notes/unlinked.md"]);

        // Dry-run dedupe does not modify disk
        let dry_dedupe = dedupe_nav_file(&toml_path, true).unwrap();
        assert!(dry_dedupe.modified);
        assert_eq!(dry_dedupe.changes.len(), 2);
        assert_eq!(fs::read_to_string(&toml_path).unwrap(), toml_src);

        // Apply dedupe removes both within-section and cross-section duplicates
        let real_dedupe = dedupe_nav_file(&toml_path, false).unwrap();
        assert!(real_dedupe.modified);
        let after_dedupe = audit_nav_file(&toml_path, &[]).unwrap();
        assert!(after_dedupe.duplicate_entries.is_empty());
        assert_eq!(after_dedupe.broken_entries.len(), 1);

        // Dry-run + apply prune removes broken Ghost entry
        let dry_prune = prune_nav_file(&toml_path, true).unwrap();
        assert!(dry_prune.modified);
        assert!(fs::read_to_string(&toml_path).unwrap().contains("ghost.md"));
        let real_prune = prune_nav_file(&toml_path, false).unwrap();
        assert!(real_prune.modified);
        let after_prune = audit_nav_file(&toml_path, &[]).unwrap();
        assert!(after_prune.broken_entries.is_empty());
        assert!(after_prune.duplicate_entries.is_empty());

        // YAML equivalent preserves comments and removes duplicates
        let yaml_path = dir.join("mkdocs.yml");
        let yaml_src = "\
site_name: Recipes
docs_dir: docs
nav:
  - Home: index.md
  # keep comment
  - Breads:
      - Sourdough: breads/sourdough.md
      - Sourdough: breads/sourdough.md
  - Pastries:
      - Sourdough Copy: breads/sourdough.md
      - Tart: pastries/tart.md
";
        fs::write(&yaml_path, yaml_src).unwrap();
        let yaml_dry = dedupe_nav_file(&yaml_path, true).unwrap();
        assert!(yaml_dry.modified);
        assert_eq!(fs::read_to_string(&yaml_path).unwrap(), yaml_src);
        let yaml_real = dedupe_nav_file(&yaml_path, false).unwrap();
        assert!(yaml_real.modified);
        assert_eq!(yaml_real.changes.len(), 2);
        let yaml_content = fs::read_to_string(&yaml_path).unwrap();
        assert!(yaml_content.contains("# keep comment"), "{yaml_content}");
        assert!(
            audit_nav_file(&yaml_path, &[])
                .unwrap()
                .duplicate_entries
                .is_empty()
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_wave1_nav_sync_skips_uncompiled_and_preserves_working_paths_and_titles() {
        let dir = std::env::temp_dir().join(format!(
            "cook_docs_nav_wave1_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&dir);

        let cook = dir.join("cook");
        let docs = dir.join("docs");
        fs::create_dir_all(cook.join("main")).unwrap();
        fs::create_dir_all(cook.join("desserts/cake")).unwrap();
        fs::create_dir_all(cook.join("breads")).unwrap();
        fs::create_dir_all(docs.join("main")).unwrap();
        fs::create_dir_all(docs.join("desserts/cake")).unwrap();
        fs::create_dir_all(docs.join("breads")).unwrap();

        fs::write(cook.join("main/Real Dish.cook"), "Cook @salt{1%tsp}.\n").unwrap();
        fs::write(
            cook.join("main/Uncompiled Dish.cook"),
            "Cook @pepper{1%tsp}.\n",
        )
        .unwrap();
        fs::write(
            cook.join("desserts/cake/Oma's Spekkoek.cook"),
            "Bake @butter{1%cup}.\n",
        )
        .unwrap();
        fs::write(
            cook.join("breads/Big and Bubbly Focaccia.cook"),
            "Bake @flour{500%g}.\n",
        )
        .unwrap();
        fs::write(cook.join("breads/Moved Dish.cook"), "Bake @flour{200%g}.\n").unwrap();

        // Only compiled .md files exist (note omas-spekkoek.md, NOT oma's-spekkoek.md)
        fs::write(docs.join("main/real-dish.md"), "# Real Dish\n").unwrap();
        fs::write(
            docs.join("desserts/cake/omas-spekkoek.md"),
            "# Oma's Spekkoek\n",
        )
        .unwrap();
        fs::write(
            docs.join("breads/big-and-bubbly-focaccia.md"),
            "# Big & Bubbly Focaccia\n",
        )
        .unwrap();
        fs::write(docs.join("breads/moved-dish.md"), "# Moved Dish\n").unwrap();

        let nav_path = dir.join("zensical.toml");
        fs::write(
            &nav_path,
            r#"[project]
site_name = "Recipes"
docs_dir = "docs"

[[project.nav]]
Main = [
  { "Ghost" = "main/ghost.md" },
]

[[project.nav]]
Desserts = [
  { "Oma's Spekkoek" = "desserts/cake/omas-spekkoek.md" },
]

[[project.nav]]
Breads = [
  { "Big & Bubbly Focaccia" = "breads/big-and-bubbly-focaccia.md" },
  { "Moved Dish" = "breads/old-dish.md" },
]
"#,
        )
        .unwrap();

        let config = crate::types::Config {
            recipe_search_root: cook.to_string_lossy().to_string(),
            output_dir: docs.to_string_lossy().to_string(),
            nav_file: nav_path.to_string_lossy().to_string(),
            ..crate::types::Config::default()
        };

        let mut out = Vec::new();
        let ok = run_nav_command(
            crate::config::NavSubcommand::Sync {
                prune: true,
                include_index: false,
            },
            &config,
            false,
            &mut out,
        )
        .unwrap();
        assert!(ok);

        let synced = fs::read_to_string(&nav_path).unwrap();
        assert!(synced.contains("main/real-dish.md"), "synced:\n{synced}");
        assert!(
            !synced.contains("Uncompiled Dish") && !synced.contains("main/uncompiled-dish.md"),
            "uncompiled dish should be skipped:\n{synced}"
        );
        assert!(
            !synced.contains("main/ghost.md"),
            "ghost should be pruned:\n{synced}"
        );
        assert!(
            synced.contains(r#"{ "Oma's Spekkoek" = "desserts/cake/omas-spekkoek.md" }"#),
            "working rel_path should be preserved:\n{synced}"
        );
        assert!(
            !synced.contains("oma's-spekkoek.md"),
            "nonexistent derived slug should not replace working path:\n{synced}"
        );
        assert!(
            synced.contains(r#"{ "Big & Bubbly Focaccia" = "breads/big-and-bubbly-focaccia.md" }"#),
            "curated display title should be preserved:\n{synced}"
        );
        assert!(
            synced.contains(r#"{ "Moved Dish" = "breads/moved-dish.md" }"#)
                && !synced.contains("breads/old-dish.md"),
            "dead old-dish.md should be updated to moved-dish.md:\n{synced}"
        );
        assert!(
            audit_nav_file(&nav_path, &[])
                .unwrap()
                .broken_entries
                .is_empty()
        );

        // Direct sync_nav_entries checks across TOML array, TOML root AoT, and YAML (prune false & true)
        let direct_entries = vec![
            NavEntry {
                title: "Oma's Spekkoek".to_string(),
                rel_path: "desserts/cake/oma's-spekkoek.md".to_string(),
            },
            NavEntry {
                title: "Big and Bubbly Focaccia".to_string(),
                rel_path: "breads/big-and-bubbly-focaccia.md".to_string(),
            },
        ];

        // 1. TOML array sections (reuse zensical.toml after first sync)
        let before_toml = fs::read_to_string(&nav_path).unwrap();
        for prune_nav in [false, true] {
            let rep = sync_nav_entries(&nav_path, &direct_entries, false, prune_nav).unwrap();
            assert!(!rep.modified, "TOML array prune={prune_nav}: {rep:?}");
            assert!(
                rep.changes.is_empty(),
                "TOML array prune={prune_nav}: {rep:?}"
            );
            assert_eq!(fs::read_to_string(&nav_path).unwrap(), before_toml);
        }

        // 2. TOML root [[project.nav]] leaf tables
        let root_aot_path = dir.join("root-aot.toml");
        let root_aot_src = r#"[project]
site_name = "Recipes"
docs_dir = "docs"

[[project.nav]]
"Oma's Spekkoek" = "desserts/cake/omas-spekkoek.md"

[[project.nav]]
"Big & Bubbly Focaccia" = "breads/big-and-bubbly-focaccia.md"
"#;
        fs::write(&root_aot_path, root_aot_src).unwrap();
        for prune_nav in [false, true] {
            let rep = sync_nav_entries(&root_aot_path, &direct_entries, false, prune_nav).unwrap();
            assert!(!rep.modified, "TOML root AoT prune={prune_nav}: {rep:?}");
            assert!(
                rep.changes.is_empty(),
                "TOML root AoT prune={prune_nav}: {rep:?}"
            );
            assert_eq!(fs::read_to_string(&root_aot_path).unwrap(), root_aot_src);
        }

        // 3. YAML (mkdocs.yml)
        let yaml_path = dir.join("mkdocs.yml");
        let yaml_src = "\
site_name: Recipes
docs_dir: docs
nav:
  - Desserts:
      - \"Oma's Spekkoek\": desserts/cake/omas-spekkoek.md
  - Breads:
      - \"Big & Bubbly Focaccia\": breads/big-and-bubbly-focaccia.md
";
        fs::write(&yaml_path, yaml_src).unwrap();
        for prune_nav in [false, true] {
            let rep = sync_nav_entries(&yaml_path, &direct_entries, false, prune_nav).unwrap();
            assert!(!rep.modified, "YAML prune={prune_nav}: {rep:?}");
            assert!(rep.changes.is_empty(), "YAML prune={prune_nav}: {rep:?}");
            assert_eq!(fs::read_to_string(&yaml_path).unwrap(), yaml_src);
        }

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_wave2_nav_audit_ignore_rule_strict_only_and_unbacked_globs() {
        let dir = std::env::temp_dir().join(format!(
            "cook_docs_nav_wave2_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&dir);

        let cook = dir.join("cook");
        let docs = dir.join("docs");
        fs::create_dir_all(cook.join("breads")).unwrap();
        fs::create_dir_all(docs.join("breads")).unwrap();
        fs::create_dir_all(docs.join("sub")).unwrap();
        fs::create_dir_all(docs.join("notes")).unwrap();
        fs::create_dir_all(docs.join("drafts")).unwrap();

        fs::write(cook.join("breads/Sourdough.cook"), "Mix @flour{500%g}.\n").unwrap();
        fs::write(cook.join("breads/Missing.cook"), "Mix @water{300%g}.\n").unwrap();

        fs::write(docs.join("README.md"), "# Docs\n").unwrap();
        fs::write(docs.join("sub/README.md"), "# Sub\n").unwrap();
        fs::write(docs.join("notes/unlinked.md"), "# Note\n").unwrap();
        fs::write(docs.join("drafts/wip.draft.md"), "# Draft\n").unwrap();
        fs::write(docs.join("breads/sourdough.md"), "# Sourdough\n").unwrap();
        fs::write(docs.join("breads/orphan.md"), "# Orphan\n").unwrap();

        let nav_path = dir.join("zensical.toml");
        fs::write(
            &nav_path,
            r#"[project]
docs_dir = "docs"
nav = [
  { Breads = [
    { Sourdough = "breads/sourdough.md" },
    { Sourdough = "breads/sourdough.md" },
  ] },
]
"#,
        )
        .unwrap();

        // README.md and sub/README.md are ignored by default; globs ignore notes/** and *.draft.md
        let audit = audit_nav_file_with_ignore(
            &nav_path,
            &[],
            Some(&docs),
            &["notes/**".to_string(), "*.draft.md".to_string()],
        )
        .unwrap();
        assert_eq!(audit.unbacked_docs, vec!["breads/orphan.md"]);

        // Write compiled doc for Missing.cook so run_nav_command reports it as nav_missing (not uncompiled)
        fs::write(docs.join("breads/missing.md"), "# Missing\n").unwrap();

        let config = crate::types::Config {
            recipe_search_root: cook.to_string_lossy().to_string(),
            output_dir: docs.to_string_lossy().to_string(),
            nav_file: nav_path.to_string_lossy().to_string(),
            ..crate::types::Config::default()
        };

        // --ignore-rule nav_missing removes missing_entries; --strict-only nav_duplicate fails
        let mut out = Vec::new();
        let ok = run_nav_command(
            crate::config::NavSubcommand::Audit {
                strict: false,
                include_unbacked_docs: true,
                ignore_rules: vec!["nav_missing".to_string()],
                strict_only: vec!["nav_duplicate".to_string()],
                ignore_unbacked: vec!["notes/**".to_string(), "*.draft.md".to_string()],
            },
            &config,
            true,
            &mut out,
        )
        .unwrap();
        assert!(!ok);
        let json: serde_json::Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(json["healthy"], false);
        assert_eq!(json["missing_entries"], serde_json::json!([]));
        assert_eq!(json["duplicate_entries"].as_array().unwrap().len(), 1);
        assert_eq!(
            json["unbacked_docs"],
            serde_json::json!(["breads/orphan.md"])
        );

        // Ignoring duplicate lets --strict-only nav_duplicate pass even with missing/unbacked
        out.clear();
        let ok = run_nav_command(
            crate::config::NavSubcommand::Audit {
                strict: false,
                include_unbacked_docs: true,
                ignore_rules: vec!["nav_duplicate".to_string()],
                strict_only: vec!["nav_duplicate".to_string()],
                ignore_unbacked: Vec::new(),
            },
            &config,
            true,
            &mut out,
        )
        .unwrap();
        assert!(ok);

        // --strict passes when missing/duplicate ignored and all unbacked docs covered by globs
        out.clear();
        let ok = run_nav_command(
            crate::config::NavSubcommand::Audit {
                strict: true,
                include_unbacked_docs: true,
                ignore_rules: vec!["nav_missing".to_string(), "nav_duplicate".to_string()],
                strict_only: Vec::new(),
                ignore_unbacked: vec![
                    "notes/**".to_string(),
                    "*.draft.md".to_string(),
                    "breads/orphan.md".to_string(),
                ],
            },
            &config,
            true,
            &mut out,
        )
        .unwrap();
        assert!(ok);
        let json: serde_json::Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(json["healthy"], true);
        assert_eq!(json["broken_entries"], serde_json::json!([]));
        assert_eq!(json["duplicate_entries"], serde_json::json!([]));
        assert_eq!(json["missing_entries"], serde_json::json!([]));
        assert_eq!(json["unbacked_docs"], serde_json::json!([]));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_issue_147_audit_skips_uncompiled_cook_files() {
        let dir = std::env::temp_dir().join(format!(
            "cook_docs_issue_147_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&dir);

        let cook = dir.join("cook");
        let docs = dir.join("docs");
        fs::create_dir_all(cook.join("breads")).unwrap();
        fs::create_dir_all(docs.join("breads")).unwrap();

        fs::write(cook.join("breads/Sourdough.cook"), "Mix @flour{500%g}.\n").unwrap();
        fs::write(cook.join("breads/Uncompiled.cook"), "Mix @water{300%g}.\n").unwrap();
        fs::write(
            cook.join("breads/CompiledMissing.cook"),
            "Mix @salt{1%tsp}.\n",
        )
        .unwrap();
        fs::write(docs.join("breads/sourdough.md"), "# Sourdough\n").unwrap();
        fs::write(
            docs.join("breads/compiledmissing.md"),
            "# CompiledMissing\n",
        )
        .unwrap();

        let nav_path = dir.join("zensical.toml");
        fs::write(
            &nav_path,
            r#"[project]
docs_dir = "docs"
nav = [
  { Breads = [
    { Sourdough = "breads/sourdough.md" },
  ] },
]
"#,
        )
        .unwrap();

        let config = crate::types::Config {
            recipe_search_root: cook.to_string_lossy().to_string(),
            output_dir: docs.to_string_lossy().to_string(),
            nav_file: nav_path.to_string_lossy().to_string(),
            ..crate::types::Config::default()
        };

        // Audit reports CompiledMissing (rendered .md exists) and skips Uncompiled
        let mut out = Vec::new();
        let ok = run_nav_command(
            crate::config::NavSubcommand::Audit {
                strict: true,
                include_unbacked_docs: false,
                ignore_rules: Vec::new(),
                strict_only: Vec::new(),
                ignore_unbacked: Vec::new(),
            },
            &config,
            true,
            &mut out,
        )
        .unwrap();
        assert!(!ok);
        let audit_json: serde_json::Value = serde_json::from_slice(&out).unwrap();
        let missing = audit_json["missing_entries"].as_array().unwrap();
        assert_eq!(missing.len(), 1, "audit_json: {audit_json}");
        assert_eq!(missing[0]["rel_path"], "breads/compiledmissing.md");

        // Sync followed by strict audit converges to healthy with 0 missing entries
        out.clear();
        assert!(
            run_nav_command(
                crate::config::NavSubcommand::Sync {
                    prune: false,
                    include_index: false,
                },
                &config,
                true,
                &mut out,
            )
            .unwrap()
        );
        out.clear();
        let ok = run_nav_command(
            crate::config::NavSubcommand::Audit {
                strict: true,
                include_unbacked_docs: false,
                ignore_rules: Vec::new(),
                strict_only: Vec::new(),
                ignore_unbacked: Vec::new(),
            },
            &config,
            true,
            &mut out,
        )
        .unwrap();
        assert!(ok);
        let after_json: serde_json::Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(after_json["healthy"], true, "after_json: {after_json}");
        assert_eq!(after_json["missing_entries"], serde_json::json!([]));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_issue_148_nav_subcommands_honor_output_dir_override() {
        let dir = std::env::temp_dir().join(format!(
            "cook_docs_issue_148_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&dir);

        let project = dir.join("project");
        let external = dir.join("external");
        let cook = project.join("cook");
        let docs = project.join("docs");
        fs::create_dir_all(cook.join("breads")).unwrap();
        fs::create_dir_all(docs.join("breads")).unwrap();
        fs::create_dir_all(&external).unwrap();

        fs::write(cook.join("breads/Sourdough.cook"), "Mix @flour{500%g}.\n").unwrap();
        fs::write(docs.join("breads/sourdough.md"), "# Sourdough\n").unwrap();
        fs::write(docs.join("breads/unlinked.md"), "# Unlinked\n").unwrap();

        let toml_nav = external.join("zensical.toml");
        let toml_src = r#"[project]
docs_dir = "docs"
nav = [
  { Breads = [
    { Sourdough = "breads/sourdough.md" },
  ] },
]
"#;
        fs::write(&toml_nav, toml_src).unwrap();

        let yaml_nav = external.join("mkdocs.yml");
        let yaml_src = "\
site_name: Recipes
docs_dir: docs
nav:
  - Breads:
      - Sourdough: breads/sourdough.md
";
        fs::write(&yaml_nav, yaml_src).unwrap();

        for nav_path in [&toml_nav, &yaml_nav] {
            let config = crate::types::Config {
                recipe_search_root: cook.to_string_lossy().to_string(),
                output_dir: docs.to_string_lossy().to_string(),
                nav_file: nav_path.to_string_lossy().to_string(),
                ..crate::types::Config::default()
            };

            let mut out = Vec::new();
            let ok = run_nav_command(
                crate::config::NavSubcommand::Audit {
                    strict: false,
                    include_unbacked_docs: true,
                    ignore_rules: Vec::new(),
                    strict_only: Vec::new(),
                    ignore_unbacked: Vec::new(),
                },
                &config,
                true,
                &mut out,
            )
            .unwrap();
            assert!(ok, "nav_path: {}", nav_path.display());
            let audit_json: serde_json::Value = serde_json::from_slice(&out).unwrap();
            assert_eq!(audit_json["broken_entries"], serde_json::json!([]));
            assert_eq!(
                audit_json["unbacked_docs"],
                serde_json::json!(["breads/unlinked.md"])
            );

            // prune and sync --prune must not delete the valid entry
            out.clear();
            assert!(
                run_nav_command(
                    crate::config::NavSubcommand::Prune {
                        include_index: false,
                    },
                    &config,
                    true,
                    &mut out,
                )
                .unwrap()
            );
            let prune_json: serde_json::Value = serde_json::from_slice(&out).unwrap();
            assert_eq!(prune_json["modified"], false, "{prune_json}");

            out.clear();
            assert!(
                run_nav_command(
                    crate::config::NavSubcommand::Sync {
                        prune: true,
                        include_index: false,
                    },
                    &config,
                    true,
                    &mut out,
                )
                .unwrap()
            );
            let sync_json: serde_json::Value = serde_json::from_slice(&out).unwrap();
            assert_eq!(sync_json["modified"], false, "{sync_json}");
        }

        assert_eq!(fs::read_to_string(&toml_nav).unwrap(), toml_src);
        assert_eq!(fs::read_to_string(&yaml_nav).unwrap(), yaml_src);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_issue_149_untouched_sections_and_diacritic_sorting() {
        // 1. Diacritic-folding collation key checks (including NFD vs NFC)
        assert_eq!(nav_sort_key("Pa\u{0302}te"), nav_sort_key("Pâte"));
        assert!(nav_sort_key("Pat-in-the-Pan") < nav_sort_key("Pâte à Choux"));
        assert!(nav_sort_key("Pâte à Choux") < nav_sort_key("Puff Pastry"));
        assert_eq!(nav_sort_key("Phở"), "pho");
        assert_eq!(nav_sort_key("Bánh Mì"), "banh mi");
        assert_eq!(nav_sort_key("Crème Brûlée"), "creme brulee");
        assert_eq!(nav_sort_key("Bœuf"), "boeuf");
        assert_eq!(nav_sort_key("Spätzle"), "spatzle");
        assert_eq!(nav_sort_key("Jalapeño"), "jalapeno");

        // 2. TOML: untouched out-of-order Pastry Dough stays untouched even when another section changes
        let toml_input = r#"[project]
site_name = "Recipes"

[[project.nav]]
Ingredients = [
  { "Pastry Dough" = [
    { "Puff Pastry" = "ingredients/pastry-dough/puff-pastry.md" },
    { "Handmade Puff Pastry (Rough Puff Method)" = "ingredients/pastry-dough/handmade-puff-pastry-rough-puff-method.md" },
    { "Pâte à Choux" = "ingredients/pastry-dough/pâte-à-choux.md" },
  ] },
]

[[project.nav]]
Breads = [
  { "Bagels" = "breads/bagels.md" },
]
"#;
        let (toml_same, toml_noop) = sync_toml_nav_str(toml_input, &[]).unwrap();
        assert!(!toml_noop.modified);
        assert!(toml_noop.changes.is_empty());
        assert_eq!(toml_same, toml_input);

        let (toml_other, toml_other_rep) = sync_toml_nav_str(
            toml_input,
            &[NavEntry {
                title: "Sourdough".to_string(),
                rel_path: "breads/sourdough.md".to_string(),
            }],
        )
        .unwrap();
        assert!(toml_other_rep.modified);
        assert_eq!(toml_other_rep.changes.len(), 1);
        assert_eq!(toml_other_rep.changes[0].section, "Breads");
        let idx_puff = toml_other.find("\"Puff Pastry\"").unwrap();
        let idx_handmade = toml_other.find("\"Handmade Puff Pastry").unwrap();
        let idx_choux = toml_other.find("\"Pâte à Choux\"").unwrap();
        assert!(idx_puff < idx_handmade && idx_handmade < idx_choux);

        // When adding directly into Pastry Dough, sort folds diacritics
        let (toml_sorted, toml_sorted_rep) = sync_toml_nav_str(
            toml_input,
            &[NavEntry {
                title: "Pat-in-the-Pan".to_string(),
                rel_path: "ingredients/pastry-dough/pat-in-the-pan.md".to_string(),
            }],
        )
        .unwrap();
        assert!(toml_sorted_rep.modified);
        let idx_pat = toml_sorted.find("\"Pat-in-the-Pan\"").unwrap();
        let idx_choux = toml_sorted.find("\"Pâte à Choux\"").unwrap();
        let idx_puff = toml_sorted.find("\"Puff Pastry\"").unwrap();
        assert!(
            idx_pat < idx_choux && idx_choux < idx_puff,
            "toml_sorted:\n{toml_sorted}"
        );

        // 3. YAML: untouched out-of-order Pastry Dough stays untouched even when another section changes
        let yaml_input = "\
site_name: Recipes
nav:
  - Ingredients:
      - Pastry Dough:
          - Puff Pastry: ingredients/pastry-dough/puff-pastry.md
          - Handmade Puff Pastry (Rough Puff Method): ingredients/pastry-dough/handmade-puff-pastry-rough-puff-method.md
          - Pâte à Choux: ingredients/pastry-dough/pâte-à-choux.md
  - Breads:
      - Bagels: breads/bagels.md
";
        let (yaml_same, yaml_noop) = sync_yaml_nav_str(yaml_input, &[]).unwrap();
        assert!(!yaml_noop.modified);
        assert!(yaml_noop.changes.is_empty());
        assert_eq!(yaml_same, yaml_input);

        let (yaml_other, yaml_other_rep) = sync_yaml_nav_str(
            yaml_input,
            &[NavEntry {
                title: "Sourdough".to_string(),
                rel_path: "breads/sourdough.md".to_string(),
            }],
        )
        .unwrap();
        assert!(yaml_other_rep.modified);
        assert_eq!(yaml_other_rep.changes.len(), 1);
        assert_eq!(yaml_other_rep.changes[0].section, "Breads");
        let idx_puff = yaml_other.find("Puff Pastry:").unwrap();
        let idx_handmade = yaml_other.find("Handmade Puff Pastry").unwrap();
        let idx_choux = yaml_other.find("Pâte à Choux:").unwrap();
        assert!(idx_puff < idx_handmade && idx_handmade < idx_choux);

        let (yaml_sorted, yaml_sorted_rep) = sync_yaml_nav_str(
            yaml_input,
            &[NavEntry {
                title: "Pat-in-the-Pan".to_string(),
                rel_path: "ingredients/pastry-dough/pat-in-the-pan.md".to_string(),
            }],
        )
        .unwrap();
        assert!(yaml_sorted_rep.modified);
        let idx_pat = yaml_sorted.find("Pat-in-the-Pan:").unwrap();
        let idx_choux = yaml_sorted.find("Pâte à Choux:").unwrap();
        let idx_puff = yaml_sorted.find("Puff Pastry:").unwrap();
        assert!(
            idx_pat < idx_choux && idx_choux < idx_puff,
            "yaml_sorted:\n{yaml_sorted}"
        );
    }

    #[test]
    fn test_issue_151_preserve_or_prune_broken_index_and_aot_index_shift() {
        let dir = std::env::temp_dir().join(format!(
            "cook_docs_issue_151_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&dir);
        let cook = dir.join("cook");
        let docs = dir.join("docs");
        fs::create_dir_all(cook.join("breads")).unwrap();
        fs::create_dir_all(docs.join("breads")).unwrap();
        fs::write(cook.join("breads/Brioche.cook"), "Mix @flour{500%g}.\n").unwrap();
        fs::write(docs.join("breads/brioche.md"), "# Brioche\n").unwrap();
        fs::write(docs.join("breads/sourdough.md"), "# Sourdough\n").unwrap();

        // 1. TOML [[project.nav]]: broken root About before Breads section tests table_idx shift fix
        let toml_aot_path = dir.join("zensical-aot.toml");
        fs::write(
            &toml_aot_path,
            r#"[project]
docs_dir = "docs"

[[project.nav]]
About = "about.md"

[[project.nav]]
Home = "index.md"

[[project.nav]]
Breads = [
  { "Index" = "breads/index.md" },
  { "Sourdough" = "breads/sourdough.md" },
]
"#,
        )
        .unwrap();

        let cfg_aot = crate::types::Config {
            recipe_search_root: cook.to_string_lossy().to_string(),
            output_dir: docs.to_string_lossy().to_string(),
            nav_file: toml_aot_path.to_string_lossy().to_string(),
            ..crate::types::Config::default()
        };

        // Default sync --prune removes broken root About, preserves broken index.md entries,
        // reports preserved_broken, and still inserts Brioche into Breads despite table_idx shift.
        let mut out = Vec::new();
        assert!(
            run_nav_command(
                crate::config::NavSubcommand::Sync {
                    prune: true,
                    include_index: false,
                },
                &cfg_aot,
                false,
                &mut out,
            )
            .unwrap()
        );
        let text = String::from_utf8(out).unwrap();
        assert!(
            text.contains("preserved (index page; pass --include-index to prune): 'Home' -> 'index.md' ((root))"),
            "text:\n{text}"
        );
        assert!(
            text.contains("preserved (index page; pass --include-index to prune): 'Index' -> 'breads/index.md' (Breads)"),
            "text:\n{text}"
        );
        assert!(text.contains("2 preserved"), "text:\n{text}");
        let synced = fs::read_to_string(&toml_aot_path).unwrap();
        assert!(!synced.contains("about.md"), "synced:\n{synced}");
        assert!(synced.contains("index.md"), "synced:\n{synced}");
        assert!(synced.contains("breads/index.md"), "synced:\n{synced}");
        assert!(synced.contains("breads/brioche.md"), "synced:\n{synced}");

        // JSON prune with include_index = false populates preserved_broken
        let mut json_out = Vec::new();
        assert!(
            run_nav_command(
                crate::config::NavSubcommand::Prune {
                    include_index: false,
                },
                &cfg_aot,
                true,
                &mut json_out,
            )
            .unwrap()
        );
        let json: serde_json::Value = serde_json::from_slice(&json_out).unwrap();
        assert_eq!(json["modified"], false, "{json}");
        assert_eq!(json["preserved_broken"].as_array().unwrap().len(), 2);

        // include_index = true removes broken index.md entries
        json_out.clear();
        assert!(
            run_nav_command(
                crate::config::NavSubcommand::Prune {
                    include_index: true,
                },
                &cfg_aot,
                true,
                &mut json_out,
            )
            .unwrap()
        );
        let json_inc: serde_json::Value = serde_json::from_slice(&json_out).unwrap();
        assert_eq!(json_inc["modified"], true, "{json_inc}");
        assert_eq!(json_inc["changes"].as_array().unwrap().len(), 2);
        assert_eq!(json_inc["preserved_broken"], serde_json::json!([]));
        let after_inc = fs::read_to_string(&toml_aot_path).unwrap();
        assert!(!after_inc.contains("index.md"), "after_inc:\n{after_inc}");
        assert!(
            after_inc.contains("breads/brioche.md"),
            "after_inc:\n{after_inc}"
        );

        // 2. TOML inline array preserves broken index.md by default, removes with include_index
        let toml_inline_path = dir.join("zensical-inline.toml");
        fs::write(
            &toml_inline_path,
            r#"[project]
docs_dir = "docs"
nav = [
  { "Home" = "index.md" },
  { "About" = "about.md" },
  { "Breads" = [
    { "Sourdough" = "breads/sourdough.md" },
  ] },
]
"#,
        )
        .unwrap();
        let rep =
            prune_nav_file_with_options(&toml_inline_path, false, false, Some(&docs)).unwrap();
        assert!(rep.modified);
        assert_eq!(rep.changes.len(), 1);
        assert_eq!(rep.preserved_broken.len(), 1);
        assert_eq!(rep.preserved_broken[0].rel_path, "index.md");
        // Write index.md on disk before include_index prune -> live index.md must be kept
        fs::write(docs.join("index.md"), "# Home\n").unwrap();
        let rep_live =
            prune_nav_file_with_options(&toml_inline_path, false, true, Some(&docs)).unwrap();
        assert!(!rep_live.modified);
        assert!(
            fs::read_to_string(&toml_inline_path)
                .unwrap()
                .contains("index.md")
        );
        let _ = fs::remove_file(docs.join("index.md"));

        // 3. YAML mkdocs.yml including bare leaf `- index.md` and `- ghost.md`
        let yaml_path = dir.join("mkdocs.yml");
        fs::write(
            &yaml_path,
            "\
site_name: Recipes
docs_dir: docs
nav:
  - index.md
  - ghost.md
  - Breads:
      - Sourdough: breads/sourdough.md
",
        )
        .unwrap();
        let y_rep = prune_nav_file_with_options(&yaml_path, false, false, Some(&docs)).unwrap();
        assert!(y_rep.modified);
        assert_eq!(y_rep.changes.len(), 1);
        assert_eq!(y_rep.changes[0].rel_path, "ghost.md");
        assert_eq!(y_rep.preserved_broken.len(), 1);
        assert_eq!(y_rep.preserved_broken[0].rel_path, "index.md");
        let y_mid = fs::read_to_string(&yaml_path).unwrap();
        assert!(y_mid.contains("- index.md"), "y_mid:\n{y_mid}");
        assert!(!y_mid.contains("ghost.md"), "y_mid:\n{y_mid}");

        let y_rep2 = prune_nav_file_with_options(&yaml_path, false, true, Some(&docs)).unwrap();
        assert!(y_rep2.modified);
        assert_eq!(y_rep2.changes.len(), 1);
        assert!(y_rep2.preserved_broken.is_empty());
        let y_after = fs::read_to_string(&yaml_path).unwrap();
        assert!(!y_after.contains("index.md"), "y_after:\n{y_after}");

        let _ = fs::remove_dir_all(&dir);
    }
}
