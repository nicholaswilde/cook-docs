use crate::types::Config;
use notify::event::{AccessKind, AccessMode, MetadataKind, ModifyKind};
use notify::{EventKind, RecursiveMode, Watcher};
use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

pub const DEFAULT_DEBOUNCE_MS: u64 = 300;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchOptions {
    pub debounce: Duration,
    pub config_path: Option<PathBuf>,
    pub reload_args: Option<Vec<String>>,
}

impl Default for WatchOptions {
    fn default() -> Self {
        Self {
            debounce: Duration::from_millis(DEFAULT_DEBOUNCE_MS),
            config_path: None,
            reload_args: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchTargets {
    pub search_root: PathBuf,
    pub external_dirs: Vec<PathBuf>,
    pub exact_template_paths: Vec<PathBuf>,
    pub base_template_names: Vec<String>,
    pub reload_all_paths: Vec<PathBuf>,
    pub config_path: Option<PathBuf>,
    pub ignored_dirs: Vec<PathBuf>,
}

/// Lexically collapse `.` and `..` components without touching the filesystem.
fn normalize_lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                if !matches!(
                    out.components().next_back(),
                    None | Some(Component::RootDir | Component::Prefix(_) | Component::ParentDir)
                ) {
                    out.pop();
                } else {
                    out.push(comp);
                }
            }
            _ => out.push(comp),
        }
    }
    out
}

/// Normalize a path so OS watcher events (e.g. macOS `/private/var`, Windows verbatim paths)
/// compare consistently with discovered paths even when a file does not exist yet or was deleted.
pub fn normalize_path(path: &Path) -> PathBuf {
    if let Ok(canon) = fs::canonicalize(path) {
        return canon;
    }

    let lexical = normalize_lexical(path);
    let mut suffix = Vec::new();
    let mut current = lexical.as_path();

    while !current.exists() {
        let Some(name) = current.file_name() else {
            return lexical;
        };
        suffix.push(name.to_os_string());
        match current.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => current = parent,
            _ => return lexical,
        }
    }

    let mut base = fs::canonicalize(current).unwrap_or_else(|_| current.to_path_buf());
    for part in suffix.into_iter().rev() {
        base.push(part);
    }
    base
}

fn has_git_component(path: &Path) -> bool {
    path.components()
        .any(|c| matches!(c, Component::Normal(name) if name == ".git"))
}

fn push_unique<T: Eq>(list: &mut Vec<T>, item: T) {
    if !list.contains(&item) {
        list.push(item);
    }
}

/// Compute watched directories and template matchers from search root, cwd, and configured templates.
pub fn collect_watch_targets(
    search_root: &Path,
    cwd: &Path,
    template_files: &[String],
) -> WatchTargets {
    let norm_root = normalize_path(search_root);
    let mut external_dirs = Vec::new();
    let mut exact_template_paths = Vec::new();
    let mut base_template_names = Vec::new();

    for raw in template_files {
        let tpl = raw.trim();
        if tpl.is_empty() {
            continue;
        }
        if crate::cook::is_base_filename(tpl) {
            push_unique(&mut base_template_names, tpl.to_string());
            continue;
        }

        let resolved = if crate::cook::is_relative_path(tpl) {
            search_root.join(tpl)
        } else if Path::new(tpl).is_absolute() {
            PathBuf::from(tpl)
        } else {
            cwd.join(tpl)
        };

        let norm_tpl = normalize_path(&resolved);
        if let Some(parent) = norm_tpl.parent()
            && !parent.as_os_str().is_empty()
            && !parent.starts_with(&norm_root)
        {
            push_unique(&mut external_dirs, parent.to_path_buf());
        }
        push_unique(&mut exact_template_paths, norm_tpl);
    }

    WatchTargets {
        search_root: norm_root,
        external_dirs,
        exact_template_paths,
        base_template_names,
        reload_all_paths: Vec::new(),
        config_path: None,
        ignored_dirs: Vec::new(),
    }
}

fn resolve_watch_file(raw: &str, cwd: &Path) -> PathBuf {
    let p = Path::new(raw.trim());
    if p.is_absolute() {
        normalize_path(p)
    } else {
        normalize_path(&cwd.join(p))
    }
}

