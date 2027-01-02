use ignore::gitignore::GitignoreBuilder;
use log::{debug, warn};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use walkdir::WalkDir;

pub fn find_git_repository_root() -> Option<PathBuf> {
    let output = Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .ok()?;
    if output.status.success() {
        let path_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
        Some(PathBuf::from(path_str))
    } else {
        None
    }
}

pub fn is_relative_path(file_path: &str) -> bool {
    file_path.starts_with('.')
        && Path::new(file_path).file_name().and_then(|f| f.to_str()) != Some(file_path)
}

pub fn is_base_filename(file_path: &str) -> bool {
    Path::new(file_path).file_name().and_then(|f| f.to_str()) == Some(file_path)
}

pub fn get_recipe_name(recipe_path: &str) -> String {
    Path::new(recipe_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string()
}

pub fn slugify_filename(name: &str) -> String {
    name.replace(' ', "-").to_lowercase()
}

pub fn build_image_slug(image_file_name: &str, image_ext_override: &str) -> String {
    if image_file_name.is_empty() {
        return String::new();
    }
    let slug = slugify_filename(image_file_name);
    let ext = image_ext_override
        .trim()
        .trim_start_matches('.')
        .to_ascii_lowercase();
    if ext.is_empty() {
        return slug;
    }
    let stem = Path::new(&slug)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(&slug);
    format!("{stem}.{ext}")
}

/// Resolve `Info.ImageSlug` honoring per-extension `image_ext_map`, `convert_images`, and legacy `image_ext`.
pub fn resolve_image_slug(image_file_name: &str, config: &crate::types::Config) -> String {
    if image_file_name.is_empty() {
        return String::new();
    }
    let src_ext = Path::new(image_file_name)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.trim().trim_start_matches('.').to_ascii_lowercase())
        .unwrap_or_default();

    if let Some(mapped) = config.image_ext_map.get(&src_ext) {
        return build_image_slug(image_file_name, mapped);
    }
    if config.convert_images == "webp" && matches!(src_ext.as_str(), "jpg" | "jpeg") {
        return build_image_slug(image_file_name, "webp");
    }
    build_image_slug(image_file_name, &config.image_ext)
}

fn relative_recipe_dir(recipe_path: &str, config: &crate::types::Config) -> Option<PathBuf> {
    let search_root = if config.recipe_search_root.is_empty() {
        "."
    } else {
        &config.recipe_search_root
    };

    let abs_search_root = Path::new(search_root)
        .canonicalize()
        .unwrap_or_else(|_| PathBuf::from(search_root));
    let abs_recipe_path = Path::new(recipe_path)
        .canonicalize()
        .unwrap_or_else(|_| PathBuf::from(recipe_path));

    abs_recipe_path
        .strip_prefix(&abs_search_root)
        .ok()
        .map(|rel| rel.parent().unwrap_or_else(|| Path::new("")).to_path_buf())
}

pub fn get_new_recipe_path(
    recipe_path: &str,
    recipe_name: &str,
    config: &crate::types::Config,
) -> PathBuf {
    let file_name = format!("{}.md", slugify_filename(recipe_name));

    if config.output_dir.is_empty() {
        let parent = Path::new(recipe_path)
            .parent()
            .unwrap_or_else(|| Path::new(""));
        return parent.join(file_name);
    }

    match relative_recipe_dir(recipe_path, config) {
        Some(rel_dir) => Path::new(&config.output_dir).join(rel_dir).join(file_name),
        None => Path::new(&config.output_dir).join(file_name),
    }
}

/// Quietly search for a companion image alongside `recipe_path`.
pub fn find_image_path(recipe_path: &str, recipe_name: &str) -> Option<PathBuf> {
    let parent = Path::new(recipe_path)
        .parent()
        .unwrap_or_else(|| Path::new(""));

    let dir = if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    };
    // Extensions match ASCII case-insensitively (`Soup.JPG`). One pass keeps the best match by
    // extension priority, then by file name, so the result does not depend on directory order.
    const EXTENSIONS: [&str; 5] = ["webp", "jpg", "jpeg", "png", "heic"];
    let mut best: Option<(usize, std::ffi::OsString)> = None;
    for entry in std::fs::read_dir(dir).ok()?.filter_map(|entry| entry.ok()) {
        let path = entry.path();
        if path.file_stem().is_none_or(|stem| stem != recipe_name) {
            continue;
        }
        let Some(rank) = path.extension().and_then(|ext| {
            EXTENSIONS
                .iter()
                .position(|known| ext.to_string_lossy().eq_ignore_ascii_case(known))
        }) else {
            continue;
        };
        let name = entry.file_name();
        if path.is_file() && best.as_ref().is_none_or(|(r, n)| (rank, &name) < (*r, n)) {
            best = Some((rank, name));
        }
    }

    best.map(|(_, name)| parent.join(name))
}

pub fn get_image_path(recipe_path: &str, recipe_name: &str) -> Option<PathBuf> {
    let found = find_image_path(recipe_path, recipe_name);
    if found.is_none() {
        warn_missing_image(recipe_path, recipe_name);
    }
    found
}

fn warn_missing_image(recipe_path: &str, recipe_name: &str) {
    let parent = Path::new(recipe_path)
        .parent()
        .unwrap_or_else(|| Path::new(""));
    warn!("Image file {} missing.", parent.join(recipe_name).display());
}

/// The first http(s) URL in the `image`, `images`, `picture` or `pictures` metadata.
/// Used when no companion image file sits next to the recipe.
/// A list is read as JSON, so a comma inside a URL (`w_800,c_fill`) stays in the URL.
pub fn metadata_image_url(metadata: &std::collections::HashMap<String, String>) -> Option<String> {
    let is_url = |text: &str| text.starts_with("http://") || text.starts_with("https://");
    ["image", "images", "picture", "pictures"]
        .iter()
        .filter_map(|key| {
            metadata.get(*key).or_else(|| {
                metadata
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case(key))
                    .map(|(_, v)| v)
            })
        })
        .find_map(|value| {
            let value = value.trim();
            if value.starts_with('[') {
                let items = serde_json::from_str::<Vec<serde_json::Value>>(value).ok()?;
                return items
                    .iter()
                    .filter_map(serde_json::Value::as_str)
                    .map(str::trim)
                    .find(|item| is_url(item))
                    .map(str::to_string);
            }
            value
                .split_whitespace()
                .map(|token| token.trim_end_matches(','))
                .find(|token| is_url(token))
                .map(str::to_string)
        })
}

pub fn find_recipe_file_paths(recipe_search_root: &str, ignore_file: &str) -> Vec<PathBuf> {
    let mut recipe_paths = Vec::new();

    // Build gitignore matcher
    let relative_dir = match find_git_repository_root() {
        Some(root) => root.canonicalize().unwrap_or(root),
        None => Path::new(".")
            .canonicalize()
            .unwrap_or_else(|_| PathBuf::from(".")),
    };

    let mut gitignore_builder = GitignoreBuilder::new(&relative_dir);
    if !ignore_file.is_empty() {
        let ignore_path = relative_dir.join(ignore_file);
        if ignore_path.exists() {
            if let Some(err) = gitignore_builder.add(&ignore_path) {
                warn!("Error loading ignore file {:?}: {:?}", ignore_path, err);
            } else {
                debug!("Loaded ignore rules from {:?}", ignore_path);
            }
        }
    }
    let gitignore = gitignore_builder
        .build()
        .unwrap_or_else(|_| ignore::gitignore::Gitignore::empty());

    let walk = WalkDir::new(recipe_search_root).into_iter();
    for entry in walk
        .filter_entry(|e| {
            let path = e.path();

            // Exclude git folder
            if path.ends_with(".git") {
                return false;
            }

            // Get relative path for ignore checking (canonicalize so short/relative prefixes match)
            let canonical_path = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
            if canonical_path
                .strip_prefix(&relative_dir)
                .map(|rel| gitignore.matched(rel, path.is_dir()).is_ignore())
                .unwrap_or(false)
            {
                debug!("Ignoring directory or file {:?}", path);
                return false;
            }
            true
        })
        .flatten()
    {
        let path = entry.path();
        if path.is_file() && path.extension().is_some_and(|ext| ext == "cook") {
            recipe_paths.push(path.to_path_buf());
        }
    }

    recipe_paths.sort();
    recipe_paths
}

pub fn resolve_recipe_paths(
    search_root: &Path,
    config: &crate::types::Config,
) -> Result<Vec<PathBuf>, String> {
    if config.recipe_files.is_empty() {
        return Ok(find_recipe_file_paths(
            &search_root.to_string_lossy(),
            &config.ignore_file,
        ));
    }

    let mut seen = HashSet::new();
    let mut recipe_paths = Vec::new();
    let mut push_unique = |path: PathBuf| {
        let key = path.canonicalize().unwrap_or_else(|_| path.clone());
        if seen.insert(key) {
            recipe_paths.push(path);
        }
    };

    for raw in &config.recipe_files {
        let direct = PathBuf::from(raw);
        let resolved = if direct.exists() {
            direct
        } else {
            let joined = search_root.join(raw);
            if joined.exists() {
                joined
            } else {
                return Err(format!("Recipe path '{}' not found", raw));
            }
        };

        if resolved.is_file() {
            if resolved.extension().is_some_and(|ext| ext == "cook") {
                push_unique(resolved);
            } else {
                return Err(format!("Recipe file '{}' must have a .cook extension", raw));
            }
        } else if resolved.is_dir() {
            for found in find_recipe_file_paths(&resolved.to_string_lossy(), &config.ignore_file) {
                push_unique(found);
            }
        } else {
            return Err(format!("Recipe path '{}' is not a file or directory", raw));
        }
    }

    Ok(recipe_paths)
}

/// Structured diagnostics and extracted recipe facts from validating a `.cook` file.
#[derive(Debug, Clone, Default)]
pub struct RecipeValidation {
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub metadata: std::collections::HashMap<String, String>,
    pub ingredients: Vec<String>,
    pub cookware: Vec<String>,
    pub recipe_references: Vec<String>,
}

fn format_cooklang_diag(content: &str, diag: &cooklang::error::SourceDiag) -> String {
    if let Some((span, _)) = diag.labels.first() {
        let offset = span.start().min(content.len());
        let line = content.as_bytes()[..offset]
            .iter()
            .filter(|&&b| b == b'\n')
            .count()
            + 1;
        format!("line {line}: {}", diag.message)
    } else {
        diag.message.to_string()
    }
}

/// Read and strictly parse a `.cook` file, collecting Cooklang syntax errors/warnings,
/// metadata keys, and ingredient/cookware names for `cook-docs doctor --check-recipes`.
pub fn validate_recipe_file(recipe_path: &str) -> Result<RecipeValidation, String> {
    let content =
        fs::read_to_string(recipe_path).map_err(|e| format!("Failed to read recipe file: {e}"))?;

    let parser =
        cooklang::CooklangParser::new(cooklang::Extensions::all(), cooklang::Converter::default());
    let parsed = parser.parse(&content);
    let report = parsed.report();

    let errors: Vec<String> = report
        .errors()
        .map(|d| format_cooklang_diag(&content, d))
        .collect();
    let warnings: Vec<String> = report
        .warnings()
        .map(|d| format_cooklang_diag(&content, d))
        .collect();

    let mut metadata = std::collections::HashMap::new();
    let mut ingredients = Vec::new();
    let mut cookware = Vec::new();
    let mut recipe_references = Vec::new();

    if let Some(recipe) = parsed.into_output() {
        for (k, v) in &recipe.metadata.map {
            let key_str = if let Some(s) = k.as_str() {
                s.to_string()
            } else {
                serde_json::to_string(k).unwrap_or_default()
            };
            let val_str = if let Some(s) = v.as_str() {
                s.to_string()
            } else if let Some(b) = v.as_bool() {
                b.to_string()
            } else if let Some(n) = v.as_f64() {
                n.to_string()
            } else if let Some(n) = v.as_i64() {
                n.to_string()
            } else {
                serde_json::to_string(v).unwrap_or_default()
            };
            metadata.insert(key_str, val_str);
        }

        for ing in &recipe.ingredients {
            if !ing.name.trim().is_empty() {
                ingredients.push(ing.name.clone());
            }
            if let Some(r) = &ing.reference {
                let ref_path = r.path("/");
                if !recipe_references
                    .iter()
                    .any(|existing| existing == &ref_path)
                {
                    recipe_references.push(ref_path);
                }
            }
        }
        for cw in &recipe.cookware {
            if !cw.name.trim().is_empty() {
                cookware.push(cw.name.clone());
            }
        }
    }

    Ok(RecipeValidation {
        errors,
        warnings,
        metadata,
        ingredients,
        cookware,
        recipe_references,
    })
}

