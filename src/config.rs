use crate::types::Config;
use clap::{Arg, ArgAction, Command};
use clap_complete::Shell;
use figment::{
    Figment,
    providers::{Format, Json, Toml, Yaml},
};
use serde::Deserialize;
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavSubcommand {
    Audit {
        strict: bool,
        include_unbacked_docs: bool,
        ignore_rules: Vec<String>,
        strict_only: Vec<String>,
        ignore_unbacked: Vec<String>,
    },
    Prune {
        include_index: bool,
    },
    Dedupe,
    Sync {
        prune: bool,
        include_index: bool,
    },
}

#[derive(Debug)]
pub enum CliAction {
    Run(Config),
    Completions(Shell),
    Man,
    Doctor {
        json: bool,
        check_recipes: bool,
        strict: bool,
        only: Vec<crate::doctor::RecipeCheckKind>,
        ignore_warnings: bool,
        ignore_rules: Vec<String>,
        strict_only: Vec<String>,
        include_unbacked_docs: bool,
        config_path: Option<PathBuf>,
        config_result: Result<Config, String>,
    },
    Nav {
        action: NavSubcommand,
        json: bool,
        config: Config,
    },
    SelfUpdate {
        check: bool,
        yes: bool,
        version: Option<String>,
    },
    Watch {
        config: Config,
        debounce_ms: u64,
        config_path: Option<PathBuf>,
    },
}

fn debounce_arg() -> Arg {
    Arg::new("debounce")
        .long("debounce")
        .value_name("MS")
        .value_parser(clap::value_parser!(u64))
        .default_value("300")
        .help("debounce delay in milliseconds for watch mode (default 300)")
}

/// Build the clap CLI command definition for `cook-docs`.
pub fn build_cli() -> Command {
    Command::new("cook-docs")
        .about("cook-docs automatically generates markdown documentation for cook recipes from template files")
        .version(env!("PROJECT_VERSION"))
        .disable_version_flag(true)
        .arg(Arg::new("version")
            .short('v')
            .long("version")
            .action(ArgAction::Version)
            .help("version for cook-docs"))
        .arg(Arg::new("config")
            .short('C')
            .long("config")
            .global(true)
            .help("path to configuration file (TOML, YAML, or JSON)"))
        .arg(Arg::new("dry-run")
            .short('d')
            .long("dry-run")
            .global(true)
            .action(ArgAction::SetTrue)
            .help("don't actually render any markdown files just print to stdout passed"))
        .arg(Arg::new("no-dry-run")
            .long("no-dry-run")
            .global(true)
            .action(ArgAction::SetTrue)
            .conflicts_with("dry-run")
            .help("override dry_run = true from config/env and write markdown files"))
        .arg(Arg::new("jsonify")
            .short('j')
            .long("jsonify")
            .global(true)
            .action(ArgAction::SetTrue)
            .help("parse the recipe and display it in json format"))
        .arg(Arg::new("json-array")
            .long("json-array")
            .global(true)
            .action(ArgAction::SetTrue)
            .help("always emit a JSON array for --jsonify even when rendering one recipe"))
        .arg(Arg::new("jobs")
            .long("jobs")
            .global(true)
            .value_name("N")
            .help("maximum concurrent worker threads for rendering recipes"))
        .arg(Arg::new("ignore-file")
            .short('i')
            .long("ignore-file")
            .global(true)
            .help("filename to use as an ignore file to exclude recipe directories (default \".cookdocsignore\")"))
        .arg(Arg::new("recipe-search-root")
            .short('c')
            .long("recipe-search-root")
            .global(true)
            .help("directory to search recursively within for recipes (default \".\")"))
        .arg(Arg::new("log-level")
            .short('l')
            .long("log-level")
            .global(true)
            .help("level of logs that should printed, one of (panic, fatal, error, warning, info, debug, trace) (default \"info\")"))
        .arg(Arg::new("template-files")
            .short('t')
            .long("template-files")
            .global(true)
            .help("gotemplate file paths relative to each recipe directory from which documentation will be generated (default \"recipe.md.gotmpl\")"))
        .arg(Arg::new("word-wrap")
            .short('w')
            .long("word-wrap")
            .global(true)
            .help("word wrap line length for recipe steps section (default 120)"))
        .arg(Arg::new("output-dir")
            .short('o')
            .long("output-dir")
            .global(true)
            .help("custom output directory to write generated markdown documentation"))
        .arg(Arg::new("assets-dir")
            .long("assets-dir")
            .global(true)
            .help("optional directory to copy companion recipe images into (slug-named)"))
        .arg(Arg::new("image-ext")
            .long("image-ext")
            .global(true)
            .help("optional image extension override for Info.ImageSlug (e.g. webp)"))
        .arg(Arg::new("image-ext-map")
            .long("image-ext-map")
            .global(true)
            .action(ArgAction::Append)
            .value_name("PAIRS")
            .help("comma-separated source=target image extension mappings for Info.ImageSlug (e.g. jpg=webp,jpeg=webp)"))
        .arg(Arg::new("convert-images")
            .long("convert-images")
            .global(true)
            .value_name("FORMAT")
            .help("convert matching companion images when copying to --assets-dir (supports 'webp' via cwebp)"))
        .arg(Arg::new("no-convert-images")
            .long("no-convert-images")
            .global(true)
            .action(ArgAction::SetTrue)
            .conflicts_with("convert-images")
            .help("disable convert_images configured in config file or environment"))
        .arg(Arg::new("image-quality")
            .long("image-quality")
            .global(true)
            .value_name("1-100")
            .help("output image quality (1-100) for --convert-images (default 80)"))
        .arg(Arg::new("optimize-png")
            .long("optimize-png")
            .global(true)
            .action(ArgAction::SetTrue)
            .help("optimize copied .png companion images using oxipng when available"))
        .arg(Arg::new("no-optimize-png")
            .long("no-optimize-png")
            .global(true)
            .action(ArgAction::SetTrue)
            .conflicts_with("optimize-png")
            .help("disable optimize_png configured in config file or environment"))
        .arg(Arg::new("optimize-png-level")
            .long("optimize-png-level")
            .global(true)
            .value_name("0-6")
            .help("oxipng optimization level preset (0-6) passed via -o <level>"))
        .arg(Arg::new("emoji-file")
            .long("emoji-file")
            .global(true)
            .help("optional YAML/TOML/JSON file mapping ingredients and cookware to emojis"))
        .arg(Arg::new("weights-file")
            .long("weights-file")
            .global(true)
            .help("optional YAML/TOML/JSON ingredient density file for toGrams volume-to-weight conversion"))
        .arg(Arg::new("link-dirs")
            .long("link-dirs")
            .global(true)
            .help("comma-separated recipe subdirectories eligible for linkRecipe cross-linking"))
        .arg(Arg::new("link-in-steps")
            .long("link-in-steps")
            .global(true)
            .action(ArgAction::SetTrue)
            .help("cross-link matching @ingredient references inside step directions"))
        .arg(Arg::new("no-link-in-steps")
            .long("no-link-in-steps")
            .global(true)
            .action(ArgAction::SetTrue)
            .conflicts_with("link-in-steps")
            .help("disable link_in_steps configured in config file or environment"))
        .arg(Arg::new("note-style")
            .long("note-style")
            .global(true)
            .value_name("STYLE")
            .help("how Cooklang '>' notes render: section, admonition, or inline-admonition"))
        .arg(Arg::new("required-metadata")
            .long("required-metadata")
            .global(true)
            .help("comma-separated metadata keys required by doctor --check-recipes (e.g. source,serves)"))
        .arg(Arg::new("ignored-ingredients-file")
            .long("ignored-ingredients-file")
            .global(true)
            .help("optional YAML/TOML/JSON list of ingredients that should not be tagged with '@' (checked by doctor --check-recipes)"))
        .arg(Arg::new("nav-file")
            .long("nav-file")
            .global(true)
            .value_name("PATH")
            .help("optional Zensical (zensical.toml) or MkDocs (mkdocs.yml) nav file to sync rendered recipes into"))
        .arg(Arg::new("no-nav-sync")
            .long("no-nav-sync")
            .global(true)
            .action(ArgAction::SetTrue)
            .conflicts_with("nav-file")
            .help("disable nav_file syncing configured in config file or environment"))
        .arg(Arg::new("prune-nav")
            .long("prune-nav")
            .global(true)
            .action(ArgAction::SetTrue)
            .help("remove broken local Markdown entries from --nav-file during sync"))
        .arg(Arg::new("no-prune-nav")
            .long("no-prune-nav")
            .global(true)
            .action(ArgAction::SetTrue)
            .conflicts_with("prune-nav")
            .help("disable prune_nav configured in config file or environment"))
        .arg(Arg::new("merge")
            .long("merge")
            .global(true)
            .action(ArgAction::SetTrue)
            .help("merge generated content into existing Markdown files without clobbering manual edits"))
        .arg(Arg::new("no-merge")
            .long("no-merge")
            .global(true)
            .action(ArgAction::SetTrue)
            .conflicts_with("merge")
            .help("disable merge mode configured in config file or environment"))
        .arg(Arg::new("force")
            .long("force")
            .global(true)
            .action(ArgAction::SetTrue)
            .help("force full overwrite of existing Markdown files even when --merge / merge is enabled"))
        .arg(Arg::new("files")
            .value_name("FILES")
            .num_args(0..)
            .help("optional recipe files or subdirectories to render (mirrored relative to --recipe-search-root)"))
        .arg(Arg::new("watch")
            .long("watch")
            .action(ArgAction::SetTrue)
            .help("watch recipes and templates and re-render automatically on changes"))
        .arg(debounce_arg())
        .subcommand(
            Command::new("watch")
                .about("Watch recipes and templates and re-render automatically on changes")
                .arg(debounce_arg()),
        )
        .subcommand(
            Command::new("completions")
                .about("Generate shell autocompletions script")
                .arg(
                    Arg::new("shell")
                        .required(true)
                        .value_name("SHELL")
                        .value_parser(clap::value_parser!(Shell))
                        .help("Shell to generate completions for"),
                ),
        )
        .subcommand(Command::new("man").about("Generate UNIX roff man page"))
        .subcommand(
            Command::new("doctor")
                .alias("doc")
                .about("Validate configuration, inputs, templates, and output permissions")
                .arg(
                    Arg::new("json")
                        .long("json")
                        .action(ArgAction::SetTrue)
                        .help("Output doctor report in JSON format"),
                )
                .arg(
                    Arg::new("check-recipes")
                        .long("check-recipes")
                        .action(ArgAction::SetTrue)
                        .help("Validate recipe syntax, companion images, required metadata, emoji mappings, ignored ingredients, and recipe references"),
                )
                .arg(
                    Arg::new("only")
                        .long("only")
                        .value_name("CATEGORIES")
                        .action(ArgAction::Append)
                        .help("Comma-separated recipe check categories to run (syntax,images,metadata,emojis,ignored,references,nav)"),
                )
                .arg(
                    Arg::new("strict")
                        .long("strict")
                        .action(ArgAction::SetTrue)
                        .help("Treat warnings as unhealthy and exit non-zero"),
                )
                .arg(
                    Arg::new("ignore-warnings")
                        .long("ignore-warnings")
                        .action(ArgAction::SetTrue)
                        .help("Suppress warning checks from output and health evaluation"),
                )
                .arg(
                    Arg::new("ignore-rule")
                        .long("ignore-rule")
                        .value_name("RULES")
                        .action(ArgAction::Append)
                        .help("Comma-separated category, rule, or nav sub-kind names to ignore (e.g. deprecated_metadata_syntax,nav_missing)"),
                )
                .arg(
                    Arg::new("strict-only")
                        .long("strict-only")
                        .value_name("CATEGORIES")
                        .action(ArgAction::Append)
                        .help("Comma-separated categories, rules, or nav sub-kinds whose warnings fail health (e.g. emojis,nav_duplicate)"),
                )
                .arg(
                    Arg::new("include-unbacked-docs")
                        .long("include-unbacked-docs")
                        .action(ArgAction::SetTrue)
                        .help("Warn on Markdown files in output_dir absent from nav_file"),
                )
                .arg(
                    Arg::new("doctor-files")
                        .value_name("FILES")
                        .num_args(0..)
                        .help("Optional recipe files or subdirectories to validate"),
                ),
        )
        .subcommand(
            Command::new("nav")
                .about("Audit, prune, deduplicate, or sync a Zensical/MkDocs navigation file")
                .subcommand_required(true)
                .arg_required_else_help(true)
                .arg(
                    Arg::new("nav-json")
                        .long("json")
                        .global(true)
                        .action(ArgAction::SetTrue)
                        .help("Emit machine-readable JSON output"),
                )
                .arg(
                    Arg::new("nav-docs-dir")
                        .long("docs-dir")
                        .global(true)
                        .value_name("PATH")
                        .help("Explicit documentation root directory for nav subcommands (overrides -o/output_dir and nav_file docs_dir)"),
                )
                .subcommand(
                    Command::new("audit")
                        .about("Audit nav_file for broken, duplicate, missing, or unbacked entries")
                        .arg(
                            Arg::new("nav-strict")
                                .long("strict")
                                .action(ArgAction::SetTrue)
                                .help("Exit non-zero on duplicate, missing, or unbacked warnings"),
                        )
                        .arg(
                            Arg::new("nav-include-unbacked-docs")
                                .long("include-unbacked-docs")
                                .action(ArgAction::SetTrue)
                                .help("Warn on Markdown files in output_dir absent from nav_file"),
                        )
                        .arg(
                            Arg::new("nav-ignore-rule")
                                .long("ignore-rule")
                                .value_name("RULES")
                                .action(ArgAction::Append)
                                .help("Comma-separated nav rules to ignore (nav_broken,nav_duplicate,nav_missing,nav_unbacked)"),
                        )
                        .arg(
                            Arg::new("nav-strict-only")
                                .long("strict-only")
                                .value_name("RULES")
                                .action(ArgAction::Append)
                                .help("Comma-separated nav rules whose warnings fail health (nav_duplicate,nav_missing,nav_unbacked)"),
                        )
                        .arg(
                            Arg::new("nav-ignore-unbacked")
                                .long("ignore-unbacked")
                                .value_name("GLOBS")
                                .action(ArgAction::Append)
                                .help("Comma-separated glob patterns to ignore when scanning unbacked docs (merged with nav_ignore)"),
                        ),
                )
                .subcommand(
                    Command::new("prune")
                        .about("Remove broken local Markdown entries from nav_file")
                        .arg(
                            Arg::new("nav-prune-include-index")
                                .long("include-index")
                                .action(ArgAction::SetTrue)
                                .help("Also prune broken index.md landing-page entries (preserved by default)"),
                        ),
                )
                .subcommand(
                    Command::new("dedupe")
                        .about("Remove duplicate entries from nav_file"),
                )
                .subcommand(
                    Command::new("sync")
                        .about("Sync discovered .cook recipes into nav_file without rendering Markdown")
                        .arg(
                            Arg::new("nav-sync-prune")
                                .long("prune")
                                .action(ArgAction::SetTrue)
                                .help("Also prune broken local Markdown entries during sync"),
                        )
                        .arg(
                            Arg::new("nav-sync-include-index")
                                .long("include-index")
                                .action(ArgAction::SetTrue)
                                .help("Also prune broken index.md landing-page entries when pruning"),
                        ),
                ),
        )
        .subcommand(
            Command::new("self-update")
                .alias("update")
                .about("Check for and install the latest cook-docs release from GitHub")
                .arg(
                    Arg::new("check")
                        .long("check")
                        .action(ArgAction::SetTrue)
                        .help("Check for available updates without installing"),
                )
                .arg(
                    Arg::new("yes")
                        .short('y')
                        .long("yes")
                        .action(ArgAction::SetTrue)
                        .help("Skip confirmation prompt before installing"),
                )
                .arg(
                    Arg::new("version")
                        .long("version")
                        .value_name("VERSION")
                        .help("Target a specific release version or tag (e.g. 0.9.1 or v0.9.1)"),
                ),
        )
}