fn register_external_parent(path: &Path, norm_root: &Path, external_dirs: &mut Vec<PathBuf>) {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
        && !parent.starts_with(norm_root)
    {
        push_unique(external_dirs, parent.to_path_buf());
    }
}

/// Compute watch targets including companion images, enrichment files, and active config file.
pub fn collect_watch_targets_for_config(
    search_root: &Path,
    cwd: &Path,
    config: &Config,
    config_path: Option<&Path>,
) -> WatchTargets {
    let mut targets = collect_watch_targets(search_root, cwd, &config.template_files);

    for raw in [
        config.emoji_file.as_str(),
        config.weights_file.as_str(),
        config.ignored_ingredients_file.as_str(),
    ] {
        if raw.trim().is_empty() {
            continue;
        }
        let norm = resolve_watch_file(raw, cwd);
        register_external_parent(&norm, &targets.search_root, &mut targets.external_dirs);
        push_unique(&mut targets.reload_all_paths, norm);
    }

    if let Some(cfg_path) = config_path {
        let norm = if cfg_path.is_absolute() {
            normalize_path(cfg_path)
        } else {
            normalize_path(&cwd.join(cfg_path))
        };
        register_external_parent(&norm, &targets.search_root, &mut targets.external_dirs);
        targets.config_path = Some(norm);
    }

    for raw_dir in [config.assets_dir.as_str(), config.output_dir.as_str()] {
        if raw_dir.trim().is_empty() {
            continue;
        }
        let norm_dir = resolve_watch_file(raw_dir, cwd);
        if norm_dir != targets.search_root {
            push_unique(&mut targets.ignored_dirs, norm_dir);
        }
    }

    targets
}

fn is_companion_image(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "jpg" | "jpeg" | "png" | "webp" | "heic"
            )
        })
}

/// Filter out read-only and access-time-only filesystem events so reading recipes never re-triggers watch.
pub fn is_relevant_event_kind(kind: &EventKind) -> bool {
    match kind {
        EventKind::Create(_) | EventKind::Remove(_) | EventKind::Any | EventKind::Other => true,
        EventKind::Modify(ModifyKind::Metadata(MetadataKind::AccessTime)) => false,
        EventKind::Modify(_) => true,
        EventKind::Access(AccessKind::Close(AccessMode::Write)) => true,
        EventKind::Access(_) => false,
    }
}

/// Return true if a changed path could affect any recipe render (`.cook`, companion image,
/// configured template, enrichment file, or active config file).
/// Generated `.md` files, `assets_dir`/`output_dir`, swap files, and `.git` paths are excluded.
pub fn is_candidate_path(path: &Path, targets: &WatchTargets) -> bool {
    let norm = normalize_path(path);
    if has_git_component(&norm) {
        return false;
    }
    if targets.config_path.as_deref() == Some(norm.as_path())
        || targets.reload_all_paths.iter().any(|p| p == &norm)
        || targets.exact_template_paths.iter().any(|t| t == &norm)
    {
        return true;
    }
    if targets.ignored_dirs.iter().any(|d| norm.starts_with(d)) {
        return false;
    }
    if norm.starts_with(&targets.search_root) {
        if norm.extension().is_some_and(|ext| ext == "cook") || is_companion_image(&norm) {
            return true;
        }
        if let Some(name) = norm.file_name().and_then(|n| n.to_str())
            && targets.base_template_names.iter().any(|t| t == name)
        {
            return true;
        }
    }
    false
}