fn approx_kitchen_fraction(val: f64) -> Option<String> {
    if !val.is_finite() || val <= 0.0 {
        return None;
    }
    let whole = val.floor() as i64;
    let frac = val - whole as f64;
    if frac < 1e-4 {
        return Some(whole.to_string());
    }
    if (1.0 - frac) < 1e-4 {
        return Some((whole + 1).to_string());
    }
    for den in [2_i64, 3, 4, 6, 8, 12, 16] {
        let num = (frac * den as f64).round() as i64;
        if num > 0 && num < den && (frac - (num as f64 / den as f64)).abs() < 1e-3 {
            return if whole == 0 {
                Some(format!("{num}/{den}"))
            } else {
                Some(format!("{whole} {num}/{den}"))
            };
        }
    }
    None
}

fn quantity_has_fraction(qty: &cooklang::quantity::Quantity) -> bool {
    match qty.value() {
        cooklang::quantity::Value::Number(cooklang::quantity::Number::Fraction { .. }) => true,
        cooklang::quantity::Value::Range { start, end } => {
            matches!(start, cooklang::quantity::Number::Fraction { .. })
                || matches!(end, cooklang::quantity::Number::Fraction { .. })
        }
        _ => false,
    }
}

fn format_cooklang_number(
    num: &cooklang::quantity::Number,
    prefer_fraction: bool,
) -> (f64, String) {
    match num {
        cooklang::quantity::Number::Regular(f) => {
            let raw = if (*f - f.round()).abs() < 1e-6 {
                format!("{}", f.round() as i64)
            } else if prefer_fraction && let Some(frac) = approx_kitchen_fraction(*f) {
                frac
            } else {
                let s = format!("{:.2}", f);
                s.trim_end_matches('0').trim_end_matches('.').to_string()
            };
            (*f, raw)
        }
        cooklang::quantity::Number::Fraction {
            whole, num, den, ..
        } => {
            let val = *whole as f64 + (*num as f64 / *den as f64);
            let raw = if *num == 0 {
                whole.to_string()
            } else if *whole == 0 {
                format!("{num}/{den}")
            } else {
                format!("{whole} {num}/{den}")
            };
            (val, raw)
        }
    }
}

fn cooklang_value_to_parts(
    val: &cooklang::quantity::Value,
    prefer_fraction: bool,
) -> (bool, f64, String) {
    match val {
        cooklang::quantity::Value::Number(num) => {
            let (v, raw) = format_cooklang_number(num, prefer_fraction);
            (true, v, raw)
        }
        cooklang::quantity::Value::Range { start, end } => {
            let (s_val, s_raw) = format_cooklang_number(start, prefer_fraction);
            let (_, e_raw) = format_cooklang_number(end, prefer_fraction);
            (true, s_val, format!("{s_raw}-{e_raw}"))
        }
        cooklang::quantity::Value::Text(t) => (false, 0.0, t.clone()),
    }
}

fn cooklang_quantity_to_amount(
    qty: &cooklang::quantity::Quantity,
    prefer_fraction: bool,
) -> crate::types::IngredientAmount {
    let (is_numeric, quantity, quantity_raw) =
        cooklang_value_to_parts(qty.value(), prefer_fraction);
    crate::types::IngredientAmount {
        is_numeric,
        quantity,
        quantity_raw,
        unit: qty.unit().unwrap_or("").to_string(),
        fixed: is_numeric && !qty.scalable(),
    }
}

fn normalize_category_tag_key(raw: &str) -> String {
    raw.trim()
        .replace('\\', "/")
        .split('/')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase)
        .collect::<Vec<_>>()
        .join("/")
}

fn push_unique_tag(out: &mut Vec<String>, seen: &mut std::collections::HashSet<String>, raw: &str) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return;
    }
    if seen.insert(trimmed.to_ascii_lowercase()) {
        out.push(trimmed.to_string());
    }
}

fn resolve_category_tags(
    categories: &[String],
    category_tags: &BTreeMap<String, Vec<String>>,
) -> Vec<String> {
    if categories.is_empty() || category_tags.is_empty() {
        return Vec::new();
    }
    let normalized_map: std::collections::HashMap<String, &Vec<String>> = category_tags
        .iter()
        .map(|(k, v)| (normalize_category_tag_key(k), v))
        .filter(|(k, _)| !k.is_empty())
        .collect();
    let segs: Vec<String> = categories
        .iter()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect();
    for end in (1..=segs.len()).rev() {
        let prefix = segs[..end].join("/");
        if let Some(tags) = normalized_map.get(&prefix) {
            let mut out = Vec::with_capacity(tags.len());
            let mut seen = std::collections::HashSet::new();
            for tag in *tags {
                push_unique_tag(&mut out, &mut seen, tag);
            }
            return out;
        }
    }
    Vec::new()
}

fn merge_recipe_tags(
    default_tags: &[String],
    frontmatter: &BTreeMap<String, serde_json::Value>,
) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for tag in default_tags {
        push_unique_tag(&mut out, &mut seen, tag);
    }
    if let Some((_, val)) = frontmatter
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("tags"))
    {
        match val {
            serde_json::Value::Array(items) => {
                for item in items {
                    if let Some(s) = item.as_str() {
                        push_unique_tag(&mut out, &mut seen, s);
                    }
                }
            }
            serde_json::Value::String(s) => {
                for part in s.split(',') {
                    push_unique_tag(&mut out, &mut seen, part);
                }
            }
            _ => {}
        }
    }
    out
}

fn push_unique_note(notes: &mut Vec<String>, raw: Option<&str>) {
    if let Some(note) = raw {
        let trimmed = note.trim();
        if !trimmed.is_empty() && !notes.iter().any(|n| n.eq_ignore_ascii_case(trimmed)) {
            notes.push(trimmed.to_string());
        }
    }
}

fn add_to_grouped_quantity(
    group: &mut cooklang::quantity::GroupedQuantity,
    qty: &cooklang::quantity::Quantity,
    converter: &cooklang::Converter,
) {
    if let Some(u) = qty.unit()
        && converter.find_unit(u).is_none()
    {
        let lower = u.trim().to_ascii_lowercase();
        let trimmed = lower.trim_end_matches('.');
        if converter.find_unit(&lower).is_some() {
            let norm_qty = cooklang::quantity::Quantity::new(qty.value().clone(), Some(lower));
            group.add(&norm_qty, converter);
            return;
        } else if trimmed != lower && converter.find_unit(trimmed).is_some() {
            let norm_qty =
                cooklang::quantity::Quantity::new(qty.value().clone(), Some(trimmed.to_string()));
            group.add(&norm_qty, converter);
            return;
        }
    }
    group.add(qty, converter);
}

fn strip_cook_ext(s: &str) -> &str {
    if s.len() >= 5 && s[s.len() - 5..].eq_ignore_ascii_case(".cook") {
        &s[..s.len() - 5]
    } else {
        s
    }
}

struct IngredientAgg {
    name: String,
    reference: String,
    scalable_group: cooklang::quantity::GroupedQuantity,
    fixed_group: cooklang::quantity::GroupedQuantity,
    group_order: Vec<bool>,
    had_fraction_scalable: bool,
    had_fraction_fixed: bool,
    notes: Vec<String>,
}

fn aggregate_ingredients(
    parsed_recipe: &cooklang::Recipe,
    converter: &cooklang::Converter,
    current_recipe_path: &Path,
    config: &crate::types::Config,
) -> Vec<crate::types::Ingredient> {
    let mut order: Vec<(String, bool, String)> = Vec::new();
    let mut entries: std::collections::HashMap<(String, bool, String), IngredientAgg> =
        std::collections::HashMap::new();

    for ing in &parsed_recipe.ingredients {
        let raw_name = if ing.reference.is_some() {
            strip_cook_ext(&ing.name)
        } else {
            ing.name.as_str()
        };
        if raw_name.trim().is_empty() {
            continue;
        }
        let ref_path = ing
            .reference
            .as_ref()
            .map(|r| r.path("/"))
            .unwrap_or_default();
        let ref_key = if ref_path.is_empty() {
            String::new()
        } else {
            crate::enrichment::resolve_recipe_reference(&ref_path, current_recipe_path, config)
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|| ref_path.to_ascii_lowercase())
        };
        let key = (
            raw_name.trim().to_ascii_lowercase(),
            ing.modifiers().is_optional(),
            ref_key,
        );
        let agg = entries.entry(key.clone()).or_insert_with(|| {
            order.push(key);
            IngredientAgg {
                name: raw_name.to_string(),
                reference: ref_path.clone(),
                scalable_group: cooklang::quantity::GroupedQuantity::empty(),
                fixed_group: cooklang::quantity::GroupedQuantity::empty(),
                group_order: Vec::new(),
                had_fraction_scalable: false,
                had_fraction_fixed: false,
                notes: Vec::new(),
            }
        });
        push_unique_note(&mut agg.notes, ing.note.as_deref());
        if let Some(qty) = &ing.quantity {
            // Classify before unit normalization/grouping because cooklang's
            // Quantity::new and try_add reset `scalable` to false.
            let is_fixed = !qty.value().is_text() && !qty.scalable();
            if !agg.group_order.contains(&is_fixed) {
                agg.group_order.push(is_fixed);
            }
            if is_fixed {
                if quantity_has_fraction(qty) {
                    agg.had_fraction_fixed = true;
                }
                add_to_grouped_quantity(&mut agg.fixed_group, qty, converter);
            } else {
                if quantity_has_fraction(qty) {
                    agg.had_fraction_scalable = true;
                }
                add_to_grouped_quantity(&mut agg.scalable_group, qty, converter);
            }
        }
    }

    let mut out = Vec::with_capacity(order.len());
    for key in order {
        let optional = key.1;
        let Some(agg) = entries.remove(&key) else {
            continue;
        };
        let note = agg.notes.join(", ");
        if agg.scalable_group.is_empty() && agg.fixed_group.is_empty() {
            out.push(crate::types::Ingredient {
                name: agg.name,
                amount: crate::types::IngredientAmount {
                    is_numeric: false,
                    quantity: 0.0,
                    quantity_raw: String::new(),
                    unit: String::new(),
                    fixed: false,
                },
                note,
                optional,
                reference: agg.reference,
            });
            continue;
        }
        let mut scalable_group = Some(agg.scalable_group);
        let mut fixed_group = Some(agg.fixed_group);
        for is_fixed in agg.group_order {
            let (group, prefer_fraction) = if is_fixed {
                (fixed_group.take(), agg.had_fraction_fixed)
            } else {
                (scalable_group.take(), agg.had_fraction_scalable)
            };
            if let Some(group) = group {
                for qty in group.into_vec() {
                    let mut amount = cooklang_quantity_to_amount(&qty, prefer_fraction);
                    amount.fixed = is_fixed && amount.is_numeric;
                    out.push(crate::types::Ingredient {
                        name: agg.name.clone(),
                        amount,
                        note: note.clone(),
                        optional,
                        reference: agg.reference.clone(),
                    });
                }
            }
        }
    }
    out
}

struct CookwareAgg {
    name: String,
    value: Option<cooklang::quantity::Value>,
    had_fraction: bool,
    notes: Vec<String>,
}