/// Write static shell completions for `shell` to `writer`.
pub fn generate_completions(shell: Shell, writer: &mut dyn Write) {
    let mut cmd = build_cli();
    let bin_name = cmd.get_name().to_string();
    clap_complete::generate(shell, &mut cmd, bin_name, writer);
}

/// Write a UNIX roff man page for `cook-docs` to `writer`.
pub fn generate_manpage(writer: &mut dyn Write) -> Result<(), String> {
    let cmd = build_cli();
    clap_mangen::Man::new(cmd)
        .render(writer)
        .map_err(|e| format!("Failed rendering man page: {e}"))
}

#[derive(Deserialize, Debug, Default, PartialEq)]
struct ConfigFile {
    #[serde(alias = "dry-run", alias = "dry_run", alias = "dryRun")]
    pub dry_run: Option<bool>,
    #[serde(alias = "jsonify")]
    pub jsonify: Option<bool>,
    #[serde(alias = "json-array", alias = "json_array", alias = "jsonArray")]
    pub json_array: Option<bool>,
    #[serde(alias = "jobs")]
    pub jobs: Option<usize>,
    #[serde(
        alias = "metadata-aliases",
        alias = "metadata_aliases",
        alias = "metadataAliases",
        default,
        deserialize_with = "crate::types::deserialize_opt_category_tags"
    )]
    pub metadata_aliases: Option<std::collections::BTreeMap<String, Vec<String>>>,
    #[serde(alias = "ignore-file", alias = "ignore_file", alias = "ignoreFile")]
    pub ignore_file: Option<String>,
    #[serde(
        alias = "recipe-search-root",
        alias = "recipe_search_root",
        alias = "recipeSearchRoot"
    )]
    pub recipe_search_root: Option<String>,
    #[serde(alias = "log-level", alias = "log_level", alias = "logLevel")]
    pub log_level: Option<String>,
    #[serde(
        alias = "template-files",
        alias = "template_files",
        alias = "templateFiles"
    )]
    pub template_files: Option<Vec<String>>,
    #[serde(alias = "word-wrap", alias = "word_wrap", alias = "wordWrap")]
    pub word_wrap: Option<usize>,
    #[serde(alias = "output-dir", alias = "output_dir", alias = "outputDir")]
    pub output_dir: Option<String>,
    #[serde(alias = "assets-dir", alias = "assets_dir", alias = "assetsDir")]
    pub assets_dir: Option<String>,
    #[serde(alias = "image-ext", alias = "image_ext", alias = "imageExt")]
    pub image_ext: Option<String>,
    #[serde(
        alias = "image-ext-map",
        alias = "image_ext_map",
        alias = "imageExtMap"
    )]
    pub image_ext_map: Option<std::collections::BTreeMap<String, String>>,
    #[serde(
        alias = "convert-images",
        alias = "convert_images",
        alias = "convertImages"
    )]
    pub convert_images: Option<String>,
    #[serde(
        alias = "image-quality",
        alias = "image_quality",
        alias = "imageQuality"
    )]
    pub image_quality: Option<u8>,
    #[serde(alias = "optimize-png", alias = "optimize_png", alias = "optimizePng")]
    pub optimize_png: Option<bool>,
    #[serde(
        alias = "optimize-png-level",
        alias = "optimize_png_level",
        alias = "optimizePngLevel"
    )]
    pub optimize_png_level: Option<u8>,
    #[serde(alias = "emoji-file", alias = "emoji_file", alias = "emojiFile")]
    pub emoji_file: Option<String>,
    #[serde(alias = "emoji")]
    pub emoji: Option<serde_json::Value>,
    #[serde(alias = "weights-file", alias = "weights_file", alias = "weightsFile")]
    pub weights_file: Option<String>,
    #[serde(alias = "link-dirs", alias = "link_dirs", alias = "linkDirs")]
    pub link_dirs: Option<Vec<String>>,
    #[serde(
        alias = "link-in-steps",
        alias = "link_in_steps",
        alias = "linkInSteps"
    )]
    pub link_in_steps: Option<bool>,
    #[serde(
        alias = "ingredient-aliases",
        alias = "ingredient_aliases",
        alias = "ingredientAliases",
        default,
        deserialize_with = "crate::types::deserialize_opt_category_tags"
    )]
    pub ingredient_aliases: Option<std::collections::BTreeMap<String, Vec<String>>>,
    #[serde(
        alias = "canonical-alias-text",
        alias = "canonical_alias_text",
        alias = "canonicalAliasText"
    )]
    pub canonical_alias_text: Option<bool>,
    #[serde(
        alias = "category-tags",
        alias = "category_tags",
        alias = "categoryTags",
        default,
        deserialize_with = "crate::types::deserialize_opt_category_tags"
    )]
    pub category_tags: Option<std::collections::BTreeMap<String, Vec<String>>>,
    #[serde(
        alias = "required-metadata",
        alias = "required_metadata",
        alias = "requiredMetadata"
    )]
    pub required_metadata: Option<Vec<String>>,
    #[serde(
        alias = "ignored-ingredients-file",
        alias = "ignored_ingredients_file",
        alias = "ignoredIngredientsFile"
    )]
    pub ignored_ingredients_file: Option<String>,
    #[serde(
        alias = "ignored-ingredients",
        alias = "ignored_ingredients",
        alias = "ignoredIngredients"
    )]
    pub ignored_ingredients: Option<Vec<String>>,
    #[serde(alias = "nav-file", alias = "nav_file", alias = "navFile")]
    pub nav_file: Option<String>,
    #[serde(alias = "prune-nav", alias = "prune_nav", alias = "pruneNav")]
    pub prune_nav: Option<bool>,
    #[serde(alias = "nav-ignore", alias = "nav_ignore", alias = "navIgnore")]
    pub nav_ignore: Option<Vec<String>>,
    #[serde(alias = "merge")]
    pub merge: Option<bool>,
    #[serde(alias = "note-style", alias = "note_style", alias = "noteStyle")]
    pub note_style: Option<String>,
}

fn parse_csv_list(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

fn parse_csv_arg(
    matches: &clap::ArgMatches,
    id: &str,
    lowercase: bool,
    empty_err: &str,
) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    if let Some(vals) = matches.get_many::<String>(id) {
        for raw_arg in vals {
            let parts = parse_csv_list(raw_arg);
            if parts.is_empty() {
                return Err(empty_err.to_string());
            }
            for part in parts {
                let item = if lowercase {
                    part.trim().to_ascii_lowercase()
                } else {
                    part.trim().to_string()
                };
                if !out.contains(&item) {
                    out.push(item);
                }
            }
        }
    }
    Ok(out)
}

pub fn load_config(args: &[&str]) -> Result<Config, String> {
    match load_action(args)? {
        CliAction::Run(cfg) => Ok(cfg),
        CliAction::Completions(_)
        | CliAction::Man
        | CliAction::Doctor { .. }
        | CliAction::Nav { .. }
        | CliAction::SelfUpdate { .. }
        | CliAction::Watch { .. } => Err("Subcommand cannot be used as config".to_string()),
    }
}

fn default_config_paths(home_dir: Option<&Path>) -> Vec<PathBuf> {
    let mut config_paths = Vec::new();
    let push_dir = |paths: &mut Vec<PathBuf>, dir: &Path| {
        for ext in ["toml", "yaml", "yml", "json"] {
            paths.push(dir.join(format!(".cookdocs.{ext}")));
        }
    };

    push_dir(&mut config_paths, Path::new("."));

    if let Some(home) = home_dir
        && !home.as_os_str().is_empty()
    {
        push_dir(&mut config_paths, &home.join(".config"));
    }

    push_dir(&mut config_paths, Path::new("/etc/cook-docs"));
    config_paths
}

fn parse_bool_env(var: &str, raw: &str) -> Result<bool, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(format!(
            "Invalid {} '{}': expected 'true' or 'false'",
            var, raw
        )),
    }
}

fn parse_word_wrap(source: &str, raw: &str) -> Result<usize, String> {
    raw.trim().parse::<usize>().map_err(|_| {
        format!(
            "Invalid {} '{}': expected a non-negative integer",
            source, raw
        )
    })
}

fn parse_jobs(source: &str, raw: &str) -> Result<usize, String> {
    let parsed = raw.trim().parse::<usize>().map_err(|_| {
        format!(
            "Invalid {} '{}': expected a positive integer (>= 1)",
            source, raw
        )
    })?;
    if parsed == 0 {
        return Err(format!(
            "Invalid {} '{}': expected a positive integer (>= 1)",
            source, raw
        ));
    }
    Ok(parsed)
}

/// Reload configuration directly from an explicit config file (used by watch mode fallback).
pub fn reload_config_from_file(base: &Config, path: &Path) -> Result<Config, String> {
    let mut cfg = base.clone();
    let cf = load_config_file(path)?;
    if let Some(val) = cf.dry_run {
        cfg.dry_run = val;
    }
    if let Some(val) = cf.jsonify {
        cfg.jsonify = val;
    }
    if let Some(val) = cf.json_array {
        cfg.json_array = val;
    }
    if let Some(val) = cf.jobs {
        if val == 0 {
            return Err("Invalid jobs '0': expected a positive integer (>= 1)".to_string());
        }
        cfg.jobs = Some(val);
    }
    if let Some(val) = cf.metadata_aliases {
        cfg.metadata_aliases = val;
    }
    if let Some(val) = cf.ignore_file {
        cfg.ignore_file = val;
    }
    if let Some(val) = cf.recipe_search_root {
        cfg.recipe_search_root = val;
    }
    if let Some(val) = cf.log_level {
        cfg.log_level = val;
    }
    if let Some(val) = cf.template_files {
        cfg.template_files = val;
    }
    if let Some(val) = cf.word_wrap {
        cfg.word_wrap = val;
    }
    if let Some(val) = cf.output_dir {
        cfg.output_dir = val;
    }
    if let Some(val) = cf.assets_dir {
        cfg.assets_dir = val;
    }
    if let Some(val) = cf.image_ext {
        cfg.image_ext = normalize_ext(&val);
    }
    if let Some(val) = cf.image_ext_map {
        cfg.image_ext_map = val
            .into_iter()
            .filter_map(|(k, v)| {
                let nk = normalize_ext(&k);
                let nv = normalize_ext(&v);
                (!nk.is_empty() && !nv.is_empty()).then_some((nk, nv))
            })
            .collect();
    }
    if let Some(val) = cf.convert_images {
        cfg.convert_images = normalize_ext(&val);
    }
    if let Some(val) = cf.image_quality {
        if !(1..=100).contains(&val) {
            return Err(format!(
                "Invalid image_quality '{}': expected an integer between 1 and 100",
                val
            ));
        }
        cfg.image_quality = val;
    }
    if let Some(val) = cf.optimize_png {
        cfg.optimize_png = val;
    }
    if let Some(val) = cf.optimize_png_level {
        if val > 6 {
            return Err(format!(
                "Invalid optimize_png_level '{}': expected an integer between 0 and 6",
                val
            ));
        }
        cfg.optimize_png_level = Some(val);
    }
    if let Some(val) = cf.emoji_file {
        cfg.emoji_file = val;
    }
    if let Some(val) = cf.emoji {
        cfg.emoji = Some(val);
    }
    if let Some(val) = cf.weights_file {
        cfg.weights_file = val;
    }
    if let Some(val) = cf.link_dirs {
        cfg.link_dirs = val;
    }
    if let Some(val) = cf.link_in_steps {
        cfg.link_in_steps = val;
    }
    if let Some(val) = cf.ingredient_aliases {
        cfg.ingredient_aliases = val;
    }
    if let Some(val) = cf.canonical_alias_text {
        cfg.canonical_alias_text = val;
    }
    if let Some(val) = cf.category_tags {
        cfg.category_tags = val;
    }
    if let Some(val) = cf.required_metadata {
        cfg.required_metadata = val;
    }
    if let Some(val) = cf.ignored_ingredients_file {
        cfg.ignored_ingredients_file = val;
    }
    if let Some(val) = cf.ignored_ingredients {
        cfg.ignored_ingredients = val;
    }
    if let Some(val) = cf.nav_file {
        cfg.nav_file = val;
    }
    if let Some(val) = cf.prune_nav {
        cfg.prune_nav = val;
    }
    if let Some(val) = cf.nav_ignore {
        cfg.nav_ignore = val;
    }
    if let Some(val) = cf.merge {
        cfg.merge = val;
    }
    if let Some(val) = cf.note_style {
        cfg.note_style = normalize_note_style(&val)?;
    }
    Ok(cfg)
}

/// Parse CLI args into an actionable command, loading config files and env vars when running normally.
pub fn load_action(args: &[&str]) -> Result<CliAction, String> {
    let config_paths = default_config_paths(std::env::home_dir().as_deref());
    load_action_with(args, &config_paths, |k| std::env::var(k).ok())
}