/// Determine which currently discovered recipes need re-rendering for a debounced batch of changed paths.
pub fn resolve_affected_recipes(
    changed_paths: &[PathBuf],
    targets: &WatchTargets,
    discovered_recipes: &[PathBuf],
) -> Vec<PathBuf> {
    let mut render_all = false;
    let mut local_template_dirs: HashSet<PathBuf> = HashSet::new();
    let mut changed_cooks: HashSet<PathBuf> = HashSet::new();
    let mut changed_image_stems: HashSet<(PathBuf, String)> = HashSet::new();

    for changed in changed_paths {
        let norm = normalize_path(changed);
        if has_git_component(&norm) {
            continue;
        }
        if targets.config_path.as_deref() == Some(norm.as_path())
            || targets.reload_all_paths.iter().any(|p| p == &norm)
            || targets.exact_template_paths.iter().any(|t| t == &norm)
        {
            render_all = true;
            break;
        }
        if targets.ignored_dirs.iter().any(|d| norm.starts_with(d)) {
            continue;
        }
        if norm.starts_with(&targets.search_root) {
            if let Some(name) = norm.file_name().and_then(|n| n.to_str())
                && targets.base_template_names.iter().any(|t| t == name)
                && let Some(parent) = norm.parent()
            {
                local_template_dirs.insert(parent.to_path_buf());
                continue;
            }
            if norm.extension().is_some_and(|ext| ext == "cook") {
                changed_cooks.insert(norm);
                continue;
            }
            if is_companion_image(&norm)
                && let Some(parent) = norm.parent()
                && let Some(stem) = norm.file_stem().and_then(|s| s.to_str())
            {
                changed_image_stems.insert((parent.to_path_buf(), stem.to_ascii_lowercase()));
            }
        }
    }

    if render_all {
        return discovered_recipes.to_vec();
    }
    if local_template_dirs.is_empty() && changed_cooks.is_empty() && changed_image_stems.is_empty()
    {
        return Vec::new();
    }

    discovered_recipes
        .iter()
        .filter(|recipe| {
            let norm = normalize_path(recipe);
            if changed_cooks.contains(&norm)
                || local_template_dirs.iter().any(|dir| norm.starts_with(dir))
            {
                return true;
            }
            if let Some(parent) = norm.parent()
                && let Some(stem) = norm.file_stem().and_then(|s| s.to_str())
            {
                return changed_image_stems
                    .contains(&(parent.to_path_buf(), stem.to_ascii_lowercase()));
            }
            false
        })
        .cloned()
        .collect()
}

/// Coalesce rapid bursts of path events into deduplicated batches after `debounce` of quiet time.
pub fn process_debounced_events<F>(
    rx: &mpsc::Receiver<Option<Vec<PathBuf>>>,
    debounce: Duration,
    mut on_batch: F,
) where
    F: FnMut(Vec<PathBuf>),
{
    while let Ok(Some(first)) = rx.recv() {
        let mut pending: BTreeSet<PathBuf> = first.into_iter().collect();
        if pending.is_empty() {
            continue;
        }

        let mut stopped = false;
        if !debounce.is_zero() {
            let mut deadline = Instant::now() + debounce;
            while let Some(remaining) = deadline.checked_duration_since(Instant::now()) {
                match rx.recv_timeout(remaining) {
                    Ok(Some(paths)) => {
                        if !paths.is_empty() {
                            pending.extend(paths);
                            deadline = Instant::now() + debounce;
                        }
                    }
                    Ok(None) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                        stopped = true;
                        break;
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => break,
                }
            }
        }

        on_batch(pending.into_iter().collect());

        if stopped {
            break;
        }
    }
}

/// Watch `recipe_search_root` and configured `template_files`, debouncing changes and re-rendering affected recipes.
pub fn run_watch(config: &Config, options: WatchOptions) -> Result<(), String> {
    run_watch_with_ready(config, options, |_| {})
}

