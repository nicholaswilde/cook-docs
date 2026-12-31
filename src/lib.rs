pub mod config;
pub mod cook;
pub mod doctor;
pub mod document;
pub mod enrichment;
pub mod merge;
pub mod nav;
pub mod types;
pub mod update;
pub mod watch;

use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Resolve configured `recipe_search_root` against the current working directory when relative.
pub fn resolve_search_root(recipe_search_root: &str) -> PathBuf {
    if Path::new(recipe_search_root).is_absolute() {
        PathBuf::from(recipe_search_root)
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(recipe_search_root)
    }
}

/// Parse and render a single `.cook` recipe file.
pub fn render_recipe(path: &str, config: &types::Config) -> Result<(), String> {
    let resources = Arc::new(enrichment::RenderResources::from_config(config));
    let _ = render_recipe_with_resources(path, config, &resources)?;
    Ok(())
}

fn render_recipe_with_resources(
    path: &str,
    config: &types::Config,
    resources: &Arc<enrichment::RenderResources>,
) -> Result<types::Recipe, String> {
    let link_index = config.link_in_steps.then_some(&resources.links);
    let recipe = cook::parse_file_with_links(path, config, link_index)?;
    if !document::try_print_documentation_with_resources(&recipe, resources) {
        return Err(format!("Failed to render documentation for {}", path));
    }
    Ok(recipe)
}

fn sync_rendered_recipes_to_nav(rendered: &[types::Recipe], config: &types::Config) {
    if config.nav_file.trim().is_empty() || (rendered.is_empty() && !config.prune_nav) {
        return;
    }
    let nav_path = Path::new(config.nav_file.trim());
    let output_dir_override =
        (!config.output_dir.trim().is_empty()).then(|| Path::new(config.output_dir.trim()));
    match nav::sync_nav_file_with_docs_root(
        nav_path,
        rendered,
        config.dry_run,
        config.prune_nav,
        output_dir_override,
    ) {
        Ok(report) => {
            for entry in &report.unmatched {
                log::warn!(
                    "No matching nav section for '{}' ({}) in {}",
                    entry.title,
                    entry.rel_path,
                    nav_path.display()
                );
            }
            if config.dry_run {
                for change in &report.changes {
                    println!(
                        "[dry-run] nav ({}): {} \"{}\" = \"{}\" in {}",
                        nav_path.display(),
                        change.kind.verb(),
                        change.title,
                        change.rel_path,
                        change.section
                    );
                }
                for preserved in &report.preserved_broken {
                    println!(
                        "[dry-run] nav ({}): preserved broken index \"{}\" = \"{}\" in {} (pass --include-index with nav prune/sync to remove)",
                        nav_path.display(),
                        preserved.title,
                        preserved.rel_path,
                        preserved.section
                    );
                }
            } else {
                if report.modified {
                    for change in &report.changes {
                        log::info!(
                            "Nav ({}): {} \"{}\" = \"{}\" in {}",
                            nav_path.display(),
                            change.kind.verb(),
                            change.title,
                            change.rel_path,
                            change.section
                        );
                    }
                }
                for preserved in &report.preserved_broken {
                    log::info!(
                        "Nav ({}): preserved broken index \"{}\" = \"{}\" in {}",
                        nav_path.display(),
                        preserved.title,
                        preserved.rel_path,
                        preserved.section
                    );
                }
            }
        }
        Err(e) => {
            log::warn!("Failed to sync nav file {}: {}", nav_path.display(), e);
        }
    }
}

fn default_worker_count() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
}

fn worker_count_for(task_count: usize, max_workers: usize) -> usize {
    task_count.min(max_workers.max(1))
}

/// Render a batch of recipe paths (serially on `--dry-run`, bounded worker pool otherwise).
/// Returns `(rendered_ok, failed)`.
pub fn render_recipes(recipe_paths: &[PathBuf], config: &types::Config) -> (usize, usize) {
    let workers = config.jobs.unwrap_or_else(default_worker_count);
    render_recipes_with_workers(recipe_paths, config, workers)
}