fn load_config_file(path: &Path) -> Result<ConfigFile, String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase());

    let figment = match ext.as_deref() {
        Some("toml") => Figment::new().merge(Toml::file(path)),
        Some("yaml") | Some("yml") => Figment::new().merge(Yaml::file(path)),
        Some("json") => Figment::new().merge(Json::file(path)),
        _ => {
            return Err(format!(
                "Unsupported config file format '{}': expected .toml, .yaml, .yml, or .json",
                path.display()
            ));
        }
    };

    figment
        .extract::<ConfigFile>()
        .map_err(|e| format!("Failed to parse config file '{}': {e}", path.display()))
}

fn load_action_with<F>(
    args: &[&str],
    config_paths: &[PathBuf],
    env_get: F,
) -> Result<CliAction, String>
where
    F: Fn(&str) -> Option<String>,
{
    let matches = build_cli().try_get_matches_from(args).map_err(|e| {
        if e.use_stderr() {
            e.to_string()
        } else {
            let _ = e.print();
            std::process::exit(0);
        }
    })?;

    if let Some(("completions", sub_matches)) = matches.subcommand() {
        let shell = *sub_matches
            .get_one::<Shell>("shell")
            .ok_or_else(|| "Missing shell argument".to_string())?;
        return Ok(CliAction::Completions(shell));
    }
    if let Some(("man", _)) = matches.subcommand() {
        return Ok(CliAction::Man);
    }
    if let Some(("doctor", sub_matches)) = matches.subcommand() {
        let json = sub_matches.get_flag("json");
        let strict = sub_matches.get_flag("strict");
        let ignore_warnings = sub_matches.get_flag("ignore-warnings");
        let mut only = Vec::new();
        if let Some(vals) = sub_matches.get_many::<String>("only") {
            for raw_arg in vals {
                let parts = parse_csv_list(raw_arg);
                if parts.is_empty() {
                    return Err(
                        "Empty --only value: expected one or more of syntax, images, metadata, emojis, ignored, references, nav"
                            .to_string(),
                    );
                }
                for part in parts {
                    let kind = crate::doctor::RecipeCheckKind::parse(&part)?;
                    if !only.contains(&kind) {
                        only.push(kind);
                    }
                }
            }
        }
        let ignore_rules = parse_csv_arg(
            sub_matches,
            "ignore-rule",
            true,
            "Empty --ignore-rule value",
        )?;
        let strict_only = parse_csv_arg(
            sub_matches,
            "strict-only",
            true,
            "Empty --strict-only value: expected one or more category, rule, or nav sub-kind names",
        )?;
        let include_unbacked_docs = sub_matches.get_flag("include-unbacked-docs");
        let check_recipes = sub_matches.get_flag("check-recipes") || !only.is_empty();
        let (config_path, mut config_result) =
            resolve_config_with_source(&matches, config_paths, env_get);
        if let Ok(ref mut cfg) = config_result
            && let Some(files) = sub_matches.get_many::<String>("doctor-files")
        {
            cfg.recipe_files = files.cloned().collect();
        }
        return Ok(CliAction::Doctor {
            json,
            check_recipes,
            strict,
            only,
            ignore_warnings,
            ignore_rules,
            strict_only,
            include_unbacked_docs,
            config_path,
            config_result,
        });
    }
    if let Some(("nav", sub_matches)) = matches.subcommand() {
        let json = sub_matches.get_flag("nav-json");
        let action = match sub_matches.subcommand() {
            Some(("audit", m)) => NavSubcommand::Audit {
                strict: m.get_flag("nav-strict"),
                include_unbacked_docs: m.get_flag("nav-include-unbacked-docs"),
                ignore_rules: parse_csv_arg(
                    m,
                    "nav-ignore-rule",
                    true,
                    "Empty --ignore-rule value",
                )?,
                strict_only: parse_csv_arg(
                    m,
                    "nav-strict-only",
                    true,
                    "Empty --strict-only value: expected one or more nav rule or sub-kind names",
                )?,
                ignore_unbacked: parse_csv_arg(
                    m,
                    "nav-ignore-unbacked",
                    false,
                    "Empty --ignore-unbacked value",
                )?,
            },
            Some(("prune", m)) => NavSubcommand::Prune {
                include_index: m.get_flag("nav-prune-include-index"),
            },
            Some(("dedupe", _)) => NavSubcommand::Dedupe,
            Some(("sync", m)) => NavSubcommand::Sync {
                prune: m.get_flag("nav-sync-prune"),
                include_index: m.get_flag("nav-sync-include-index"),
            },
            _ => {
                return Err(
                    "Missing nav subcommand: expected one of audit, prune, dedupe, sync"
                        .to_string(),
                );
            }
        };
        let (_, config_result) = resolve_config_with_source(&matches, config_paths, env_get);
        let mut config = config_result?;
        if let Some(docs_dir) = sub_matches.get_one::<String>("nav-docs-dir") {
            let trimmed = docs_dir.trim();
            if trimmed.is_empty() {
                return Err("Empty --docs-dir value: expected a directory path".to_string());
            }
            config.output_dir = trimmed.to_string();
        }
        return Ok(CliAction::Nav {
            action,
            json,
            config,
        });
    }
    if let Some(("self-update", sub_matches)) = matches.subcommand() {
        let check = sub_matches.get_flag("check");
        let yes = sub_matches.get_flag("yes");
        let version = sub_matches.get_one::<String>("version").cloned();
        return Ok(CliAction::SelfUpdate {
            check,
            yes,
            version,
        });
    }
    if let Some(("watch", sub_matches)) = matches.subcommand() {
        let debounce_ms = if sub_matches.value_source("debounce")
            == Some(clap::parser::ValueSource::CommandLine)
        {
            *sub_matches
                .get_one::<u64>("debounce")
                .unwrap_or(&crate::watch::DEFAULT_DEBOUNCE_MS)
        } else {
            *matches
                .get_one::<u64>("debounce")
                .unwrap_or(&crate::watch::DEFAULT_DEBOUNCE_MS)
        };
        let (config_path, config_result) =
            resolve_config_with_source(&matches, config_paths, env_get);
        return Ok(CliAction::Watch {
            config: config_result?,
            debounce_ms,
            config_path,
        });
    }

    let (config_path, config_result) = resolve_config_with_source(&matches, config_paths, env_get);
    let config = config_result?;
    if matches.get_flag("watch") {
        let debounce_ms = *matches
            .get_one::<u64>("debounce")
            .unwrap_or(&crate::watch::DEFAULT_DEBOUNCE_MS);
        return Ok(CliAction::Watch {
            config,
            debounce_ms,
            config_path,
        });
    }

    Ok(CliAction::Run(config))
}

#[cfg(test)]
fn load_config_with<F>(
    args: &[&str],
    config_paths: &[PathBuf],
    env_get: F,
) -> Result<Config, String>
where
    F: Fn(&str) -> Option<String>,
{
    match load_action_with(args, config_paths, env_get)? {
        CliAction::Run(cfg) => Ok(cfg),
        CliAction::Completions(_)
        | CliAction::Man
        | CliAction::Doctor { .. }
        | CliAction::Nav { .. }
        | CliAction::SelfUpdate { .. }
        | CliAction::Watch { .. } => Err("Subcommand cannot be used as config".to_string()),
    }
}