fn aggregate_cookware(parsed_recipe: &cooklang::Recipe) -> Vec<crate::types::Cookware> {
    use cooklang::quantity::{TryAdd, Value};

    let mut order: Vec<(String, bool)> = Vec::new();
    let mut items: std::collections::HashMap<(String, bool), CookwareAgg> =
        std::collections::HashMap::new();

    for cw in &parsed_recipe.cookware {
        if cw.name.trim().is_empty() {
            continue;
        }
        let key = (
            cw.name.trim().to_ascii_lowercase(),
            cw.modifiers().is_optional(),
        );
        let agg = items.entry(key.clone()).or_insert_with(|| {
            order.push(key);
            CookwareAgg {
                name: cw.name.clone(),
                value: None,
                had_fraction: false,
                notes: Vec::new(),
            }
        });
        push_unique_note(&mut agg.notes, cw.note.as_deref());
        if let Some(qty) = &cw.quantity {
            if quantity_has_fraction(qty) {
                agg.had_fraction = true;
            }
            let next = qty.value();
            match (&mut agg.value, next) {
                (None, v) => agg.value = Some(v.clone()),
                (Some(Value::Text(_)), v @ (Value::Number(_) | Value::Range { .. })) => {
                    agg.value = Some(v.clone());
                }
                (Some(Value::Text(cur)), Value::Text(new)) => {
                    if cur.is_empty() && !new.is_empty() {
                        *cur = new.clone();
                    }
                }
                (Some(Value::Number(_) | Value::Range { .. }), Value::Text(_)) => {}
                (Some(Value::Number(a)), Value::Number(b)) => {
                    if b.value() > a.value() {
                        *a = *b;
                    }
                }
                (
                    Some(cur @ Value::Range { .. }),
                    rhs @ (Value::Range { .. } | Value::Number(_)),
                )
                | (Some(cur @ Value::Number(_)), rhs @ Value::Range { .. }) => {
                    if let Ok(summed) = cur.try_add(rhs) {
                        *cur = summed;
                    }
                }
            }
        }
    }

    order
        .into_iter()
        .filter_map(|key| {
            let optional = key.1;
            let agg = items.remove(&key)?;
            let (is_numeric, quantity, quantity_raw) = if let Some(val) = &agg.value {
                cooklang_value_to_parts(val, agg.had_fraction)
            } else {
                (false, 1.0, String::new())
            };
            Some(crate::types::Cookware {
                is_numeric,
                name: agg.name,
                quantity,
                quantity_raw,
                note: agg.notes.join(", "),
                optional,
            })
        })
        .collect()
}

fn is_inside_markdown_link(prefix: &str) -> bool {
    let mut chars = prefix.chars().peekable();
    let mut bracket_depth = 0usize;
    let mut paren_depth = 0usize;
    let mut in_link_url = false;

    while let Some(ch) = chars.next() {
        match ch {
            '\\' => {
                chars.next();
            }
            '[' if !in_link_url => bracket_depth += 1,
            ']' if !in_link_url && bracket_depth > 0 => {
                bracket_depth -= 1;
                if bracket_depth == 0 && chars.peek() == Some(&'(') {
                    chars.next();
                    in_link_url = true;
                    paren_depth = 1;
                }
            }
            '(' if in_link_url => paren_depth += 1,
            ')' if in_link_url => {
                paren_depth -= 1;
                if paren_depth == 0 {
                    in_link_url = false;
                }
            }
            _ => {}
        }
    }

    bracket_depth > 0 || in_link_url
}

fn json_value_to_meta_string(v: &serde_json::Value) -> Option<String> {
    match v {
        serde_json::Value::Null => None,
        serde_json::Value::String(s) => Some(s.clone()),
        serde_json::Value::Bool(b) => Some(b.to_string()),
        serde_json::Value::Number(n) => Some(n.to_string()),
        other => Some(serde_json::to_string(other).unwrap_or_default()),
    }
}

fn flatten_json_object_to_metadata(
    prefix: &str,
    map: &serde_json::Map<String, serde_json::Value>,
    out: &mut std::collections::HashMap<String, String>,
) {
    for (sub_key, v) in map {
        let full_key = format!("{prefix}.{sub_key}");
        if let serde_json::Value::Object(nested) = v {
            flatten_json_object_to_metadata(&full_key, nested, out);
        } else if let Some(val_str) = json_value_to_meta_string(v) {
            out.insert(full_key, val_str);
        }
    }
}

pub fn parse_file(
    recipe_path: &str,
    config: &crate::types::Config,
) -> Result<crate::types::Recipe, String> {
    if config.link_in_steps {
        let index = crate::enrichment::RecipeLinkIndex::build(config);
        parse_file_with_links(recipe_path, config, Some(&index))
    } else {
        parse_file_with_links(recipe_path, config, None)
    }
}

pub fn parse_file_with_links(
    recipe_path: &str,
    config: &crate::types::Config,
    link_index: Option<&crate::enrichment::RecipeLinkIndex>,
) -> Result<crate::types::Recipe, String> {
    let recipe_name = get_recipe_name(recipe_path);
    let recipe_slug = slugify_filename(&recipe_name);
    let categories: Vec<String> = relative_recipe_dir(recipe_path, config)
        .unwrap_or_default()
        .components()
        .filter_map(|c| match c {
            Component::Normal(s) => Some(s.to_string_lossy().to_string()),
            _ => None,
        })
        .collect();
    let rel_root = if categories.is_empty() {
        ".".to_string()
    } else {
        vec![".."; categories.len()].join("/")
    };

    let mut info = crate::types::Info {
        recipe_file_path: recipe_path.to_string(),
        recipe_name,
        recipe_slug,
        new_recipe_file_path: "".to_string(),
        image_file_path: "".to_string(),
        image_file_name: "".to_string(),
        image_slug: "".to_string(),
        image_url: "".to_string(),
        rel_root,
        categories,
        default_tags: Vec::new(),
        tags: Vec::new(),
    };

    info.new_recipe_file_path = get_new_recipe_path(recipe_path, &info.recipe_name, config)
        .to_string_lossy()
        .to_string();

    if let Some(img_path) = find_image_path(recipe_path, &info.recipe_name) {
        info.image_file_path = img_path.to_string_lossy().to_string();
        info.image_file_name = img_path
            .file_name()
            .and_then(|f| f.to_str())
            .unwrap_or("")
            .to_string();
        info.image_slug = resolve_image_slug(&info.image_file_name, config);
    }

    let content = fs::read_to_string(recipe_path)
        .map_err(|e| format!("Failed to read recipe file: {}", e))?
        .replace("\r\n", "\n");

    let converter = cooklang::Converter::default();
    let parser = cooklang::CooklangParser::new(cooklang::Extensions::all(), converter.clone());
    let parsed_recipe = parser
        .parse(&content)
        .into_output()
        .ok_or_else(|| "Failed to parse recipe content".to_string())?;

    let mut metadata = std::collections::HashMap::new();
    let mut frontmatter = BTreeMap::new();
    for (k, v) in &parsed_recipe.metadata.map {
        let key_str = if let Some(s) = k.as_str() {
            s.to_string()
        } else {
            serde_json::to_string(k).unwrap_or_default()
        };
        if let Ok(json_val) = serde_json::to_value(v) {
            if let serde_json::Value::Object(map) = &json_val {
                flatten_json_object_to_metadata(&key_str, map, &mut metadata);
            } else if let Some(val_str) = json_value_to_meta_string(&json_val) {
                metadata.insert(key_str.clone(), val_str);
            }
            frontmatter.insert(key_str, json_val);
        }
    }

    if info.image_file_name.is_empty() {
        match metadata_image_url(&metadata) {
            Some(url) => info.image_url = url,
            None => warn_missing_image(recipe_path, &info.recipe_name),
        }
    }

    info.default_tags = resolve_category_tags(&info.categories, &config.category_tags);
    info.tags = merge_recipe_tags(&info.default_tags, &frontmatter);

    let (steps, sections, notes) =
        parse_sections_and_steps(&parsed_recipe, &content, &info, config, link_index);

    let aggregated_ingredients = aggregate_ingredients(
        &parsed_recipe,
        &converter,
        Path::new(&info.recipe_file_path),
        config,
    );
    let aggregated_cookware = aggregate_cookware(&parsed_recipe);

    Ok(crate::types::Recipe {
        steps,
        sections,
        notes,
        ingredients: aggregated_ingredients,
        cookware: aggregated_cookware,
        metadata,
        frontmatter,
        config: config.clone(),
        info,
    })
}

fn strip_yaml_frontmatter_raw(raw: &str) -> &str {
    let Some(rest) = raw
        .strip_prefix("---\n")
        .or_else(|| raw.strip_prefix("---\r\n"))
    else {
        return raw;
    };
    let mut offset = 0usize;
    for line in rest.split_inclusive('\n') {
        if line.trim() == "---" {
            return &rest[offset + line.len()..];
        }
        offset += line.len();
    }
    raw
}

fn extract_step_comments(raw: &str) -> Vec<Vec<String>> {
    let body = strip_yaml_frontmatter_raw(raw);
    let mut result: Vec<Vec<String>> = Vec::new();
    let mut cur_comments: Vec<String> = Vec::new();
    let mut cur_has_step_text = false;
    let mut in_block_comment = false;
    let mut cur_block = String::new();

    let flush = |comments: &mut Vec<String>, has_text: &mut bool, out: &mut Vec<Vec<String>>| {
        if *has_text {
            out.push(std::mem::take(comments));
        } else {
            comments.clear();
        }
        *has_text = false;
    };

    for raw_line in body.lines() {
        let line = raw_line.trim_end_matches('\r');
        if !in_block_comment {
            let trimmed = line.trim_start();
            if trimmed.is_empty()
                || trimmed.starts_with(">>")
                || trimmed.starts_with('=')
                || trimmed.starts_with('>')
            {
                flush(&mut cur_comments, &mut cur_has_step_text, &mut result);
                continue;
            }
        }

        let mut i = 0usize;
        let bytes = line.as_bytes();
        while i < bytes.len() {
            if in_block_comment {
                if let Some(end_rel) = line[i..].find("-]") {
                    cur_block.push_str(&line[i..i + end_rel]);
                    let trimmed = cur_block.trim();
                    if !trimmed.is_empty() {
                        cur_comments.push(trimmed.to_string());
                    }
                    cur_block.clear();
                    in_block_comment = false;
                    i += end_rel + 2;
                } else {
                    cur_block.push_str(&line[i..]);
                    cur_block.push(' ');
                    break;
                }
            } else if line[i..].starts_with("[-") {
                in_block_comment = true;
                cur_block.clear();
                i += 2;
            } else if line[i..].starts_with("--") {
                let comment = line[i + 2..].trim();
                if !comment.is_empty() {
                    cur_comments.push(comment.to_string());
                }
                break;
            } else {
                let ch = line[i..].chars().next().unwrap();
                if !ch.is_whitespace() {
                    cur_has_step_text = true;
                }
                i += ch.len_utf8();
            }
        }
    }

    flush(&mut cur_comments, &mut cur_has_step_text, &mut result);
    result
}

fn format_note_run_text(run: &cooklang::model::TextRun) -> String {
    match (run.strong, run.emphasis) {
        (true, true) => format!("***{}***", run.value),
        (true, false) => format!("**{}**", run.value),
        (false, true) => format!("*{}*", run.value),
        (false, false) => run.value.clone(),
    }
}

fn render_note_to_markdown(
    note: &cooklang::model::Note,
    current_recipe_path: &Path,
    current_output_path: &Path,
    config: &crate::types::Config,
) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < note.items.len() {
        if let Some(dest) = note.items[i].link.as_deref() {
            let mut label = String::new();
            while i < note.items.len() && note.items[i].link.as_deref() == Some(dest) {
                label.push_str(&format_note_run_text(&note.items[i]));
                i += 1;
            }
            if let Some(safe_dest) = crate::enrichment::sanitize_and_rewrite_note_link(
                dest,
                current_recipe_path,
                current_output_path,
                config,
            ) {
                out.push_str(&crate::enrichment::format_markdown_link(&label, &safe_dest));
            } else {
                out.push_str(&label);
            }
        } else {
            out.push_str(&format_note_run_text(&note.items[i]));
            i += 1;
        }
    }
    out
}

fn extract_callout_headers(content: &str) -> Vec<Option<String>> {
    use cooklang::parser::{BlockKind, Event, PullParser};
    use cooklang::text::TextFragmentKind;

    let mut headers = Vec::new();
    let mut in_text_block = false;
    let mut lines: Vec<String> = Vec::new();

    for event in PullParser::new(content, cooklang::Extensions::all()) {
        match event {
            Event::Start(BlockKind::Text) => {
                in_text_block = true;
                lines.clear();
            }
            Event::Text(text) if in_text_block => {
                let mut line = String::new();
                for frag in text.fragments() {
                    if !matches!(frag.kind(), TextFragmentKind::SoftBreak) {
                        line.push_str(frag.text());
                    }
                }
                let trimmed = line.trim();
                if !trimmed.is_empty() {
                    lines.push(trimmed.to_string());
                }
            }
            Event::End(BlockKind::Text) if in_text_block => {
                in_text_block = false;
                if lines.len() >= 2 && crate::document::has_callout_prefix(&lines[0]) {
                    headers.push(Some(lines[0].clone()));
                } else {
                    headers.push(None);
                }
                lines.clear();
            }
            _ => {}
        }
    }

    headers
}