fn run_watch_with_ready<F>(
    config: &Config,
    options: WatchOptions,
    on_ready: F,
) -> Result<(), String>
where
    F: FnOnce(mpsc::Sender<Option<Vec<PathBuf>>>),
{
    let search_root = crate::resolve_search_root(&config.recipe_search_root);
    if !search_root.exists() {
        return Err(format!(
            "Recipe search root '{}' does not exist",
            search_root.display()
        ));
    }
    if !search_root.is_dir() {
        return Err(format!(
            "Recipe search root '{}' is not a directory",
            search_root.display()
        ));
    }

    let search_root_str = search_root.to_string_lossy().to_string();
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let mut active_config = config.clone();
    let targets = collect_watch_targets_for_config(
        &search_root,
        &cwd,
        &active_config,
        options.config_path.as_deref(),
    );

    // 1. Initial full render
    let initial_recipes =
        crate::cook::find_recipe_file_paths(&search_root_str, &active_config.ignore_file);
    log::info!(
        "Found recipes [{}]",
        initial_recipes
            .iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect::<Vec<_>>()
            .join(", ")
    );
    let (ok, failed) = crate::render_recipes(&initial_recipes, &active_config);
    log::info!(
        "Initial render complete: {} recipe(s) rendered ({} error(s))",
        ok,
        failed
    );

    // 2. Start filesystem watcher
    let (tx, rx) = mpsc::channel::<Option<Vec<PathBuf>>>();
    let stop_tx = tx.clone();
    let callback_targets = targets.clone();
    let mut watcher =
        notify::recommended_watcher(move |res: notify::Result<notify::Event>| match res {
            Ok(event) => {
                if !is_relevant_event_kind(&event.kind) {
                    return;
                }
                let relevant: Vec<PathBuf> = event
                    .paths
                    .into_iter()
                    .filter(|p| is_candidate_path(p, &callback_targets))
                    .collect();
                if !relevant.is_empty() {
                    let _ = tx.send(Some(relevant));
                }
            }
            Err(err) => {
                log::warn!("File watch error: {}", err);
            }
        })
        .map_err(|e| format!("Failed to initialize file watcher: {}", e))?;

    watcher
        .watch(&targets.search_root, RecursiveMode::Recursive)
        .map_err(|e| {
            format!(
                "Failed to watch recipe search root '{}': {}",
                targets.search_root.display(),
                e
            )
        })?;

    for ext_dir in &targets.external_dirs {
        if ext_dir.is_dir() {
            if let Err(e) = watcher.watch(ext_dir, RecursiveMode::NonRecursive) {
                log::warn!(
                    "Could not watch external template directory '{}': {}",
                    ext_dir.display(),
                    e
                );
            } else {
                log::debug!("Watching external template directory {}", ext_dir.display());
            }
        } else {
            log::warn!(
                "External template directory '{}' does not exist; changes there will not be watched",
                ext_dir.display()
            );
        }
    }

    log::info!(
        "Watching {} ({} recipe(s), debounce {}ms). Press Ctrl+C to stop.",
        targets.search_root.display(),
        initial_recipes.len(),
        options.debounce.as_millis()
    );

    on_ready(stop_tx);

    // 3. Debounce loop (keeps `watcher` alive until loop exits)
    process_debounced_events(&rx, options.debounce, |changed| {
        let config_changed = targets
            .config_path
            .as_deref()
            .is_some_and(|cfg_p| changed.iter().any(|c| normalize_path(c) == cfg_p));
        if config_changed && let Some(cfg_p) = targets.config_path.as_deref() {
            let reloaded = if let Some(ref raw_args) = options.reload_args {
                let refs: Vec<&str> = raw_args.iter().map(String::as_str).collect();
                crate::config::load_action(&refs).and_then(|act| match act {
                    crate::config::CliAction::Watch { config, .. }
                    | crate::config::CliAction::Run(config) => Ok(config),
                    _ => Err("Reloaded action is not a watch/run config".to_string()),
                })
            } else {
                crate::config::reload_config_from_file(&active_config, cfg_p)
            };
            match reloaded {
                Ok(new_cfg) => {
                    log::info!("Configuration reloaded from {}", cfg_p.display());
                    active_config = new_cfg;
                }
                Err(e) => {
                    log::warn!(
                        "Failed reloading configuration from {} ({}); keeping previous config",
                        cfg_p.display(),
                        e
                    );
                    return;
                }
            }
        }

        let discovered =
            crate::cook::find_recipe_file_paths(&search_root_str, &active_config.ignore_file);
        let affected = resolve_affected_recipes(&changed, &targets, &discovered);
        if affected.is_empty() {
            log::debug!("Change event matched no active recipes, skipping");
            return;
        }
        log::info!(
            "Change detected; re-rendering {} recipe(s)...",
            affected.len()
        );
        let (rendered, errors) = crate::render_recipes(&affected, &active_config);
        log::info!("Re-rendered {} recipe(s) ({} error(s))", rendered, errors);
    });

    drop(watcher);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use notify::event::{
        AccessKind, AccessMode, CreateKind, DataChange, MetadataKind, ModifyKind, RemoveKind,
        RenameMode,
    };
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(prefix: &str) -> Self {
            let id = COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "cook_docs_watch_{}_{}_{}",
                prefix,
                std::process::id(),
                id
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn base_config(search_root: &Path) -> Config {
        Config {
            recipe_search_root: search_root.to_string_lossy().to_string(),
            ..Config::default()
        }
    }

    #[test]
    fn test_is_relevant_event_kind() {
        assert!(is_relevant_event_kind(&EventKind::Create(CreateKind::File)));
        assert!(is_relevant_event_kind(&EventKind::Modify(
            ModifyKind::Data(DataChange::Content)
        )));
        assert!(is_relevant_event_kind(&EventKind::Modify(
            ModifyKind::Name(RenameMode::To)
        )));
        assert!(is_relevant_event_kind(&EventKind::Modify(
            ModifyKind::Metadata(MetadataKind::WriteTime)
        )));
        assert!(is_relevant_event_kind(&EventKind::Remove(RemoveKind::File)));
        assert!(is_relevant_event_kind(&EventKind::Access(
            AccessKind::Close(AccessMode::Write)
        )));

        assert!(!is_relevant_event_kind(&EventKind::Access(
            AccessKind::Open(AccessMode::Any)
        )));
        assert!(!is_relevant_event_kind(&EventKind::Access(
            AccessKind::Read
        )));
        assert!(!is_relevant_event_kind(&EventKind::Access(
            AccessKind::Close(AccessMode::Read)
        )));
        assert!(!is_relevant_event_kind(&EventKind::Modify(
            ModifyKind::Metadata(MetadataKind::AccessTime)
        )));
    }

    #[test]
    fn test_collect_watch_targets_classifies_templates_and_external_dirs() {
        let dir = TempDir::new("targets");
        let recipes_dir = dir.path().join("recipes");
        let external_dir = dir.path().join("shared_templates");
        fs::create_dir_all(&recipes_dir).unwrap();
        fs::create_dir_all(&external_dir).unwrap();

        let abs_tpl = external_dir.join("abs.gotmpl");
        fs::write(&abs_tpl, "abs").unwrap();

        let templates = vec![
            "recipe.md.gotmpl".to_string(),
            "./local.gotmpl".to_string(),
            "../shared_templates/rel.gotmpl".to_string(),
            abs_tpl.to_string_lossy().to_string(),
        ];

        let targets = collect_watch_targets(&recipes_dir, dir.path(), &templates);

        assert_eq!(targets.search_root, normalize_path(&recipes_dir));
        assert_eq!(targets.base_template_names, vec!["recipe.md.gotmpl"]);
        assert_eq!(targets.exact_template_paths.len(), 3);
        assert!(
            targets
                .exact_template_paths
                .contains(&normalize_path(&recipes_dir.join("local.gotmpl")))
        );
        assert!(
            targets
                .exact_template_paths
                .contains(&normalize_path(&external_dir.join("rel.gotmpl")))
        );
        assert!(
            targets
                .exact_template_paths
                .contains(&normalize_path(&abs_tpl))
        );
        // External dir should be deduplicated and exclude search_root itself
        assert_eq!(targets.external_dirs, vec![normalize_path(&external_dir)]);
    }

    #[test]
    fn test_resolve_affected_recipes_cook_local_and_shared_templates() {
        let dir = TempDir::new("affected");
        let root = dir.path().join("recipes");
        let soups = root.join("soups");
        let desserts = root.join("desserts");
        let shared = dir.path().join("shared");
        fs::create_dir_all(&soups).unwrap();
        fs::create_dir_all(&desserts).unwrap();
        fs::create_dir_all(&shared).unwrap();

        let tomato = soups.join("Tomato.cook");
        let miso = soups.join("Miso.cook");
        let cake = desserts.join("Cake.cook");
        let shared_tpl = shared.join("base.gotmpl");
        fs::write(&tomato, "Boil @tomato{1}.").unwrap();
        fs::write(&miso, "Boil @miso{1}.").unwrap();
        fs::write(&cake, "Bake @flour{1%cup}.").unwrap();
        fs::write(&shared_tpl, "# {{ .Info.RecipeName }}").unwrap();

        let discovered = vec![tomato.clone(), miso.clone(), cake.clone()];
        let templates = vec![
            "recipe.md.gotmpl".to_string(),
            shared_tpl.to_string_lossy().to_string(),
        ];
        let targets = collect_watch_targets(&root, dir.path(), &templates);

        // 1. Editing one .cook file only affects that recipe
        let affected =
            resolve_affected_recipes(std::slice::from_ref(&tomato), &targets, &discovered);
        assert_eq!(affected, vec![tomato.clone()]);

        // 2. Generated .md files and .git paths are ignored
        let md_file = soups.join("tomato.md");
        let git_file = root.join(".git").join("index");
        assert!(resolve_affected_recipes(&[md_file, git_file], &targets, &discovered).is_empty());

        // 3. Deleted/ignored .cook file not in discovered list is skipped
        let deleted = soups.join("Ghost.cook");
        assert!(resolve_affected_recipes(&[deleted], &targets, &discovered).is_empty());

        // 4. Local base-filename template affects recipes in its directory (and descendants)
        let local_tpl = soups.join("recipe.md.gotmpl");
        let affected_local = resolve_affected_recipes(&[local_tpl], &targets, &discovered);
        assert_eq!(affected_local, vec![tomato.clone(), miso.clone()]);

        // 4b. Parent/root base-filename template affects all descendant recipes
        let root_tpl = root.join("recipe.md.gotmpl");
        let affected_root = resolve_affected_recipes(&[root_tpl], &targets, &discovered);
        assert_eq!(affected_root, discovered);

        // 5. Shared external template affects all discovered recipes
        let affected_shared = resolve_affected_recipes(&[shared_tpl], &targets, &discovered);
        assert_eq!(affected_shared, discovered);
    }

    #[test]
    fn test_wave5_watch_images_enrichment_config_and_ignored_dirs() {
        let dir = TempDir::new("wave5_watch");
        let root = dir.path().join("cook");
        let assets = root.join("assets");
        let out_dir = dir.path().join("docs");
        fs::create_dir_all(&assets).unwrap();
        fs::create_dir_all(&out_dir).unwrap();

        let bagels = root.join("Bagels.cook");
        let toast = root.join("Toast.cook");
        let bagels_img = root.join("Bagels.jpg");
        let assets_img = assets.join("bagels.jpg");
        let emoji_file = dir.path().join("emoji.yaml");
        let weights_file = dir.path().join("weights.yaml");
        let ignored_file = dir.path().join("ignored.yaml");
        let cfg_file = dir.path().join(".cookdocs.toml");

        fs::write(&bagels, "Bake @flour{2%cups}.").unwrap();
        fs::write(&toast, "Toast @bread{1%slice}.").unwrap();
        fs::write(&bagels_img, b"img").unwrap();
        fs::write(&assets_img, b"copied-img").unwrap();
        fs::write(&emoji_file, "emoji: {}\n").unwrap();
        fs::write(&weights_file, "flour: 120\n").unwrap();
        fs::write(&ignored_file, "- water\n").unwrap();
        fs::write(&cfg_file, "word_wrap = 80\n").unwrap();

        let cfg = Config {
            recipe_search_root: root.to_string_lossy().to_string(),
            assets_dir: assets.to_string_lossy().to_string(),
            output_dir: out_dir.to_string_lossy().to_string(),
            emoji_file: emoji_file.to_string_lossy().to_string(),
            weights_file: weights_file.to_string_lossy().to_string(),
            ignored_ingredients_file: ignored_file.to_string_lossy().to_string(),
            ..Config::default()
        };
        let targets = collect_watch_targets_for_config(&root, dir.path(), &cfg, Some(&cfg_file));
        let discovered = vec![bagels.clone(), toast.clone()];

        // Companion image affects only matching recipe
        assert!(is_candidate_path(&bagels_img, &targets));
        assert_eq!(
            resolve_affected_recipes(std::slice::from_ref(&bagels_img), &targets, &discovered),
            vec![bagels.clone()]
        );

        // .heic in any letter case counts as a companion image
        let heic_img = root.join("Bagels.HEIC");
        assert!(is_candidate_path(&heic_img, &targets));
        assert_eq!(
            resolve_affected_recipes(std::slice::from_ref(&heic_img), &targets, &discovered),
            vec![bagels.clone()]
        );

        // Copied image inside assets_dir is ignored to avoid render loops
        assert!(!is_candidate_path(&assets_img, &targets));
        assert!(resolve_affected_recipes(&[assets_img], &targets, &discovered).is_empty());

        // Enrichment files & config file trigger full re-render
        for trigger in [&emoji_file, &weights_file, &ignored_file, &cfg_file] {
            assert!(is_candidate_path(trigger, &targets), "{trigger:?}");
            assert_eq!(
                resolve_affected_recipes(std::slice::from_ref(trigger), &targets, &discovered),
                discovered
            );
        }
    }

    #[test]
    fn test_process_debounced_events_coalesces_burst_and_splits_batches() {
        let (tx, rx) = mpsc::channel();
        let (batch_tx, batch_rx) = mpsc::channel();
        let p1 = PathBuf::from("a.cook");
        let p2 = PathBuf::from("b.cook");

        // Burst 1: queue three rapid events before draining so they always coalesce
        tx.send(Some(vec![p1.clone()])).unwrap();
        tx.send(Some(vec![p1.clone(), p2.clone()])).unwrap();
        tx.send(Some(vec![p2.clone()])).unwrap();

        let producer = thread::spawn({
            let p1 = p1.clone();
            move || {
                // Wait until Burst 1 has flushed after the debounce window before sending Burst 2
                batch_rx
                    .recv_timeout(Duration::from_secs(5))
                    .expect("expected first debounced batch");
                tx.send(Some(vec![p1])).unwrap();
            }
        });

        let mut batches = Vec::new();
        process_debounced_events(&rx, Duration::from_millis(40), |batch| {
            batches.push(batch);
            let _ = batch_tx.send(());
        });
        producer.join().unwrap();

        assert_eq!(
            batches.len(),
            2,
            "expected 2 debounced batches: {batches:?}"
        );
        assert_eq!(batches[0], vec![p1.clone(), p2]);
        assert_eq!(batches[1], vec![p1]);
    }

    #[test]
    fn test_run_watch_missing_search_root_returns_error() {
        let missing = std::env::temp_dir().join("cook_docs_watch_nonexistent_dir_12345");
        let cfg = base_config(&missing);
        let err = run_watch(&cfg, WatchOptions::default()).unwrap_err();
        assert!(err.contains("does not exist") || err.contains("not found"));
    }

    #[test]
    fn test_run_watch_live_rerenders_recipe_and_template_changes() {
        let dir = TempDir::new("live");
        let recipe = dir.path().join("Soup.cook");
        let tpl = dir.path().join("recipe.md.gotmpl");
        let output = dir.path().join("soup.md");

        fs::write(&recipe, "Boil @water{1%l}.").unwrap();
        fs::write(
            &tpl,
            "# {{ .Info.RecipeName }}\n\n{{ template \"cook.steps\" . }}\n",
        )
        .unwrap();

        let cfg = base_config(dir.path());
        let (ready_tx, ready_rx) = mpsc::channel();

        let watch_handle = thread::spawn({
            let cfg = cfg.clone();
            move || {
                run_watch_with_ready(
                    &cfg,
                    WatchOptions {
                        debounce: Duration::from_millis(60),
                        ..WatchOptions::default()
                    },
                    move |stop_tx| {
                        let _ = ready_tx.send(stop_tx);
                    },
                )
            }
        });

        let stop_tx = ready_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("watcher should become ready");

        // Initial render happened on startup
        let initial = fs::read_to_string(&output).expect("initial soup.md should exist");
        assert!(initial.contains("water"));

        // Edit 1: modify .cook file
        fs::write(&recipe, "Simmer @broth{2%cups}.").unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        loop {
            if let Ok(content) = fs::read_to_string(&output)
                && content.contains("broth")
            {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "timed out waiting for recipe re-render"
            );
            thread::sleep(Duration::from_millis(25));
        }

        // Edit 2: modify .gotmpl file
        fs::write(
            &tpl,
            "# CUSTOM {{ .Info.RecipeName }}\n\n{{ template \"cook.steps\" . }}\n",
        )
        .unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        loop {
            if let Ok(content) = fs::read_to_string(&output)
                && content.contains("# CUSTOM Soup")
            {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "timed out waiting for template re-render"
            );
            thread::sleep(Duration::from_millis(25));
        }

        let _ = stop_tx.send(None);
        watch_handle
            .join()
            .expect("watch thread panicked")
            .expect("run_watch failed");
    }

    #[test]
    fn test_normalize_helpers_and_candidate_paths() {
        assert_eq!(
            normalize_lexical(Path::new("./a/./b/../c")),
            PathBuf::from("a/c")
        );
        assert_eq!(
            normalize_lexical(Path::new("../a/b")),
            PathBuf::from("../a/b")
        );
        assert_eq!(
            normalize_path(Path::new("nonexistent_watch_rel_xyz")),
            PathBuf::from("nonexistent_watch_rel_xyz")
        );
        assert_eq!(normalize_path(Path::new("")), PathBuf::new());

        let dir = TempDir::new("candidates");
        let root = dir.path().join("recipes");
        let ext = dir.path().join("shared");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(&ext).unwrap();

        let targets = collect_watch_targets(
            &root,
            dir.path(),
            &[
                "   ".to_string(),
                "recipe.md.gotmpl".to_string(),
                "shared/header.gotmpl".to_string(),
            ],
        );
        assert_eq!(targets.base_template_names, vec!["recipe.md.gotmpl"]);
        assert_eq!(
            targets.exact_template_paths,
            vec![normalize_path(&ext.join("header.gotmpl"))]
        );
        assert_eq!(targets.external_dirs, vec![normalize_path(&ext)]);

        assert!(!is_candidate_path(&root.join(".git/index"), &targets));
        assert!(is_candidate_path(&ext.join("header.gotmpl"), &targets));
        assert!(is_candidate_path(&root.join("Soup.cook"), &targets));
        assert!(is_candidate_path(&root.join("recipe.md.gotmpl"), &targets));
        assert!(!is_candidate_path(&root.join("soup.md"), &targets));
        assert!(!is_candidate_path(&ext.join("other.txt"), &targets));
    }

    #[test]
    fn test_process_debounced_events_empty_and_zero_debounce() {
        let (tx, rx) = mpsc::channel();
        tx.send(Some(vec![])).unwrap();
        tx.send(Some(vec![PathBuf::from("a.cook")])).unwrap();
        tx.send(None).unwrap();

        let mut batches = Vec::new();
        process_debounced_events(&rx, Duration::ZERO, |b| batches.push(b));
        assert_eq!(batches, vec![vec![PathBuf::from("a.cook")]]);

        // Empty event followed by stop signal inside active debounce window
        let (tx2, rx2) = mpsc::channel();
        tx2.send(Some(vec![PathBuf::from("b.cook")])).unwrap();
        tx2.send(Some(vec![])).unwrap();
        tx2.send(None).unwrap();

        let mut batches2 = Vec::new();
        process_debounced_events(&rx2, Duration::from_millis(200), |b| batches2.push(b));
        assert_eq!(batches2, vec![vec![PathBuf::from("b.cook")]]);
    }

    #[test]
    fn test_run_watch_non_dir_and_external_template_dirs() {
        let dir = TempDir::new("ext_and_err");
        let file_root = dir.path().join("not_a_dir.cook");
        fs::write(&file_root, "Boil @water{1%l}.").unwrap();
        let file_cfg = base_config(&file_root);
        let err = run_watch(&file_cfg, WatchOptions::default()).unwrap_err();
        assert!(err.contains("not a directory"));

        let recipes = dir.path().join("recipes");
        let ext_existing = dir.path().join("ext_tpl");
        let ext_missing = dir.path().join("missing_tpl_dir");
        fs::create_dir_all(&recipes).unwrap();
        fs::create_dir_all(&ext_existing).unwrap();
        fs::write(recipes.join("Dish.cook"), "Boil @water{1%l}.").unwrap();
        let ext_tpl = ext_existing.join("custom.gotmpl");
        fs::write(&ext_tpl, "# {{ .Info.RecipeName }}\n").unwrap();

        let mut cfg = base_config(&recipes);
        cfg.template_files = vec![
            ext_tpl.to_string_lossy().to_string(),
            ext_missing
                .join("absent.gotmpl")
                .to_string_lossy()
                .to_string(),
        ];

        let (ready_tx, ready_rx) = mpsc::channel();
        let handle = thread::spawn({
            let cfg = cfg.clone();
            move || {
                run_watch_with_ready(
                    &cfg,
                    WatchOptions {
                        debounce: Duration::from_millis(30),
                        ..WatchOptions::default()
                    },
                    move |stop_tx| {
                        let _ = ready_tx.send(stop_tx);
                    },
                )
            }
        });

        let stop_tx = ready_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("watcher should start");

        // Send a path that matches no active recipe to cover empty affected branch
        let _ = stop_tx.send(Some(vec![recipes.join("unmatched.md")]));
        thread::sleep(Duration::from_millis(60));
        let _ = stop_tx.send(None);

        handle
            .join()
            .expect("watch thread panicked")
            .expect("run_watch failed");
    }
}