fn resolve_config_with_source<F>(
    matches: &clap::ArgMatches,
    config_paths: &[PathBuf],
    env_get: F,
) -> (Option<PathBuf>, Result<Config, String>)
where
    F: Fn(&str) -> Option<String>,
{
    // 1. Set default configuration values
    let mut config = Config::default();

    // 2. Resolve the config file: explicit -C/--config or COOK_DOCS_CONFIG, else default discovery
    let explicit_config = matches
        .get_one::<String>("config")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            env_get("COOK_DOCS_CONFIG")
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        });

    let (resolved_path, loaded_config_file) = if let Some(explicit_path) = explicit_config {
        let path = PathBuf::from(&explicit_path);
        if !path.exists() {
            return (
                Some(path.clone()),
                Err(format!("Configuration file '{}' not found", path.display())),
            );
        }
        if !path.is_file() {
            return (
                Some(path.clone()),
                Err(format!(
                    "Configuration path '{}' is not a regular file",
                    path.display()
                )),
            );
        }
        match load_config_file(&path) {
            Ok(cfg) => (Some(path), Some(cfg)),
            Err(e) => return (Some(path), Err(e)),
        }
    } else {
        let found_path = config_paths
            .iter()
            .find(|path| path.exists() && path.is_file())
            .cloned();
        match found_path {
            Some(path) => match load_config_file(&path) {
                Ok(cfg) => (Some(path), Some(cfg)),
                Err(e) => return (Some(path), Err(e)),
            },
            None => (None, None),
        }
    };

    // 3. Merge config file if found
    if let Some(config_file) = loaded_config_file {
        if let Some(val) = config_file.dry_run {
            config.dry_run = val;
        }
        if let Some(val) = config_file.jsonify {
            config.jsonify = val;
        }
        if let Some(val) = config_file.json_array {
            config.json_array = val;
        }
        if let Some(val) = config_file.jobs {
            config.jobs = Some(val);
        }
        if let Some(val) = config_file.metadata_aliases {
            config.metadata_aliases = val;
        }
        if let Some(val) = config_file.ignore_file {
            config.ignore_file = val;
        }
        if let Some(val) = config_file.recipe_search_root {
            config.recipe_search_root = val;
        }
        if let Some(val) = config_file.log_level {
            config.log_level = val;
        }
        if let Some(val) = config_file.template_files {
            config.template_files = val;
        }
        if let Some(val) = config_file.word_wrap {
            config.word_wrap = val;
        }
        if let Some(val) = config_file.output_dir {
            config.output_dir = val;
        }
        if let Some(val) = config_file.assets_dir {
            config.assets_dir = val;
        }
        if let Some(val) = config_file.image_ext {
            config.image_ext = val;
        }
        if let Some(val) = config_file.image_ext_map {
            config.image_ext_map = val;
        }
        if let Some(val) = config_file.convert_images {
            config.convert_images = val;
        }
        if let Some(val) = config_file.image_quality {
            config.image_quality = val;
        }
        if let Some(val) = config_file.optimize_png {
            config.optimize_png = val;
        }
        if let Some(val) = config_file.optimize_png_level {
            config.optimize_png_level = Some(val);
        }
        if let Some(val) = config_file.emoji_file {
            config.emoji_file = val;
        }
        if let Some(val) = config_file.emoji {
            config.emoji = Some(val);
        }
        if let Some(val) = config_file.weights_file {
            config.weights_file = val;
        }
        if let Some(val) = config_file.link_dirs {
            config.link_dirs = val;
        }
        if let Some(val) = config_file.link_in_steps {
            config.link_in_steps = val;
        }
        if let Some(val) = config_file.ingredient_aliases {
            config.ingredient_aliases = val;
        }
        if let Some(val) = config_file.canonical_alias_text {
            config.canonical_alias_text = val;
        }
        if let Some(val) = config_file.category_tags {
            config.category_tags = val;
        }
        if let Some(val) = config_file.required_metadata {
            config.required_metadata = val;
        }
        if let Some(val) = config_file.ignored_ingredients_file {
            config.ignored_ingredients_file = val;
        }
        if let Some(val) = config_file.ignored_ingredients {
            config.ignored_ingredients = val;
        }
        if let Some(val) = config_file.nav_file {
            config.nav_file = val;
        }
        if let Some(val) = config_file.prune_nav {
            config.prune_nav = val;
        }
        if let Some(val) = config_file.nav_ignore {
            config.nav_ignore = val;
        }
        if let Some(val) = config_file.merge {
            config.merge = val;
        }
        if let Some(val) = config_file.note_style {
            match normalize_note_style(&val) {
                Ok(style) => config.note_style = style,
                Err(e) => return (resolved_path, Err(e)),
            }
        }
    }

    // 4. Merge environment variables
    if let Some(val) = env_get("COOK_DOCS_DRY_RUN") {
        match parse_bool_env("COOK_DOCS_DRY_RUN", &val) {
            Ok(b) => config.dry_run = b,
            Err(e) => return (resolved_path, Err(e)),
        }
    }
    if let Some(val) = env_get("COOK_DOCS_JSONIFY") {
        match parse_bool_env("COOK_DOCS_JSONIFY", &val) {
            Ok(b) => config.jsonify = b,
            Err(e) => return (resolved_path, Err(e)),
        }
    }
    if let Some(val) = env_get("COOK_DOCS_JSON_ARRAY") {
        match parse_bool_env("COOK_DOCS_JSON_ARRAY", &val) {
            Ok(b) => config.json_array = b,
            Err(e) => return (resolved_path, Err(e)),
        }
    }
    if let Some(val) = env_get("COOK_DOCS_JOBS") {
        match parse_jobs("COOK_DOCS_JOBS", &val) {
            Ok(n) => config.jobs = Some(n),
            Err(e) => return (resolved_path, Err(e)),
        }
    }
    if let Some(val) = env_get("COOK_DOCS_IGNORE_FILE") {
        config.ignore_file = val;
    }
    if let Some(val) = env_get("COOK_DOCS_RECIPE_SEARCH_ROOT") {
        config.recipe_search_root = val;
    }
    if let Some(val) = env_get("COOK_DOCS_LOG_LEVEL") {
        config.log_level = val;
    }
    if let Some(val) = env_get("COOK_DOCS_TEMPLATE_FILES") {
        config.template_files = val.split(',').map(|s| s.trim().to_string()).collect();
    }
    if let Some(val) = env_get("COOK_DOCS_WORD_WRAP") {
        match parse_word_wrap("COOK_DOCS_WORD_WRAP", &val) {
            Ok(w) => config.word_wrap = w,
            Err(e) => return (resolved_path, Err(e)),
        }
    }
    if let Some(val) = env_get("COOK_DOCS_OUTPUT_DIR") {
        config.output_dir = val;
    }
    if let Some(val) = env_get("COOK_DOCS_ASSETS_DIR") {
        config.assets_dir = val;
    }
    if let Some(val) = env_get("COOK_DOCS_IMAGE_EXT") {
        config.image_ext = val;
    }
    if let Some(val) = env_get("COOK_DOCS_IMAGE_EXT_MAP") {
        match parse_ext_map(&val) {
            Ok(map) => config.image_ext_map = map,
            Err(e) => return (resolved_path, Err(e)),
        }
    }
    if let Some(val) = env_get("COOK_DOCS_CONVERT_IMAGES") {
        config.convert_images = val;
    }
    if let Some(val) = env_get("COOK_DOCS_IMAGE_QUALITY") {
        match val.trim().parse::<u8>() {
            Ok(q) => config.image_quality = q,
            Err(_) => {
                return (
                    resolved_path,
                    Err(format!(
                        "Invalid COOK_DOCS_IMAGE_QUALITY '{}': expected an integer between 1 and 100",
                        val
                    )),
                );
            }
        }
    }
    if let Some(val) = env_get("COOK_DOCS_OPTIMIZE_PNG") {
        match parse_bool_env("COOK_DOCS_OPTIMIZE_PNG", &val) {
            Ok(b) => config.optimize_png = b,
            Err(e) => return (resolved_path, Err(e)),
        }
    }
    if let Some(val) = env_get("COOK_DOCS_OPTIMIZE_PNG_LEVEL") {
        match val.trim().parse::<u8>() {
            Ok(lvl) => config.optimize_png_level = Some(lvl),
            Err(_) => {
                return (
                    resolved_path,
                    Err(format!(
                        "Invalid COOK_DOCS_OPTIMIZE_PNG_LEVEL '{}': expected an integer between 0 and 6",
                        val
                    )),
                );
            }
        }
    }
    if let Some(val) = env_get("COOK_DOCS_EMOJI_FILE") {
        config.emoji_file = val;
    }
    if let Some(val) = env_get("COOK_DOCS_WEIGHTS_FILE") {
        config.weights_file = val;
    }
    if let Some(val) = env_get("COOK_DOCS_LINK_DIRS") {
        config.link_dirs = parse_csv_list(&val);
    }
    if let Some(val) = env_get("COOK_DOCS_LINK_IN_STEPS") {
        match parse_bool_env("COOK_DOCS_LINK_IN_STEPS", &val) {
            Ok(b) => config.link_in_steps = b,
            Err(e) => return (resolved_path, Err(e)),
        }
    }
    if let Some(val) = env_get("COOK_DOCS_CANONICAL_ALIAS_TEXT") {
        match parse_bool_env("COOK_DOCS_CANONICAL_ALIAS_TEXT", &val) {
            Ok(b) => config.canonical_alias_text = b,
            Err(e) => return (resolved_path, Err(e)),
        }
    }
    if let Some(val) = env_get("COOK_DOCS_NOTE_STYLE") {
        match normalize_note_style(&val) {
            Ok(style) => config.note_style = style,
            Err(e) => return (resolved_path, Err(e)),
        }
    }
    if let Some(val) = env_get("COOK_DOCS_REQUIRED_METADATA") {
        config.required_metadata = parse_csv_list(&val);
    }
    if let Some(val) = env_get("COOK_DOCS_IGNORED_INGREDIENTS_FILE") {
        config.ignored_ingredients_file = val;
    }
    if let Some(val) = env_get("COOK_DOCS_IGNORED_INGREDIENTS") {
        config.ignored_ingredients = parse_csv_list(&val);
    }
    if let Some(val) = env_get("COOK_DOCS_NAV_FILE") {
        config.nav_file = val;
    }
    if let Some(val) = env_get("COOK_DOCS_PRUNE_NAV") {
        match parse_bool_env("COOK_DOCS_PRUNE_NAV", &val) {
            Ok(b) => config.prune_nav = b,
            Err(e) => return (resolved_path, Err(e)),
        }
    }
    if let Some(val) = env_get("COOK_DOCS_NAV_IGNORE") {
        config.nav_ignore = parse_csv_list(&val);
    }
    if let Some(val) = env_get("COOK_DOCS_MERGE") {
        match parse_bool_env("COOK_DOCS_MERGE", &val) {
            Ok(b) => config.merge = b,
            Err(e) => return (resolved_path, Err(e)),
        }
    }
    if let Some(val) = env_get("COOK_DOCS_FORCE") {
        match parse_bool_env("COOK_DOCS_FORCE", &val) {
            Ok(b) => config.force = b,
            Err(e) => return (resolved_path, Err(e)),
        }
    }

    // 5. Merge CLI arguments
    if matches.value_source("dry-run") == Some(clap::parser::ValueSource::CommandLine) {
        config.dry_run = matches.get_flag("dry-run");
    }
    if matches.get_flag("no-dry-run") {
        config.dry_run = false;
    }
    if matches.value_source("jsonify") == Some(clap::parser::ValueSource::CommandLine) {
        config.jsonify = matches.get_flag("jsonify");
    }
    if matches.value_source("json-array") == Some(clap::parser::ValueSource::CommandLine) {
        config.json_array = matches.get_flag("json-array");
    }
    if let Some(val) = matches.get_one::<String>("jobs") {
        match parse_jobs("jobs", val) {
            Ok(n) => config.jobs = Some(n),
            Err(e) => return (resolved_path, Err(e)),
        }
    }
    if let Some(val) = matches.get_one::<String>("ignore-file") {
        config.ignore_file = val.clone();
    }
    if let Some(val) = matches.get_one::<String>("recipe-search-root") {
        config.recipe_search_root = val.clone();
    }
    if let Some(val) = matches.get_one::<String>("log-level") {
        config.log_level = val.clone();
    }
    if let Some(val) = matches.get_one::<String>("template-files") {
        config.template_files = val.split(',').map(|s| s.trim().to_string()).collect();
    }
    if let Some(val) = matches.get_one::<String>("word-wrap") {
        match parse_word_wrap("word_wrap", val) {
            Ok(w) => config.word_wrap = w,
            Err(e) => return (resolved_path, Err(e)),
        }
    }
    if let Some(val) = matches.get_one::<String>("output-dir") {
        config.output_dir = val.clone();
    }
    if let Some(val) = matches.get_one::<String>("assets-dir") {
        config.assets_dir = val.clone();
    }
    if let Some(val) = matches.get_one::<String>("image-ext") {
        config.image_ext = val.clone();
    }
    if let Some(vals) = matches.get_many::<String>("image-ext-map") {
        let mut combined = std::collections::BTreeMap::new();
        for raw in vals {
            match parse_ext_map(raw) {
                Ok(parsed) => combined.extend(parsed),
                Err(e) => return (resolved_path, Err(e)),
            }
        }
        config.image_ext_map = combined;
    }
    if let Some(val) = matches.get_one::<String>("convert-images") {
        config.convert_images = val.clone();
    }
    if matches.get_flag("no-convert-images") {
        config.convert_images.clear();
    }
    if let Some(val) = matches.get_one::<String>("image-quality") {
        match val.trim().parse::<u8>() {
            Ok(q) => config.image_quality = q,
            Err(_) => {
                return (
                    resolved_path,
                    Err(format!(
                        "Invalid image_quality '{}': expected an integer between 1 and 100",
                        val
                    )),
                );
            }
        }
    }
    if matches.value_source("optimize-png") == Some(clap::parser::ValueSource::CommandLine) {
        config.optimize_png = matches.get_flag("optimize-png");
    }
    if matches.get_flag("no-optimize-png") {
        config.optimize_png = false;
    }
    if let Some(val) = matches.get_one::<String>("optimize-png-level") {
        match val.trim().parse::<u8>() {
            Ok(lvl) => config.optimize_png_level = Some(lvl),
            Err(_) => {
                return (
                    resolved_path,
                    Err(format!(
                        "Invalid optimize_png_level '{}': expected an integer between 0 and 6",
                        val
                    )),
                );
            }
        }
    }
    if let Some(val) = matches.get_one::<String>("emoji-file") {
        config.emoji_file = val.clone();
    }
    if let Some(val) = matches.get_one::<String>("weights-file") {
        config.weights_file = val.clone();
    }
    if let Some(val) = matches.get_one::<String>("link-dirs") {
        config.link_dirs = parse_csv_list(val);
    }
    if matches.value_source("link-in-steps") == Some(clap::parser::ValueSource::CommandLine) {
        config.link_in_steps = matches.get_flag("link-in-steps");
    }
    if matches.get_flag("no-link-in-steps") {
        config.link_in_steps = false;
    }
    if let Some(val) = matches.get_one::<String>("required-metadata") {
        config.required_metadata = parse_csv_list(val);
    }
    if let Some(val) = matches.get_one::<String>("ignored-ingredients-file") {
        config.ignored_ingredients_file = val.clone();
    }
    if let Some(val) = matches.get_one::<String>("nav-file") {
        config.nav_file = val.clone();
    }
    if matches.get_flag("no-nav-sync") {
        config.nav_file.clear();
    }
    if matches.value_source("prune-nav") == Some(clap::parser::ValueSource::CommandLine) {
        config.prune_nav = matches.get_flag("prune-nav");
    }
    if matches.get_flag("no-prune-nav") {
        config.prune_nav = false;
    }
    if matches.value_source("merge") == Some(clap::parser::ValueSource::CommandLine) {
        config.merge = matches.get_flag("merge");
    }
    if matches.get_flag("no-merge") {
        config.merge = false;
    }
    if matches.value_source("force") == Some(clap::parser::ValueSource::CommandLine) {
        config.force = matches.get_flag("force");
    }
    if let Some(val) = matches.get_one::<String>("note-style") {
        match normalize_note_style(val) {
            Ok(style) => config.note_style = style,
            Err(e) => return (resolved_path, Err(e)),
        }
    }
    if let Some(files) = matches.get_many::<String>("files") {
        config.recipe_files = files.cloned().collect();
    }
    config.image_ext = normalize_ext(&config.image_ext);
    config.convert_images = normalize_ext(&config.convert_images);
    config.image_ext_map = config
        .image_ext_map
        .into_iter()
        .filter_map(|(k, v)| {
            let nk = normalize_ext(&k);
            let nv = normalize_ext(&v);
            (!nk.is_empty() && !nv.is_empty()).then_some((nk, nv))
        })
        .collect();

    if !config.convert_images.is_empty() && config.convert_images != "webp" {
        return (
            resolved_path,
            Err(format!(
                "Unsupported convert_images value '{}': currently only 'webp' is supported",
                config.convert_images
            )),
        );
    }
    if config.jobs == Some(0) {
        return (
            resolved_path,
            Err("Invalid jobs '0': expected a positive integer (>= 1)".to_string()),
        );
    }
    if !(1..=100).contains(&config.image_quality) {
        return (
            resolved_path,
            Err(format!(
                "Invalid image_quality '{}': expected an integer between 1 and 100",
                config.image_quality
            )),
        );
    }
    if let Some(level) = config.optimize_png_level
        && level > 6
    {
        return (
            resolved_path,
            Err(format!(
                "Invalid optimize_png_level '{}': expected an integer between 0 and 6",
                level
            )),
        );
    }

    (resolved_path, Ok(config))
}

fn normalize_ext(raw: &str) -> String {
    raw.trim().trim_start_matches('.').to_ascii_lowercase()
}

pub fn normalize_note_style(raw: &str) -> Result<String, String> {
    let norm = raw.trim().to_ascii_lowercase().replace('_', "-");
    match norm.as_str() {
        "section" | "admonition" | "inline-admonition" => Ok(norm),
        _ => Err(format!(
            "Invalid note_style '{}': expected one of section, admonition, inline-admonition",
            raw.trim()
        )),
    }
}