fn render_recipes_with_workers(
    recipe_paths: &[PathBuf],
    config: &types::Config,
    max_workers: usize,
) -> (usize, usize) {
    let recipe_paths_strs: Vec<String> = recipe_paths
        .iter()
        .map(|p| p.to_string_lossy().to_string())
        .collect();

    if config.jsonify {
        let link_index = config
            .link_in_steps
            .then(|| enrichment::RecipeLinkIndex::build(config));
        let mut recipes = Vec::with_capacity(recipe_paths_strs.len());
        let mut ok = 0;
        let mut failed = 0;
        for path_str in recipe_paths_strs {
            match cook::parse_file_with_links(&path_str, config, link_index.as_ref()) {
                Ok(recipe) => {
                    recipes.push(recipe);
                    ok += 1;
                }
                Err(e) => {
                    log::warn!(
                        "Error parsing file for recipe {}, skipping: {}",
                        path_str,
                        e
                    );
                    failed += 1;
                }
            }
        }
        let json_out = if !config.json_array && recipes.len() == 1 {
            serde_json::to_string_pretty(&recipes[0])
        } else {
            serde_json::to_string_pretty(&recipes)
        };
        match json_out {
            Ok(j) => println!("{}", j),
            Err(e) => {
                log::warn!("Error serializing recipes to JSON: {}", e);
                return (0, recipes.len().max(1) + failed);
            }
        }
        return (ok, failed);
    }

    let resources = Arc::new(enrichment::RenderResources::from_config(config));

    if config.dry_run {
        let mut ok = 0;
        let mut failed = 0;
        let mut rendered = Vec::new();
        for path_str in recipe_paths_strs {
            match render_recipe_with_resources(&path_str, config, &resources) {
                Ok(recipe) => {
                    rendered.push(recipe);
                    ok += 1;
                }
                Err(e) => {
                    log::warn!("Error rendering recipe {}, skipping: {}", path_str, e);
                    failed += 1;
                }
            }
        }
        sync_rendered_recipes_to_nav(&rendered, config);
        return (ok, failed);
    }

    if recipe_paths_strs.is_empty() {
        return (0, 0);
    }

    use std::sync::atomic::{AtomicUsize, Ordering};
    let next_idx = AtomicUsize::new(0);
    let worker_count = worker_count_for(recipe_paths_strs.len(), max_workers);

    let mut ok = 0;
    let mut failed = 0;
    let mut rendered_indexed = Vec::new();

    std::thread::scope(|s| {
        let handles: Vec<_> = (0..worker_count)
            .map(|_| {
                let next_idx = &next_idx;
                let paths = &recipe_paths_strs;
                let resources = &resources;
                s.spawn(move || {
                    let mut local_ok = 0usize;
                    let mut local_failed = 0usize;
                    let mut local_rendered = Vec::new();
                    loop {
                        let idx = next_idx.fetch_add(1, Ordering::Relaxed);
                        let Some(path_str) = paths.get(idx) else {
                            break;
                        };
                        match render_recipe_with_resources(path_str, config, resources) {
                            Ok(recipe) => {
                                local_rendered.push((idx, recipe));
                                local_ok += 1;
                            }
                            Err(e) => {
                                log::warn!("Error rendering recipe {}, skipping: {}", path_str, e);
                                local_failed += 1;
                            }
                        }
                    }
                    (local_ok, local_failed, local_rendered)
                })
            })
            .collect();

        for handle in handles {
            match handle.join() {
                Ok((local_ok, local_failed, local_rendered)) => {
                    ok += local_ok;
                    failed += local_failed;
                    rendered_indexed.extend(local_rendered);
                }
                Err(_) => failed += 1,
            }
        }
    });

    rendered_indexed.sort_by_key(|(idx, _)| *idx);
    let rendered: Vec<types::Recipe> = rendered_indexed.into_iter().map(|(_, r)| r).collect();
    sync_rendered_recipes_to_nav(&rendered, config);
    (ok, failed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    #[test]
    fn test_resolve_search_root_absolute_and_relative() {
        let abs = std::env::temp_dir().join("cook_docs_abs_check");
        assert_eq!(resolve_search_root(&abs.to_string_lossy()), abs);

        let rel = resolve_search_root("testdata");
        assert!(rel.ends_with("testdata"));
        assert!(rel.is_absolute());
    }

    #[test]
    fn test_render_recipes_dry_run_and_threaded_ok_and_failed() {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("cook_docs_lib_{}_{}", std::process::id(), id));
        fs::create_dir_all(&dir).unwrap();

        let valid = dir.join("Soup.cook");
        fs::write(&valid, "Boil @water{1%l} for ~{5%minutes}.").unwrap();
        let missing = dir.join("Missing.cook");

        let mut cfg = types::Config {
            dry_run: true,
            recipe_search_root: dir.to_string_lossy().to_string(),
            ..types::Config::default()
        };

        let paths = vec![valid.clone(), missing.clone()];
        assert_eq!(render_recipes(&paths, &cfg), (1, 1));
        assert!(!dir.join("soup.md").exists());

        cfg.jsonify = true;
        assert_eq!(render_recipes(&paths, &cfg), (1, 1));
        assert!(!dir.join("soup.md").exists());

        cfg.jsonify = false;
        cfg.dry_run = false;
        assert_eq!(render_recipes(&paths, &cfg), (1, 1));
        assert!(dir.join("soup.md").exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_render_recipes_counts_template_failure_as_failed() {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("cook_docs_lib_tpl_{}_{}", std::process::id(), id));
        fs::create_dir_all(&dir).unwrap();

        let recipe = dir.join("Broken.cook");
        fs::write(&recipe, "Boil @water{1%l}.").unwrap();
        let bad_tpl = dir.join("bad.gotmpl");
        fs::write(&bad_tpl, "{{ if .Broken").unwrap();

        let mut cfg = types::Config {
            dry_run: true,
            recipe_search_root: dir.to_string_lossy().to_string(),
            template_files: vec!["bad.gotmpl".to_string()],
            ..types::Config::default()
        };

        assert!(render_recipe(&recipe.to_string_lossy(), &cfg).is_err());
        assert_eq!(render_recipes(std::slice::from_ref(&recipe), &cfg), (0, 1));

        cfg.dry_run = false;
        assert_eq!(render_recipes(&[recipe], &cfg), (0, 1));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_worker_count_for_bounds() {
        assert_eq!(worker_count_for(0, 8), 0);
        assert_eq!(worker_count_for(3, 8), 3);
        assert_eq!(worker_count_for(1323, 8), 8);
        assert_eq!(worker_count_for(10, 0), 1);
    }

    #[test]
    fn test_render_recipes_with_bounded_workers() {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "cook_docs_lib_workers_{}_{}",
            std::process::id(),
            id
        ));
        fs::create_dir_all(&dir).unwrap();

        let mut paths = Vec::new();
        for i in 0..5 {
            let p = dir.join(format!("Dish{i}.cook"));
            fs::write(&p, "Boil @water{1%l}.").unwrap();
            paths.push(p);
        }
        paths.push(dir.join("Missing.cook"));

        let cfg = types::Config {
            dry_run: false,
            recipe_search_root: dir.to_string_lossy().to_string(),
            ..types::Config::default()
        };

        assert_eq!(render_recipes_with_workers(&paths, &cfg, 2), (5, 1));
        for i in 0..5 {
            assert!(dir.join(format!("dish{i}.md")).exists());
        }

        let _ = fs::remove_dir_all(&dir);
    }
}