fn parse_sections_and_steps(
    parsed_recipe: &cooklang::Recipe,
    content: &str,
    info: &crate::types::Info,
    config: &crate::types::Config,
    link_index: Option<&crate::enrichment::RecipeLinkIndex>,
) -> (
    Vec<crate::types::Step>,
    Vec<crate::types::Section>,
    Vec<String>,
) {
    let step_comments = extract_step_comments(content);
    let callout_headers = extract_callout_headers(content);
    let mut global_step_idx = 0usize;
    let mut note_block_idx = 0usize;
    let mut steps = Vec::new();
    let mut sections = Vec::new();
    let mut notes = Vec::new();

    let current_recipe_path = Path::new(&info.recipe_file_path);
    let current_output_path = Path::new(&info.new_recipe_file_path);

    for section in &parsed_recipe.sections {
        let sec_name = section.name.clone().unwrap_or_default();
        let mut sec_steps = Vec::new();
        let mut sec_notes = Vec::new();
        let mut sec_items = Vec::new();
        let mut sec_step_num = 0usize;
        for item in &section.content {
            match item {
                cooklang::model::Content::Text(note) => {
                    let header = callout_headers
                        .get(note_block_idx)
                        .and_then(Option::as_deref);
                    note_block_idx += 1;
                    let rendered = render_note_to_markdown(
                        note,
                        current_recipe_path,
                        current_output_path,
                        config,
                    );
                    let trimmed = rendered.trim();
                    if !trimmed.is_empty() {
                        let final_note = if let Some(h) = header
                            && let Some(after) = trimmed.strip_prefix(h)
                            && let Some(rest) = after.strip_prefix(' ')
                        {
                            format!("{h}\n{rest}")
                        } else {
                            trimmed.to_string()
                        };
                        sec_notes.push(final_note.clone());
                        notes.push(final_note.clone());
                        sec_items.push(crate::types::SectionItem {
                            kind: "note".to_string(),
                            step_number: 0,
                            step: None,
                            note: final_note,
                        });
                    }
                }
                cooklang::model::Content::Step(step) => {
                    let mut directions = String::new();
                    let mut timers = Vec::new();
                    let mut ingredients = Vec::new();
                    let mut cookware = Vec::new();

                    for step_item in &step.items {
                        match step_item {
                            cooklang::model::Item::Text { value } => {
                                directions.push_str(value);
                            }
                            cooklang::model::Item::Ingredient { index } => {
                                if let Some(ing) = parsed_recipe.ingredients.get(*index) {
                                    let ing_name = if ing.reference.is_some() {
                                        strip_cook_ext(&ing.name).to_string()
                                    } else {
                                        ing.name.clone()
                                    };
                                    let ref_path = ing
                                        .reference
                                        .as_ref()
                                        .map(|r| r.path("/"))
                                        .unwrap_or_default();
                                    let display_name =
                                        ing.alias.clone().unwrap_or_else(|| ing_name.clone());

                                    if !ref_path.is_empty() {
                                        if !is_inside_markdown_link(&directions)
                                            && let Some(rel) =
                                                crate::enrichment::resolve_recipe_reference_markdown_link(
                                                    &ref_path,
                                                    current_recipe_path,
                                                    current_output_path,
                                                    config,
                                                )
                                        {
                                            directions.push_str(
                                                &crate::enrichment::format_markdown_link(
                                                    &display_name,
                                                    &rel,
                                                ),
                                            );
                                        } else {
                                            directions.push_str(&display_name);
                                        }
                                    } else if config.link_in_steps
                                        && let Some(links) = link_index
                                        && !is_inside_markdown_link(&directions)
                                    {
                                        let linked = links.link_with_display(
                                            &ing_name,
                                            &display_name,
                                            current_output_path,
                                        );
                                        directions.push_str(&linked);
                                    } else {
                                        directions.push_str(&display_name);
                                    }

                                    let amount = if let Some(qty) = &ing.quantity {
                                        cooklang_quantity_to_amount(qty, false)
                                    } else {
                                        crate::types::IngredientAmount {
                                            is_numeric: false,
                                            quantity: 0.0,
                                            quantity_raw: String::new(),
                                            unit: String::new(),
                                            fixed: false,
                                        }
                                    };

                                    ingredients.push(crate::types::Ingredient {
                                        name: ing_name,
                                        amount,
                                        note: ing.note.clone().unwrap_or_default(),
                                        optional: ing.modifiers().is_optional(),
                                        reference: ref_path,
                                    });
                                }
                            }
                            cooklang::model::Item::Cookware { index } => {
                                if let Some(cw) = parsed_recipe.cookware.get(*index) {
                                    directions.push_str(cw.display_name());

                                    let (is_numeric, quantity, quantity_raw) =
                                        if let Some(qty) = &cw.quantity {
                                            let amt = cooklang_quantity_to_amount(qty, false);
                                            (amt.is_numeric, amt.quantity, amt.quantity_raw)
                                        } else {
                                            (false, 1.0, String::new())
                                        };

                                    cookware.push(crate::types::Cookware {
                                        is_numeric,
                                        name: cw.name.clone(),
                                        quantity,
                                        quantity_raw,
                                        note: cw.note.clone().unwrap_or_default(),
                                        optional: cw.modifiers().is_optional(),
                                    });
                                }
                            }
                            cooklang::model::Item::Timer { index } => {
                                if let Some(t) = parsed_recipe.timers.get(*index) {
                                    let name = t.name.clone().unwrap_or_default();
                                    let (duration, duration_raw, unit) = if let Some(qty) =
                                        &t.quantity
                                    {
                                        let amt = cooklang_quantity_to_amount(qty, true);
                                        if amt.unit.is_empty() {
                                            directions.push_str(&amt.quantity_raw);
                                        } else if amt.quantity_raw.is_empty() {
                                            directions.push_str(&amt.unit);
                                        } else {
                                            directions.push_str(&format!(
                                                "{} {}",
                                                amt.quantity_raw, amt.unit
                                            ));
                                        }
                                        let duration = match qty.value() {
                                            cooklang::quantity::Value::Range { start, end } => {
                                                let (s_val, _) =
                                                    format_cooklang_number(start, true);
                                                let (e_val, _) = format_cooklang_number(end, true);
                                                s_val.max(e_val)
                                            }
                                            _ => amt.quantity,
                                        };
                                        (duration, amt.quantity_raw, amt.unit)
                                    } else {
                                        if !name.is_empty() {
                                            directions.push_str(&name);
                                        }
                                        (0.0, String::new(), String::new())
                                    };

                                    timers.push(crate::types::Timer {
                                        name,
                                        duration,
                                        duration_raw,
                                        unit,
                                    });
                                }
                            }
                            cooklang::model::Item::InlineQuantity { index } => {
                                if let Some(qty) = parsed_recipe.inline_quantities.get(*index) {
                                    let amt = cooklang_quantity_to_amount(qty, true);
                                    if amt.unit.is_empty() {
                                        directions.push_str(&amt.quantity_raw);
                                    } else if amt.quantity_raw.is_empty() {
                                        directions.push_str(&amt.unit);
                                    } else {
                                        directions.push_str(&format!(
                                            "{} {}",
                                            amt.quantity_raw, amt.unit
                                        ));
                                    }
                                }
                            }
                        }
                    }

                    let comments = step_comments
                        .get(global_step_idx)
                        .cloned()
                        .unwrap_or_default();
                    global_step_idx += 1;

                    let parsed_step = crate::types::Step {
                        directions,
                        timers,
                        ingredients,
                        cookware,
                        comments,
                    };
                    sec_step_num += 1;
                    sec_steps.push(parsed_step.clone());
                    sec_items.push(crate::types::SectionItem {
                        kind: "step".to_string(),
                        step_number: sec_step_num,
                        step: Some(parsed_step.clone()),
                        note: String::new(),
                    });
                    steps.push(parsed_step);
                }
            }
        }
        if !sec_name.is_empty() || !sec_steps.is_empty() || !sec_notes.is_empty() {
            sections.push(crate::types::Section {
                name: sec_name,
                steps: sec_steps,
                notes: sec_notes,
                items: sec_items,
            });
        }
    }

    (steps, sections, notes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Config;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(prefix: &str) -> Self {
            let id = COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "cook_docs_cook_{}_{}_{}",
                prefix,
                std::process::id(),
                id
            ));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn touch(dir: &Path, name: &str) {
        fs::write(dir.join(name), b"x").unwrap();
    }

    #[test]
    fn find_image_path_matches_extension_case_insensitively() {
        let tmp = TempDir::new("image_case");
        touch(&tmp.0, "Soup.JPG");
        let recipe = tmp.0.join("Soup.cook");

        let found = find_image_path(recipe.to_str().unwrap(), "Soup").unwrap();

        assert_eq!(found, tmp.0.join("Soup.JPG"));
    }

    #[test]
    fn find_image_path_finds_heic_and_keeps_extension_order() {
        let tmp = TempDir::new("image_heic");
        touch(&tmp.0, "Soup.HEIC");
        let recipe = tmp.0.join("Soup.cook");
        assert_eq!(
            find_image_path(recipe.to_str().unwrap(), "Soup").unwrap(),
            tmp.0.join("Soup.HEIC")
        );

        touch(&tmp.0, "Soup.png");
        assert_eq!(
            find_image_path(recipe.to_str().unwrap(), "Soup").unwrap(),
            tmp.0.join("Soup.png")
        );
    }

    #[test]
    fn find_image_path_ignores_other_names_and_step_images() {
        let tmp = TempDir::new("image_other");
        touch(&tmp.0, "Soup.1.jpg");
        touch(&tmp.0, "Soup2.jpg");
        touch(&tmp.0, "Soup.txt");
        let recipe = tmp.0.join("Soup.cook");

        assert!(find_image_path(recipe.to_str().unwrap(), "Soup").is_none());
    }

    #[test]
    fn metadata_image_url_reads_first_http_url_of_known_keys() {
        let mut meta = std::collections::HashMap::new();
        assert_eq!(metadata_image_url(&meta), None);

        meta.insert("image".to_string(), "soup.jpg".to_string());
        assert_eq!(metadata_image_url(&meta), None);

        meta.insert(
            "images".to_string(),
            r#"["https://example.com/a.jpg","https://example.com/b.jpg"]"#.to_string(),
        );
        assert_eq!(
            metadata_image_url(&meta).as_deref(),
            Some("https://example.com/a.jpg")
        );

        let mut cdn = std::collections::HashMap::new();
        cdn.insert(
            "image".to_string(),
            "https://res.example.com/upload/w_800,c_fill,q_auto/soup.jpg".to_string(),
        );
        assert_eq!(
            metadata_image_url(&cdn).as_deref(),
            Some("https://res.example.com/upload/w_800,c_fill,q_auto/soup.jpg")
        );
        let mut cdn_list = std::collections::HashMap::new();
        cdn_list.insert(
            "images".to_string(),
            r#"["https://img.example.com/cdn-cgi/image/width=800,quality=80/a.jpg"]"#.to_string(),
        );
        assert_eq!(
            metadata_image_url(&cdn_list).as_deref(),
            Some("https://img.example.com/cdn-cgi/image/width=800,quality=80/a.jpg")
        );

        let mut single = std::collections::HashMap::new();
        single.insert(
            "picture".to_string(),
            "http://example.com/p.png".to_string(),
        );
        assert_eq!(
            metadata_image_url(&single).as_deref(),
            Some("http://example.com/p.png")
        );

        let mut upper = std::collections::HashMap::new();
        upper.insert(
            "Image".to_string(),
            "https://example.com/upper.jpg".to_string(),
        );
        assert_eq!(
            metadata_image_url(&upper).as_deref(),
            Some("https://example.com/upper.jpg")
        );
    }

    #[test]
    fn parse_file_uses_metadata_image_url_without_companion_file() {
        let tmp = TempDir::new("image_url");
        let recipe = tmp.0.join("Soup.cook");
        fs::write(
            &recipe,
            "---\nimage: https://example.com/soup.jpg\n---\nBoil @water{1%l}.\n",
        )
        .unwrap();

        let parsed = parse_file(recipe.to_str().unwrap(), &default_config()).unwrap();
        assert_eq!(parsed.info.image_url, "https://example.com/soup.jpg");
        assert!(parsed.info.image_file_name.is_empty());

        // YAML list with a local entry before a CDN URL containing commas.
        let list_recipe = tmp.0.join("Stew.cook");
        fs::write(
            &list_recipe,
            "---\nimages:\n  - soup.jpg\n  - https://res.example.com/upload/w_800,c_fill/soup.jpg\n---\nBoil @water{1%l}.\n",
        )
        .unwrap();
        let parsed_list = parse_file(list_recipe.to_str().unwrap(), &default_config()).unwrap();
        assert_eq!(
            parsed_list.info.image_url,
            "https://res.example.com/upload/w_800,c_fill/soup.jpg"
        );
        assert!(parsed_list.info.image_file_name.is_empty());

        // A companion file wins over the URL.
        fs::write(tmp.0.join("Soup.png"), b"x").unwrap();
        let parsed = parse_file(recipe.to_str().unwrap(), &default_config()).unwrap();
        assert_eq!(parsed.info.image_file_name, "Soup.png");
        assert!(parsed.info.image_url.is_empty());
    }

    fn default_config() -> Config {
        Config::default()
    }

    #[test]
    fn test_find_git_repository_root_succeeds() {
        assert!(find_git_repository_root().is_some());
    }

    #[test]
    fn test_path_and_name_helpers() {
        assert!(is_relative_path("./templates/a.gotmpl"));
        assert!(is_relative_path("../a.gotmpl"));
        assert!(!is_relative_path("recipe.md.gotmpl"));
        assert!(!is_relative_path("/abs/recipe.md.gotmpl"));

        assert!(is_base_filename("recipe.md.gotmpl"));
        assert!(!is_base_filename("./recipe.md.gotmpl"));
        assert!(!is_base_filename("dir/recipe.md.gotmpl"));

        assert_eq!(get_recipe_name("a/b/Tomato Soup.cook"), "Tomato Soup");
        assert_eq!(get_recipe_name(""), "");
    }

    #[test]
    fn test_get_new_recipe_path_variants() {
        let mut cfg = default_config();
        assert_eq!(
            get_new_recipe_path("recipes/Tomato Soup.cook", "Tomato Soup", &cfg),
            PathBuf::from("recipes/tomato-soup.md")
        );

        let root = TempDir::new("out_path");
        let sub = root.0.join("breakfast");
        fs::create_dir_all(&sub).unwrap();
        let recipe_file = sub.join("Pancakes.cook");
        fs::write(&recipe_file, "").unwrap();

        cfg.recipe_search_root = root.0.to_string_lossy().to_string();
        cfg.output_dir = root.0.join("out").to_string_lossy().to_string();
        assert_eq!(
            get_new_recipe_path(&recipe_file.to_string_lossy(), "Pancakes", &cfg),
            root.0.join("out/breakfast/pancakes.md")
        );

        cfg.recipe_search_root = "".to_string();
        assert_eq!(
            get_new_recipe_path("/unrelated/dir/Bread.cook", "Bread", &cfg),
            root.0.join("out/bread.md")
        );
    }

    #[test]
    fn test_get_image_path_priority_and_missing() {
        let dir = TempDir::new("images");
        let cook = dir.0.join("Soup.cook");
        fs::write(&cook, "").unwrap();
        let cook_str = cook.to_string_lossy().to_string();

        assert_eq!(get_image_path(&cook_str, "Soup"), None);

        let png = dir.0.join("Soup.png");
        fs::write(&png, b"png").unwrap();
        assert_eq!(get_image_path(&cook_str, "Soup"), Some(png));

        let jpg = dir.0.join("Soup.jpg");
        fs::write(&jpg, b"jpg").unwrap();
        assert_eq!(get_image_path(&cook_str, "Soup"), Some(jpg));
    }

    #[test]
    fn test_find_recipe_file_paths_respects_ignore_and_git() {
        let dir = TempDir::new("find");
        fs::create_dir_all(dir.0.join("keep")).unwrap();
        fs::create_dir_all(dir.0.join("skip")).unwrap();
        fs::create_dir_all(dir.0.join(".git")).unwrap();

        fs::write(dir.0.join("keep/One.cook"), "").unwrap();
        fs::write(dir.0.join("keep/note.txt"), "").unwrap();
        fs::write(dir.0.join("skip/Two.cook"), "").unwrap();
        fs::write(dir.0.join(".git/Three.cook"), "").unwrap();

        let paths = find_recipe_file_paths(&dir.0.to_string_lossy(), "");
        assert!(paths.iter().any(|p| p.ends_with("keep/One.cook")));
        assert!(paths.iter().any(|p| p.ends_with("skip/Two.cook")));
        assert!(!paths.iter().any(|p| p.ends_with(".git/Three.cook")));

        let repo_paths = find_recipe_file_paths("testdata", ".cookdocsignore");
        assert!(
            repo_paths
                .iter()
                .any(|p| p.ends_with("My Test Recipe.cook"))
        );
    }

    #[test]
    fn test_parse_file_missing_returns_error() {
        let cfg = default_config();
        let err = parse_file("/nonexistent/path/missing.cook", &cfg).unwrap_err();
        assert!(err.contains("Failed to read recipe file"));
    }

    #[test]
    fn test_aggregate_ingredients_and_cookware_across_steps() {
        let dir = TempDir::new("aggregate");
        let recipe_path = dir.0.join("Layered Cake.cook");
        fs::write(
            &recipe_path,
            "\
Whisk @all-purpose flour{2%cups}, @granulated sugar{1%cup}, @cinnamon{1%Tbsp}, and @salt in #mixing bowl{1}.

Make topping with @All-Purpose Flour{1/2%cup}, @granulated sugar{1/2%cup}, @cinnamon{3%tsp}, @lemon{2}, and @lemon{1%tbsp} in #mixing bowl{2} and #mixing bowl{}.
",
        )
        .unwrap();

        let cfg = default_config();
        let parsed = parse_file(&recipe_path.to_string_lossy(), &cfg).unwrap();

        // Per-step lists preserved for backwards compatibility
        assert_eq!(parsed.steps.len(), 2);
        assert_eq!(parsed.steps[0].ingredients.len(), 4);
        assert_eq!(parsed.steps[1].ingredients.len(), 5);

        // Top-level aggregated ingredients combine repeated items across steps
        let flour = parsed
            .ingredients
            .iter()
            .find(|i| i.name == "all-purpose flour")
            .unwrap();
        assert!((flour.amount.quantity - 2.5).abs() < 1e-6);
        assert_eq!(flour.amount.unit, "cups");
        assert_eq!(
            parsed
                .ingredients
                .iter()
                .filter(|i| i.name.eq_ignore_ascii_case("all-purpose flour"))
                .count(),
            1
        );

        let sugar = parsed
            .ingredients
            .iter()
            .find(|i| i.name == "granulated sugar")
            .unwrap();
        assert!((sugar.amount.quantity - 1.5).abs() < 1e-6);

        // 1 tbsp + 3 tsp = 2 tbsp
        let cinnamon = parsed
            .ingredients
            .iter()
            .find(|i| i.name == "cinnamon")
            .unwrap();
        assert!((cinnamon.amount.quantity - 2.0).abs() < 1e-3);
        assert_eq!(cinnamon.amount.unit, "tbsp");

        // Bare ingredient preserved with quantity 0
        let salt = parsed
            .ingredients
            .iter()
            .find(|i| i.name == "salt")
            .unwrap();
        assert!(!salt.amount.is_numeric);
        assert_eq!(salt.amount.quantity, 0.0);

        // Incompatible units (2 whole lemons + 1 tbsp lemon) kept as separate aggregated entries
        let lemons: Vec<&crate::types::Ingredient> = parsed
            .ingredients
            .iter()
            .filter(|i| i.name == "lemon")
            .collect();
        assert_eq!(lemons.len(), 2);

        // Cookware deduplicated with max explicit quantity
        assert_eq!(parsed.cookware.len(), 1);
        assert_eq!(parsed.cookware[0].name, "mixing bowl");
        assert_eq!(parsed.cookware[0].quantity, 2.0);
    }

    #[test]
    fn test_aggregate_ingredients_preserves_and_sums_fractions() {
        let dir = TempDir::new("agg_fractions");
        let recipe_path = dir.0.join("Fractions.cook");
        fs::write(
            &recipe_path,
            "\
Mix @flour{1/2%cup}, @sugar{1/3%cup}, @milk{1 1/2%cups}, @oil{0.25%cup}, and @salt{24.6%g}.

Finish with @flour{1/4%cup}, @sugar{1/3%cup}, and @oil{0.5%cup}.
",
        )
        .unwrap();

        let cfg = default_config();
        let parsed = parse_file(&recipe_path.to_string_lossy(), &cfg).unwrap();

        let raw_of = |name: &str| {
            parsed
                .ingredients
                .iter()
                .find(|i| i.name == name)
                .map(|i| i.amount.quantity_raw.clone())
                .unwrap()
        };

        // Summed fractions stay clean fractions
        assert_eq!(raw_of("flour"), "3/4");
        assert_eq!(raw_of("sugar"), "2/3");
        // Single mixed fraction preserved
        assert_eq!(raw_of("milk"), "1 1/2");
        // Decimal-only inputs stay decimal (not turned into fractions)
        assert_eq!(raw_of("oil"), "0.75");
        assert_eq!(raw_of("salt"), "24.6");
    }

    #[test]
    fn test_category_tags_resolution_and_deduplication() {
        let dir = TempDir::new("cat_tags");
        let root = dir.0.join("cook");
        fs::create_dir_all(root.join("desserts/cake")).unwrap();
        fs::create_dir_all(root.join("desserts/pie")).unwrap();
        fs::create_dir_all(root.join("misc")).unwrap();

        let cake = root.join("desserts/cake/Lemon Cake.cook");
        fs::write(
            &cake,
            "---\ntags:\n  - Dessert\n  - citrus\n---\nBake @sugar{1%cup}.\n",
        )
        .unwrap();
        let pie = root.join("desserts/pie/Cherry Pie.cook");
        fs::write(&pie, ">> tags: fruit, DESSERT\nBake @cherries{2%cups}.\n").unwrap();
        let misc = root.join("misc/Toast.cook");
        fs::write(&misc, "Toast @bread{1%slice}.\n").unwrap();

        let mut category_tags = BTreeMap::new();
        category_tags.insert("desserts".to_string(), vec!["dessert".to_string()]);
        category_tags.insert(
            "Desserts\\Cake/".to_string(),
            vec!["dessert".to_string(), "cake".to_string()],
        );

        let cfg = crate::types::Config {
            recipe_search_root: root.to_string_lossy().to_string(),
            ignore_file: String::new(),
            category_tags,
            ..default_config()
        };

        let r_cake = parse_file(&cake.to_string_lossy(), &cfg).unwrap();
        assert_eq!(r_cake.info.default_tags, vec!["dessert", "cake"]);
        assert_eq!(r_cake.info.tags, vec!["dessert", "cake", "citrus"]);

        let r_pie = parse_file(&pie.to_string_lossy(), &cfg).unwrap();
        assert_eq!(r_pie.info.default_tags, vec!["dessert"]);
        assert_eq!(r_pie.info.tags, vec!["dessert", "fruit"]);

        let r_misc = parse_file(&misc.to_string_lossy(), &cfg).unwrap();
        assert!(r_misc.info.default_tags.is_empty());
        assert!(r_misc.info.tags.is_empty());
    }

    #[test]
    fn test_parse_file_quantities_cookware_timers_metadata() {
        let dir = TempDir::new("parse");
        let recipe_path = dir.0.join("Rich Recipe.cook");
        let img_path = dir.0.join("Rich Recipe.jpg");
        fs::write(&img_path, b"img").unwrap();
        fs::write(
            &recipe_path,
            "\
>> servings: 4
>> flag: true
>> ratio: 1.5
>> count: 2
Add @flour{1/2%cup}, @sugar{1 1/2%tbsp}, @butter{1-2%sticks}, @salt{some}, and @pepper in #bowl{1}, #pan{1/2}, #tray{1-2}, #pot{big}, and #spoon for ~boil{1/2%hour} and ~rest{10%minutes} at ~{20%minutes}.
",
        )
        .unwrap();

        let cfg = default_config();
        let parsed = parse_file(&recipe_path.to_string_lossy(), &cfg).unwrap();
        assert_eq!(parsed.info.recipe_name, "Rich Recipe");
        assert_eq!(parsed.info.image_file_name, "Rich Recipe.jpg");
        assert_eq!(parsed.metadata.get("servings"), Some(&"4".to_string()));
        assert_eq!(parsed.metadata.get("flag"), Some(&"true".to_string()));
        assert_eq!(parsed.metadata.get("ratio"), Some(&"1.5".to_string()));
        assert_eq!(parsed.metadata.get("count"), Some(&"2".to_string()));
        assert_eq!(parsed.steps.len(), 1);

        let step = &parsed.steps[0];
        assert_eq!(step.ingredients.len(), 5);
        assert_eq!(step.ingredients[0].amount.quantity_raw, "1/2");
        assert!((step.ingredients[0].amount.quantity - 0.5).abs() < 1e-6);
        assert_eq!(step.ingredients[1].amount.quantity_raw, "1 1/2");
        assert!((step.ingredients[1].amount.quantity - 1.5).abs() < 1e-6);
        assert_eq!(step.ingredients[2].amount.quantity_raw, "1-2");
        assert!(!step.ingredients[3].amount.is_numeric);
        assert_eq!(step.ingredients[3].amount.quantity_raw, "some");
        assert!(!step.ingredients[4].amount.is_numeric);

        assert_eq!(step.cookware.len(), 5);
        assert_eq!(step.cookware[1].quantity_raw, "1/2");
        assert_eq!(step.cookware[2].quantity_raw, "1-2");
        assert_eq!(step.cookware[3].quantity_raw, "big");
        assert_eq!(step.cookware[4].quantity, 1.0);

        assert_eq!(step.timers.len(), 3);
        assert_eq!(step.timers[0].name, "boil");
        assert!((step.timers[0].duration - 0.5).abs() < 1e-6);
        assert_eq!(step.timers[0].unit, "hour");
    }

    #[test]
    fn test_parse_file_yaml_frontmatter_fraction_ranges_and_inline_quantities() {
        let dir = TempDir::new("yaml_frac");
        let recipe_path = dir.0.join("Advanced.cook");
        fs::write(
            &recipe_path,
            "\
---
title: Advanced Dish
vegan: true
rating: 4.5
offset: -3
tags:
  - quick
  - dinner
123: numeric-key
---
Mix @milk{1/2-3/4%cup} and @cream{1 1/2-2 1/4%cup} in #bowl{1 1/2}, #pan{1/2-3/4}, and #pot{1 1/2-2 1/4}.

Bake at 180°C for ~{10-15%minutes}.
",
        )
        .unwrap();

        let cfg = default_config();
        let parsed = parse_file(&recipe_path.to_string_lossy(), &cfg).unwrap();
        assert_eq!(
            parsed.metadata.get("title"),
            Some(&"Advanced Dish".to_string())
        );
        assert_eq!(parsed.metadata.get("vegan"), Some(&"true".to_string()));
        assert_eq!(parsed.metadata.get("rating"), Some(&"4.5".to_string()));
        assert_eq!(parsed.metadata.get("offset"), Some(&"-3".to_string()));
        assert!(
            parsed
                .metadata
                .get("tags")
                .is_some_and(|v| v.contains("quick") && v.contains("dinner"))
        );
        assert_eq!(parsed.metadata.get("123"), Some(&"numeric-key".to_string()));

        assert_eq!(parsed.steps.len(), 2);
        let s0 = &parsed.steps[0];
        assert_eq!(s0.ingredients[0].amount.quantity_raw, "1/2-3/4");
        assert!((s0.ingredients[0].amount.quantity - 0.5).abs() < 1e-6);
        assert_eq!(s0.ingredients[1].amount.quantity_raw, "1 1/2-2 1/4");
        assert!((s0.ingredients[1].amount.quantity - 1.5).abs() < 1e-6);

        assert_eq!(s0.cookware[0].quantity_raw, "1 1/2");
        assert!((s0.cookware[0].quantity - 1.5).abs() < 1e-6);
        assert_eq!(s0.cookware[1].quantity_raw, "1/2-3/4");
        assert!((s0.cookware[1].quantity - 0.5).abs() < 1e-6);
        assert_eq!(s0.cookware[2].quantity_raw, "1 1/2-2 1/4");
        assert!((s0.cookware[2].quantity - 1.5).abs() < 1e-6);

        let s1 = &parsed.steps[1];
        assert!(
            s1.directions.contains("180 °C"),
            "expected inline temperature in directions: {}",
            s1.directions
        );
        assert_eq!(s1.timers.len(), 1);
        assert_eq!(s1.timers[0].duration, 15.0);
        assert_eq!(s1.timers[0].unit, "minutes");
        assert!(
            s1.directions.contains("10-15 minutes"),
            "expected readable range timer in directions: {}",
            s1.directions
        );

        // Invalid timer syntax triggers Cooklang parse error
        let invalid_path = dir.0.join("Invalid.cook");
        fs::write(&invalid_path, "Wait for ~rest{}.").unwrap();
        let err = parse_file(&invalid_path.to_string_lossy(), &cfg).unwrap_err();
        assert!(err.contains("Failed to parse recipe content"));
    }

    #[test]
    fn test_timer_and_inline_quantity_ranges_fractions_and_empty_units() {
        let dir = TempDir::new("timer_inline_qty");
        let recipe_path = dir.0.join("Timers.cook");
        fs::write(
            &recipe_path,
            "Cook for ~{5-10%minutes}, rest ~{1/3%hour}, and sear ~{30%seconds}.\n",
        )
        .unwrap();

        let cfg = default_config();
        let parsed = parse_file(&recipe_path.to_string_lossy(), &cfg).unwrap();
        assert_eq!(parsed.steps.len(), 1);
        let s0 = &parsed.steps[0];
        assert_eq!(
            s0.directions,
            "Cook for 5-10 minutes, rest 1/3 hour, and sear 30 seconds."
        );
        assert_eq!(s0.timers.len(), 3);
        assert!((s0.timers[0].duration - 10.0).abs() < 1e-6);
        assert_eq!(s0.timers[0].unit, "minutes");
        assert!((s0.timers[1].duration - (1.0 / 3.0)).abs() < 1e-6);
        assert_eq!(s0.timers[1].unit, "hour");
        assert!((s0.timers[2].duration - 30.0).abs() < 1e-6);
        assert_eq!(s0.timers[2].unit, "seconds");

        let text_path = dir.0.join("TextTimer.cook");
        fs::write(&text_path, "Bake ~{until golden} or ~{1/2%hour}.\n").unwrap();
        let parsed_text = parse_file(&text_path.to_string_lossy(), &cfg).unwrap();
        assert_eq!(
            parsed_text.steps[0].directions,
            "Bake until golden or 1/2 hour."
        );
        assert!(!parsed_text.steps[0].directions.contains("golden  "));
    }

    #[test]
    fn test_sections_notes_step_comments_and_ingredient_prep_notes() {
        let dir = TempDir::new("sections_notes_comments");
        let recipe_path = dir.0.join("Tart.cook");
        fs::write(
            &recipe_path,
            "\
-- Header comment should not attach to step 1
> Chill everything well.

== Crust ==
Mix @flour{2%cups}(sifted) and @butter{1%cup}(cubed). -- keep cold

== Filling ==
Fold @butter{1/2%cup}(softened) with @onion{1}(diced) [- optional shallots -].
",
        )
        .unwrap();

        let cfg = default_config();
        let parsed = parse_file(&recipe_path.to_string_lossy(), &cfg).unwrap();
        assert_eq!(parsed.notes, vec!["Chill everything well."]);
        assert_eq!(parsed.sections.len(), 3);
        assert_eq!(parsed.sections[0].name, "");
        assert_eq!(parsed.sections[0].notes, vec!["Chill everything well."]);
        assert_eq!(parsed.sections[1].name, "Crust");
        assert_eq!(parsed.sections[1].steps.len(), 1);
        assert_eq!(parsed.sections[1].steps[0].comments, vec!["keep cold"]);
        assert_eq!(parsed.sections[1].steps[0].ingredients[0].note, "sifted");
        assert_eq!(parsed.sections[1].steps[0].ingredients[1].note, "cubed");
        assert_eq!(parsed.sections[2].name, "Filling");
        assert_eq!(parsed.sections[2].steps.len(), 1);
        assert_eq!(
            parsed.sections[2].steps[0].comments,
            vec!["optional shallots"]
        );
        assert_eq!(parsed.sections[2].steps[0].ingredients[1].note, "diced");

        let agg_butter = parsed
            .ingredients
            .iter()
            .find(|i| i.name == "butter")
            .unwrap();
        assert_eq!(agg_butter.note, "cubed, softened");
    }

    #[test]
    fn test_find_recipe_file_paths_invalid_ignore_and_path_fallbacks() {
        let dir = TempDir::new("bad_ignore");
        fs::write(dir.0.join("One.cook"), "Boil @water{1%l}.").unwrap();
        let bad_ignore = dir.0.join(".badignore");
        fs::write(&bad_ignore, b"\xff\xfe\n").unwrap();

        // Absolute ignore_file path overrides git root join and exercises error warning path
        let found = find_recipe_file_paths(&dir.0.to_string_lossy(), &bad_ignore.to_string_lossy());
        assert!(found.iter().any(|p| p.ends_with("One.cook")));

        // Bare filename & nonexistent root fallbacks in get_new_recipe_path / get_image_path
        let mut cfg = default_config();
        assert_eq!(
            get_new_recipe_path("Soup.cook", "Soup", &cfg),
            PathBuf::from("soup.md")
        );
        cfg.recipe_search_root = "/nonexistent_cook_docs_root_123".to_string();
        cfg.output_dir = "/tmp/out".to_string();
        assert_eq!(
            get_new_recipe_path(
                "/nonexistent_cook_docs_root_123/sub/Soup.cook",
                "Soup",
                &cfg
            ),
            PathBuf::from("/tmp/out/sub/soup.md")
        );
        assert_eq!(get_image_path("/", "Missing"), None);
    }

    #[test]
    fn test_image_discovery_webp_jpeg_and_slug_builder() {
        let dir = TempDir::new("img_slug");
        let cook_path = dir.0.join("My Dish.cook");
        fs::write(&cook_path, "Season with @salt{}.").unwrap();

        assert_eq!(build_image_slug("", ""), "");
        assert_eq!(build_image_slug("My Dish.JPG", ""), "my-dish.jpg");
        assert_eq!(build_image_slug("My Dish.jpg", ".WEBP"), "my-dish.webp");

        // .png only
        fs::write(dir.0.join("My Dish.png"), b"p").unwrap();
        assert!(
            get_image_path(&cook_path.to_string_lossy(), "My Dish")
                .unwrap()
                .ends_with("My Dish.png")
        );

        // .jpeg beats .png
        fs::write(dir.0.join("My Dish.jpeg"), b"j").unwrap();
        assert!(
            get_image_path(&cook_path.to_string_lossy(), "My Dish")
                .unwrap()
                .ends_with("My Dish.jpeg")
        );

        // .jpg beats .jpeg
        fs::write(dir.0.join("My Dish.jpg"), b"j").unwrap();
        assert!(
            get_image_path(&cook_path.to_string_lossy(), "My Dish")
                .unwrap()
                .ends_with("My Dish.jpg")
        );

        // .webp beats .jpg
        fs::write(dir.0.join("My Dish.webp"), b"w").unwrap();
        assert!(
            get_image_path(&cook_path.to_string_lossy(), "My Dish")
                .unwrap()
                .ends_with("My Dish.webp")
        );

        let mut cfg = default_config();
        cfg.image_ext = "png".to_string();
        let parsed = parse_file(&cook_path.to_string_lossy(), &cfg).unwrap();
        assert_eq!(parsed.info.image_file_name, "My Dish.webp");
        assert_eq!(parsed.info.image_slug, "my-dish.png");
        assert_eq!(parsed.steps[0].ingredients[0].amount.quantity, 0.0);
        assert!(!parsed.steps[0].ingredients[0].amount.is_numeric);
    }

    #[test]
    fn test_resolve_recipe_paths_files_dirs_dedupe_and_errors() {
        let dir = TempDir::new("resolve_paths");
        let breads = dir.0.join("breads");
        let soups = dir.0.join("soups");
        fs::create_dir_all(&breads).unwrap();
        fs::create_dir_all(&soups).unwrap();
        let bagels = breads.join("Bagels.cook");
        let chili = soups.join("Chili.cook");
        let notes = breads.join("notes.txt");
        fs::write(&bagels, "Bake @flour{500%g}.").unwrap();
        fs::write(&chili, "Simmer @beans{1%can}.").unwrap();
        fs::write(&notes, "plain text").unwrap();

        let mut cfg = default_config();
        cfg.recipe_search_root = dir.0.to_string_lossy().to_string();
        cfg.ignore_file = String::new();

        // Duplicate entries (absolute + relative to search_root + subdir) deduped
        cfg.recipe_files = vec![
            bagels.to_string_lossy().to_string(),
            "breads/Bagels.cook".to_string(),
            "soups".to_string(),
        ];
        let resolved = resolve_recipe_paths(&dir.0, &cfg).unwrap();
        assert_eq!(resolved.len(), 2);

        // Non-.cook file rejected
        cfg.recipe_files = vec!["breads/notes.txt".to_string()];
        assert!(
            resolve_recipe_paths(&dir.0, &cfg)
                .unwrap_err()
                .contains(".cook")
        );

        // Missing file rejected
        cfg.recipe_files = vec!["breads/Missing.cook".to_string()];
        assert!(
            resolve_recipe_paths(&dir.0, &cfg)
                .unwrap_err()
                .contains("not found")
        );
    }

    #[test]
    fn test_link_in_steps_ast_linking_self_link_and_already_linked() {
        let dir = TempDir::new("link_in_steps");
        let cook_root = dir.0.join("cook");
        let sauces = cook_root.join("sauces-and-dressings");
        let mains = cook_root.join("mains");
        let docs_out = dir.0.join("docs");
        fs::create_dir_all(&sauces).unwrap();
        fs::create_dir_all(&mains).unwrap();

        let sauce_path = sauces.join("Garlic Butter.cook");
        fs::write(
            &sauce_path,
            "Whisk @butter{1%stick} and @garlic{2%cloves}. Save extra @garlic butter{} for later.\n",
        )
        .unwrap();

        let main_path = mains.join("Steak.cook");
        fs::write(
            &main_path,
            "Top with @Garlic Butter{2%tbsp} or @Garlic Butter|herb butter{1%tbsp}, skip [homemade @Garlic Butter{}](https://example.com), keep plain garlic butter unlinked, and season with @salt{1%tsp}.\n",
        )
        .unwrap();

        let base_cfg = Config {
            recipe_search_root: cook_root.to_string_lossy().to_string(),
            output_dir: docs_out.to_string_lossy().to_string(),
            link_dirs: vec!["sauces-and-dressings".to_string()],
            ..default_config()
        };

        // 1. Default off: no links injected into step directions
        let parsed_off = parse_file(&main_path.to_string_lossy(), &base_cfg).unwrap();
        assert!(
            !parsed_off.steps[0]
                .directions
                .contains("../sauces-and-dressings/garlic-butter.md"),
            "directions: {}",
            parsed_off.steps[0].directions
        );

        // 2. Enabled: links @ingredient AST items, preserves casing & alias, skips prose & already-linked spans
        let linked_cfg = Config {
            link_in_steps: true,
            ..base_cfg
        };
        let index = crate::enrichment::RecipeLinkIndex::build(&linked_cfg);
        let parsed_on =
            parse_file_with_links(&main_path.to_string_lossy(), &linked_cfg, Some(&index)).unwrap();
        let dirs = &parsed_on.steps[0].directions;
        assert!(
            dirs.contains("[Garlic Butter](../sauces-and-dressings/garlic-butter.md)"),
            "expected linked Garlic Butter in: {dirs}"
        );
        assert!(
            dirs.contains("[herb butter](../sauces-and-dressings/garlic-butter.md)"),
            "expected linked alias herb butter in: {dirs}"
        );
        assert!(
            dirs.contains("[homemade Garlic Butter](https://example.com)"),
            "expected already-linked span untouched in: {dirs}"
        );
        assert!(
            dirs.contains("keep plain garlic butter unlinked"),
            "expected plain prose unlinked in: {dirs}"
        );
        assert!(
            dirs.contains("season with salt."),
            "expected unmatched ingredient unlinked in: {dirs}"
        );

        // 3. Self-link exclusion: Garlic Butter.cook does not link to itself
        let parsed_self =
            parse_file_with_links(&sauce_path.to_string_lossy(), &linked_cfg, Some(&index))
                .unwrap();
        assert!(
            !parsed_self.steps[0].directions.contains("garlic-butter.md"),
            "expected self-link excluded in: {}",
            parsed_self.steps[0].directions
        );
    }

    #[test]
    fn test_resolve_image_slug_with_ext_map_and_convert_images() {
        let mut map = std::collections::BTreeMap::new();
        map.insert("jpg".to_string(), "webp".to_string());
        map.insert("jpeg".to_string(), "webp".to_string());

        // 1. image_ext_map only rewrites matching extensions
        let cfg_map = Config {
            image_ext_map: map,
            ..default_config()
        };
        assert_eq!(resolve_image_slug("My Pie.JPG", &cfg_map), "my-pie.webp");
        assert_eq!(resolve_image_slug("My Pie.jpeg", &cfg_map), "my-pie.webp");
        assert_eq!(resolve_image_slug("My Pie.png", &cfg_map), "my-pie.png");
        assert_eq!(resolve_image_slug("My Pie.webp", &cfg_map), "my-pie.webp");

        // 2. convert_images = "webp" without image_ext_map rewrites jpg/jpeg only
        let cfg_conv = Config {
            convert_images: "webp".to_string(),
            ..default_config()
        };
        assert_eq!(resolve_image_slug("My Pie.jpg", &cfg_conv), "my-pie.webp");
        assert_eq!(resolve_image_slug("My Pie.JPEG", &cfg_conv), "my-pie.webp");
        assert_eq!(resolve_image_slug("My Pie.png", &cfg_conv), "my-pie.png");
        assert_eq!(resolve_image_slug("My Pie.webp", &cfg_conv), "my-pie.webp");

        // 3. Legacy image_ext overrides unconditionally when image_ext_map doesn't match
        let cfg_legacy = Config {
            image_ext: "webp".to_string(),
            ..default_config()
        };
        assert_eq!(resolve_image_slug("My Pie.png", &cfg_legacy), "my-pie.webp");

        // 4. image_ext_map takes precedence over global image_ext (allows exempting png)
        let mut exempt = std::collections::BTreeMap::new();
        exempt.insert("png".to_string(), "png".to_string());
        let cfg_exempt = Config {
            image_ext: "webp".to_string(),
            image_ext_map: exempt,
            ..default_config()
        };
        assert_eq!(resolve_image_slug("My Pie.png", &cfg_exempt), "my-pie.png");
        assert_eq!(resolve_image_slug("My Pie.jpg", &cfg_exempt), "my-pie.webp");
    }

    #[test]
    fn test_cooklang_024_notes_bom_ranges_and_modifiers() {
        let dir = TempDir::new("cooklang_024");
        let recipe_path = dir.0.join("Modern.cook");
        let content = "\u{feff}---\ntitle: Modern\n---\n\n\
> Plain note.\n\n\
> Use *italic*, **bold**, ***both***, [link](https://example.com), [**bold** link](https://example.com), and [Spinach pie](<./Spinach pie.cook>).\n\n\
Add @?flour{1–2%cup} and @salt{=1%tsp} in #?skillet{1-2}.\n";
        fs::write(&recipe_path, content).unwrap();
        fs::write(dir.0.join("Spinach pie.cook"), "Bake @spinach.\n").unwrap();

        let validation = validate_recipe_file(&recipe_path.to_string_lossy()).unwrap();
        assert!(
            validation.errors.is_empty(),
            "errors: {:?}",
            validation.errors
        );

        let cfg = Config {
            recipe_search_root: dir.0.to_string_lossy().to_string(),
            ignore_file: String::new(),
            ..default_config()
        };
        let parsed = parse_file(&recipe_path.to_string_lossy(), &cfg).unwrap();
        assert_eq!(
            parsed.notes,
            vec![
                "Plain note.",
                "Use *italic*, **bold**, ***both***, [link](https://example.com), [**bold** link](https://example.com), and [Spinach pie](spinach-pie.md).",
            ]
        );
        assert_eq!(parsed.ingredients.len(), 2);
        assert_eq!(parsed.cookware.len(), 1);
    }

    #[test]
    fn test_optional_ingredients_and_cookware() {
        let dir = TempDir::new("optional_components");
        let recipe_path = dir.0.join("Optional.cook");
        fs::write(
            &recipe_path,
            "\
Toss with @parmesan{100%g} in #skillet{1}.\n\
\n\
Top with @?parmesan{50%g}(grated), @?parmesan{25%g}, and @?garnish using #?skillet{1}(cast iron) and #?stand mixer{}.\n",
        )
        .unwrap();

        let validation = validate_recipe_file(&recipe_path.to_string_lossy()).unwrap();
        assert!(
            validation.errors.is_empty(),
            "errors: {:?}",
            validation.errors
        );
        let parsed = parse_file(&recipe_path.to_string_lossy(), &default_config()).unwrap();

        // Per-step flags
        assert!(!parsed.steps[0].ingredients[0].optional);
        assert!(!parsed.steps[0].cookware[0].optional);
        assert!(parsed.steps[1].ingredients[0].optional);
        assert!(parsed.steps[1].ingredients[1].optional);
        assert!(parsed.steps[1].ingredients[2].optional);
        assert!(parsed.steps[1].cookware[0].optional);
        assert!(parsed.steps[1].cookware[1].optional);

        // Aggregated ingredients stay separated by (name, optional)
        let req_parmesan = parsed
            .ingredients
            .iter()
            .find(|i| i.name == "parmesan" && !i.optional)
            .unwrap();
        assert!((req_parmesan.amount.quantity - 100.0).abs() < 1e-6);
        assert_eq!(req_parmesan.amount.unit, "g");
        assert!(req_parmesan.note.is_empty());

        let opt_parmesan = parsed
            .ingredients
            .iter()
            .find(|i| i.name == "parmesan" && i.optional)
            .unwrap();
        assert!((opt_parmesan.amount.quantity - 75.0).abs() < 1e-6);
        assert_eq!(opt_parmesan.amount.unit, "g");
        assert_eq!(opt_parmesan.note, "grated");

        let garnish = parsed
            .ingredients
            .iter()
            .find(|i| i.name == "garnish")
            .unwrap();
        assert!(garnish.optional);

        // Aggregated cookware stays separated by (name, optional)
        let req_skillet = parsed
            .cookware
            .iter()
            .find(|c| c.name == "skillet" && !c.optional)
            .unwrap();
        assert_eq!(req_skillet.quantity, 1.0);
        assert!(req_skillet.note.is_empty());

        let opt_skillet = parsed
            .cookware
            .iter()
            .find(|c| c.name == "skillet" && c.optional)
            .unwrap();
        assert_eq!(opt_skillet.quantity, 1.0);
        assert_eq!(opt_skillet.note, "cast iron");

        let mixer = parsed
            .cookware
            .iter()
            .find(|c| c.name == "stand mixer")
            .unwrap();
        assert!(mixer.optional);
    }

    #[test]
    fn test_fixed_quantities_in_steps_and_aggregation() {
        let dir = TempDir::new("fixed_quantities");
        let recipe_path = dir.0.join("Fixed.cook");
        fs::write(
            &recipe_path,
            "\
Mix @salt{=1%tsp}, @pepper{=1-2%tsp}, @flour{2%cups}, @cinnamon{1%Tbsp}, @garlic{=1%tsp}, @oil{=1%Tbsp}, and @herb{to taste}.\n\
\n\
Finish with @flour{1/2%cup}, @cinnamon{3%tsp}, @garlic{1%tsp}, and @oil{=3%tsp}.\n",
        )
        .unwrap();

        let validation = validate_recipe_file(&recipe_path.to_string_lossy()).unwrap();
        assert!(
            validation.errors.is_empty(),
            "errors: {:?}",
            validation.errors
        );
        let parsed = parse_file(&recipe_path.to_string_lossy(), &default_config()).unwrap();

        // Per-step fixed flags
        let s0 = &parsed.steps[0].ingredients;
        assert!(s0[0].amount.fixed, "salt =1%tsp should be fixed");
        assert!(s0[1].amount.fixed, "pepper =1-2%tsp should be fixed");
        assert!(!s0[2].amount.fixed, "flour 2%cups should be scalable");
        assert!(!s0[3].amount.fixed, "cinnamon 1%Tbsp should be scalable");
        assert!(s0[4].amount.fixed, "garlic =1%tsp should be fixed");
        assert!(s0[5].amount.fixed, "oil =1%Tbsp should be fixed");
        assert!(!s0[6].amount.is_numeric);
        assert!(
            !s0[6].amount.fixed,
            "text quantity must not be marked fixed"
        );

        // Aggregated scalable ingredients remain scalable after grouping/unit-normalization
        let flour = parsed
            .ingredients
            .iter()
            .find(|i| i.name == "flour")
            .unwrap();
        assert_eq!(flour.amount.quantity_raw, "2 1/2");
        assert!(!flour.amount.fixed);

        let cinnamon = parsed
            .ingredients
            .iter()
            .find(|i| i.name == "cinnamon")
            .unwrap();
        assert_eq!(cinnamon.amount.quantity_raw, "2");
        assert_eq!(cinnamon.amount.unit, "tbsp");
        assert!(!cinnamon.amount.fixed);

        // Aggregated fixed ingredients stay fixed
        let salt = parsed
            .ingredients
            .iter()
            .find(|i| i.name == "salt")
            .unwrap();
        assert_eq!(salt.amount.quantity_raw, "1");
        assert!(salt.amount.fixed);

        let pepper = parsed
            .ingredients
            .iter()
            .find(|i| i.name == "pepper")
            .unwrap();
        assert_eq!(pepper.amount.quantity_raw, "1-2");
        assert!(pepper.amount.fixed);

        let oil = parsed.ingredients.iter().find(|i| i.name == "oil").unwrap();
        assert_eq!(oil.amount.quantity_raw, "2");
        assert_eq!(oil.amount.unit, "tbsp");
        assert!(oil.amount.fixed);

        // Mixed fixed + scalable stay separate
        let garlic_items: Vec<_> = parsed
            .ingredients
            .iter()
            .filter(|i| i.name == "garlic")
            .collect();
        assert_eq!(garlic_items.len(), 2);
        assert!(garlic_items.iter().any(|i| i.amount.fixed));
        assert!(garlic_items.iter().any(|i| !i.amount.fixed));

        let herb = parsed
            .ingredients
            .iter()
            .find(|i| i.name == "herb")
            .unwrap();
        assert!(!herb.amount.is_numeric);
        assert!(!herb.amount.fixed);
    }

    #[test]
    fn test_timer_duration_raw_and_em_dash_and_cookware_ranges() {
        let dir = TempDir::new("timer_ranges_cw");
        let recipe_path = dir.0.join("Ranges.cook");
        fs::write(
            &recipe_path,
            "\
Bake @garlic{2—3%cloves} in #ramekins{4-6}, #sheet pan{2}, and #mixing bowl{1} for ~{25-30%minutes}, ~{5—10%minutes}, ~{1/2%hour}, and ~{15%seconds}.\n\
\n\
Serve in #ramekins{2-3}, #sheet pan{1—2}, and #mixing bowl{2}.\n",
        )
        .unwrap();

        let parsed = parse_file(&recipe_path.to_string_lossy(), &default_config()).unwrap();

        // Timers preserve Duration (upper bound) and expose DurationRaw
        let timers = &parsed.steps[0].timers;
        assert_eq!(timers.len(), 4);
        assert_eq!(timers[0].duration, 30.0);
        assert_eq!(timers[0].duration_raw, "25-30");
        assert_eq!(timers[1].duration, 10.0);
        assert_eq!(timers[1].duration_raw, "5-10");
        assert!((timers[2].duration - 0.5).abs() < 1e-6);
        assert_eq!(timers[2].duration_raw, "1/2");
        assert_eq!(timers[3].duration, 15.0);
        assert_eq!(timers[3].duration_raw, "15");

        // Em-dash ingredient range
        let garlic = parsed
            .ingredients
            .iter()
            .find(|i| i.name == "garlic")
            .unwrap();
        assert!(garlic.amount.is_numeric);
        assert_eq!(garlic.amount.quantity, 2.0);
        assert_eq!(garlic.amount.quantity_raw, "2-3");

        // Cookware range aggregation (Proposal 0011)
        let ramekins = parsed
            .cookware
            .iter()
            .find(|c| c.name == "ramekins")
            .unwrap();
        assert_eq!(ramekins.quantity, 6.0);
        assert_eq!(ramekins.quantity_raw, "6-9");

        let sheet = parsed
            .cookware
            .iter()
            .find(|c| c.name == "sheet pan")
            .unwrap();
        assert_eq!(sheet.quantity, 3.0);
        assert_eq!(sheet.quantity_raw, "3-4");

        // Scalar cookware retains max dedup
        let bowl = parsed
            .cookware
            .iter()
            .find(|c| c.name == "mixing bowl")
            .unwrap();
        assert_eq!(bowl.quantity, 2.0);
        assert_eq!(bowl.quantity_raw, "2");
    }

    #[test]
    fn test_cookware_note_and_display_name_alias() {
        let dir = TempDir::new("cookware_note_alias");
        let recipe_path = dir.0.join("Alias.cook");
        fs::write(
            &recipe_path,
            "Sear in #skillet|pan{1}(cast iron) and finish in #skillet{1}(preheated) with #skillet{1}(Cast Iron) and #?Dutch oven|pot{}(heavy-bottomed).\n",
        )
        .unwrap();

        let validation = validate_recipe_file(&recipe_path.to_string_lossy()).unwrap();
        assert!(
            validation.errors.is_empty(),
            "errors: {:?}",
            validation.errors
        );
        let parsed = parse_file(&recipe_path.to_string_lossy(), &default_config()).unwrap();

        // Step directions use display_name() alias
        let dir_text = &parsed.steps[0].directions;
        assert!(dir_text.contains("Sear in pan"), "directions: {dir_text}");
        assert!(dir_text.contains("and pot"), "directions: {dir_text}");

        // Names stay canonical
        assert_eq!(parsed.steps[0].cookware[0].name, "skillet");
        assert_eq!(parsed.steps[0].cookware[0].note, "cast iron");
        assert_eq!(parsed.steps[0].cookware[1].note, "preheated");
        assert_eq!(parsed.steps[0].cookware[3].name, "Dutch oven");
        assert_eq!(parsed.steps[0].cookware[3].note, "heavy-bottomed");
        assert!(parsed.steps[0].cookware[3].optional);

        // Aggregated notes deduplicated case-insensitively and joined
        let skillet = parsed
            .cookware
            .iter()
            .find(|c| c.name == "skillet" && !c.optional)
            .unwrap();
        assert_eq!(skillet.note, "cast iron, preheated");

        let dutch = parsed
            .cookware
            .iter()
            .find(|c| c.name == "Dutch oven" && c.optional)
            .unwrap();
        assert_eq!(dutch.note, "heavy-bottomed");
    }

    #[test]
    fn test_nested_yaml_frontmatter_and_hard_line_breaks() {
        let dir = TempDir::new("nested_yaml_hard_breaks");
        let recipe_path = dir.0.join("Nested.cook");
        fs::write(
            &recipe_path,
            concat!(
                "---\n",
                "source:\n",
                "  name: Serious Eats\n",
                "  url: https://example.com/r\n",
                "  author: Kenji\n",
                "time:\n",
                "  prep: 15 minutes\n",
                "  cook: 30 minutes\n",
                "---\n",
                "Line A\n",
                "Line B\n",
                "\n",
                "Line 1\\\n",
                "Line 2\\\r\n",
                "Line 3\n",
            ),
        )
        .unwrap();

        let parsed = parse_file(&recipe_path.to_string_lossy(), &default_config()).unwrap();

        // Frontmatter preserves nested JSON objects
        assert!(parsed.frontmatter["source"].is_object());
        assert_eq!(parsed.frontmatter["source"]["name"], "Serious Eats");
        assert!(parsed.frontmatter["time"].is_object());
        assert_eq!(parsed.frontmatter["time"]["prep"], "15 minutes");

        // Flat Metadata flattens nested mappings into dotted keys instead of JSON strings
        assert!(!parsed.metadata.contains_key("source"));
        assert!(!parsed.metadata.contains_key("time"));
        assert_eq!(
            parsed.metadata.get("source.name").map(String::as_str),
            Some("Serious Eats")
        );
        assert_eq!(
            parsed.metadata.get("source.url").map(String::as_str),
            Some("https://example.com/r")
        );
        assert_eq!(
            parsed.metadata.get("source.author").map(String::as_str),
            Some("Kenji")
        );
        assert_eq!(
            parsed.metadata.get("time.prep").map(String::as_str),
            Some("15 minutes")
        );
        assert_eq!(
            parsed.metadata.get("time.cook").map(String::as_str),
            Some("30 minutes")
        );

        // Soft break collapses to space; LF & CRLF hard breaks become '\n'
        assert_eq!(parsed.steps[0].directions, "Line A Line B");
        assert_eq!(parsed.steps[1].directions, "Line 1\nLine 2\nLine 3");
    }

    #[test]
    fn test_file_based_recipe_references_and_note_link_rewriting() {
        let dir = TempDir::new("wave5_cook_refs_notes");
        let cook = dir.0.join("cook");
        let sauces = cook.join("sauces");
        let mains = cook.join("mains");
        fs::create_dir_all(&sauces).unwrap();
        fs::create_dir_all(&mains).unwrap();

        fs::write(sauces.join("Hollandaise.cook"), "Whisk @egg yolk{2}.\n").unwrap();
        fs::write(sauces.join("Chimichurri.cook"), "Chop @parsley{1%cup}.\n").unwrap();
        fs::write(cook.join("Spinach pie.cook"), "Bake @spinach{200%g}.\n").unwrap();
        fs::write(dir.0.join("outside.cook"), "Secret @salt.\n").unwrap();

        let benedict = mains.join("Eggs Benedict.cook");
        fs::write(
            &benedict,
            concat!(
                "== Assembly ==\n",
                "> See [**Spinach** pie](<./Spinach pie.cook>), [External](https://example.com), and [Mail](mailto:chef@example.com).\n",
                "\n",
                "Spoon @./sauces/Hollandaise{150%g} and @?./sauces/Chimichurri{} over eggs.\n",
                "\n",
                "> Ignore [Bad JS](javascript:alert(1)), [Bad Data](data:text/plain,hi), [Bad File](file:///etc/passwd), [Proto Rel](//example.com), [Escape](../../outside.cook), and [Missing](./Nope.cook).\n",
                "\n",
                "Finish with @../sauces/Hollandaise{50%g} and @./sauces/Missing{1%tbsp}.\n",
            ),
        )
        .unwrap();

        let cfg = Config {
            recipe_search_root: cook.to_string_lossy().to_string(),
            ignore_file: String::new(),
            ..Config::default()
        };
        let parsed = parse_file(&benedict.to_string_lossy(), &cfg).unwrap();

        // Recipe references aggregated across ./ and ../ pointing to same file
        let hollandaise = parsed
            .ingredients
            .iter()
            .find(|i| i.name == "Hollandaise")
            .expect("clean Hollandaise display name");
        assert_eq!(hollandaise.reference, "./sauces/Hollandaise");
        assert!((hollandaise.amount.quantity - 200.0).abs() < 1e-6);

        let chimichurri = parsed
            .ingredients
            .iter()
            .find(|i| i.name == "Chimichurri")
            .expect("Chimichurri");
        assert!(chimichurri.optional);
        assert_eq!(chimichurri.reference, "./sauces/Chimichurri");

        // Step directions link resolved refs even without link_in_steps; missing stays plain
        assert!(
            parsed.steps[0]
                .directions
                .contains("[Hollandaise](../sauces/hollandaise.md)"),
            "step0: {}",
            parsed.steps[0].directions
        );
        assert!(
            parsed.steps[0]
                .directions
                .contains("[Chimichurri](../sauces/chimichurri.md)"),
            "step0: {}",
            parsed.steps[0].directions
        );
        assert!(
            parsed.steps[1].directions.contains("and Missing."),
            "step1: {}",
            parsed.steps[1].directions
        );

        // Safe note links rewritten/kept; unsafe/escaping/missing stripped to plain label
        assert_eq!(
            parsed.notes[0],
            "See [**Spinach** pie](../spinach-pie.md), [External](https://example.com), and [Mail](mailto:chef@example.com)."
        );
        assert_eq!(
            parsed.notes[1],
            "Ignore Bad JS, Bad Data, Bad File, Proto Rel, Escape, and Missing."
        );

        // Section.items preserves exact interleaved order and 1-based step numbering
        assert_eq!(parsed.sections.len(), 1);
        let items = &parsed.sections[0].items;
        assert_eq!(items.len(), 4);
        assert_eq!(items[0].kind, "note");
        assert_eq!(items[1].kind, "step");
        assert_eq!(items[1].step_number, 1);
        assert_eq!(items[2].kind, "note");
        assert_eq!(items[3].kind, "step");
        assert_eq!(items[3].step_number, 2);
    }
}