fn parse_ext_map(raw: &str) -> Result<std::collections::BTreeMap<String, String>, String> {
    let mut map = std::collections::BTreeMap::new();
    for entry in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let Some((src, dst)) = entry.split_once('=') else {
            return Err(format!(
                "Invalid image_ext_map entry '{entry}': expected 'src=dst' (e.g. jpg=webp)"
            ));
        };
        let src_norm = normalize_ext(src);
        let dst_norm = normalize_ext(dst);
        if src_norm.is_empty() || dst_norm.is_empty() {
            return Err(format!(
                "Invalid image_ext_map entry '{entry}': expected 'src=dst' (e.g. jpg=webp)"
            ));
        }
        map.insert(src_norm, dst_norm);
    }
    Ok(map)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    #[test]
    fn test_load_config_with_yaml_file_and_precedence() {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("cook_docs_cfg_{}_{}", std::process::id(), id));
        fs::create_dir_all(&dir).unwrap();
        let cfg_file = dir.join(".cookdocs.yaml");
        fs::write(
            &cfg_file,
            "\
dryRun: true
jsonify: true
ignoreFile: .myignore
recipeSearchRoot: recipes
logLevel: debug
templateFiles:
  - custom.gotmpl
wordWrap: 90
outputDir: build
",
        )
        .unwrap();

        let empty_env = |_: &str| None;
        let cfg =
            load_config_with(&["cook-docs"], std::slice::from_ref(&cfg_file), empty_env).unwrap();
        assert!(cfg.dry_run);
        assert!(cfg.jsonify);
        assert_eq!(cfg.ignore_file, ".myignore");
        assert_eq!(cfg.recipe_search_root, "recipes");
        assert_eq!(cfg.log_level, "debug");
        assert_eq!(cfg.template_files, vec!["custom.gotmpl"]);
        assert_eq!(cfg.word_wrap, 90);
        assert_eq!(cfg.output_dir, "build");

        let mut env_map = HashMap::new();
        env_map.insert("COOK_DOCS_DRY_RUN", "false");
        env_map.insert("COOK_DOCS_JSONIFY", "true");
        env_map.insert("COOK_DOCS_IGNORE_FILE", ".envignore");
        env_map.insert("COOK_DOCS_RECIPE_SEARCH_ROOT", "env_root");
        env_map.insert("COOK_DOCS_LOG_LEVEL", "warn");
        env_map.insert("COOK_DOCS_TEMPLATE_FILES", "a.gotmpl, b.gotmpl");
        env_map.insert("COOK_DOCS_WORD_WRAP", "72");
        env_map.insert("COOK_DOCS_OUTPUT_DIR", "env_out");

        let cfg2 = load_config_with(&["cook-docs"], &[cfg_file], |k| {
            env_map.get(k).map(|s| s.to_string())
        })
        .unwrap();
        assert!(!cfg2.dry_run);
        assert!(cfg2.jsonify);
        assert_eq!(cfg2.ignore_file, ".envignore");
        assert_eq!(cfg2.recipe_search_root, "env_root");
        assert_eq!(cfg2.log_level, "warn");
        assert_eq!(cfg2.template_files, vec!["a.gotmpl", "b.gotmpl"]);
        assert_eq!(cfg2.word_wrap, 72);
        assert_eq!(cfg2.output_dir, "env_out");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_load_config_with_invalid_cli_arg_returns_err() {
        let err = load_config_with(&["cook-docs", "--no-such-flag"], &[], |_| None).unwrap_err();
        assert!(err.contains("unexpected argument"));
    }

    #[test]
    fn test_load_action_completions_and_generate() {
        let shells = [
            ("bash", Shell::Bash),
            ("zsh", Shell::Zsh),
            ("fish", Shell::Fish),
            ("powershell", Shell::PowerShell),
            ("elvish", Shell::Elvish),
        ];
        for (name, expected) in shells {
            let action = load_action_with(&["cook-docs", "completions", name], &[], |_| None)
                .expect("valid shell");
            match action {
                CliAction::Completions(shell) => {
                    assert_eq!(shell, expected);
                    let mut buf = Vec::new();
                    generate_completions(shell, &mut buf);
                    let script = String::from_utf8(buf).unwrap();
                    assert!(script.contains("cook-docs"), "empty script for {name}");
                }
                CliAction::Run(_)
                | CliAction::Man
                | CliAction::Doctor { .. }
                | CliAction::Nav { .. }
                | CliAction::SelfUpdate { .. }
                | CliAction::Watch { .. } => {
                    panic!("expected Completions action for {name}")
                }
            }
        }

        assert!(load_action_with(&["cook-docs", "completions"], &[], |_| None).is_err());
        assert!(load_action_with(&["cook-docs", "completions", "tcsh"], &[], |_| None).is_err());
        assert!(load_config_with(&["cook-docs", "completions", "bash"], &[], |_| None).is_err());
    }

    #[test]
    fn test_load_action_man_and_generate() {
        let action = load_action_with(&["cook-docs", "man"], &[], |_| None).expect("valid man");
        assert!(matches!(action, CliAction::Man));
        let mut buf = Vec::new();
        generate_manpage(&mut buf).unwrap();
        let roff = String::from_utf8(buf).unwrap();
        assert!(roff.contains(".TH cook-docs 1"));
        assert!(roff.contains("OPTIONS"));
        assert!(load_config_with(&["cook-docs", "man"], &[], |_| None).is_err());
        assert!(load_action_with(&["cook-docs", "man", "extra"], &[], |_| None).is_err());
    }

    #[test]
    fn test_load_config_toml_and_json_files() {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("cook_docs_toml_json_{}_{}", std::process::id(), id));
        fs::create_dir_all(&dir).unwrap();

        let toml_file = dir.join(".cookdocs.toml");
        fs::write(
            &toml_file,
            "\
dry_run = true
jsonify = true
ignore_file = \".tomlignore\"
recipe_search_root = \"toml_root\"
log_level = \"debug\"
template_files = [\"t1.gotmpl\", \"t2.gotmpl\"]
word_wrap = 88
output_dir = \"toml_out\"
",
        )
        .unwrap();

        let cfg_toml = load_config_with(&["cook-docs"], &[toml_file], |_| None).unwrap();
        assert!(cfg_toml.dry_run);
        assert!(cfg_toml.jsonify);
        assert_eq!(cfg_toml.ignore_file, ".tomlignore");
        assert_eq!(cfg_toml.recipe_search_root, "toml_root");
        assert_eq!(cfg_toml.log_level, "debug");
        assert_eq!(cfg_toml.template_files, vec!["t1.gotmpl", "t2.gotmpl"]);
        assert_eq!(cfg_toml.word_wrap, 88);
        assert_eq!(cfg_toml.output_dir, "toml_out");

        let json_file = dir.join(".cookdocs.json");
        fs::write(
            &json_file,
            r#"{
  "dryRun": true,
  "ignore-file": ".jsonignore",
  "recipeSearchRoot": "json_root",
  "logLevel": "warn",
  "templateFiles": ["j.gotmpl"],
  "wordWrap": 64,
  "outputDir": "json_out"
}"#,
        )
        .unwrap();

        let cfg_json = load_config_with(&["cook-docs"], &[json_file], |_| None).unwrap();
        assert!(cfg_json.dry_run);
        assert!(!cfg_json.jsonify);
        assert_eq!(cfg_json.ignore_file, ".jsonignore");
        assert_eq!(cfg_json.recipe_search_root, "json_root");
        assert_eq!(cfg_json.log_level, "warn");
        assert_eq!(cfg_json.template_files, vec!["j.gotmpl"]);
        assert_eq!(cfg_json.word_wrap, 64);
        assert_eq!(cfg_json.output_dir, "json_out");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_explicit_config_flag_and_env_precedence() {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("cook_docs_explicit_{}_{}", std::process::id(), id));
        fs::create_dir_all(&dir).unwrap();

        let default_cfg = dir.join(".cookdocs.yaml");
        fs::write(&default_cfg, "logLevel: error\nwordWrap: 40\n").unwrap();

        let env_cfg = dir.join("env.toml");
        fs::write(&env_cfg, "log_level = \"warn\"\nword_wrap = 60\n").unwrap();

        let cli_cfg = dir.join("cli.json");
        fs::write(
            &cli_cfg,
            r#"{"logLevel": "debug", "wordWrap": 80, "dryRun": true}"#,
        )
        .unwrap();

        // 1. COOK_DOCS_CONFIG overrides default config_paths
        let env_path_str = env_cfg.to_string_lossy().to_string();
        let cfg_env = load_config_with(&["cook-docs"], std::slice::from_ref(&default_cfg), |k| {
            (k == "COOK_DOCS_CONFIG").then(|| env_path_str.clone())
        })
        .unwrap();
        assert_eq!(cfg_env.log_level, "warn");
        assert_eq!(cfg_env.word_wrap, 60);

        // 2. -C / --config overrides COOK_DOCS_CONFIG and default config_paths
        let cli_path_str = cli_cfg.to_string_lossy().to_string();
        let cfg_cli = load_config_with(&["cook-docs", "-C", &cli_path_str], &[default_cfg], |k| {
            (k == "COOK_DOCS_CONFIG").then(|| env_path_str.clone())
        })
        .unwrap();
        assert_eq!(cfg_cli.log_level, "debug");
        assert_eq!(cfg_cli.word_wrap, 80);
        assert!(cfg_cli.dry_run);

        // 3. Other CLI flags override values from --config file
        let cfg_cli_override = load_config_with(
            &["cook-docs", "--config", &cli_path_str, "-w", "100"],
            &[],
            |_| None,
        )
        .unwrap();
        assert_eq!(cfg_cli_override.word_wrap, 100);
        assert_eq!(cfg_cli_override.log_level, "debug");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_explicit_config_error_cases() {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("cook_docs_cfg_err_{}_{}", std::process::id(), id));
        fs::create_dir_all(&dir).unwrap();

        let missing = dir.join("missing.toml");
        let missing_str = missing.to_string_lossy().to_string();
        assert!(load_config_with(&["cook-docs", "-C", &missing_str], &[], |_| None).is_err());
        assert!(
            load_config_with(&["cook-docs"], &[], |k| {
                (k == "COOK_DOCS_CONFIG").then(|| missing_str.clone())
            })
            .is_err()
        );

        let dir_str = dir.to_string_lossy().to_string();
        assert!(load_config_with(&["cook-docs", "--config", &dir_str], &[], |_| None).is_err());

        let bad_ext = dir.join("config.txt");
        fs::write(&bad_ext, "dry_run = true").unwrap();
        let bad_ext_str = bad_ext.to_string_lossy().to_string();
        assert!(load_config_with(&["cook-docs", "-C", &bad_ext_str], &[], |_| None).is_err());

        let bad_toml = dir.join("bad.toml");
        fs::write(&bad_toml, "dry_run = [not valid").unwrap();
        let bad_toml_str = bad_toml.to_string_lossy().to_string();
        assert!(load_config_with(&["cook-docs", "-C", &bad_toml_str], &[], |_| None).is_err());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_example_config_file_validity() {
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let example_path = manifest_dir.join("assets/config.example.toml");
        assert!(
            example_path.is_file(),
            "assets/config.example.toml must exist"
        );

        // Commented-out example config must parse to all-None ConfigFile
        let raw_cfg = load_config_file(&example_path)
            .expect("assets/config.example.toml must parse cleanly as-is");
        assert_eq!(raw_cfg, ConfigFile::default());

        // Uncommenting all setting lines must parse into populated defaults
        let content = fs::read_to_string(&example_path).unwrap();
        let uncommented: String = content
            .lines()
            .map(|line| {
                let trimmed = line.trim_start();
                if let Some(rest) = trimmed.strip_prefix("# ")
                    && (rest.starts_with("dry_run =")
                        || rest.starts_with("jsonify =")
                        || rest.starts_with("json_array =")
                        || rest.starts_with("ignore_file =")
                        || rest.starts_with("recipe_search_root =")
                        || rest.starts_with("log_level =")
                        || rest.starts_with("template_files =")
                        || rest.starts_with("word_wrap =")
                        || rest.starts_with("output_dir =")
                        || rest.starts_with("assets_dir =")
                        || rest.starts_with("image_ext =")
                        || rest.starts_with("convert_images =")
                        || rest.starts_with("image_quality =")
                        || rest.starts_with("optimize_png =")
                        || rest.starts_with("emoji_file =")
                        || rest.starts_with("weights_file =")
                        || rest.starts_with("link_dirs =")
                        || rest.starts_with("link_in_steps =")
                        || rest.starts_with("required_metadata =")
                        || rest.starts_with("ignored_ingredients_file =")
                        || rest.starts_with("ignored_ingredients =")
                        || rest.starts_with("merge ="))
                {
                    return rest.to_string();
                }
                line.to_string()
            })
            .collect::<Vec<_>>()
            .join("\n");

        let parsed: ConfigFile = Figment::new()
            .merge(Toml::string(&uncommented))
            .extract()
            .expect("uncommented assets/config.example.toml must parse");
        assert_eq!(parsed.dry_run, Some(false));
        assert_eq!(parsed.jsonify, Some(false));
        assert_eq!(parsed.json_array, Some(false));
        assert_eq!(parsed.ignore_file.as_deref(), Some(".cookdocsignore"));
        assert_eq!(parsed.recipe_search_root.as_deref(), Some("."));
        assert_eq!(parsed.log_level.as_deref(), Some("info"));
        assert_eq!(
            parsed.template_files.as_deref(),
            Some(&["recipe.md.gotmpl".to_string()][..])
        );
        assert_eq!(parsed.word_wrap, Some(120));
        assert_eq!(parsed.output_dir.as_deref(), Some(""));
        assert_eq!(parsed.assets_dir.as_deref(), Some(""));
        assert_eq!(parsed.image_ext.as_deref(), Some(""));
        assert_eq!(parsed.convert_images.as_deref(), Some(""));
        assert_eq!(parsed.image_quality, Some(80));
        assert_eq!(parsed.optimize_png, Some(false));
        assert_eq!(parsed.emoji_file.as_deref(), Some(""));
        assert_eq!(parsed.weights_file.as_deref(), Some(""));
        assert_eq!(parsed.link_dirs.as_deref(), Some(&[][..]));
        assert_eq!(parsed.link_in_steps, Some(false));
        assert_eq!(parsed.required_metadata.as_deref(), Some(&[][..]));
        assert_eq!(parsed.ignored_ingredients_file.as_deref(), Some(""));
        assert_eq!(parsed.ignored_ingredients.as_deref(), Some(&[][..]));
        assert_eq!(parsed.merge, Some(false));
    }

    #[test]
    fn test_load_action_doctor_and_alias() {
        for cmd in ["doctor", "doc"] {
            let action = load_action_with(&["cook-docs", cmd], &[], |_| None).unwrap();
            match action {
                CliAction::Doctor {
                    json,
                    check_recipes,
                    strict,
                    only,
                    config_path,
                    config_result,
                    ..
                } => {
                    assert!(!json);
                    assert!(!check_recipes);
                    assert!(!strict);
                    assert!(only.is_empty());
                    assert!(config_path.is_none());
                    assert!(config_result.is_ok());
                }
                _ => panic!("expected Doctor action for {cmd}"),
            }
        }

        let action_json = load_action_with(
            &[
                "cook-docs",
                "doctor",
                "--json",
                "--check-recipes",
                "--required-metadata",
                "source,serves",
                "recipes/A.cook",
            ],
            &[],
            |_| None,
        )
        .unwrap();
        match action_json {
            CliAction::Doctor {
                json,
                check_recipes,
                config_result,
                ..
            } => {
                assert!(json);
                assert!(check_recipes);
                let cfg = config_result.unwrap();
                assert_eq!(cfg.required_metadata, vec!["source", "serves"]);
                assert_eq!(cfg.recipe_files, vec!["recipes/A.cook"]);
            }
            _ => panic!("expected Doctor action"),
        }
        assert!(load_config_with(&["cook-docs", "doctor"], &[], |_| None).is_err());
    }

    #[test]
    fn test_load_action_self_update_and_alias() {
        let default_action =
            load_action_with(&["cook-docs", "self-update"], &[], |_| None).unwrap();
        assert!(matches!(
            default_action,
            CliAction::SelfUpdate {
                check: false,
                yes: false,
                version: None
            }
        ));

        let flags_action = load_action_with(
            &[
                "cook-docs",
                "self-update",
                "--check",
                "-y",
                "--version",
                "0.9.1",
            ],
            &[],
            |_| None,
        )
        .unwrap();
        assert!(matches!(
            flags_action,
            CliAction::SelfUpdate {
                check: true,
                yes: true,
                version: Some(ref v)
            } if v == "0.9.1"
        ));

        let alias_action =
            load_action_with(&["cook-docs", "update", "--yes"], &[], |_| None).unwrap();
        assert!(matches!(
            alias_action,
            CliAction::SelfUpdate {
                check: false,
                yes: true,
                version: None
            }
        ));

        assert!(load_config_with(&["cook-docs", "self-update"], &[], |_| None).is_err());
    }

    #[test]
    fn test_cli_version_uses_project_version() {
        assert_eq!(build_cli().get_version(), Some(env!("PROJECT_VERSION")));
    }

    #[test]
    fn test_load_action_watch_flag_and_subcommand() {
        // 1. --watch flag on root command
        let flag_action = load_action_with(&["cook-docs", "--watch"], &[], |_| None).unwrap();
        match flag_action {
            CliAction::Watch {
                config,
                debounce_ms,
                ..
            } => {
                assert_eq!(debounce_ms, crate::watch::DEFAULT_DEBOUNCE_MS);
                assert!(!config.dry_run);
            }
            other => panic!("expected Watch action for --watch, got {other:?}"),
        }

        // 2. watch subcommand with --debounce and shared options
        let sub_action = load_action_with(
            &[
                "cook-docs",
                "watch",
                "--debounce",
                "150",
                "--dry-run",
                "-c",
                "recipes",
            ],
            &[],
            |_| None,
        )
        .unwrap();
        match sub_action {
            CliAction::Watch {
                config,
                debounce_ms,
                ..
            } => {
                assert_eq!(debounce_ms, 150);
                assert!(config.dry_run);
                assert_eq!(config.recipe_search_root, "recipes");
            }
            other => panic!("expected Watch action for watch subcommand, got {other:?}"),
        }

        // 3. --watch with --debounce on root command
        let root_debounce =
            load_action_with(&["cook-docs", "--watch", "--debounce", "500"], &[], |_| {
                None
            })
            .unwrap();
        assert!(matches!(
            root_debounce,
            CliAction::Watch {
                debounce_ms: 500,
                ..
            }
        ));

        // 4. Invalid --debounce rejected
        assert!(
            load_action_with(&["cook-docs", "watch", "--debounce", "abc"], &[], |_| None).is_err()
        );

        // 5. watch subcommand rejected by load_config_with
        assert!(load_config_with(&["cook-docs", "watch"], &[], |_| None).is_err());
    }

    #[test]
    fn test_load_config_rejects_subcommands_and_manpage_write_error() {
        assert!(load_config(&["cook-docs", "man"]).is_err());
        assert!(load_config(&["cook-docs", "watch"]).is_err());

        struct FailingWriter;
        impl Write for FailingWriter {
            fn write(&mut self, _buf: &[u8]) -> std::io::Result<usize> {
                Err(std::io::Error::other("disk full"))
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }

        let err = generate_manpage(&mut FailingWriter).unwrap_err();
        assert!(err.contains("Failed rendering man page"));
    }

    #[test]
    fn test_positional_files_assets_dir_and_image_ext_precedence() {
        let mut env = HashMap::new();
        env.insert("COOK_DOCS_ASSETS_DIR".to_string(), "env_assets".to_string());
        env.insert("COOK_DOCS_IMAGE_EXT".to_string(), ".WEBP".to_string());

        let cfg_env = load_config_with(&["cook-docs"], &[], |k| env.get(k).cloned()).unwrap();
        assert_eq!(cfg_env.assets_dir, "env_assets");
        assert_eq!(cfg_env.image_ext, "webp");
        assert!(cfg_env.recipe_files.is_empty());

        let cfg_cli = load_config_with(
            &[
                "cook-docs",
                "-c",
                "cook",
                "-o",
                "docs",
                "--assets-dir",
                "docs/assets/images",
                "--image-ext",
                ".PNG",
                "cook/breads/Bagels.cook",
                "cook/soups/Chili.cook",
            ],
            &[],
            |k| env.get(k).cloned(),
        )
        .unwrap();
        assert_eq!(cfg_cli.assets_dir, "docs/assets/images");
        assert_eq!(cfg_cli.image_ext, "png");
        assert_eq!(
            cfg_cli.recipe_files,
            vec!["cook/breads/Bagels.cook", "cook/soups/Chili.cook"]
        );

        // Subcommands still take precedence over positional files
        assert!(matches!(
            load_action_with(&["cook-docs", "doctor"], &[], |_| None).unwrap(),
            CliAction::Doctor { .. }
        ));
        assert!(matches!(
            load_action_with(&["cook-docs", "watch"], &[], |_| None).unwrap(),
            CliAction::Watch { .. }
        ));
    }

    #[test]
    fn test_batch_c_config_env_and_cli_precedence() {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("cook_docs_batch_c_{}_{}", std::process::id(), id));
        fs::create_dir_all(&dir).unwrap();
        let cfg_file = dir.join(".cookdocs.yaml");
        fs::write(
            &cfg_file,
            "\
emojiFile: file_emoji.yaml
weightsFile: file_weights.yaml
linkDirs:
  - sauces
  - ingredients
requiredMetadata:
  - source
emoji:
  ingredients:
    - herb:
        - cilantro
",
        )
        .unwrap();

        let from_file =
            load_config_with(&["cook-docs"], std::slice::from_ref(&cfg_file), |_| None).unwrap();
        assert_eq!(from_file.emoji_file, "file_emoji.yaml");
        assert_eq!(from_file.weights_file, "file_weights.yaml");
        assert_eq!(from_file.link_dirs, vec!["sauces", "ingredients"]);
        assert_eq!(from_file.required_metadata, vec!["source"]);
        assert!(from_file.emoji.is_some());

        let mut env = HashMap::new();
        env.insert("COOK_DOCS_EMOJI_FILE", "env_emoji.yaml");
        env.insert("COOK_DOCS_WEIGHTS_FILE", "env_weights.yaml");
        env.insert("COOK_DOCS_LINK_DIRS", "breads, sauces");
        env.insert("COOK_DOCS_REQUIRED_METADATA", "source, serves");
        let from_env = load_config_with(&["cook-docs"], std::slice::from_ref(&cfg_file), |k| {
            env.get(k).map(|s| s.to_string())
        })
        .unwrap();
        assert_eq!(from_env.emoji_file, "env_emoji.yaml");
        assert_eq!(from_env.weights_file, "env_weights.yaml");
        assert_eq!(from_env.link_dirs, vec!["breads", "sauces"]);
        assert_eq!(from_env.required_metadata, vec!["source", "serves"]);

        let from_cli = load_config_with(
            &[
                "cook-docs",
                "--emoji-file",
                "cli_emoji.toml",
                "--weights-file",
                "cli_weights.toml",
                "--link-dirs",
                "condiments",
                "--required-metadata",
                "title",
            ],
            &[cfg_file],
            |k| env.get(k).map(|s| s.to_string()),
        )
        .unwrap();
        assert_eq!(from_cli.emoji_file, "cli_emoji.toml");
        assert_eq!(from_cli.weights_file, "cli_weights.toml");
        assert_eq!(from_cli.link_dirs, vec!["condiments"]);
        assert_eq!(from_cli.required_metadata, vec!["title"]);

        // Merge & force precedence across config file, env, and CLI
        let merge_cfg = dir.join(".cookdocs.toml");
        fs::write(&merge_cfg, "merge = true\n").unwrap();
        let cfg_m =
            load_config_with(&["cook-docs"], std::slice::from_ref(&merge_cfg), |_| None).unwrap();
        assert!(cfg_m.merge);
        assert!(!cfg_m.force);

        let cfg_f = load_config_with(
            &["cook-docs", "--force"],
            std::slice::from_ref(&merge_cfg),
            |_| None,
        )
        .unwrap();
        assert!(cfg_f.merge);
        assert!(cfg_f.force);

        let cfg_env_mf = load_config_with(&["cook-docs"], &[], |k| match k {
            "COOK_DOCS_MERGE" => Some("true".to_string()),
            "COOK_DOCS_FORCE" => Some("true".to_string()),
            _ => None,
        })
        .unwrap();
        assert!(cfg_env_mf.merge);
        assert!(cfg_env_mf.force);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_category_tags_config_formats() {
        let dir = std::env::temp_dir().join(format!(
            "cook_docs_cat_tags_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();

        let toml_cfg = dir.join(".cookdocs.toml");
        fs::write(
            &toml_cfg,
            "\
[category_tags]
beverages = \"beverage\"
breads = [\"bread\"]
\"desserts/cake\" = [\"dessert\", \"cake\"]
",
        )
        .unwrap();
        let cfg_t =
            load_config_with(&["cook-docs"], std::slice::from_ref(&toml_cfg), |_| None).unwrap();
        assert_eq!(
            cfg_t.category_tags.get("beverages"),
            Some(&vec!["beverage".to_string()])
        );
        assert_eq!(
            cfg_t.category_tags.get("desserts/cake"),
            Some(&vec!["dessert".to_string(), "cake".to_string()])
        );

        let yaml_cfg = dir.join(".cookdocs.yaml");
        fs::write(
            &yaml_cfg,
            "\
categoryTags:
  cookies-and-bars:
    - cookie
    - bar
",
        )
        .unwrap();
        let cfg_y =
            load_config_with(&["cook-docs"], std::slice::from_ref(&yaml_cfg), |_| None).unwrap();
        assert_eq!(
            cfg_y.category_tags.get("cookies-and-bars"),
            Some(&vec!["cookie".to_string(), "bar".to_string()])
        );

        let json_cfg = dir.join(".cookdocs.json");
        fs::write(
            &json_cfg,
            r#"{"category-tags": {"soups": ["soup", "comfort"]}}"#,
        )
        .unwrap();
        let cfg_j =
            load_config_with(&["cook-docs"], std::slice::from_ref(&json_cfg), |_| None).unwrap();
        assert_eq!(
            cfg_j.category_tags.get("soups"),
            Some(&vec!["soup".to_string(), "comfort".to_string()])
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_default_config_paths_uses_home_dir() {
        let with_home = default_config_paths(Some(Path::new("/home/alice")));
        assert_eq!(with_home.len(), 12);
        assert_eq!(with_home[0], PathBuf::from("./.cookdocs.toml"));
        assert_eq!(
            with_home[4],
            PathBuf::from("/home/alice/.config/.cookdocs.toml")
        );
        assert_eq!(
            with_home[7],
            PathBuf::from("/home/alice/.config/.cookdocs.json")
        );
        assert_eq!(with_home[8], PathBuf::from("/etc/cook-docs/.cookdocs.toml"));

        let win_home = default_config_paths(Some(Path::new(r"C:\Users\alice")));
        assert_eq!(
            win_home[4],
            Path::new(r"C:\Users\alice")
                .join(".config")
                .join(".cookdocs.toml")
        );

        let without_home = default_config_paths(None);
        assert_eq!(without_home.len(), 8);
        assert_eq!(without_home[0], PathBuf::from("./.cookdocs.toml"));
        assert_eq!(
            without_home[4],
            PathBuf::from("/etc/cook-docs/.cookdocs.toml")
        );

        let empty_home = default_config_paths(Some(Path::new("")));
        assert_eq!(empty_home, without_home);
    }

    #[test]
    fn test_local_config_precedence_over_home_config() {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("cook_docs_cfg_prec_{}_{}", std::process::id(), id));
        let local_cfg = dir.join("local.toml");
        let home_cfg = dir.join("home.toml");
        fs::create_dir_all(&dir).unwrap();
        fs::write(&local_cfg, "word_wrap = 77\n").unwrap();
        fs::write(&home_cfg, "word_wrap = 42\n").unwrap();

        let cfg = load_config_with(&["cook-docs"], &[local_cfg, home_cfg], |_| None).unwrap();
        assert_eq!(cfg.word_wrap, 77);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_invalid_word_wrap_and_bool_env_vars_fail_fast() {
        let err = load_config_with(&["cook-docs", "--word-wrap", "notanumber"], &[], |_| None)
            .unwrap_err();
        assert!(err.contains("word_wrap"), "got: {err}");

        let err = load_config_with(&["cook-docs", "--word-wrap=-5"], &[], |_| None).unwrap_err();
        assert!(err.contains("word_wrap"), "got: {err}");

        let err = load_config_with(&["cook-docs"], &[], |k| {
            (k == "COOK_DOCS_WORD_WRAP").then(|| "abc".to_string())
        })
        .unwrap_err();
        assert!(err.contains("COOK_DOCS_WORD_WRAP"), "got: {err}");

        for (var, val) in [
            ("COOK_DOCS_MERGE", "yes"),
            ("COOK_DOCS_JSONIFY", "notabool"),
            ("COOK_DOCS_DRY_RUN", "1"),
            ("COOK_DOCS_LINK_IN_STEPS", "nope"),
            ("COOK_DOCS_FORCE", "invalid"),
            ("COOK_DOCS_OPTIMIZE_PNG", "maybe"),
        ] {
            let err =
                load_config_with(&["cook-docs"], &[], |k| (k == var).then(|| val.to_string()))
                    .unwrap_err();
            assert!(err.contains(var), "expected {var} in err: {err}");
        }

        let cfg = load_config_with(&["cook-docs"], &[], |k| match k {
            "COOK_DOCS_MERGE" => Some(" TRUE ".to_string()),
            "COOK_DOCS_DRY_RUN" => Some(" False ".to_string()),
            _ => None,
        })
        .unwrap();
        assert!(cfg.merge);
        assert!(!cfg.dry_run);
    }

    #[test]
    fn test_optimize_png_config_env_and_cli_precedence() {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("cook_docs_opt_png_{}_{}", std::process::id(), id));
        let cfg_file = dir.join(".cookdocs.toml");
        fs::create_dir_all(&dir).unwrap();
        fs::write(&cfg_file, "optimize_png = true\n").unwrap();

        let cfg =
            load_config_with(&["cook-docs"], std::slice::from_ref(&cfg_file), |_| None).unwrap();
        assert!(cfg.optimize_png);

        let cfg_env = load_config_with(&["cook-docs"], std::slice::from_ref(&cfg_file), |k| {
            (k == "COOK_DOCS_OPTIMIZE_PNG").then(|| "false".to_string())
        })
        .unwrap();
        assert!(!cfg_env.optimize_png);

        let cfg_cli = load_config_with(
            &["cook-docs", "--optimize-png"],
            std::slice::from_ref(&cfg_file),
            |k| (k == "COOK_DOCS_OPTIMIZE_PNG").then(|| "false".to_string()),
        )
        .unwrap();
        assert!(cfg_cli.optimize_png);

        // #120: --no-optimize-png, --no-prune-nav, optimize_png_level precedence & validation
        fs::write(
            &cfg_file,
            "optimize_png = true\noptimize_png_level = 3\nprune_nav = true\n",
        )
        .unwrap();
        let cfg_neg = load_config_with(
            &[
                "cook-docs",
                "--no-optimize-png",
                "--no-prune-nav",
                "--optimize-png-level",
                "5",
            ],
            std::slice::from_ref(&cfg_file),
            |k| match k {
                "COOK_DOCS_OPTIMIZE_PNG_LEVEL" => Some("4".to_string()),
                _ => None,
            },
        )
        .unwrap();
        assert!(!cfg_neg.optimize_png);
        assert!(!cfg_neg.prune_nav);
        assert_eq!(cfg_neg.optimize_png_level, Some(5));

        let cfg_env_lvl = load_config_with(&["cook-docs"], std::slice::from_ref(&cfg_file), |k| {
            (k == "COOK_DOCS_OPTIMIZE_PNG_LEVEL").then(|| "4".to_string())
        })
        .unwrap();
        assert_eq!(cfg_env_lvl.optimize_png_level, Some(4));

        assert!(
            load_config_with(
                &["cook-docs", "--optimize-png", "--no-optimize-png"],
                &[],
                |_| None
            )
            .is_err()
        );
        assert!(
            load_config_with(&["cook-docs", "--prune-nav", "--no-prune-nav"], &[], |_| {
                None
            })
            .is_err()
        );
        assert!(
            load_config_with(&["cook-docs", "--optimize-png-level", "7"], &[], |_| None).is_err()
        );
        assert!(
            load_config_with(&["cook-docs", "--optimize-png-level", "abc"], &[], |_| None).is_err()
        );
        assert!(
            load_config_with(&["cook-docs"], &[], |k| {
                (k == "COOK_DOCS_OPTIMIZE_PNG_LEVEL").then(|| "9".to_string())
            })
            .is_err()
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_wave4_negation_flags_jobs_json_array_and_metadata_aliases() {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("cook_docs_wave4_cfg_{}_{}", std::process::id(), id));
        let cfg_file = dir.join(".cookdocs.toml");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            &cfg_file,
            "\
dry_run = true
merge = true
link_in_steps = true
nav_file = \"zensical.toml\"
jobs = 4
json_array = false

[metadata_aliases]
serves = [\"yield\", \"portion\"]
chef = \"author\"
",
        )
        .unwrap();

        let cfg =
            load_config_with(&["cook-docs"], std::slice::from_ref(&cfg_file), |_| None).unwrap();
        assert!(cfg.dry_run);
        assert!(cfg.merge);
        assert!(cfg.link_in_steps);
        assert_eq!(cfg.nav_file, "zensical.toml");
        assert_eq!(cfg.jobs, Some(4));
        assert!(!cfg.json_array);
        assert_eq!(
            cfg.metadata_aliases.get("serves"),
            Some(&vec!["yield".to_string(), "portion".to_string()])
        );
        assert_eq!(
            cfg.metadata_aliases.get("chef"),
            Some(&vec!["author".to_string()])
        );

        let env_fn = |k: &str| match k {
            "COOK_DOCS_DRY_RUN" => Some("true".to_string()),
            "COOK_DOCS_MERGE" => Some("true".to_string()),
            "COOK_DOCS_LINK_IN_STEPS" => Some("true".to_string()),
            "COOK_DOCS_NAV_FILE" => Some("mkdocs.yml".to_string()),
            "COOK_DOCS_JOBS" => Some("3".to_string()),
            "COOK_DOCS_JSON_ARRAY" => Some("true".to_string()),
            _ => None,
        };
        let cfg_neg = load_config_with(
            &[
                "cook-docs",
                "--no-dry-run",
                "--no-merge",
                "--no-link-in-steps",
                "--no-nav-sync",
                "--jobs",
                "2",
            ],
            std::slice::from_ref(&cfg_file),
            env_fn,
        )
        .unwrap();
        assert!(!cfg_neg.dry_run);
        assert!(!cfg_neg.merge);
        assert!(!cfg_neg.link_in_steps);
        assert!(cfg_neg.nav_file.is_empty());
        assert_eq!(cfg_neg.jobs, Some(2));
        assert!(cfg_neg.json_array);

        assert!(load_config_with(&["cook-docs", "--merge", "--no-merge"], &[], |_| None).is_err());
        assert!(load_config_with(&["cook-docs", "--jobs", "0"], &[], |_| None).is_err());
        assert!(load_config_with(&["cook-docs", "--jobs", "abc"], &[], |_| None).is_err());
        assert!(
            load_config_with(&["cook-docs"], &[], |k| {
                (k == "COOK_DOCS_JOBS").then(|| "0".to_string())
            })
            .is_err()
        );
        assert!(
            load_config_with(&["cook-docs"], &[], |k| {
                (k == "COOK_DOCS_JSON_ARRAY").then(|| "nope".to_string())
            })
            .is_err()
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_doctor_only_strict_and_ignored_ingredients_config() {
        let action = load_action_with(
            &[
                "cook-docs",
                "doctor",
                "--strict",
                "--only",
                "syntax,images",
                "--only",
                "ignored",
                "--ignored-ingredients-file",
                "config/ignored_ingredients.yaml",
            ],
            &[],
            |_| None,
        )
        .unwrap();
        match action {
            CliAction::Doctor {
                json,
                check_recipes,
                strict,
                only,
                config_result,
                ..
            } => {
                assert!(!json);
                assert!(check_recipes);
                assert!(strict);
                assert_eq!(
                    only,
                    vec![
                        crate::doctor::RecipeCheckKind::Syntax,
                        crate::doctor::RecipeCheckKind::Images,
                        crate::doctor::RecipeCheckKind::Ignored,
                    ]
                );
                let cfg = config_result.unwrap();
                assert_eq!(
                    cfg.ignored_ingredients_file,
                    "config/ignored_ingredients.yaml"
                );
            }
            other => panic!("expected Doctor action, got {other:?}"),
        }

        // Invalid --only category fails with helpful error
        let err = load_action_with(&["cook-docs", "doctor", "--only", "bogus"], &[], |_| None)
            .unwrap_err();
        assert!(err.contains("bogus"), "err: {err}");
        assert!(err.contains("ignored"), "err: {err}");

        // Config file -> env -> CLI precedence for ignored_ingredients_file & ignored_ingredients
        let dir = std::env::temp_dir().join(format!("cook_docs_ign_cfg_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let cfg_file = dir.join(".cookdocs.toml");
        fs::write(
            &cfg_file,
            r#"
ignored_ingredients_file = "file_ignored.yaml"
ignored_ingredients = ["nonstick baking spray", "cooking spray"]
"#,
        )
        .unwrap();

        let from_file =
            load_config_with(&["cook-docs"], std::slice::from_ref(&cfg_file), |_| None).unwrap();
        assert_eq!(from_file.ignored_ingredients_file, "file_ignored.yaml");
        assert_eq!(
            from_file.ignored_ingredients,
            vec!["nonstick baking spray", "cooking spray"]
        );

        let from_env = load_config_with(
            &["cook-docs"],
            std::slice::from_ref(&cfg_file),
            |k| match k {
                "COOK_DOCS_IGNORED_INGREDIENTS_FILE" => Some("env_ignored.yaml".to_string()),
                "COOK_DOCS_IGNORED_INGREDIENTS" => Some("water, ice".to_string()),
                _ => None,
            },
        )
        .unwrap();
        assert_eq!(from_env.ignored_ingredients_file, "env_ignored.yaml");
        assert_eq!(from_env.ignored_ingredients, vec!["water", "ice"]);

        let from_cli = load_config_with(
            &[
                "cook-docs",
                "--ignored-ingredients-file",
                "cli_ignored.yaml",
            ],
            std::slice::from_ref(&cfg_file),
            |k| match k {
                "COOK_DOCS_IGNORED_INGREDIENTS_FILE" => Some("env_ignored.yaml".to_string()),
                _ => None,
            },
        )
        .unwrap();
        assert_eq!(from_cli.ignored_ingredients_file, "cli_ignored.yaml");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_link_in_steps_config_env_and_cli_precedence() {
        assert!(!Config::default().link_in_steps);

        let dir = std::env::temp_dir().join(format!("cook_docs_lis_cfg_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let toml_cfg = dir.join(".cookdocs.toml");
        fs::write(&toml_cfg, "link_in_steps = true\n").unwrap();
        let from_toml =
            load_config_with(&["cook-docs"], std::slice::from_ref(&toml_cfg), |_| None).unwrap();
        assert!(from_toml.link_in_steps);

        let yaml_cfg = dir.join(".cookdocs.yaml");
        fs::write(&yaml_cfg, "linkInSteps: true\n").unwrap();
        let from_yaml =
            load_config_with(&["cook-docs"], std::slice::from_ref(&yaml_cfg), |_| None).unwrap();
        assert!(from_yaml.link_in_steps);

        let json_cfg = dir.join(".cookdocs.json");
        fs::write(&json_cfg, r#"{"link-in-steps": true}"#).unwrap();
        let from_json =
            load_config_with(&["cook-docs"], std::slice::from_ref(&json_cfg), |_| None).unwrap();
        assert!(from_json.link_in_steps);

        // Env overrides config file
        let from_env = load_config_with(
            &["cook-docs"],
            std::slice::from_ref(&toml_cfg),
            |k| match k {
                "COOK_DOCS_LINK_IN_STEPS" => Some("false".to_string()),
                _ => None,
            },
        )
        .unwrap();
        assert!(!from_env.link_in_steps);

        // CLI overrides env
        let from_cli = load_config_with(
            &["cook-docs", "--link-in-steps"],
            std::slice::from_ref(&toml_cfg),
            |k| match k {
                "COOK_DOCS_LINK_IN_STEPS" => Some("false".to_string()),
                _ => None,
            },
        )
        .unwrap();
        assert!(from_cli.link_in_steps);

        // #123: [ingredient_aliases] parsing from TOML, YAML, and JSON (array + scalar + aliases)
        fs::write(
            &toml_cfg,
            "[ingredient_aliases]\n\"vegetarian terasi\" = [\"terasi\", \"shrimp paste\", \"belacan\"]\ncashew-crema = \"cashew cream\"\n",
        )
        .unwrap();
        let ia_toml =
            load_config_with(&["cook-docs"], std::slice::from_ref(&toml_cfg), |_| None).unwrap();
        assert_eq!(
            ia_toml.ingredient_aliases.get("vegetarian terasi"),
            Some(&vec![
                "terasi".to_string(),
                "shrimp paste".to_string(),
                "belacan".to_string()
            ])
        );
        assert_eq!(
            ia_toml.ingredient_aliases.get("cashew-crema"),
            Some(&vec!["cashew cream".to_string()])
        );

        fs::write(
            &yaml_cfg,
            "ingredient-aliases:\n  sambal oelek:\n    - sambal ulek\n",
        )
        .unwrap();
        let ia_yaml =
            load_config_with(&["cook-docs"], std::slice::from_ref(&yaml_cfg), |_| None).unwrap();
        assert_eq!(
            ia_yaml.ingredient_aliases.get("sambal oelek"),
            Some(&vec!["sambal ulek".to_string()])
        );

        fs::write(
            &json_cfg,
            r#"{"ingredientAliases":{"cashew crema":["cashew cream"]}}"#,
        )
        .unwrap();
        let ia_json =
            load_config_with(&["cook-docs"], std::slice::from_ref(&json_cfg), |_| None).unwrap();
        assert_eq!(
            ia_json.ingredient_aliases.get("cashew crema"),
            Some(&vec!["cashew cream".to_string()])
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_image_ext_map_convert_images_and_quality_config() {
        let def = Config::default();
        assert!(def.image_ext_map.is_empty());
        assert!(def.convert_images.is_empty());
        assert_eq!(def.image_quality, 80);

        let dir = std::env::temp_dir().join(format!("cook_docs_img_cfg_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let toml_cfg = dir.join(".cookdocs.toml");
        fs::write(
            &toml_cfg,
            r#"
convert_images = "WEBP"
image_quality = 85

[image_ext_map]
".JPG" = ".WEBP"
jpeg = "webp"
"#,
        )
        .unwrap();
        let from_toml =
            load_config_with(&["cook-docs"], std::slice::from_ref(&toml_cfg), |_| None).unwrap();
        assert_eq!(from_toml.convert_images, "webp");
        assert_eq!(from_toml.image_quality, 85);
        assert_eq!(
            from_toml.image_ext_map.get("jpg").map(String::as_str),
            Some("webp")
        );
        assert_eq!(
            from_toml.image_ext_map.get("jpeg").map(String::as_str),
            Some("webp")
        );

        let yaml_cfg = dir.join(".cookdocs.yaml");
        fs::write(
            &yaml_cfg,
            "convertImages: webp\nimageQuality: 70\nimageExtMap:\n  jpg: webp\n",
        )
        .unwrap();
        let from_yaml =
            load_config_with(&["cook-docs"], std::slice::from_ref(&yaml_cfg), |_| None).unwrap();
        assert_eq!(from_yaml.convert_images, "webp");
        assert_eq!(from_yaml.image_quality, 70);
        assert_eq!(
            from_yaml.image_ext_map.get("jpg").map(String::as_str),
            Some("webp")
        );

        let json_cfg = dir.join(".cookdocs.json");
        fs::write(
            &json_cfg,
            r#"{"convert-images": "webp", "image-quality": 92, "image-ext-map": {"jpeg": "webp"}}"#,
        )
        .unwrap();
        let from_json =
            load_config_with(&["cook-docs"], std::slice::from_ref(&json_cfg), |_| None).unwrap();
        assert_eq!(from_json.convert_images, "webp");
        assert_eq!(from_json.image_quality, 92);
        assert_eq!(
            from_json.image_ext_map.get("jpeg").map(String::as_str),
            Some("webp")
        );

        // Env overrides config file
        let from_env = load_config_with(
            &["cook-docs"],
            std::slice::from_ref(&toml_cfg),
            |k| match k {
                "COOK_DOCS_IMAGE_EXT_MAP" => Some("png=webp".to_string()),
                "COOK_DOCS_CONVERT_IMAGES" => Some("".to_string()),
                "COOK_DOCS_IMAGE_QUALITY" => Some("65".to_string()),
                _ => None,
            },
        )
        .unwrap();
        assert_eq!(from_env.convert_images, "");
        assert_eq!(from_env.image_quality, 65);
        assert_eq!(from_env.image_ext_map.len(), 1);
        assert_eq!(
            from_env.image_ext_map.get("png").map(String::as_str),
            Some("webp")
        );

        // CLI overrides env
        let from_cli = load_config_with(
            &[
                "cook-docs",
                "--image-ext-map",
                "jpg=webp,jpeg=webp",
                "--convert-images",
                "webp",
                "--image-quality",
                "90",
            ],
            std::slice::from_ref(&toml_cfg),
            |k| match k {
                "COOK_DOCS_IMAGE_QUALITY" => Some("65".to_string()),
                _ => None,
            },
        )
        .unwrap();
        assert_eq!(from_cli.convert_images, "webp");
        assert_eq!(from_cli.image_quality, 90);
        assert_eq!(
            from_cli.image_ext_map.get("jpg").map(String::as_str),
            Some("webp")
        );

        // Validation errors
        assert!(
            load_config_with(&["cook-docs", "--convert-images", "avif"], &[], |_| None).is_err()
        );
        assert!(load_config_with(&["cook-docs", "--image-quality", "0"], &[], |_| None).is_err());
        assert!(load_config_with(&["cook-docs", "--image-quality", "101"], &[], |_| None).is_err());
        assert!(
            load_config_with(&["cook-docs", "--image-ext-map", "malformed"], &[], |_| {
                None
            })
            .is_err()
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_nav_file_config_env_cli_and_watch_precedence() {
        let dir = std::env::temp_dir().join(format!(
            "cook_docs_nav_file_cfg_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();

        let toml_cfg = dir.join(".cookdocs.toml");
        fs::write(&toml_cfg, "nav_file = \"zensical.toml\"\n").unwrap();
        let from_toml =
            load_config_with(&["cook-docs"], std::slice::from_ref(&toml_cfg), |_| None).unwrap();
        assert_eq!(from_toml.nav_file, "zensical.toml");

        let yaml_cfg = dir.join(".cookdocs.yaml");
        fs::write(&yaml_cfg, "navFile: mkdocs.yml\n").unwrap();
        let from_yaml =
            load_config_with(&["cook-docs"], std::slice::from_ref(&yaml_cfg), |_| None).unwrap();
        assert_eq!(from_yaml.nav_file, "mkdocs.yml");

        let json_cfg = dir.join(".cookdocs.json");
        fs::write(&json_cfg, r#"{"nav-file": "docs/mkdocs.yaml"}"#).unwrap();
        let from_json =
            load_config_with(&["cook-docs"], std::slice::from_ref(&json_cfg), |_| None).unwrap();
        assert_eq!(from_json.nav_file, "docs/mkdocs.yaml");

        let from_env = load_config_with(
            &["cook-docs"],
            std::slice::from_ref(&toml_cfg),
            |k| match k {
                "COOK_DOCS_NAV_FILE" => Some("env-mkdocs.yml".to_string()),
                _ => None,
            },
        )
        .unwrap();
        assert_eq!(from_env.nav_file, "env-mkdocs.yml");

        let from_cli = load_config_with(
            &["cook-docs", "--nav-file", "cli-zensical.toml"],
            std::slice::from_ref(&toml_cfg),
            |k| match k {
                "COOK_DOCS_NAV_FILE" => Some("env-mkdocs.yml".to_string()),
                _ => None,
            },
        )
        .unwrap();
        assert_eq!(from_cli.nav_file, "cli-zensical.toml");

        let watch_action = load_action_with(
            &["cook-docs", "watch", "--nav-file", "zensical.toml"],
            &[],
            |_| None,
        )
        .unwrap();
        match watch_action {
            CliAction::Watch { config, .. } => assert_eq!(config.nav_file, "zensical.toml"),
            other => panic!("Expected Watch action, got {:?}", other),
        }

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_wave5_prune_nav_and_doctor_filter_flags() {
        let cfg = load_config_with(&["cook-docs", "--prune-nav"], &[], |_| None).unwrap();
        assert!(cfg.prune_nav);

        let cfg_env = load_config_with(&["cook-docs"], &[], |k| {
            (k == "COOK_DOCS_PRUNE_NAV").then(|| "true".to_string())
        })
        .unwrap();
        assert!(cfg_env.prune_nav);

        assert!(
            load_config_with(&["cook-docs"], &[], |k| {
                (k == "COOK_DOCS_PRUNE_NAV").then(|| "nope".to_string())
            })
            .is_err()
        );

        let action = load_action_with(
            &[
                "cook-docs",
                "doctor",
                "--only",
                "nav,syntax",
                "--ignore-warnings",
                "--ignore-rule",
                "deprecated_metadata_syntax,recipe_images",
                "--strict-only",
                "emojis,nav",
            ],
            &[],
            |_| None,
        )
        .unwrap();
        match action {
            CliAction::Doctor {
                only,
                ignore_warnings,
                ignore_rules,
                strict_only,
                ..
            } => {
                assert_eq!(
                    only,
                    vec![
                        crate::doctor::RecipeCheckKind::Nav,
                        crate::doctor::RecipeCheckKind::Syntax
                    ]
                );
                assert!(ignore_warnings);
                assert_eq!(
                    ignore_rules,
                    vec!["deprecated_metadata_syntax", "recipe_images"]
                );
                assert_eq!(strict_only, vec!["emojis", "nav"]);
            }
            other => panic!("expected Doctor action, got {other:?}"),
        }

        // #119: standalone nav subcommands + #121: --include-unbacked-docs
        let doc_unbacked = load_action_with(
            &[
                "cook-docs",
                "doctor",
                "--only",
                "nav",
                "--include-unbacked-docs",
                "--strict-only",
                "nav_duplicate,nav_broken",
            ],
            &[],
            |_| None,
        )
        .unwrap();
        match doc_unbacked {
            CliAction::Doctor {
                include_unbacked_docs,
                strict_only,
                ..
            } => {
                assert!(include_unbacked_docs);
                assert_eq!(strict_only, vec!["nav_duplicate", "nav_broken"]);
            }
            other => panic!("expected Doctor action, got {other:?}"),
        }

        for (argv, expected_action, expected_json, expected_dry_run) in [
            (
                vec![
                    "cook-docs",
                    "--nav-file",
                    "zensical.toml",
                    "nav",
                    "audit",
                    "--strict",
                    "--include-unbacked-docs",
                    "--json",
                ],
                NavSubcommand::Audit {
                    strict: true,
                    include_unbacked_docs: true,
                    ignore_rules: Vec::new(),
                    strict_only: Vec::new(),
                    ignore_unbacked: Vec::new(),
                },
                true,
                false,
            ),
            (
                vec![
                    "cook-docs",
                    "--nav-file",
                    "zensical.toml",
                    "--dry-run",
                    "nav",
                    "prune",
                ],
                NavSubcommand::Prune {
                    include_index: false,
                },
                false,
                true,
            ),
            (
                vec![
                    "cook-docs",
                    "--nav-file",
                    "zensical.toml",
                    "nav",
                    "dedupe",
                    "--json",
                ],
                NavSubcommand::Dedupe,
                true,
                false,
            ),
            (
                vec![
                    "cook-docs",
                    "--nav-file",
                    "zensical.toml",
                    "nav",
                    "sync",
                    "--prune",
                ],
                NavSubcommand::Sync {
                    prune: true,
                    include_index: false,
                },
                false,
                false,
            ),
        ] {
            match load_action_with(&argv, &[], |_| None).unwrap() {
                CliAction::Nav {
                    action,
                    json,
                    config,
                } => {
                    assert_eq!(action, expected_action);
                    assert_eq!(json, expected_json);
                    assert_eq!(config.dry_run, expected_dry_run);
                    assert_eq!(config.nav_file, "zensical.toml");
                }
                other => panic!("expected Nav action for {argv:?}, got {other:?}"),
            }
        }
    }

    #[test]
    fn test_wave2_no_convert_images_nav_audit_flags_and_nav_ignore() {
        let dir = std::env::temp_dir().join(format!(
            "cook_docs_cfg_wave2_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let cfg_path = dir.join(".cookdocs.toml");
        fs::write(
            &cfg_path,
            "convert_images = \"webp\"\nnav_ignore = [\"notes/**\", \"*.draft.md\"]\n",
        )
        .unwrap();

        // --no-convert-images overrides TOML config
        let cfg_from_file = load_config_with(
            &[
                "cook-docs",
                "-C",
                &cfg_path.to_string_lossy(),
                "--no-convert-images",
            ],
            &[],
            |_| None,
        )
        .unwrap();
        assert!(cfg_from_file.convert_images.is_empty());
        assert_eq!(cfg_from_file.nav_ignore, vec!["notes/**", "*.draft.md"]);

        // --no-convert-images overrides COOK_DOCS_CONVERT_IMAGES env var
        let cfg_from_env =
            load_config_with(&["cook-docs", "--no-convert-images"], &[], |k| match k {
                "COOK_DOCS_CONVERT_IMAGES" => Some("webp".to_string()),
                "COOK_DOCS_NAV_IGNORE" => Some("notes/**,drafts/**".to_string()),
                _ => None,
            })
            .unwrap();
        assert!(cfg_from_env.convert_images.is_empty());
        assert_eq!(cfg_from_env.nav_ignore, vec!["notes/**", "drafts/**"]);

        // --no-convert-images conflicts with --convert-images
        assert!(
            load_config_with(
                &[
                    "cook-docs",
                    "--convert-images",
                    "webp",
                    "--no-convert-images"
                ],
                &[],
                |_| None,
            )
            .is_err()
        );

        // nav audit parses --ignore-rule, --strict-only, --ignore-unbacked
        match load_action_with(
            &[
                "cook-docs",
                "--nav-file",
                "zensical.toml",
                "nav",
                "audit",
                "--ignore-rule",
                "nav_missing,nav_unbacked",
                "--strict-only",
                "nav_duplicate",
                "--include-unbacked-docs",
                "--ignore-unbacked",
                "notes/**,*.draft.md",
            ],
            &[],
            |_| None,
        )
        .unwrap()
        {
            CliAction::Nav { action, .. } => assert_eq!(
                action,
                NavSubcommand::Audit {
                    strict: false,
                    include_unbacked_docs: true,
                    ignore_rules: vec!["nav_missing".to_string(), "nav_unbacked".to_string()],
                    strict_only: vec!["nav_duplicate".to_string()],
                    ignore_unbacked: vec!["notes/**".to_string(), "*.draft.md".to_string()],
                }
            ),
            other => panic!("expected Nav audit action, got {other:?}"),
        }

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_wave1_nav_docs_dir_and_include_index_flags() {
        let dir = std::env::temp_dir().join(format!(
            "cook_docs_wave1_nav_cfg_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let cfg_file = dir.join(".cookdocs.toml");
        fs::write(&cfg_file, "output_dir = \"from_cfg\"\n").unwrap();

        // --docs-dir overrides config file, env, and -o (placed before and after sub-subcommand)
        for argv in [
            vec![
                "cook-docs",
                "-C",
                cfg_file.to_str().unwrap(),
                "-o",
                "from_cli_o",
                "--nav-file",
                "zensical.toml",
                "nav",
                "--docs-dir",
                "from_docs_dir",
                "audit",
            ],
            vec![
                "cook-docs",
                "-C",
                cfg_file.to_str().unwrap(),
                "-o",
                "from_cli_o",
                "--nav-file",
                "zensical.toml",
                "nav",
                "prune",
                "--docs-dir",
                "from_docs_dir",
                "--include-index",
            ],
            vec![
                "cook-docs",
                "-C",
                cfg_file.to_str().unwrap(),
                "-o",
                "from_cli_o",
                "--nav-file",
                "zensical.toml",
                "nav",
                "dedupe",
                "--docs-dir",
                "from_docs_dir",
            ],
            vec![
                "cook-docs",
                "-C",
                cfg_file.to_str().unwrap(),
                "-o",
                "from_cli_o",
                "--nav-file",
                "zensical.toml",
                "nav",
                "sync",
                "--prune",
                "--include-index",
                "--docs-dir",
                "from_docs_dir",
            ],
        ] {
            match load_action_with(&argv, &[], |k| {
                (k == "COOK_DOCS_OUTPUT_DIR").then(|| "from_env".to_string())
            })
            .unwrap()
            {
                CliAction::Nav { action, config, .. } => {
                    assert_eq!(config.output_dir, "from_docs_dir", "{argv:?}");
                    match action {
                        NavSubcommand::Prune { include_index } => assert!(include_index),
                        NavSubcommand::Sync {
                            prune,
                            include_index,
                        } => {
                            assert!(prune);
                            assert!(include_index);
                        }
                        NavSubcommand::Audit { .. } | NavSubcommand::Dedupe => {}
                    }
                }
                other => panic!("expected Nav action for {argv:?}, got {other:?}"),
            }
        }

        // Empty --docs-dir returns error
        let err = load_action_with(
            &[
                "cook-docs",
                "--nav-file",
                "zensical.toml",
                "nav",
                "audit",
                "--docs-dir",
                "   ",
            ],
            &[],
            |_| None,
        )
        .unwrap_err();
        assert!(err.contains("--docs-dir"), "err: {err}");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_note_style_cli_env_config_and_validation() {
        let dir = std::env::temp_dir().join(format!("cook_docs_note_style_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let cfg_path = dir.join(".cookdocs.toml");
        fs::write(&cfg_path, "note_style = \"admonition\"\n").unwrap();

        // Default without config file
        let default_cfg = load_config_with(&["cook-docs"], &[], |_| None).unwrap();
        assert_eq!(default_cfg.note_style, "section");

        // Config file value
        let from_file =
            load_config_with(&["cook-docs"], std::slice::from_ref(&cfg_path), |_| None).unwrap();
        assert_eq!(from_file.note_style, "admonition");

        // Env overrides config file (case/underscore normalized)
        let from_env = load_config_with(&["cook-docs"], std::slice::from_ref(&cfg_path), |k| {
            (k == "COOK_DOCS_NOTE_STYLE").then(|| "inline_admonition".to_string())
        })
        .unwrap();
        assert_eq!(from_env.note_style, "inline-admonition");

        // CLI overrides env and config file
        let from_cli = load_config_with(
            &["cook-docs", "--note-style", "section"],
            std::slice::from_ref(&cfg_path),
            |k| (k == "COOK_DOCS_NOTE_STYLE").then(|| "inline-admonition".to_string()),
        )
        .unwrap();
        assert_eq!(from_cli.note_style, "section");

        // Invalid value returns Err across CLI, env, and config
        let err_cli =
            load_config_with(&["cook-docs", "--note-style", "bogus"], &[], |_| None).unwrap_err();
        assert!(err_cli.contains("note_style"), "err: {err_cli}");

        let err_env = load_config_with(&["cook-docs"], &[], |k| {
            (k == "COOK_DOCS_NOTE_STYLE").then(|| "bogus".to_string())
        })
        .unwrap_err();
        assert!(err_env.contains("note_style"), "err: {err_env}");

        let _ = fs::remove_dir_all(&dir);
    }
}
