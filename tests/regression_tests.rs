use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(prefix: &str) -> Self {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "cook_docs_reg_{}_{}_{}",
            prefix,
            std::process::id(),
            id
        ));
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

fn bin_if_runnable() -> Option<&'static str> {
    let bin = env!("CARGO_BIN_EXE_cook-docs");
    match Command::new(bin).arg("--version").output() {
        Ok(o) if o.status.success() => Some(bin),
        _ => None,
    }
}

fn run_cli(bin: &str, cwd: Option<&Path>, args: &[&str], envs: &[(&str, &str)]) -> Output {
    let mut cmd = Command::new(bin);
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    cmd.args(args);
    for (k, _) in envs {
        cmd.env_remove(k);
    }
    // Isolate from ambient COOK_DOCS_* environment variables
    for (k, _) in std::env::vars() {
        if k.starts_with("COOK_DOCS_") {
            cmd.env_remove(k);
        }
    }
    for (k, v) in envs {
        cmd.env(k, v);
    }
    cmd.output().unwrap()
}

#[test]
fn regression_cli_help_and_version_contract() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };

    for flag in ["-v", "--version"] {
        let out = run_cli(bin, None, &[flag], &[]);
        assert!(out.status.success(), "{flag} failed");
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert_eq!(
            stdout.trim(),
            format!("cook-docs {}", env!("PROJECT_VERSION"))
        );
    }

    let expected_usage = if cfg!(windows) {
        "Usage: cook-docs.exe [OPTIONS]"
    } else {
        "Usage: cook-docs [OPTIONS]"
    };

    for flag in ["-h", "--help"] {
        let out = run_cli(bin, None, &[flag], &[]);
        assert!(out.status.success(), "{flag} failed");
        let stdout = String::from_utf8_lossy(&out.stdout);
        for expected in [
            expected_usage,
            "-v, --version",
            "-C, --config <config>",
            "-d, --dry-run",
            "-j, --jsonify",
            "-i, --ignore-file <ignore-file>",
            "-c, --recipe-search-root <recipe-search-root>",
            "-l, --log-level <log-level>",
            "-t, --template-files <template-files>",
            "-w, --word-wrap <word-wrap>",
            "-o, --output-dir <output-dir>",
            "--assets-dir <assets-dir>",
            "--image-ext <image-ext>",
            "--watch",
            "--debounce <MS>",
            "-h, --help",
        ] {
            assert!(
                stdout.contains(expected),
                "help output missing {expected:?}:\n{stdout}"
            );
        }
    }

    let bad = run_cli(bin, None, &["--does-not-exist"], &[]);
    assert!(!bad.status.success());
}

#[test]
fn regression_testdata_golden_markdown_output() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };

    let out = run_cli(
        bin,
        None,
        &["--recipe-search-root", "testdata", "--dry-run"],
        &[],
    );
    assert!(out.status.success());

    let expected = "\
# My Test Recipe

![My Test Recipe](./assets/images/my-test-recipe.png){ loading=lazy }

| :fork_and_knife_with_plate: Serves | :timer_clock: Total Time |
|:----------------------------------:|:-----------------------:|
| 6 | 2.04 days |

## :salt: Ingredients

- 820 g tipo zero flour
- 533 ml water
- 24.6 g salt
- 1.6 g fresh yeast
- 3 cans chopped tomato
- 3 cloves garlic
- 3 tbsp dried oregano
- 18 leaves fresh basil
- 3 packs parma ham
- 3 packs mozzarella

## :cooking: Cookware

- fridge
- oven
- pizza stone
- pan
- spoon

## :pencil: Instructions

### Step 1

Make 6 pizza balls using tipo zero flour, water, salt and fresh yeast. Put in a fridge for 2 days.

### Step 2

Set oven to max temperature and heat pizza stone for about 40 minutes.

### Step 3

Make some tomato sauce with chopped tomato and garlic and dried oregano. Put on a pan and leave for 15 minutes
occasionally stirring.

### Step 4

Make pizzas putting some tomato sauce with spoon on top of flattened dough. Add fresh basil, parma ham and mozzarella.

### Step 5

Put in an oven for 4 minutes.

## :link: Source

- <https://www.somewebsite.com/pizza-balls>

";

    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(stdout, expected);
    assert!(!Path::new("testdata/my-test-recipe.md").exists());
}

#[test]
fn regression_jsonify_schema_and_no_disk_write() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };

    let dir = TempDir::new("jsonify");
    let recipe = dir.path().join("My Test Recipe.cook");
    fs::write(
        &recipe,
        fs::read_to_string("testdata/My Test Recipe.cook").unwrap(),
    )
    .unwrap();
    fs::write(dir.path().join("My Test Recipe.png"), b"png").unwrap();

    let out = run_cli(
        bin,
        Some(dir.path()),
        &["--jsonify", "--log-level", "info"],
        &[],
    );
    assert!(out.status.success());
    assert!(
        !dir.path().join("my-test-recipe.md").exists(),
        "--jsonify must not write markdown file"
    );

    let stdout = String::from_utf8_lossy(&out.stdout);
    let parsed: Value = serde_json::from_str(stdout.trim()).expect("valid JSON on stdout");

    assert_eq!(parsed["Info"]["RecipeName"], "My Test Recipe");
    assert_eq!(parsed["Info"]["ImageFileName"], "My Test Recipe.png");
    assert_eq!(parsed["Info"]["ImageSlug"], "my-test-recipe.png");
    assert_eq!(parsed["Metadata"]["servings"], "6");
    assert_eq!(
        parsed["Metadata"]["source"],
        "https://www.somewebsite.com/pizza-balls"
    );
    assert_eq!(parsed["Config"]["Jsonify"], true);
    assert_eq!(parsed["Config"]["DryRun"], false);
    assert_eq!(parsed["Config"]["WordWrap"], 120);
    assert_eq!(parsed["Config"]["IgnoreFile"], ".cookdocsignore");
    assert_eq!(parsed["Config"]["RecipeSearchRoot"], ".");
    assert_eq!(parsed["Config"]["LogLevel"], "info");
    assert_eq!(parsed["Config"]["TemplateFiles"][0], "recipe.md.gotmpl");
    assert_eq!(parsed["Config"]["OutputDir"], "");

    let steps = parsed["Steps"].as_array().unwrap();
    assert_eq!(steps.len(), 5);
    assert!(steps[0]["Directions"].is_string());
    assert!(steps[0]["Timers"].is_array());
    assert!(steps[0]["Cookware"].is_array());
    assert!(steps[0]["Comments"].is_array());
    let first_ing = &steps[0]["Ingredients"][0];
    assert_eq!(first_ing["Name"], "tipo zero flour");
    assert_eq!(first_ing["Amount"]["IsNumeric"], true);
    assert_eq!(first_ing["Amount"]["Quantity"], 820.0);
    assert_eq!(first_ing["Amount"]["QuantityRaw"], "820");
    assert_eq!(first_ing["Amount"]["Unit"], "g");
}

#[test]
fn regression_write_markdown_default_and_output_dir() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };

    let dir = TempDir::new("write_out");
    let sub = dir.path().join("desserts");
    fs::create_dir_all(&sub).unwrap();
    let cook = sub.join("Apple Pie.cook");
    fs::write(
        &cook,
        ">> serves: 8\nBake @apples{4} in #dish for ~{30%minutes}.",
    )
    .unwrap();

    // 1. Default output writes next to .cook file with kebab-case name
    let out1 = run_cli(bin, Some(dir.path()), &[], &[]);
    assert!(out1.status.success());
    let in_place_md = sub.join("apple-pie.md");
    assert!(in_place_md.exists(), "expected {}", in_place_md.display());
    let content1 = fs::read_to_string(&in_place_md).unwrap();
    assert!(content1.contains("# Apple Pie"));
    assert!(content1.contains("- 4 apples"));
    assert!(content1.contains("- dish"));
    assert!(content1.contains("| 8 | 30 minutes |"));
    fs::remove_file(&in_place_md).unwrap();

    // 2. --output-dir mirrors relative subdirectories without writing in source dir
    let out_root = dir.path().join("rendered/docs");
    let out2 = run_cli(
        bin,
        Some(dir.path()),
        &["-o", out_root.to_str().unwrap()],
        &[],
    );
    assert!(out2.status.success());
    let mirrored_md = out_root.join("desserts/apple-pie.md");
    assert!(mirrored_md.exists(), "expected {}", mirrored_md.display());
    assert!(!in_place_md.exists());
}

#[test]
fn regression_config_file_env_cli_precedence_and_aliases() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };

    let dir = TempDir::new("precedence");
    let recipes_dir = dir.path().join("recipes");
    fs::create_dir_all(&recipes_dir).unwrap();
    fs::write(
        recipes_dir.join("Toast.cook"),
        "Toast @bread{2%slices} until golden brown and crispy on both sides.",
    )
    .unwrap();

    fs::write(
        dir.path().join(".cookdocs.yaml"),
        "\
dryRun: true
recipe-search-root: recipes
word_wrap: 20
logLevel: warn
",
    )
    .unwrap();

    // 1. Config file alone: dryRun=true (prints to stdout, nothing written), wordWrap=20
    let out_cfg = run_cli(bin, Some(dir.path()), &[], &[]);
    assert!(out_cfg.status.success());
    let stdout_cfg = String::from_utf8_lossy(&out_cfg.stdout);
    assert!(stdout_cfg.contains("# Toast"));
    assert!(stdout_cfg.contains("Toast bread until\ngolden brown and"));
    assert!(!recipes_dir.join("toast.md").exists());

    // 2. Env overrides config file: COOK_DOCS_DRY_RUN=false writes file, COOK_DOCS_WORD_WRAP=120 unwraps
    let out_env = run_cli(
        bin,
        Some(dir.path()),
        &[],
        &[
            ("COOK_DOCS_DRY_RUN", "false"),
            ("COOK_DOCS_WORD_WRAP", "120"),
        ],
    );
    assert!(out_env.status.success());
    let written = fs::read_to_string(recipes_dir.join("toast.md")).unwrap();
    assert!(written.contains("Toast bread until golden brown and crispy on both sides."));
    fs::remove_file(recipes_dir.join("toast.md")).unwrap();

    // 3. CLI overrides env and config file
    let out_cli = run_cli(
        bin,
        Some(dir.path()),
        &["-d", "-w", "15"],
        &[
            ("COOK_DOCS_DRY_RUN", "false"),
            ("COOK_DOCS_WORD_WRAP", "120"),
        ],
    );
    assert!(out_cli.status.success());
    let stdout_cli = String::from_utf8_lossy(&out_cli.stdout);
    assert!(stdout_cli.contains("Toast bread\nuntil golden"));
    assert!(!recipes_dir.join("toast.md").exists());

    // 4. .cookdocs.yml works when .cookdocs.yaml is removed
    fs::remove_file(dir.path().join(".cookdocs.yaml")).unwrap();
    fs::write(
        dir.path().join(".cookdocs.yml"),
        "dryRun: true\nrecipeSearchRoot: recipes\n",
    )
    .unwrap();
    let out_yml = run_cli(bin, Some(dir.path()), &[], &[]);
    assert!(out_yml.status.success());
    assert!(String::from_utf8_lossy(&out_yml.stdout).contains("# Toast"));
}

#[test]
fn regression_ignore_file_excludes_recipes_and_directories() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };

    let dir = TempDir::new("ignore");
    // find_recipe_file_paths anchors ignore_file to git root when inside a git repo
    let git_init = Command::new("git")
        .args(["init", "-q"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert!(git_init.status.success());

    fs::create_dir_all(dir.path().join("kept")).unwrap();
    fs::create_dir_all(dir.path().join("ignored_dir")).unwrap();
    fs::write(dir.path().join("kept/Keep Me.cook"), "Boil @water{1%l}.").unwrap();
    fs::write(dir.path().join("kept/Skip Me.cook"), "Fry @egg{1}.").unwrap();
    fs::write(
        dir.path().join("ignored_dir/Hidden.cook"),
        "Steam @rice{1%cup}.",
    )
    .unwrap();
    fs::write(
        dir.path().join(".cookdocsignore"),
        "ignored_dir/\nSkip Me.cook\n",
    )
    .unwrap();

    let out = run_cli(bin, Some(dir.path()), &["--dry-run"], &[]);
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("# Keep Me"));
    assert!(!stdout.contains("# Skip Me"));
    assert!(!stdout.contains("# Hidden"));

    // Custom -i ignore file overrides .cookdocsignore
    fs::write(dir.path().join(".altignore"), "kept/Keep Me.cook\n").unwrap();
    let out_alt = run_cli(
        bin,
        Some(dir.path()),
        &["--dry-run", "-i", ".altignore"],
        &[],
    );
    assert!(out_alt.status.success());
    let stdout_alt = String::from_utf8_lossy(&out_alt.stdout);
    assert!(!stdout_alt.contains("# Keep Me"));
    assert!(stdout_alt.contains("# Skip Me"));
    assert!(stdout_alt.contains("# Hidden"));
}

#[test]
fn regression_template_composition_fallback_and_variants() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };

    let dir = TempDir::new("templates");
    fs::create_dir_all(dir.path().join("shared")).unwrap();
    fs::create_dir_all(dir.path().join("dishes")).unwrap();

    // Shared template overrides cook.headerSection, local template uses it
    fs::write(
        dir.path().join("shared/header.gotmpl"),
        r#"{{ define "cook.headerSection" }}# Recipe: {{ .Info.RecipeName }}{{ end }}"#,
    )
    .unwrap();
    fs::write(
        dir.path().join("dishes/recipe.md.gotmpl"),
        "{{ template \"cook.headerSection\" . }}\n\n{{ template \"cook.tableSection\" . }}\n\n{{ template \"cook.sourceSection\" . }}\n",
    )
    .unwrap();
    fs::write(
        dir.path().join("dishes/Plain Soup.cook"),
        ">> source: Grandma's Book\nSimmer @water{1%l} for ~{10%minutes}.",
    )
    .unwrap();
    // Both .png and .jpg exist -> .jpg takes priority
    fs::write(dir.path().join("dishes/Plain Soup.png"), b"png").unwrap();
    fs::write(dir.path().join("dishes/Plain Soup.jpg"), b"jpg").unwrap();

    let out = run_cli(
        bin,
        Some(dir.path()),
        &["-d", "-t", "./shared/header.gotmpl,recipe.md.gotmpl"],
        &[],
    );
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("# Recipe: Plain Soup"));
    // Without servings/serves metadata, only Total Time column renders
    assert!(
        stdout
            .contains("| :timer_clock: Total Time |\n|:-----------------------:|\n| 10 minutes |")
    );
    assert!(!stdout.contains("Serves"));
    // Non-URL source is not wrapped in <>
    assert!(stdout.contains("- Grandma's Book"));
    assert!(!stdout.contains("<Grandma's Book>"));

    // Missing template falls back to default template, which uses .jpg over .png
    let out_fallback = run_cli(
        bin,
        Some(dir.path()),
        &["-d", "-t", "nonexistent.gotmpl"],
        &[],
    );
    assert!(out_fallback.status.success());
    let stdout_fb = String::from_utf8_lossy(&out_fallback.stdout);
    assert!(stdout_fb.contains("# Plain Soup"));
    assert!(stdout_fb.contains("plain-soup.jpg"));
    assert!(!stdout_fb.contains("plain-soup.png"));
}

#[test]
fn regression_log_level_and_error_resilience() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };

    let out_warn = run_cli(
        bin,
        None,
        &[
            "--recipe-search-root",
            "testdata",
            "--dry-run",
            "--log-level",
            "warn",
        ],
        &[],
    );
    assert!(out_warn.status.success());
    assert!(String::from_utf8_lossy(&out_warn.stdout).contains("# My Test Recipe"));
    assert!(!String::from_utf8_lossy(&out_warn.stderr).contains("INFO"));

    let out_debug = run_cli(
        bin,
        None,
        &[
            "--recipe-search-root",
            "testdata",
            "--dry-run",
            "--log-level",
            "debug",
        ],
        &[],
    );
    assert!(out_debug.status.success());
    assert!(String::from_utf8_lossy(&out_debug.stdout).contains("# My Test Recipe"));
    assert!(String::from_utf8_lossy(&out_debug.stderr).contains("DEBUG"));

    let out_missing_root = run_cli(
        bin,
        None,
        &[
            "--recipe-search-root",
            "/nonexistent/cook-docs-root",
            "--dry-run",
        ],
        &[],
    );
    assert!(out_missing_root.status.success());
}

#[test]
fn regression_completions_subcommand_all_shells() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };

    let dir = TempDir::new("completions");
    fs::write(dir.path().join("Sample.cook"), "Boil @water{1%l}.").unwrap();

    for shell in ["bash", "zsh", "fish", "powershell", "elvish"] {
        let out = run_cli(bin, Some(dir.path()), &["completions", shell], &[]);
        assert!(
            out.status.success(),
            "completions {shell} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(
            stdout.contains("cook-docs") && stdout.contains("dry-run"),
            "unexpected completions output for {shell}:\n{stdout}"
        );
        assert!(
            !String::from_utf8_lossy(&out.stderr).contains("Found recipes"),
            "completions {shell} must not trigger recipe scanning"
        );
    }

    assert!(!dir.path().join("sample.md").exists());

    let missing = run_cli(bin, Some(dir.path()), &["completions"], &[]);
    assert!(!missing.status.success());

    let invalid = run_cli(bin, Some(dir.path()), &["completions", "tcsh"], &[]);
    assert!(!invalid.status.success());
}

#[test]
fn regression_man_subcommand() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };

    let dir = TempDir::new("man");
    fs::write(dir.path().join("Sample.cook"), "Boil @water{1%l}.").unwrap();

    let out = run_cli(bin, Some(dir.path()), &["man"], &[]);
    assert!(
        out.status.success(),
        "man failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains(".TH cook-docs 1") && stdout.contains("OPTIONS"),
        "unexpected man output:\n{stdout}"
    );
    assert!(
        !String::from_utf8_lossy(&out.stderr).contains("Found recipes"),
        "man must not trigger recipe scanning"
    );
    assert!(!dir.path().join("sample.md").exists());

    let extra = run_cli(bin, Some(dir.path()), &["man", "unexpected"], &[]);
    assert!(!extra.status.success());
}

#[test]
fn regression_config_flag_toml_json_and_env() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };

    let dir = TempDir::new("config_formats");
    let recipes_dir = dir.path().join("recipes");
    fs::create_dir_all(&recipes_dir).unwrap();
    fs::write(
        recipes_dir.join("Soup.cook"),
        "Simmer @water{1%l} until hot and steaming.",
    )
    .unwrap();

    let toml_cfg = dir.path().join("custom.toml");
    fs::write(
        &toml_cfg,
        "dry_run = true\nrecipe_search_root = \"recipes\"\nword_wrap = 20\n",
    )
    .unwrap();

    let out_toml = run_cli(
        bin,
        Some(dir.path()),
        &["-C", toml_cfg.to_str().unwrap()],
        &[],
    );
    assert!(out_toml.status.success());
    let stdout_toml = String::from_utf8_lossy(&out_toml.stdout);
    assert!(stdout_toml.contains("# Soup"));
    assert!(stdout_toml.contains("Simmer water until\nhot and steaming."));
    assert!(!recipes_dir.join("soup.md").exists());

    let json_cfg = dir.path().join("custom.json");
    fs::write(
        &json_cfg,
        r#"{"dryRun": true, "recipeSearchRoot": "recipes", "wordWrap": 120}"#,
    )
    .unwrap();

    let out_env_json = run_cli(
        bin,
        Some(dir.path()),
        &[],
        &[("COOK_DOCS_CONFIG", json_cfg.to_str().unwrap())],
    );
    assert!(out_env_json.status.success());
    let stdout_json = String::from_utf8_lossy(&out_env_json.stdout);
    assert!(stdout_json.contains("Simmer water until hot and steaming."));

    let missing_cfg = dir.path().join("missing.toml");
    let out_missing = run_cli(
        bin,
        Some(dir.path()),
        &["--config", missing_cfg.to_str().unwrap()],
        &[],
    );
    assert!(!out_missing.status.success());
}

#[test]
fn regression_doctor_subcommand_text_and_json() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };

    let dir = TempDir::new("doctor");
    let recipes_dir = dir.path().join("recipes");
    let out_dir = dir.path().join("out");
    fs::create_dir_all(&recipes_dir).unwrap();
    fs::create_dir_all(&out_dir).unwrap();
    fs::write(recipes_dir.join("Toast.cook"), "Toast @bread{2%slices}.").unwrap();
    fs::write(dir.path().join(".cookdocsignore"), "ignored/\n").unwrap();

    let cfg_path = dir.path().join("doctor.toml");
    fs::write(
        &cfg_path,
        format!(
            "recipe_search_root = {:?}\noutput_dir = {:?}\n",
            recipes_dir, out_dir
        ),
    )
    .unwrap();

    // 1. Healthy text report via `doctor`
    let out_ok = run_cli(
        bin,
        Some(dir.path()),
        &["doctor", "-C", cfg_path.to_str().unwrap()],
        &[],
    );
    assert!(
        out_ok.status.success(),
        "doctor failed: {}",
        String::from_utf8_lossy(&out_ok.stderr)
    );
    let stdout_ok = String::from_utf8_lossy(&out_ok.stdout);
    assert!(stdout_ok.contains("[OK]"));
    assert!(stdout_ok.contains("Doctor summary:"));
    assert!(stdout_ok.contains("0 error(s)."));

    // 2. Healthy JSON report via `doc` alias
    let out_json = run_cli(
        bin,
        Some(dir.path()),
        &["doc", "--json", "-C", cfg_path.to_str().unwrap()],
        &[],
    );
    assert!(out_json.status.success());
    let report: Value =
        serde_json::from_slice(&out_json.stdout).expect("doctor --json must output valid JSON");
    assert_eq!(report["healthy"], true);
    assert_eq!(report["errors"], 0);
    let checks = report["checks"].as_array().unwrap();
    assert!(checks.iter().any(|c| c["category"] == "config"));
    assert!(checks.iter().any(|c| c["category"] == "recipe_search_root"));
    assert!(checks.iter().any(|c| c["category"] == "ignore_file"));
    assert!(checks.iter().any(|c| c["category"] == "templates"));
    assert!(checks.iter().any(|c| c["category"] == "output_dir"));

    // 3. Unhealthy: broken template compilation & missing search root -> exit non-zero
    fs::write(recipes_dir.join("recipe.md.gotmpl"), "{{ .Unclosed").unwrap();
    let out_bad_tmpl = run_cli(
        bin,
        Some(dir.path()),
        &["doctor", "--json", "-C", cfg_path.to_str().unwrap()],
        &[],
    );
    assert!(!out_bad_tmpl.status.success());
    let bad_report: Value = serde_json::from_slice(&out_bad_tmpl.stdout).unwrap();
    assert_eq!(bad_report["healthy"], false);
    assert!(bad_report["errors"].as_u64().unwrap() >= 1);

    let out_missing_cfg = run_cli(
        bin,
        Some(dir.path()),
        &["doctor", "--json", "-C", "/nonexistent/cookdocs.toml"],
        &[],
    );
    assert!(!out_missing_cfg.status.success());
    let missing_report: Value = serde_json::from_slice(&out_missing_cfg.stdout).unwrap();
    assert_eq!(missing_report["healthy"], false);
    assert_eq!(missing_report["checks"][0]["category"], "config");
}

#[test]
fn regression_self_update_help_and_non_interactive_guard() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };

    for sub in ["self-update", "update"] {
        let out = run_cli(bin, None, &[sub, "--help"], &[]);
        assert!(out.status.success(), "{sub} --help failed");
        let stdout = String::from_utf8_lossy(&out.stdout);
        for expected in ["--check", "-y, --yes", "--version <VERSION>"] {
            assert!(
                stdout.contains(expected),
                "{sub} help missing {expected:?}:\n{stdout}"
            );
        }
    }

    let dir = TempDir::new("self_update_guard");
    fs::write(dir.path().join("Sample.cook"), "Boil @water{1%l}.").unwrap();
    let out = run_cli(bin, Some(dir.path()), &["self-update"], &[]);
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("--yes"),
        "expected non-interactive --yes error, got:\n{stderr}"
    );
    assert!(
        !dir.path().join("sample.md").exists(),
        "self-update must not trigger recipe rendering"
    );
}

#[test]
fn regression_watch_help_and_missing_root() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };

    let out = run_cli(bin, None, &["watch", "--help"], &[]);
    assert!(out.status.success(), "watch --help failed");
    let stdout = String::from_utf8_lossy(&out.stdout);
    for expected in ["--debounce <MS>", "--dry-run", "--recipe-search-root"] {
        assert!(
            stdout.contains(expected),
            "watch help missing {expected:?}:\n{stdout}"
        );
    }

    let missing = run_cli(
        bin,
        None,
        &["watch", "-c", "nonexistent_watch_dir_99999"],
        &[],
    );
    assert!(!missing.status.success());
    let stderr = String::from_utf8_lossy(&missing.stderr);
    assert!(
        stderr.contains("does not exist"),
        "expected missing search root error, got:\n{stderr}"
    );
}

#[test]
fn regression_jsonify_multi_recipe_stdout_array_and_empty() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };

    let dir = TempDir::new("jsonify_multi");
    fs::write(dir.path().join("Alpha.cook"), "Boil @water{1%l}.").unwrap();
    fs::write(dir.path().join("Beta.cook"), "Season with @salt{}.").unwrap();

    let out = run_cli(bin, Some(dir.path()), &["--jsonify"], &[]);
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    let parsed: Value = serde_json::from_str(stdout.trim()).expect("valid JSON array on stdout");
    let arr = parsed
        .as_array()
        .expect("expected JSON array for multiple recipes");
    assert_eq!(arr.len(), 2);
    assert_eq!(arr[0]["Info"]["RecipeName"], "Alpha");
    assert_eq!(arr[1]["Info"]["RecipeName"], "Beta");

    // Empty dir returns valid empty JSON array
    let empty_dir = TempDir::new("jsonify_empty");
    let out_empty = run_cli(bin, Some(empty_dir.path()), &["--jsonify"], &[]);
    assert!(out_empty.status.success());
    let empty_stdout = String::from_utf8_lossy(&out_empty.stdout);
    let empty_parsed: Value =
        serde_json::from_str(empty_stdout.trim()).expect("valid JSON array for 0 recipes");
    assert_eq!(empty_parsed.as_array().unwrap().len(), 0);
}

#[test]
fn regression_bare_ingredient_quantity_zero_renders_some() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };

    let dir = TempDir::new("bare_ing");
    fs::write(
        dir.path().join("Seasoning.cook"),
        "Season with @salt{} and @black pepper in a #bowl{}.",
    )
    .unwrap();

    let out_json = run_cli(bin, Some(dir.path()), &["--jsonify"], &[]);
    assert!(out_json.status.success());
    let parsed: Value =
        serde_json::from_str(String::from_utf8_lossy(&out_json.stdout).trim()).unwrap();
    let ings = parsed["Steps"][0]["Ingredients"].as_array().unwrap();
    assert_eq!(ings[0]["Name"], "salt");
    assert_eq!(ings[0]["Amount"]["IsNumeric"], false);
    assert_eq!(ings[0]["Amount"]["Quantity"], 0.0);
    assert_eq!(ings[1]["Name"], "black");
    assert_eq!(ings[1]["Amount"]["Quantity"], 0.0);
    assert_eq!(parsed["Steps"][0]["Cookware"][0]["Quantity"], 1.0);

    let out_md = run_cli(bin, Some(dir.path()), &["--dry-run"], &[]);
    assert!(out_md.status.success());
    let md = String::from_utf8_lossy(&out_md.stdout);
    assert!(
        md.contains("- salt\n"),
        "expected '- salt' without 'some ' prefix in:\n{md}"
    );
    assert!(
        !md.contains("- some salt"),
        "unexpected '- some salt' in:\n{md}"
    );
    assert!(!md.contains("- 1 salt"), "unexpected '- 1 salt' in:\n{md}");
    assert!(md.contains("- bowl"), "expected '- bowl' in:\n{md}");
}

#[test]
fn regression_positional_recipe_files_with_output_dir() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };

    let dir = TempDir::new("positional_files");
    fs::create_dir_all(dir.path().join("cook/breads")).unwrap();
    fs::create_dir_all(dir.path().join("cook/soups")).unwrap();
    fs::write(
        dir.path().join("cook/breads/My Bagels.cook"),
        "Bake @flour{500%g} for ~{20%minutes}.",
    )
    .unwrap();
    fs::write(
        dir.path().join("cook/soups/Chili.cook"),
        "Simmer @beans{2%cans} for ~{30%minutes}.",
    )
    .unwrap();

    // 1. Positional file relative to cwd with -c cook -o docs
    let out = run_cli(
        bin,
        Some(dir.path()),
        &["-c", "cook", "-o", "docs", "cook/breads/My Bagels.cook"],
        &[],
    );
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(dir.path().join("docs/breads/my-bagels.md").exists());
    assert!(!dir.path().join("docs/soups/chili.md").exists());
    assert!(!dir.path().join("cook/breads/my-bagels.md").exists());

    // 2. Positional file relative to search root (-c cook)
    let out_rel = run_cli(
        bin,
        Some(dir.path()),
        &["-c", "cook", "-o", "docs2", "soups/Chili.cook"],
        &[],
    );
    assert!(
        out_rel.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out_rel.stderr)
    );
    assert!(dir.path().join("docs2/soups/chili.md").exists());
    assert!(!dir.path().join("docs2/breads/my-bagels.md").exists());

    // 3. Nonexistent positional file fails cleanly
    let bad = run_cli(
        bin,
        Some(dir.path()),
        &["-c", "cook", "cook/breads/Nope.cook"],
        &[],
    );
    assert!(!bad.status.success());
}

#[test]
fn regression_webp_jpeg_image_slug_and_assets_dir() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };

    let dir = TempDir::new("image_assets");
    fs::create_dir_all(dir.path().join("cook/breads")).unwrap();
    fs::write(
        dir.path().join("cook/breads/Sourdough Loaf.cook"),
        "Bake @flour{500%g} for ~{35%minutes}.",
    )
    .unwrap();
    fs::write(
        dir.path().join("cook/breads/Sourdough Loaf.jpeg"),
        b"jpeg-bytes",
    )
    .unwrap();
    fs::write(
        dir.path().join("cook/breads/recipe.md.gotmpl"),
        "slug={{ .Info.ImageSlug }}\nname={{ .Info.ImageFileName }}\n",
    )
    .unwrap();

    // 1. .jpeg detected, --image-ext overrides ImageSlug only, --assets-dir copies with source ext
    let out = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            "cook",
            "-o",
            "docs",
            "--assets-dir",
            "docs/assets/images",
            "--image-ext",
            "webp",
        ],
        &[],
    );
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let md = fs::read_to_string(dir.path().join("docs/breads/sourdough-loaf.md")).unwrap();
    assert!(md.contains("slug=sourdough-loaf.webp"), "md:\n{md}");
    assert!(md.contains("name=Sourdough Loaf.jpeg"), "md:\n{md}");
    let copied = dir.path().join("docs/assets/images/sourdough-loaf.jpeg");
    assert!(
        copied.exists(),
        "expected copied asset at {}",
        copied.display()
    );
    assert_eq!(fs::read(&copied).unwrap(), b"jpeg-bytes");
    assert!(
        !dir.path()
            .join("docs/assets/images/sourdough-loaf.webp")
            .exists()
    );

    // 2. .webp takes priority over .jpeg and .jpg; --dry-run does not copy assets
    fs::write(
        dir.path().join("cook/breads/Sourdough Loaf.jpg"),
        b"jpg-bytes",
    )
    .unwrap();
    fs::write(
        dir.path().join("cook/breads/Sourdough Loaf.webp"),
        b"webp-bytes",
    )
    .unwrap();
    let out_dry = run_cli(
        bin,
        Some(dir.path()),
        &["-c", "cook", "-d", "--assets-dir", "dry_assets"],
        &[],
    );
    assert!(out_dry.status.success());
    let dry_stdout = String::from_utf8_lossy(&out_dry.stdout);
    assert!(
        dry_stdout.contains("slug=sourdough-loaf.webp"),
        "dry:\n{dry_stdout}"
    );
    assert!(
        dry_stdout.contains("name=Sourdough Loaf.webp"),
        "dry:\n{dry_stdout}"
    );
    assert!(!dir.path().join("dry_assets").exists());
}

#[test]
fn regression_structured_frontmatter_info_fields_and_defaults() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };

    let dir = TempDir::new("frontmatter_info");
    fs::create_dir_all(dir.path().join("cook/desserts/cake")).unwrap();
    fs::write(
        dir.path().join("cook/desserts/cake/Lemon Tart.cook"),
        "\
---
title: \":pie: Lemon Tart\"
serves: 8
total time: 1 hour 15 minutes
comments: true
tags:
  - dessert
  - citrus
---
Bake @lemon{2} for ~{20%minutes}.
",
    )
    .unwrap();
    fs::write(dir.path().join("cook/desserts/cake/Lemon Tart.webp"), b"w").unwrap();
    fs::write(
        dir.path().join("cook/Simple Toast.cook"),
        "Toast @bread{2%slices} for ~{3%minutes}.",
    )
    .unwrap();

    // 1. JSON output checks structured Frontmatter + new Info fields
    let out_json = run_cli(bin, Some(dir.path()), &["-c", "cook", "--jsonify"], &[]);
    assert!(out_json.status.success());
    let arr: Value =
        serde_json::from_str(String::from_utf8_lossy(&out_json.stdout).trim()).unwrap();
    let recipes = arr.as_array().unwrap();
    assert_eq!(recipes.len(), 2);

    let tart = recipes
        .iter()
        .find(|r| r["Info"]["RecipeName"] == "Lemon Tart")
        .unwrap();
    assert_eq!(tart["Info"]["RecipeSlug"], "lemon-tart");
    assert_eq!(tart["Info"]["RelRoot"], "../..");
    assert_eq!(
        tart["Info"]["Categories"],
        serde_json::json!(["desserts", "cake"])
    );
    assert_eq!(
        tart["Frontmatter"]["tags"],
        serde_json::json!(["dessert", "citrus"])
    );
    assert_eq!(tart["Frontmatter"]["serves"], 8);
    assert_eq!(tart["Frontmatter"]["comments"], true);
    assert_eq!(tart["Metadata"]["serves"], "8");

    let toast = recipes
        .iter()
        .find(|r| r["Info"]["RecipeName"] == "Simple Toast")
        .unwrap();
    assert_eq!(toast["Info"]["RecipeSlug"], "simple-toast");
    assert_eq!(toast["Info"]["RelRoot"], ".");
    assert_eq!(toast["Info"]["Categories"], serde_json::json!([]));

    // 2. Default template uses Metadata.title and Metadata["total time"]
    let out_md = run_cli(
        bin,
        Some(dir.path()),
        &["-c", "cook", "-d", "cook/desserts/cake/Lemon Tart.cook"],
        &[],
    );
    assert!(out_md.status.success());
    let md = String::from_utf8_lossy(&out_md.stdout);
    assert!(md.contains("# :pie: Lemon Tart"), "md:\n{md}");
    assert!(md.contains("| 8 | 1 hour 15 minutes |"), "md:\n{md}");
}

#[test]
fn regression_parent_template_fallback_and_to_yaml() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };

    let dir = TempDir::new("parent_template");
    fs::create_dir_all(dir.path().join("cook/desserts/cake")).unwrap();
    fs::create_dir_all(dir.path().join("cook/breads")).unwrap();

    // Template outside search root must NOT be picked up
    fs::write(dir.path().join("recipe.md.gotmpl"), "OUTSIDE_ROOT_LEAK\n").unwrap();

    // Root template inside search root
    fs::write(
        dir.path().join("cook/recipe.md.gotmpl"),
        "\
---
categories:
{{ toYaml .Info.Categories }}
tags:
{{ toYaml .Frontmatter.tags }}
---
{{ template \"cook.headerSection\" . }}
img={{ .Info.RelRoot }}/assets/images/{{ .Info.ImageSlug }}
",
    )
    .unwrap();

    // Local override in cook/breads/
    fs::write(
        dir.path().join("cook/breads/recipe.md.gotmpl"),
        "LOCAL_BREAD={{ .Info.RecipeSlug }}|{{ .Info.RelRoot }}\n",
    )
    .unwrap();

    fs::write(
        dir.path().join("cook/desserts/cake/Lemon Tart.cook"),
        "\
---
title: \":pie: Lemon Tart\"
tags:
  - dessert
  - citrus
---
Bake @lemon{2}.
",
    )
    .unwrap();
    fs::write(dir.path().join("cook/desserts/cake/Lemon Tart.webp"), b"w").unwrap();
    fs::write(
        dir.path().join("cook/breads/Bagels.cook"),
        "Bake @flour{500%g}.",
    )
    .unwrap();

    // 1. Nested recipe inherits cook/recipe.md.gotmpl
    let out_tart = run_cli(
        bin,
        Some(dir.path()),
        &["-c", "cook", "-d", "cook/desserts/cake/Lemon Tart.cook"],
        &[],
    );
    assert!(out_tart.status.success());
    let tart_md = String::from_utf8_lossy(&out_tart.stdout);
    assert!(tart_md.contains("- desserts\n- cake"), "tart:\n{tart_md}");
    assert!(tart_md.contains("- dessert\n- citrus"), "tart:\n{tart_md}");
    assert!(tart_md.contains("# :pie: Lemon Tart"), "tart:\n{tart_md}");
    assert!(
        tart_md.contains("img=../../assets/images/lemon-tart.webp"),
        "tart:\n{tart_md}"
    );
    assert!(!tart_md.contains("OUTSIDE_ROOT_LEAK"));

    // 2. Local override wins over root template
    let out_bagels = run_cli(
        bin,
        Some(dir.path()),
        &["-c", "cook", "-d", "cook/breads/Bagels.cook"],
        &[],
    );
    assert!(out_bagels.status.success());
    let bagels_md = String::from_utf8_lossy(&out_bagels.stdout);
    assert!(
        bagels_md.contains("LOCAL_BREAD=bagels|.."),
        "bagels:\n{bagels_md}"
    );

    // 3. Removing cook/recipe.md.gotmpl must NOT walk above search root to dir/recipe.md.gotmpl
    fs::remove_file(dir.path().join("cook/recipe.md.gotmpl")).unwrap();
    let out_bounded = run_cli(
        bin,
        Some(dir.path()),
        &["-c", "cook", "-d", "cook/desserts/cake/Lemon Tart.cook"],
        &[],
    );
    assert!(out_bounded.status.success());
    let bounded_md = String::from_utf8_lossy(&out_bounded.stdout);
    assert!(
        !bounded_md.contains("OUTSIDE_ROOT_LEAK"),
        "leaked:\n{bounded_md}"
    );
    assert!(
        bounded_md.contains("# :pie: Lemon Tart"),
        "bounded:\n{bounded_md}"
    );
}

#[test]
fn regression_batch_c_emoji_weights_and_link_recipe() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };

    let dir = TempDir::new("batch_c_enrich");
    fs::create_dir_all(dir.path().join("cook/mains")).unwrap();
    fs::create_dir_all(dir.path().join("cook/sauces-and-dressings")).unwrap();
    fs::create_dir_all(dir.path().join("cook/desserts")).unwrap();

    fs::write(
        dir.path().join("cook/mains/Tacos.cook"),
        "\
---
serves: 4
---
Mix @all-purpose flour{2%cups}, @cilantro{1%tbsp}, @salsa verde{1/2%cup}, and @olive oil{50%g} in #bowl{1}.
",
    )
    .unwrap();
    fs::write(
        dir.path()
            .join("cook/sauces-and-dressings/Salsa Verde.cook"),
        "Blend @tomatillos{1%lb} and @cilantro{1%cup} in #blender{1}.\n",
    )
    .unwrap();
    fs::write(
        dir.path().join("cook/desserts/Brownies.cook"),
        "Bake @sugar{1%cup} in #pan{1}.\n",
    )
    .unwrap();

    fs::write(
        dir.path().join("emoji.yaml"),
        "\
---
emoji:
  ingredients:
    - ear_of_rice:
        - all-purpose flour
    - herb:
        - cilantro
    - hot_pepper:
        - salsa verde
  cookware:
    - bowl_with_spoon:
        - bowl
",
    )
    .unwrap();

    fs::write(
        dir.path().join("weights.yaml"),
        "\
exclude_small_units:
  - cilantro
weights:
  all-purpose flour: 120
  cilantro: 16
  salsa verde:
    grams_per_cup: 240
    aliases:
      - green salsa
  olive oil:
    grams_per_ml: 0.915
",
    )
    .unwrap();

    let out = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            "cook",
            "-o",
            "docs",
            "--emoji-file",
            "emoji.yaml",
            "--weights-file",
            "weights.yaml",
            "--link-dirs",
            "sauces-and-dressings",
            "cook/mains/Tacos.cook",
        ],
        &[],
    );
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let tacos_md = fs::read_to_string(dir.path().join("docs/mains/tacos.md")).unwrap();
    assert!(
        tacos_md.contains("- :ear_of_rice: 2 cups (240 g) all-purpose flour"),
        "tacos:\n{tacos_md}"
    );
    // cilantro in exclude_small_units (tbsp) -> emoji present, grams omitted
    assert!(
        tacos_md.contains("- :herb: 1 tbsp cilantro"),
        "tacos:\n{tacos_md}"
    );
    // salsa verde -> emoji + 1/2 cup (120 g) + cross-link across nested directories
    assert!(
        tacos_md.contains(
            "- :hot_pepper: 1/2 cup (120 g) [salsa verde](../sauces-and-dressings/salsa-verde.md)"
        ),
        "tacos:\n{tacos_md}"
    );
    // olive oil already weight-based (g) -> no duplicate (X g)
    assert!(tacos_md.contains("- 50 g olive oil"), "tacos:\n{tacos_md}");
    assert!(
        tacos_md.contains("- :bowl_with_spoon: 1 bowl"),
        "tacos:\n{tacos_md}"
    );

    // Inline emoji config in .cookdocs.yaml works without --emoji-file
    let inline_cfg = dir.path().join(".cookdocs.yaml");
    fs::write(
        &inline_cfg,
        "\
emoji:
  ingredients:
    - candy:
        - sugar
  cookware:
    - shallow_pan_of_food:
        - pan
",
    )
    .unwrap();
    let out_inline = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-C",
            ".cookdocs.yaml",
            "-c",
            "cook",
            "-d",
            "cook/desserts/Brownies.cook",
        ],
        &[],
    );
    assert!(out_inline.status.success());
    let brownies_md = String::from_utf8_lossy(&out_inline.stdout);
    assert!(
        brownies_md.contains("- :candy: 1 cup sugar"),
        "brownies:\n{brownies_md}"
    );
    assert!(
        brownies_md.contains("- :shallow_pan_of_food: 1 pan"),
        "brownies:\n{brownies_md}"
    );
}

#[test]
fn regression_doctor_check_recipes_text_and_json() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };

    let dir = TempDir::new("doctor_recipes");
    fs::create_dir_all(dir.path().join("cook")).unwrap();

    fs::write(
        dir.path().join("emoji.yaml"),
        "emoji:\n  ingredients:\n    - herb:\n        - cilantro\n  cookware:\n    - bowl_with_spoon:\n        - bowl\n",
    )
    .unwrap();
    fs::write(dir.path().join("weights.yaml"), "cilantro: 16\n").unwrap();

    fs::write(
        dir.path().join("cook/Good.cook"),
        "---\nsource: https://example.com/good\nserves: 2\n---\nChop @cilantro{1%cup} in #bowl{}.\n",
    )
    .unwrap();
    fs::write(dir.path().join("cook/Good.webp"), b"w").unwrap();

    fs::write(
        dir.path().join("cook/Bad.cook"),
        "Bake @mystery{1%cup} in #cauldron{} for ~{10%bogusunit}.\n",
    )
    .unwrap();

    // 1. Healthy single targeted recipe in JSON mode
    let ok_out = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            "cook",
            "--emoji-file",
            "emoji.yaml",
            "--weights-file",
            "weights.yaml",
            "--required-metadata",
            "source,serves",
            "doctor",
            "--check-recipes",
            "--json",
            "cook/Good.cook",
        ],
        &[],
    );
    assert!(
        ok_out.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&ok_out.stdout),
        String::from_utf8_lossy(&ok_out.stderr)
    );
    let ok_json: Value = serde_json::from_slice(&ok_out.stdout).unwrap();
    assert_eq!(ok_json["healthy"], true);
    assert_eq!(ok_json["warnings"], 0);
    assert_eq!(ok_json["errors"], 0);

    // 2. Failing recipe reports syntax error, missing metadata error, missing image warning, and unmapped emoji warning
    let bad_out = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            "cook",
            "--emoji-file",
            "emoji.yaml",
            "--required-metadata",
            "source",
            "doctor",
            "--check-recipes",
            "--json",
            "cook/Bad.cook",
        ],
        &[],
    );
    assert!(!bad_out.status.success());
    let bad_json: Value = serde_json::from_slice(&bad_out.stdout).unwrap();
    assert_eq!(bad_json["healthy"], false);
    let checks = bad_json["checks"].as_array().unwrap();
    assert!(
        checks
            .iter()
            .any(|c| c["category"] == "recipe_syntax" && c["severity"] == "error"),
        "checks: {checks:#?}"
    );
    assert!(
        checks
            .iter()
            .any(|c| c["category"] == "recipe_metadata" && c["severity"] == "error"),
        "checks: {checks:#?}"
    );
    assert!(
        checks
            .iter()
            .any(|c| c["category"] == "recipe_images" && c["severity"] == "warning"),
        "checks: {checks:#?}"
    );
    assert!(
        checks
            .iter()
            .any(|c| c["category"] == "recipe_emojis" && c["severity"] == "warning"),
        "checks: {checks:#?}"
    );

    // 3. Human-readable mode includes summary and [ERROR]/[WARN] markers
    let text_out = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            "cook",
            "--emoji-file",
            "emoji.yaml",
            "--required-metadata",
            "source",
            "doctor",
            "--check-recipes",
            "cook/Bad.cook",
        ],
        &[],
    );
    assert!(!text_out.status.success());
    let text = String::from_utf8_lossy(&text_out.stdout);
    assert!(text.contains("[ERROR]"), "text:\n{text}");
    assert!(text.contains("[WARN]"), "text:\n{text}");
    assert!(text.contains("Doctor summary:"), "text:\n{text}");
}

#[test]
fn regression_merge_mode_and_force_overwrite() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };

    let dir = TempDir::new("merge_mode");
    fs::create_dir_all(dir.path().join("cook/breads")).unwrap();
    fs::create_dir_all(dir.path().join("docs/breads")).unwrap();

    fs::write(
        dir.path().join("cook/recipe.md.gotmpl"),
        "\
---
comments: true
tags:
  - bread
---
{{ template \"cook.headerSection\" . }}

{{ template \"cook.ingredientsSection\" . }}

{{ template \"cook.stepsSection\" . -}}

{{ template \"cook.sourceSection\" . }}
",
    )
    .unwrap();

    fs::write(
        dir.path().join("cook/breads/Bagels.cook"),
        "\
---
source: https://example.com/bagels
---
Mix @bread flour{500%g} and @water{300%ml} for ~{10%minutes}.
",
    )
    .unwrap();

    let out_md_path = dir.path().join("docs/breads/bagels.md");
    fs::write(
        &out_md_path,
        "\
---
comments: true
hero: assets/images/bagels.webp
tags:
  - bread
  - breakfast
---

# :bagel: Bagels

![Bagels](../assets/images/bagels.webp){ loading=lazy }

## :salt: Ingredients

- 400 g old flour

## :pencil: Instructions

### Step 1

Old step.

!!! note
    Boil 1 minute per side for chewy crust.

## :calendar: Timeline

```mermaid
flowchart LR
  Mix --> Boil --> Bake
```

## :link: Source

- [NYT Bagels][1]

[1]: https://example.com/bagels
",
    )
    .unwrap();

    // 1. --merge updates Ingredients & Instructions while preserving hero, tags, H1 emoji, admonition, Mermaid, custom section, and source formatting
    let merge1 = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            "cook",
            "-o",
            "docs",
            "--merge",
            "cook/breads/Bagels.cook",
        ],
        &[],
    );
    assert!(
        merge1.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&merge1.stderr)
    );
    let content1 = fs::read_to_string(&out_md_path).unwrap();
    assert!(
        content1.contains("hero: assets/images/bagels.webp"),
        "merged:\n{content1}"
    );
    assert!(content1.contains("- breakfast"), "merged:\n{content1}");
    assert!(content1.contains("# :bagel: Bagels"), "merged:\n{content1}");
    assert!(
        content1.contains("- 500 g bread flour"),
        "merged:\n{content1}"
    );
    assert!(!content1.contains("400 g old flour"), "merged:\n{content1}");
    assert!(
        content1.contains("Boil 1 minute per side for chewy crust."),
        "merged:\n{content1}"
    );
    assert!(
        content1.contains("## :calendar: Timeline"),
        "merged:\n{content1}"
    );
    assert!(
        content1.contains("```mermaid\nflowchart LR\n  Mix --> Boil --> Bake\n```"),
        "merged:\n{content1}"
    );
    assert!(
        content1.contains("- [NYT Bagels][1]"),
        "merged:\n{content1}"
    );

    // 2. Second --merge run is strictly idempotent
    let merge2 = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            "cook",
            "-o",
            "docs",
            "--merge",
            "cook/breads/Bagels.cook",
        ],
        &[],
    );
    assert!(merge2.status.success());
    let content2 = fs::read_to_string(&out_md_path).unwrap();
    assert_eq!(content1, content2);

    // 3. --merge --force performs a full overwrite
    let forced = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            "cook",
            "-o",
            "docs",
            "--merge",
            "--force",
            "cook/breads/Bagels.cook",
        ],
        &[],
    );
    assert!(forced.status.success());
    let forced_content = fs::read_to_string(&out_md_path).unwrap();
    assert!(!forced_content.contains("## :calendar: Timeline"));
    assert!(!forced_content.contains("breakfast"));
    assert!(forced_content.contains("- 500 g bread flour"));

    // 4. HTML region markers preserve arbitrary manual surrounding content
    fs::write(
        &out_md_path,
        "# Handcrafted Page\n\n<!-- cook-docs:begin -->\nSTALE\n<!-- cook-docs:end -->\n\n## My Manual Footer\n",
    )
    .unwrap();
    let marker_out = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            "cook",
            "-o",
            "docs",
            "--merge",
            "cook/breads/Bagels.cook",
        ],
        &[],
    );
    assert!(marker_out.status.success());
    let marker_content = fs::read_to_string(&out_md_path).unwrap();
    assert!(marker_content.starts_with("# Handcrafted Page\n"));
    assert!(marker_content.contains("- 500 g bread flour"));
    assert!(!marker_content.contains("STALE"));
    assert!(marker_content.contains("## My Manual Footer"));
}

#[test]
fn regression_aggregated_ingredients_and_scale_template_helper() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };

    let dir = TempDir::new("agg_scale");
    fs::create_dir_all(dir.path().join("cook")).unwrap();
    fs::write(
        dir.path().join("cook/Cinnamon Bread.cook"),
        "\
---
serves: 16
---
Mix @flour{3%cups}, @sugar{1 1/2%cups}, and @salt in #bowl{1}.

Top with @flour{1/2%cup} and @sugar{1/2%cup} using #bowl{1}.
",
    )
    .unwrap();

    // 1. Default template uses deduplicated top-level Ingredients and Cookware
    let default_out = run_cli(bin, Some(dir.path()), &["-c", "cook", "-d"], &[]);
    assert!(default_out.status.success());
    let default_md = String::from_utf8_lossy(&default_out.stdout);
    assert!(
        default_md.contains("- 3 1/2 cups flour"),
        "default:\n{default_md}"
    );
    assert!(
        default_md.contains("- 2 cups sugar"),
        "default:\n{default_md}"
    );
    assert_eq!(default_md.matches("cups flour").count(), 1);
    assert_eq!(default_md.matches("1 bowl").count(), 1);

    // 2. JSON output exposes both aggregated top-level Ingredients/Cookware and per-step lists
    let json_out = run_cli(bin, Some(dir.path()), &["-c", "cook", "-j"], &[]);
    assert!(json_out.status.success());
    let parsed: Value = serde_json::from_slice(&json_out.stdout).unwrap();
    assert_eq!(parsed["Ingredients"].as_array().unwrap().len(), 3);
    assert_eq!(parsed["Cookware"].as_array().unwrap().len(), 1);
    assert_eq!(parsed["Steps"].as_array().unwrap().len(), 2);
    assert_eq!(
        parsed["Steps"][0]["Ingredients"].as_array().unwrap().len(),
        3
    );
    assert_eq!(
        parsed["Steps"][1]["Ingredients"].as_array().unwrap().len(),
        2
    );

    // 3. Custom template with `scale` helper and legacy per-step `.Steps` template both work
    fs::write(
        dir.path().join("cook/recipe.md.gotmpl"),
        r#"=== "1/2 Batch ({{ (scale 0.5 .).Metadata.serves }})"
{{- range scale 0.5 .Ingredients }}
    - {{ if .Amount.QuantityRaw }}{{ .Amount.QuantityRaw }}{{ if .Amount.Unit }} {{ .Amount.Unit }}{{ end }}{{ else }}some{{ end }} {{ .Name }}
{{- end }}

LEGACY_STEP_COUNT={{ range .Steps }}{{ range .Ingredients }}[{{ .Name }}]{{ end }}{{ end }}
"#,
    )
    .unwrap();
    let scaled_out = run_cli(bin, Some(dir.path()), &["-c", "cook", "-d"], &[]);
    assert!(scaled_out.status.success());
    let scaled_md = String::from_utf8_lossy(&scaled_out.stdout);
    assert!(
        scaled_md.contains("=== \"1/2 Batch (8)\""),
        "scaled:\n{scaled_md}"
    );
    assert!(
        scaled_md.contains("- 1 3/4 cups flour"),
        "scaled:\n{scaled_md}"
    );
    assert!(scaled_md.contains("- 1 cups sugar"), "scaled:\n{scaled_md}");
    assert!(scaled_md.contains("- some salt"), "scaled:\n{scaled_md}");
    assert!(
        scaled_md.contains("LEGACY_STEP_COUNT=[flour][sugar][salt][flour][sugar]"),
        "scaled:\n{scaled_md}"
    );
}

#[test]
fn regression_title_emoji_merge_orphan_ref_and_weights_except() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };

    let dir = TempDir::new("bundle_79_80_82");
    fs::create_dir_all(dir.path().join("cook/desserts/cake")).unwrap();
    fs::create_dir_all(dir.path().join("cook/mains")).unwrap();
    fs::create_dir_all(dir.path().join("docs/mains")).unwrap();

    fs::write(
        dir.path().join("cook/mains/Pesto Pasta.cook"),
        "Toss @basil pesto{2%Tbsp} and @fresh basil{1%tbsp} with @pasta{200%g}.\n",
    )
    .unwrap();
    fs::write(dir.path().join("cook/mains/Pesto Pasta.webp"), b"fake-webp").unwrap();

    fs::write(
        dir.path().join("cook/desserts/cake/Family Secret.cook"),
        "Bake @sugar{1%cup}.\n",
    )
    .unwrap();
    fs::write(
        dir.path().join("cook/desserts/cake/Tagged Cake.cook"),
        "---\ntitle: \":cupcake: Tagged Cake\"\n---\nBake @sugar{1%cup}.\n",
    )
    .unwrap();

    fs::write(
        dir.path().join(".cookdocs.toml"),
        "\
weights_file = \"weights.yaml\"

[emoji.titles]
spaghetti = [\"pasta\"]

[emoji.categories]
\"desserts/cake\" = \":birthday:\"
desserts = \":cake:\"
",
    )
    .unwrap();

    fs::write(
        dir.path().join("weights.yaml"),
        "\
exclude_small_units:
  - basil
exclude_small_units_except:
  - pesto
weights:
  basil pesto: 224
  fresh basil: 24
",
    )
    .unwrap();

    // Existing Markdown file uses legacy reference-style image `[1]` + footer `[1]:`
    let existing_pasta_md = dir.path().join("docs/mains/pesto-pasta.md");
    fs::write(
        &existing_pasta_md,
        "\
# :spaghetti: Pesto Pasta

![Pesto Pasta][1]{ loading=lazy }

## :salt: Ingredients

- old ingredient

## :memo: Notes

Serve immediately.

[1]: <../assets/images/pesto-pasta.webp>
",
    )
    .unwrap();

    // Run with --merge against inline default template
    let out = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-C",
            ".cookdocs.toml",
            "-c",
            "cook",
            "-o",
            "docs",
            "--merge",
        ],
        &[],
    );
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    // #79 (title word match), #80 (orphaned [1]: dropped), #82 (basil pesto converted, fresh basil skipped)
    let pasta_md = fs::read_to_string(&existing_pasta_md).unwrap();
    assert!(
        pasta_md.starts_with("# :spaghetti: Pesto Pasta\n"),
        "pasta:\n{pasta_md}"
    );
    assert!(
        !pasta_md.contains("[1]: <../assets/images/pesto-pasta.webp>"),
        "orphan [1]: must be removed:\n{pasta_md}"
    );
    assert!(
        pasta_md.contains("## :memo: Notes\n\nServe immediately."),
        "custom section preserved:\n{pasta_md}"
    );
    assert!(
        pasta_md.contains("2 tbsp (28 g) basil pesto"),
        "basil pesto should convert via exclude_small_units_except:\n{pasta_md}"
    );
    assert!(
        pasta_md.contains("- 1 tbsp fresh basil\n"),
        "fresh basil should stay excluded on tbsp:\n{pasta_md}"
    );

    // #79 nested category fallback and explicit title emoji preservation
    let secret_md =
        fs::read_to_string(dir.path().join("docs/desserts/cake/family-secret.md")).unwrap();
    assert!(
        secret_md.starts_with("# :birthday: Family Secret\n"),
        "secret:\n{secret_md}"
    );
    let tagged_md =
        fs::read_to_string(dir.path().join("docs/desserts/cake/tagged-cake.md")).unwrap();
    assert!(
        tagged_md.starts_with("# :cupcake: Tagged Cake\n"),
        "tagged:\n{tagged_md}"
    );
}

#[test]
fn regression_category_tags_and_default_ingredient_cookware_formatting() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };

    let dir = TempDir::new("bundle_74_77");
    fs::create_dir_all(dir.path().join("cook/desserts/cake")).unwrap();
    fs::create_dir_all(dir.path().join("cook/desserts/pie")).unwrap();
    fs::create_dir_all(dir.path().join("cook/breads")).unwrap();
    fs::create_dir_all(dir.path().join("cook/misc")).unwrap();

    fs::write(
        dir.path().join(".cookdocs.toml"),
        "\
[category_tags]
breads = \"bread\"
desserts = [\"dessert\"]
\"desserts/cake\" = [\"dessert\", \"cake\"]
",
    )
    .unwrap();

    fs::write(
        dir.path().join("cook/recipe.md.gotmpl"),
        "\
---
{{- if .Info.Tags }}
tags:
{{ toYaml .Info.Tags | indent 2 }}
{{- end }}
---
{{ template \"cook.headerSection\" . }}

{{ template \"cook.ingredientsSection\" . }}

{{ template \"cook.cookwareSection\" . }}

{{ template \"cook.stepsSection\" . -}}
",
    )
    .unwrap();

    // Nested exact match + dedupe with Frontmatter.tags (case-insensitive) + #77 formatting
    fs::write(
        dir.path().join("cook/desserts/cake/Lemon Cake.cook"),
        "\
---
tags:
  - Dessert
  - citrus
---
Whisk @flour{1/2%cup}, @agave{0.25 to 0.5%cup}, @salt{pinch}, and @neutral oil{}.

Fold in @flour{1/4%cup}.
",
    )
    .unwrap();

    // Parent prefix fallback ("desserts/pie" -> "desserts")
    fs::write(
        dir.path().join("cook/desserts/pie/Apple Pie.cook"),
        "Bake @apples{3} in #pie dish{1}.\n",
    )
    .unwrap();

    // Unmapped category with no frontmatter tags
    fs::write(
        dir.path().join("cook/misc/Toast.cook"),
        "Toast @bread{2%slices}.\n",
    )
    .unwrap();

    // 1. Verify --jsonify exposes DefaultTags and deduplicated Tags
    let json_out = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-C",
            ".cookdocs.toml",
            "-c",
            "cook",
            "-j",
            "cook/desserts/cake/Lemon Cake.cook",
        ],
        &[],
    );
    assert!(
        json_out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&json_out.stderr)
    );
    let parsed: Value = serde_json::from_slice(&json_out.stdout).unwrap();
    assert_eq!(
        parsed["Info"]["DefaultTags"],
        serde_json::json!(["dessert", "cake"])
    );
    assert_eq!(
        parsed["Info"]["Tags"],
        serde_json::json!(["dessert", "cake", "citrus"])
    );

    // 2. Render all recipes and verify frontmatter tags + #77 formatting
    let render_out = run_cli(
        bin,
        Some(dir.path()),
        &["-C", ".cookdocs.toml", "-c", "cook", "-o", "docs"],
        &[],
    );
    assert!(
        render_out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&render_out.stderr)
    );

    let cake_md = fs::read_to_string(dir.path().join("docs/desserts/cake/lemon-cake.md")).unwrap();
    assert!(
        cake_md.contains("tags:\n  - dessert\n  - cake\n  - citrus\n"),
        "cake:\n{cake_md}"
    );
    assert!(cake_md.contains("- 3/4 cup flour\n"), "cake:\n{cake_md}");
    assert!(
        cake_md.contains("- 0.25 to 0.5 cup agave\n"),
        "cake:\n{cake_md}"
    );
    assert!(cake_md.contains("- salt (pinch)\n"), "cake:\n{cake_md}");
    assert!(cake_md.contains("- neutral oil\n"), "cake:\n{cake_md}");
    assert!(
        !cake_md.contains("## :cooking: Cookware"),
        "cake:\n{cake_md}"
    );

    let pie_md = fs::read_to_string(dir.path().join("docs/desserts/pie/apple-pie.md")).unwrap();
    assert!(pie_md.contains("tags:\n  - dessert\n"), "pie:\n{pie_md}");
    assert!(
        pie_md.contains("## :cooking: Cookware\n\n- 1 pie dish\n"),
        "pie:\n{pie_md}"
    );

    let toast_md = fs::read_to_string(dir.path().join("docs/misc/toast.md")).unwrap();
    assert!(!toast_md.contains("tags:"), "toast:\n{toast_md}");
}

#[test]
fn regression_config_discovered_in_user_home_dir() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };
    let dir = TempDir::new("home_dir_cfg");
    let fake_home = dir.path().join("home");
    let work_dir = dir.path().join("work");
    fs::create_dir_all(fake_home.join(".config")).unwrap();
    fs::create_dir_all(&work_dir).unwrap();

    fs::write(fake_home.join(".config/.cookdocs.toml"), "word_wrap = 42\n").unwrap();
    fs::write(work_dir.join("Toast.cook"), "Toast @bread{1%slice}.\n").unwrap();

    let mut cmd = Command::new(bin);
    cmd.current_dir(&work_dir).args(["--dry-run", "--jsonify"]);
    for (k, _) in std::env::vars() {
        if k.starts_with("COOK_DOCS_") {
            cmd.env_remove(k);
        }
    }
    cmd.env_remove("HOME").env_remove("USERPROFILE");
    #[cfg(windows)]
    cmd.env("USERPROFILE", &fake_home);
    #[cfg(not(windows))]
    cmd.env("HOME", &fake_home);

    let out = cmd.output().unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let parsed: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(parsed["Config"]["WordWrap"], 42);
}

#[test]
fn regression_doctor_only_strict_and_ignored_ingredients() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };
    let dir = TempDir::new("doctor_only_strict");
    let cook_dir = dir.path().join("cook");
    fs::create_dir_all(&cook_dir).unwrap();

    let ignored_file = dir.path().join("ignored_ingredients.yaml");
    fs::write(&ignored_file, "---\n- nonstick baking spray\n").unwrap();

    // Recipe with legacy `>>` syntax warning, missing image, and ignored ingredient
    let recipe = cook_dir.join("Muffins.cook");
    fs::write(
        &recipe,
        ">> title: Muffins\nSpray pan with @nonstick baking spray{} and add @flour{1%cup}.\n",
    )
    .unwrap();

    // 1. --only images without --strict: warnings present, still healthy (exit 0), only recipe_images reported
    let out_images = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            "cook",
            "doctor",
            "--check-recipes",
            "--only",
            "images",
            "--json",
        ],
        &[],
    );
    assert!(
        out_images.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out_images.stderr)
    );
    let rep_images: Value = serde_json::from_slice(&out_images.stdout).unwrap();
    assert_eq!(rep_images["healthy"], true);
    let cats: Vec<&str> = rep_images["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|c| c["category"].as_str())
        .collect();
    assert!(cats.contains(&"recipe_images"), "cats: {cats:?}");
    assert!(!cats.contains(&"recipe_syntax"), "cats: {cats:?}");
    assert!(!cats.contains(&"recipe_ignored"), "cats: {cats:?}");

    // 2. Same check with --strict: exits non-zero and healthy == false
    let out_strict = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            "cook",
            "doctor",
            "--check-recipes",
            "--only",
            "images",
            "--strict",
            "--json",
        ],
        &[],
    );
    assert!(!out_strict.status.success());
    let rep_strict: Value = serde_json::from_slice(&out_strict.stdout).unwrap();
    assert_eq!(rep_strict["healthy"], false);
    assert_eq!(rep_strict["errors"], 0);
    assert!(rep_strict["warnings"].as_u64().unwrap() > 0);

    // 3. --only ignored with --ignored-ingredients-file + --strict flags the ignored item and exits non-zero
    let out_ignored = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            "cook",
            "--ignored-ingredients-file",
            "ignored_ingredients.yaml",
            "doctor",
            "--only",
            "ignored",
            "--strict",
            "--json",
        ],
        &[],
    );
    assert!(!out_ignored.status.success());
    let rep_ignored: Value = serde_json::from_slice(&out_ignored.stdout).unwrap();
    assert_eq!(rep_ignored["healthy"], false);
    assert!(
        rep_ignored["checks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["category"] == "recipe_ignored"
                && c["severity"] == "warning"
                && c["message"]
                    .as_str()
                    .unwrap_or("")
                    .contains("nonstick baking spray")),
        "report: {rep_ignored}"
    );

    // 4. Clean recipe passes --only ignored --strict with exit 0
    let clean = cook_dir.join("Clean.cook");
    fs::write(&clean, "---\ntitle: Clean\n---\nMix @flour{1%cup}.\n").unwrap();
    let out_clean = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            "cook",
            "--ignored-ingredients-file",
            "ignored_ingredients.yaml",
            "doctor",
            "--only",
            "ignored",
            "--strict",
            "--json",
            "cook/Clean.cook",
        ],
        &[],
    );
    assert!(
        out_clean.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out_clean.stdout),
        String::from_utf8_lossy(&out_clean.stderr)
    );
    let rep_clean: Value = serde_json::from_slice(&out_clean.stdout).unwrap();
    assert_eq!(rep_clean["healthy"], true);

    // 5. Invalid --only category exits non-zero with error message
    let out_bad = run_cli(
        bin,
        Some(dir.path()),
        &["-c", "cook", "doctor", "--only", "unknown"],
        &[],
    );
    assert!(!out_bad.status.success());
    let stderr = String::from_utf8_lossy(&out_bad.stderr);
    assert!(stderr.contains("unknown"), "stderr: {stderr}");
}

#[test]
fn regression_link_in_steps_cli_word_wrap_and_default_off() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };
    let dir = TempDir::new("link_in_steps_cli");
    let cook_dir = dir.path().join("cook");
    let sauces = cook_dir.join("sauces");
    let mains = cook_dir.join("mains");
    fs::create_dir_all(&sauces).unwrap();
    fs::create_dir_all(&mains).unwrap();

    fs::write(
        sauces.join("Salsa Verde.cook"),
        "Blend @tomatillos{4} and extra @salsa verde{} if desired.\n",
    )
    .unwrap();
    fs::write(
        mains.join("Tacos.cook"),
        "Spoon plenty of fresh warm @Salsa Verde{1/2%cup} over warm tortillas, skip [custom @Salsa Verde{}](https://example.com), and serve extra salsa verde on the side.\n",
    )
    .unwrap();

    // 1. Default off: Ingredients links Salsa Verde, Instructions does NOT
    let out_off = run_cli(
        bin,
        Some(dir.path()),
        &["-c", "cook", "-o", "docs", "--link-dirs", "sauces"],
        &[],
    );
    assert!(
        out_off.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out_off.stderr)
    );
    let tacos_off = fs::read_to_string(dir.path().join("docs/mains/tacos.md")).unwrap();
    let (_, steps_off) = tacos_off.split_once("## :pencil: Instructions").unwrap();
    assert!(
        tacos_off.contains("[Salsa Verde](../sauces/salsa-verde.md)"),
        "expected ingredient link in:\n{tacos_off}"
    );
    assert!(
        !steps_off.contains("../sauces/salsa-verde.md"),
        "expected steps unlinked by default:\n{steps_off}"
    );

    // 2. --link-in-steps with tight word-wrap keeps link unbroken, preserves already-linked & prose, skips self-link
    let out_on = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            "cook",
            "-o",
            "docs",
            "--link-dirs",
            "sauces",
            "--link-in-steps",
            "-w",
            "45",
        ],
        &[],
    );
    assert!(
        out_on.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out_on.stderr)
    );
    let tacos_on = fs::read_to_string(dir.path().join("docs/mains/tacos.md")).unwrap();
    let (_, steps_on) = tacos_on.split_once("## :pencil: Instructions").unwrap();
    assert!(
        steps_on
            .lines()
            .any(|l| l.contains("[Salsa Verde](../sauces/salsa-verde.md)")),
        "expected unbroken step link in:\n{steps_on}"
    );
    assert!(
        steps_on.contains("[custom Salsa Verde](https://example.com)"),
        "expected already-linked span preserved in:\n{steps_on}"
    );
    assert!(
        steps_on.contains("extra salsa verde"),
        "expected plain prose unlinked in:\n{steps_on}"
    );

    let salsa_on = fs::read_to_string(dir.path().join("docs/sauces/salsa-verde.md")).unwrap();
    assert!(
        !salsa_on.contains("salsa-verde.md"),
        "expected self-link excluded in:\n{salsa_on}"
    );

    // 3. --jsonify reflects linked step directions when --link-in-steps is enabled
    let out_json = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            "cook",
            "-o",
            "docs",
            "--link-dirs",
            "sauces",
            "--link-in-steps",
            "--jsonify",
            "cook/mains/Tacos.cook",
        ],
        &[],
    );
    assert!(
        out_json.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out_json.stderr)
    );
    let parsed: Value = serde_json::from_slice(&out_json.stdout).unwrap();
    let json_dir = parsed["Steps"][0]["Directions"].as_str().unwrap();
    assert!(
        json_dir.contains("[Salsa Verde](../sauces/salsa-verde.md)"),
        "expected linked step in jsonify output: {json_dir}"
    );
}

#[test]
fn regression_image_ext_map_and_convert_images_cli() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };
    const TINY_JPEG: &[u8] = &[
        0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, 0x4A, 0x46, 0x49, 0x46, 0x00, 0x01, 0x01, 0x01, 0x00,
        0x48, 0x00, 0x48, 0x00, 0x00, 0xFF, 0xDB, 0x00, 0x43, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
        0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
        0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
        0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
        0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
        0xC0, 0x00, 0x0B, 0x08, 0x00, 0x01, 0x00, 0x01, 0x01, 0x01, 0x11, 0x00, 0xFF, 0xC4, 0x00,
        0x14, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x09, 0xFF, 0xC4, 0x00, 0x14, 0x10, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xDA, 0x00, 0x08,
        0x01, 0x01, 0x00, 0x00, 0x3F, 0x00, 0xD2, 0xCF, 0x20, 0xFF, 0xD9,
    ];

    let dir = TempDir::new("image_ext_map_cli");
    let cook_dir = dir.path().join("cook");
    fs::create_dir_all(&cook_dir).unwrap();
    fs::write(
        cook_dir.join("recipe.md.gotmpl"),
        "slug={{ .Info.ImageSlug }}\n",
    )
    .unwrap();

    for (name, ext, data) in [
        ("Pie", "jpg", TINY_JPEG),
        ("Tart", "jpeg", TINY_JPEG),
        ("Cake", "png", b"png-bytes".as_slice()),
        ("Bread", "webp", b"webp-bytes".as_slice()),
    ] {
        fs::write(
            cook_dir.join(format!("{name}.cook")),
            "Mix @flour{1%cup}.\n",
        )
        .unwrap();
        fs::write(cook_dir.join(format!("{name}.{ext}")), data).unwrap();
    }

    // 1. --image-ext-map rewrites jpg/jpeg slugs only and leaves png/webp untouched
    let out_map = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            "cook",
            "-o",
            "docs_map",
            "--assets-dir",
            "assets_map",
            "--image-ext-map",
            "jpg=webp,jpeg=webp",
        ],
        &[],
    );
    assert!(
        out_map.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out_map.stderr)
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("docs_map/pie.md")).unwrap(),
        "slug=pie.webp\n"
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("docs_map/tart.md")).unwrap(),
        "slug=tart.webp\n"
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("docs_map/cake.md")).unwrap(),
        "slug=cake.png\n"
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("docs_map/bread.md")).unwrap(),
        "slug=bread.webp\n"
    );
    assert!(dir.path().join("assets_map/pie.jpg").is_file());
    assert!(dir.path().join("assets_map/tart.jpeg").is_file());
    assert!(dir.path().join("assets_map/cake.png").is_file());
    assert!(dir.path().join("assets_map/bread.webp").is_file());

    // 2. --convert-images webp converts jpg/jpeg (when cwebp available) and keeps png/webp untouched
    let out_conv = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            "cook",
            "-o",
            "docs_conv",
            "--assets-dir",
            "assets_conv",
            "--convert-images",
            "webp",
            "--image-quality",
            "82",
        ],
        &[],
    );
    assert!(
        out_conv.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out_conv.stderr)
    );
    let has_cwebp = Command::new("cwebp")
        .arg("-version")
        .output()
        .is_ok_and(|o| o.status.success());
    if has_cwebp {
        assert_eq!(
            fs::read_to_string(dir.path().join("docs_conv/pie.md")).unwrap(),
            "slug=pie.webp\n"
        );
        assert_eq!(
            fs::read_to_string(dir.path().join("docs_conv/tart.md")).unwrap(),
            "slug=tart.webp\n"
        );
    } else {
        assert_eq!(
            fs::read_to_string(dir.path().join("docs_conv/pie.md")).unwrap(),
            "slug=pie.jpg\n"
        );
        assert_eq!(
            fs::read_to_string(dir.path().join("docs_conv/tart.md")).unwrap(),
            "slug=tart.jpeg\n"
        );
    }
    assert_eq!(
        fs::read_to_string(dir.path().join("docs_conv/cake.md")).unwrap(),
        "slug=cake.png\n"
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("docs_conv/bread.md")).unwrap(),
        "slug=bread.webp\n"
    );
    assert_eq!(
        fs::read(dir.path().join("assets_conv/cake.png")).unwrap(),
        b"png-bytes"
    );
    assert_eq!(
        fs::read(dir.path().join("assets_conv/bread.webp")).unwrap(),
        b"webp-bytes"
    );

    if has_cwebp {
        for stem in ["pie", "tart"] {
            let bytes = fs::read(dir.path().join(format!("assets_conv/{stem}.webp"))).unwrap();
            assert!(bytes.len() >= 12);
            assert_eq!(&bytes[..4], b"RIFF");
            assert_eq!(&bytes[8..12], b"WEBP");
        }
        assert!(!dir.path().join("assets_conv/pie.jpg").exists());
        assert!(!dir.path().join("assets_conv/tart.jpeg").exists());
    } else {
        assert_eq!(
            fs::read(dir.path().join("assets_conv/pie.jpg")).unwrap(),
            TINY_JPEG
        );
        assert_eq!(
            fs::read(dir.path().join("assets_conv/tart.jpeg")).unwrap(),
            TINY_JPEG
        );
        assert!(!dir.path().join("assets_conv/pie.webp").exists());
        assert!(!dir.path().join("assets_conv/tart.webp").exists());
    }
}

#[test]
fn regression_nav_file_sync_zensical_and_mkdocs_dry_run_and_doctor() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };

    let dir = TempDir::new("nav_file_sync");
    fs::create_dir_all(dir.path().join("cook/cookies-and-bars")).unwrap();
    fs::create_dir_all(dir.path().join("cook/ingredients/butter")).unwrap();
    fs::create_dir_all(dir.path().join("cook/desserts/pie")).unwrap();
    fs::create_dir_all(dir.path().join("docs")).unwrap();

    fs::write(
        dir.path().join("cook/cookies-and-bars/Date Brownies.cook"),
        "Mix @dates{1%cup} and @cocoa{2%tbsp}.\n",
    )
    .unwrap();
    fs::write(
        dir.path()
            .join("cook/ingredients/butter/Clarified Butter.cook"),
        "Melt @butter{1%cup}.\n",
    )
    .unwrap();
    fs::write(
        dir.path().join("cook/desserts/pie/Key Lime Pie.cook"),
        "Whisk @lime juice{1/2%cup}.\n",
    )
    .unwrap();

    // 1. Zensical TOML (`[[project.nav]]`) with nested subcategories, flattened category, duplicates, and comments
    let zensical_path = dir.path().join("zensical.toml");
    let zensical_initial = r#"[project]
site_name = "Recipes"

# Preserved nav comment
[[project.nav]]
Home = "index.md"

[[project.nav]]
"Cookies & Bars" = [
  { "Snickerdoodles" = "cookies-and-bars/snickerdoodles.md" },
  { "Almond Biscotti" = "cookies-and-bars/almond-biscotti.md" },
  { "Almond Biscotti" = "cookies-and-bars/almond-biscotti.md" },
]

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
  { "Apple Butter" = "ingredients/apple-butter.md" },
]

[project.theme]
name = "material"
"#;
    fs::write(&zensical_path, zensical_initial).unwrap();

    // 1a. --dry-run prints planned nav additions without modifying zensical.toml or writing .md
    let dry_out = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            "cook",
            "-o",
            "docs",
            "--nav-file",
            "zensical.toml",
            "--dry-run",
        ],
        &[],
    );
    assert!(
        dry_out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&dry_out.stderr)
    );
    let dry_stdout = String::from_utf8_lossy(&dry_out.stdout);
    assert!(
        dry_stdout.contains("[dry-run] nav (zensical.toml): add \"Date Brownies\" = \"cookies-and-bars/date-brownies.md\" in Cookies & Bars"),
        "dry_stdout:\n{dry_stdout}"
    );
    assert!(
        dry_stdout.contains("[dry-run] nav (zensical.toml): add \"Clarified Butter\" = \"ingredients/butter/clarified-butter.md\" in Ingredients > Butter"),
        "dry_stdout:\n{dry_stdout}"
    );
    assert!(
        dry_stdout.contains("[dry-run] nav (zensical.toml): add \"Key Lime Pie\" = \"desserts/pie/key-lime-pie.md\" in Desserts"),
        "dry_stdout:\n{dry_stdout}"
    );
    assert_eq!(
        fs::read_to_string(&zensical_path).unwrap(),
        zensical_initial,
        "--dry-run must not modify nav_file"
    );
    assert!(
        !dir.path()
            .join("docs/cookies-and-bars/date-brownies.md")
            .exists()
    );

    // 1b. Real run updates zensical.toml alphabetically, preserves comments & nested sub-sections, and deduplicates
    let real_out = run_cli(
        bin,
        Some(dir.path()),
        &["-c", "cook", "-o", "docs", "--nav-file", "zensical.toml"],
        &[],
    );
    assert!(
        real_out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&real_out.stderr)
    );
    let zensical_after = fs::read_to_string(&zensical_path).unwrap();
    assert!(zensical_after.contains("# Preserved nav comment"));
    assert!(zensical_after.contains("[project.theme]\nname = \"material\""));
    assert_eq!(
        zensical_after
            .matches("cookies-and-bars/almond-biscotti.md")
            .count(),
        1
    );
    let idx_almond = zensical_after.find("Almond Biscotti").unwrap();
    let idx_brownies = zensical_after.find("Date Brownies").unwrap();
    let idx_snicker = zensical_after.find("Snickerdoodles").unwrap();
    assert!(idx_almond < idx_brownies && idx_brownies < idx_snicker);
    assert!(zensical_after.contains(
        "  { \"Butter\" = [\n    { \"Almond Butter\" = \"ingredients/butter/almond-butter.md\" },\n    { \"Clarified Butter\" = \"ingredients/butter/clarified-butter.md\" },\n    { \"Ghee\" = \"ingredients/butter/ghee.md\" },\n  ] },"
    ));
    assert!(zensical_after.contains("{ \"Key Lime Pie\" = \"desserts/pie/key-lime-pie.md\" },"));

    // 1c. Re-running with COOK_DOCS_NAV_FILE is idempotent
    let rerun_out = run_cli(
        bin,
        Some(dir.path()),
        &["-c", "cook", "-o", "docs"],
        &[("COOK_DOCS_NAV_FILE", "zensical.toml")],
    );
    assert!(rerun_out.status.success());
    assert_eq!(fs::read_to_string(&zensical_path).unwrap(), zensical_after);

    // 2. MkDocs YAML (`nav:`) preserving comments & !!python/name tags
    let mkdocs_path = dir.path().join("mkdocs.yml");
    let mkdocs_initial = r#"site_name: Recipes
markdown_extensions:
  - pymdownx.emoji:
      emoji_index: !!python/name:material.extensions.emoji.twemoji

# Navigation tree
nav:
  - Home: index.md
  - Cookies & Bars:
      - Snickerdoodles: cookies-and-bars/snickerdoodles.md
      - Almond Biscotti: cookies-and-bars/almond-biscotti.md
  - Desserts:
      - Apple Cake: desserts/cake/apple-cake.md
  - Ingredients:
      - Butter:
          - Almond Butter: ingredients/butter/almond-butter.md
          - Ghee: ingredients/butter/ghee.md
      - Apple Butter: ingredients/apple-butter.md

theme:
  name: material
"#;
    fs::write(&mkdocs_path, mkdocs_initial).unwrap();

    // 2a. --dry-run against mkdocs.yml via .cookdocs.toml config file
    fs::write(
        dir.path().join(".cookdocs.toml"),
        "recipe_search_root = \"cook\"\noutput_dir = \"docs\"\nnav_file = \"mkdocs.yml\"\n",
    )
    .unwrap();
    let mk_dry = run_cli(bin, Some(dir.path()), &["--dry-run"], &[]);
    assert!(mk_dry.status.success());
    let mk_dry_stdout = String::from_utf8_lossy(&mk_dry.stdout);
    assert!(
        mk_dry_stdout.contains("[dry-run] nav (mkdocs.yml): add \"Date Brownies\" = \"cookies-and-bars/date-brownies.md\" in Cookies & Bars"),
        "mk_dry_stdout:\n{mk_dry_stdout}"
    );
    assert_eq!(fs::read_to_string(&mkdocs_path).unwrap(), mkdocs_initial);

    // 2b. Real run updates mkdocs.yml cleanly and stays idempotent
    let mk_real = run_cli(bin, Some(dir.path()), &[], &[]);
    assert!(mk_real.status.success());
    let mkdocs_after = fs::read_to_string(&mkdocs_path).unwrap();
    assert!(mkdocs_after.contains("!!python/name:material.extensions.emoji.twemoji"));
    assert!(mkdocs_after.contains("# Navigation tree"));
    assert!(mkdocs_after.contains("theme:\n  name: material"));
    assert!(mkdocs_after.contains(
        "      - Almond Biscotti: cookies-and-bars/almond-biscotti.md\n      - Date Brownies: cookies-and-bars/date-brownies.md\n      - Snickerdoodles: cookies-and-bars/snickerdoodles.md"
    ));
    assert!(mkdocs_after.contains(
        "          - Almond Butter: ingredients/butter/almond-butter.md\n          - Clarified Butter: ingredients/butter/clarified-butter.md\n          - Ghee: ingredients/butter/ghee.md"
    ));
    assert!(mkdocs_after.contains("      - Key Lime Pie: desserts/pie/key-lime-pie.md"));

    let mk_rerun = run_cli(bin, Some(dir.path()), &[], &[]);
    assert!(mk_rerun.status.success());
    assert_eq!(fs::read_to_string(&mkdocs_path).unwrap(), mkdocs_after);

    // 3. Doctor validates nav_file (ok on valid file, error on missing/invalid file)
    let doc_ok = run_cli(bin, Some(dir.path()), &["doctor", "--json"], &[]);
    assert!(doc_ok.status.success());
    let ok_json: Value = serde_json::from_slice(&doc_ok.stdout).unwrap();
    assert_eq!(ok_json["healthy"], true);
    assert!(
        ok_json["checks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["category"] == "nav_file" && c["severity"] == "ok")
    );

    let doc_bad = run_cli(
        bin,
        Some(dir.path()),
        &["--nav-file", "missing.toml", "doctor", "--json"],
        &[],
    );
    assert!(!doc_bad.status.success());
    let bad_json: Value = serde_json::from_slice(&doc_bad.stdout).unwrap();
    assert_eq!(bad_json["healthy"], false);
    assert!(
        bad_json["checks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["category"] == "nav_file" && c["severity"] == "error")
    );
}

#[test]
fn regression_wave1_exit_nonzero_on_broken_template() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };
    let dir = TempDir::new("wave1_broken_tpl");
    let recipe = dir.path().join("Recipe.cook");
    let bad_tpl = dir.path().join("bad.gotmpl");
    fs::write(&recipe, "Boil @water{1%l}.\n").unwrap();
    fs::write(&bad_tpl, "{{ if .Broken").unwrap();

    let out = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            &dir.path().to_string_lossy(),
            "-t",
            "bad.gotmpl",
            "-d",
            &recipe.to_string_lossy(),
        ],
        &[],
    );
    assert!(
        !out.status.success(),
        "expected non-zero exit for broken template; stdout={} stderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn regression_wave1_local_config_beats_home_config() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };
    let dir = TempDir::new("wave1_cfg_order");
    let fake_home = dir.path().join("home");
    let work_dir = dir.path().join("work");
    fs::create_dir_all(fake_home.join(".config")).unwrap();
    fs::create_dir_all(&work_dir).unwrap();

    fs::write(fake_home.join(".config/.cookdocs.toml"), "word_wrap = 42\n").unwrap();
    fs::write(work_dir.join(".cookdocs.toml"), "word_wrap = 77\n").unwrap();
    fs::write(work_dir.join("Toast.cook"), "Toast @bread{1%slice}.\n").unwrap();

    let mut cmd = Command::new(bin);
    cmd.current_dir(&work_dir).args(["--dry-run", "--jsonify"]);
    for (k, _) in std::env::vars() {
        if k.starts_with("COOK_DOCS_") {
            cmd.env_remove(k);
        }
    }
    cmd.env_remove("HOME").env_remove("USERPROFILE");
    #[cfg(windows)]
    cmd.env("USERPROFILE", &fake_home);
    #[cfg(not(windows))]
    cmd.env("HOME", &fake_home);

    let out = cmd.output().unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let parsed: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(parsed["Config"]["WordWrap"], 77);
}

#[test]
fn regression_wave1_missing_secondary_template_does_not_duplicate() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };
    let dir = TempDir::new("wave1_partial_tpl");
    let recipe = dir.path().join("Recipe.cook");
    fs::write(&recipe, "Boil @water{1%l}.\n").unwrap();
    fs::write(
        dir.path().join("recipe.md.gotmpl"),
        "# {{ .Info.RecipeName }}\n",
    )
    .unwrap();

    let out = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            &dir.path().to_string_lossy(),
            "-t",
            "recipe.md.gotmpl,missing.gotmpl",
            "-d",
            &recipe.to_string_lossy(),
        ],
        &[],
    );
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let heading_count = stdout.lines().filter(|l| l.starts_with("# ")).count();
    assert_eq!(
        heading_count, 1,
        "expected exactly one H1 heading, got:\n{stdout}"
    );
}

#[test]
fn regression_wave1_invalid_word_wrap_and_bool_env_exit_nonzero() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };
    let dir = TempDir::new("wave1_invalid_cfg");
    let recipe = dir.path().join("Recipe.cook");
    fs::write(&recipe, "Boil @water{1%l}.\n").unwrap();

    let bad_wrap = run_cli(
        bin,
        Some(dir.path()),
        &["--word-wrap", "notanumber", "-d", &recipe.to_string_lossy()],
        &[],
    );
    assert!(!bad_wrap.status.success());
    let wrap_stderr = String::from_utf8_lossy(&bad_wrap.stderr);
    assert!(
        wrap_stderr.contains("word_wrap"),
        "expected word_wrap in stderr: {wrap_stderr}"
    );

    let bad_env = run_cli(
        bin,
        Some(dir.path()),
        &["-d", &recipe.to_string_lossy()],
        &[("COOK_DOCS_MERGE", "yes")],
    );
    assert!(!bad_env.status.success());
    let env_stderr = String::from_utf8_lossy(&bad_env.stderr);
    assert!(
        env_stderr.contains("COOK_DOCS_MERGE"),
        "expected COOK_DOCS_MERGE in stderr: {env_stderr}"
    );
}

#[test]
fn regression_wave2_merge_refs_preamble_frontmatter_and_fences() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };
    let dir = TempDir::new("wave2_merge");
    let cook_dir = dir.path().join("cook");
    let out_dir = dir.path().join("docs");
    fs::create_dir_all(&cook_dir).unwrap();
    fs::create_dir_all(&out_dir).unwrap();

    fs::write(
        cook_dir.join("Pie.cook"),
        "---\ntags:\n  - bread\n  - dessert\n---\nBake @apples{2}.\n",
    )
    .unwrap();
    fs::write(
        cook_dir.join("recipe.md.gotmpl"),
        "---\ncomments: true\ntags:\n  - bread\n  - dessert\n---\n# {{ .Info.RecipeName }}\n\n![{{ .Info.RecipeName }}][1]{ loading=lazy }\n\n## :salt: Ingredients\n\n- 2 apples\n\n[1]: <./assets/images/pie.webp>\n",
    )
    .unwrap();
    let existing_md = out_dir.join("pie.md");
    fs::write(
        &existing_md,
        "---\nrating: 5\ncomments: false\ntags:\n  - Bread\n---\n\n# 🥧 Pie\n\nFamily intro note.\n\n## :salt: Ingredients\n\n- 1 apple\n\n## :memo: Notes\n\n```markdown\n!!! note\n    inside fence\n\n\nkeep blank\n```\n\n## :link: Source\n\n- [Grandma's Pie][1]\n\n[1]: <https://example.com/pie>\n",
    )
    .unwrap();

    let out = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            &cook_dir.to_string_lossy(),
            "-o",
            &out_dir.to_string_lossy(),
            "--merge",
        ],
        &[],
    );
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let merged = fs::read_to_string(&existing_md).unwrap();
    assert!(merged.contains("comments: false"), "merged:\n{merged}");
    assert!(!merged.contains("comments: true"), "merged:\n{merged}");
    assert!(
        merged.find("rating: 5").unwrap() < merged.find("comments: false").unwrap(),
        "merged:\n{merged}"
    );
    assert!(merged.contains("  - Bread"), "merged:\n{merged}");
    assert!(!merged.contains("  - bread"), "merged:\n{merged}");
    assert!(merged.contains("# 🥧 Pie"), "merged:\n{merged}");
    assert!(merged.contains("Family intro note."), "merged:\n{merged}");
    assert!(
        merged.contains("!!! note\n    inside fence\n\n\nkeep blank"),
        "merged:\n{merged}"
    );
    assert!(merged.contains("- [Grandma's Pie][2]"), "merged:\n{merged}");
    assert!(
        merged.contains("[2]: <https://example.com/pie>"),
        "merged:\n{merged}"
    );
    assert!(
        merged.contains("[1]: <./assets/images/pie.webp>"),
        "merged:\n{merged}"
    );
}

#[test]
fn regression_wave2_corrupt_jpeg_falls_back_in_markdown_link() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };
    let dir = TempDir::new("wave2_corrupt_jpg");
    let cook_dir = dir.path().join("cook");
    let out_dir = dir.path().join("docs");
    let assets_dir = dir.path().join("docs/assets/images");
    fs::create_dir_all(&cook_dir).unwrap();

    fs::write(cook_dir.join("Pie.cook"), "Bake @apples{2}.\n").unwrap();
    fs::write(cook_dir.join("Pie.jpg"), b"corrupt-jpeg-bytes").unwrap();
    fs::write(
        cook_dir.join("recipe.md.gotmpl"),
        "# {{ .Info.RecipeName }}\n\n![{{ .Info.RecipeName }}](assets/images/{{ .Info.ImageSlug }})\n",
    )
    .unwrap();

    let out = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            &cook_dir.to_string_lossy(),
            "-o",
            &out_dir.to_string_lossy(),
            "--assets-dir",
            &assets_dir.to_string_lossy(),
            "--convert-images",
            "webp",
        ],
        &[],
    );
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let md = fs::read_to_string(out_dir.join("pie.md")).unwrap();
    assert!(
        md.contains("assets/images/pie.jpg"),
        "expected fallback .jpg link in:\n{md}"
    );
    assert!(
        !md.contains("assets/images/pie.webp"),
        "unexpected broken .webp link in:\n{md}"
    );
    assert!(assets_dir.join("pie.jpg").is_file());
    assert!(!assets_dir.join("pie.webp").exists());
}

#[test]
fn regression_wave2_webp_mtime_skip_and_force_override() {
    use std::time::{Duration, SystemTime};

    let Some(bin) = bin_if_runnable() else {
        return;
    };
    const TINY_JPEG: &[u8] = &[
        0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, 0x4A, 0x46, 0x49, 0x46, 0x00, 0x01, 0x01, 0x01, 0x00,
        0x48, 0x00, 0x48, 0x00, 0x00, 0xFF, 0xDB, 0x00, 0x43, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
        0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
        0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
        0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
        0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
        0xC0, 0x00, 0x0B, 0x08, 0x00, 0x01, 0x00, 0x01, 0x01, 0x01, 0x11, 0x00, 0xFF, 0xC4, 0x00,
        0x14, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x09, 0xFF, 0xC4, 0x00, 0x14, 0x10, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xDA, 0x00, 0x08,
        0x01, 0x01, 0x00, 0x00, 0x3F, 0x00, 0xD2, 0xCF, 0x20, 0xFF, 0xD9,
    ];

    let dir = TempDir::new("wave2_mtime_skip");
    let cook_dir = dir.path().join("cook");
    let out_dir = dir.path().join("docs");
    let assets_dir = dir.path().join("docs/assets/images");
    fs::create_dir_all(&cook_dir).unwrap();
    fs::create_dir_all(&assets_dir).unwrap();

    let t_old = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    let t_new = t_old + Duration::from_secs(120);

    fs::write(cook_dir.join("Pie.cook"), "Bake @apples{2}.\n").unwrap();
    let jpg_path = cook_dir.join("Pie.jpg");
    fs::write(&jpg_path, TINY_JPEG).unwrap();
    fs::File::options()
        .write(true)
        .open(&jpg_path)
        .unwrap()
        .set_modified(t_old)
        .unwrap();

    let webp_path = assets_dir.join("pie.webp");
    fs::write(&webp_path, b"MARKER-UP-TO-DATE").unwrap();
    fs::File::options()
        .write(true)
        .open(&webp_path)
        .unwrap()
        .set_modified(t_new)
        .unwrap();

    let out = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            &cook_dir.to_string_lossy(),
            "-o",
            &out_dir.to_string_lossy(),
            "--assets-dir",
            &assets_dir.to_string_lossy(),
            "--convert-images",
            "webp",
        ],
        &[],
    );
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(fs::read(&webp_path).unwrap(), b"MARKER-UP-TO-DATE");

    let has_cwebp = Command::new("cwebp")
        .arg("-version")
        .output()
        .is_ok_and(|o| o.status.success());
    if has_cwebp {
        let out_force = run_cli(
            bin,
            Some(dir.path()),
            &[
                "-c",
                &cook_dir.to_string_lossy(),
                "-o",
                &out_dir.to_string_lossy(),
                "--assets-dir",
                &assets_dir.to_string_lossy(),
                "--convert-images",
                "webp",
                "--force",
            ],
            &[],
        );
        assert!(
            out_force.status.success(),
            "stderr: {}",
            String::from_utf8_lossy(&out_force.stderr)
        );
        let forced_bytes = fs::read(&webp_path).unwrap();
        assert!(forced_bytes.len() >= 12);
        assert_eq!(&forced_bytes[..4], b"RIFF");
        assert_eq!(&forced_bytes[8..12], b"WEBP");
    }
}

#[test]
fn regression_wave3_timers_metadata_images_ingredients_and_cookware() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };
    let dir = TempDir::new("wave3_all");
    let cook_dir = dir.path().join("cook");
    let out_dir = dir.path().join("docs");
    let cake_dir = cook_dir.join("desserts/cake");
    fs::create_dir_all(&cake_dir).unwrap();

    // 1. #95 & #101: ranges, fractions, seconds, abbreviations, and mixed case in timers
    let timers_cook = cook_dir.join("Timers.cook");
    fs::write(
        &timers_cook,
        "Cook for ~{5-10%minutes}, rest ~{1/3%hour}, sear ~{30%seconds}, simmer ~{10%mins}, roast ~{1%hr}, and cool ~{5%Minutes}.\n",
    )
    .unwrap();
    let out_timers = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            &cook_dir.to_string_lossy(),
            "-d",
            &timers_cook.to_string_lossy(),
        ],
        &[],
    );
    assert!(out_timers.status.success());
    let timers_md = String::from_utf8_lossy(&out_timers.stdout);
    assert!(
        timers_md.contains("Cook for 5-10 minutes, rest 1/3 hour, sear 30 seconds"),
        "timers_md:\n{timers_md}"
    );
    assert!(
        !timers_md.contains("0.333333"),
        "raw fraction float leaked:\n{timers_md}"
    );
    // 10 + 20 + 0.5 + 10 + 60 + 5 = 105.5 min ≈ 1 hour 46 minutes
    assert!(
        timers_md.contains("1 hour 46 minutes"),
        "expected summed total time in:\n{timers_md}"
    );

    // 2. #96: metadata and comments built-in templates emit real newlines
    let meta_tpl = cook_dir.join("meta.gotmpl");
    fs::write(
        &meta_tpl,
        "{{ template \"cook.metadataSection\" . }}\n{{ template \"cook.commentsSection\" . }}\n",
    )
    .unwrap();
    let meta_cook = cook_dir.join("Meta.cook");
    fs::write(
        &meta_cook,
        "---\ntitle: Test Meta\nserves: 4\n---\nBoil @water{1%l}.\n",
    )
    .unwrap();
    let out_meta = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            &cook_dir.to_string_lossy(),
            "-t",
            "meta.gotmpl",
            "-d",
            &meta_cook.to_string_lossy(),
        ],
        &[],
    );
    assert!(out_meta.status.success());
    let meta_md = String::from_utf8_lossy(&out_meta.stdout);
    assert!(
        meta_md.contains("## Metadata\n\n- "),
        "expected real newline in:\n{meta_md}"
    );
    assert!(
        !meta_md.contains(r"\n- "),
        "unexpected literal \\n in:\n{meta_md}"
    );

    // 3. #97, #98, #99: nested RelRoot/ImageSlug, ungated toGrams/linkRecipe, cookware quantities
    fs::write(cook_dir.join("Pesto.cook"), "Blend @basil{2%cups}.\n").unwrap();
    let choc_cook = cake_dir.join("Choc Cake.cook");
    fs::write(cake_dir.join("Choc Cake.jpg"), b"placeholder-jpg").unwrap();
    fs::write(
        &choc_cook,
        "Mix @butter{8%oz}, @flour{1%lbs}, and @pesto{2%tbsp} in #skillet{large}, #bowl, and #pot{2}.\n",
    )
    .unwrap();
    let out_cake = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            &cook_dir.to_string_lossy(),
            "-o",
            &out_dir.to_string_lossy(),
            "--convert-images",
            "webp",
            "-d",
            &choc_cook.to_string_lossy(),
        ],
        &[],
    );
    assert!(out_cake.status.success());
    let cake_md = String::from_utf8_lossy(&out_cake.stdout);
    assert!(
        cake_md.contains("![Choc Cake](../../assets/images/choc-cake.webp){ loading=lazy }"),
        "cake_md:\n{cake_md}"
    );
    assert!(
        cake_md.contains("- 8 oz (227 g) butter"),
        "cake_md:\n{cake_md}"
    );
    assert!(
        cake_md.contains("- 1 lbs (454 g) flour"),
        "cake_md:\n{cake_md}"
    );
    assert!(
        cake_md.contains("- 2 tbsp [pesto](../../pesto.md)"),
        "cake_md:\n{cake_md}"
    );
    assert!(cake_md.contains("- large skillet\n"), "cake_md:\n{cake_md}");
    assert!(cake_md.contains("- bowl\n"), "cake_md:\n{cake_md}");
    assert!(cake_md.contains("- 2 pot\n"), "cake_md:\n{cake_md}");
}

#[test]
fn regression_wave4_negation_flags_jobs_and_json_array() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };
    let dir = TempDir::new("wave4_cli");
    let cook_dir = dir.path().join("cook");
    let out_dir = dir.path().join("docs");
    fs::create_dir_all(&cook_dir).unwrap();
    fs::create_dir_all(&out_dir).unwrap();

    let nav_path = dir.path().join("zensical.toml");
    let nav_orig = "[project]\nname = \"Test\"\nnav = [{ \"Home\" = \"index.md\" }]\n";
    fs::write(&nav_path, nav_orig).unwrap();

    let cfg_path = dir.path().join(".cookdocs.toml");
    fs::write(
        &cfg_path,
        format!(
            "dry_run = true\nmerge = true\nlink_in_steps = true\nnav_file = {:?}\n",
            nav_path
        ),
    )
    .unwrap();

    fs::write(cook_dir.join("Toast.cook"), "Toast @bread{2%slices}.\n").unwrap();
    let out_md = out_dir.join("toast.md");
    fs::write(&out_md, "# Toast\n\n## Custom\n\nOld custom section.\n").unwrap();

    // Negation flags override config defaults & --jobs 2 writes file without touching nav
    let out = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-C",
            &cfg_path.to_string_lossy(),
            "-c",
            &cook_dir.to_string_lossy(),
            "-o",
            &out_dir.to_string_lossy(),
            "--no-dry-run",
            "--no-merge",
            "--no-link-in-steps",
            "--no-nav-sync",
            "--jobs",
            "2",
        ],
        &[],
    );
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let written = fs::read_to_string(&out_md).unwrap();
    assert!(!written.contains("Old custom section."));
    assert_eq!(fs::read_to_string(&nav_path).unwrap(), nav_orig);

    // Invalid --jobs 0 exits non-zero
    let bad_jobs = run_cli(
        bin,
        Some(dir.path()),
        &["-c", &cook_dir.to_string_lossy(), "--jobs", "0"],
        &[],
    );
    assert!(!bad_jobs.status.success());

    // --jsonify on 1 recipe emits object; --json-array / COOK_DOCS_JSON_ARRAY emits array
    let j_obj = run_cli(
        bin,
        Some(dir.path()),
        &["-c", &cook_dir.to_string_lossy(), "--jsonify"],
        &[],
    );
    assert!(j_obj.status.success());
    let val_obj: Value = serde_json::from_slice(&j_obj.stdout).unwrap();
    assert!(val_obj.is_object(), "expected single object: {val_obj}");

    let j_arr = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            &cook_dir.to_string_lossy(),
            "--jsonify",
            "--json-array",
        ],
        &[],
    );
    assert!(j_arr.status.success());
    let val_arr: Value = serde_json::from_slice(&j_arr.stdout).unwrap();
    assert_eq!(val_arr.as_array().map(|a| a.len()), Some(1));

    let j_env = run_cli(
        bin,
        Some(dir.path()),
        &["-c", &cook_dir.to_string_lossy(), "--jsonify"],
        &[("COOK_DOCS_JSON_ARRAY", "true")],
    );
    assert!(j_env.status.success());
    let val_env: Value = serde_json::from_slice(&j_env.stdout).unwrap();
    assert_eq!(val_env.as_array().map(|a| a.len()), Some(1));

    // Empty dir with --json-array emits []
    let empty_dir = dir.path().join("empty");
    fs::create_dir_all(&empty_dir).unwrap();
    let j_empty = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            &empty_dir.to_string_lossy(),
            "--jsonify",
            "--json-array",
        ],
        &[],
    );
    assert!(j_empty.status.success());
    let val_empty: Value = serde_json::from_slice(&j_empty.stdout).unwrap();
    assert_eq!(val_empty, serde_json::json!([]));
}

#[test]
fn regression_wave4_sections_notes_comments_prep_notes_and_metadata_aliases() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };
    let dir = TempDir::new("wave4_lang_meta");
    let cook_dir = dir.path().join("cook");
    fs::create_dir_all(&cook_dir).unwrap();

    let cfg_path = dir.path().join(".cookdocs.toml");
    fs::write(&cfg_path, "[metadata_aliases]\nserves = [\"yield\"]\n").unwrap();

    let recipe_path = cook_dir.join("Pie.cook");
    fs::write(
        &recipe_path,
        "\
---
Serving Size: 4
total_time: 45 min
---
> Rest dough overnight.

== Dough ==
Mix @flour{2%cups} and @onion{1}(diced). -- keep cold

== Filling ==
Simmer @apples{4}(peeled) [- or pears -] for ~{15%minutes}.
",
    )
    .unwrap();

    let out_md = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-C",
            &cfg_path.to_string_lossy(),
            "-c",
            &cook_dir.to_string_lossy(),
            "-d",
        ],
        &[],
    );
    assert!(out_md.status.success());
    let md = String::from_utf8_lossy(&out_md.stdout);
    assert!(md.contains("| 4 | 45 min |"), "md:\n{md}");
    assert!(md.contains("- 1 onion, diced\n"), "md:\n{md}");
    assert!(md.contains("### Dough\n\n#### Step 1\n\n"), "md:\n{md}");
    assert!(md.contains("### Filling\n\n#### Step 1\n\n"), "md:\n{md}");
    assert!(
        md.contains("## :memo: Notes\n\nRest dough overnight."),
        "md:\n{md}"
    );

    let out_json = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-C",
            &cfg_path.to_string_lossy(),
            "-c",
            &cook_dir.to_string_lossy(),
            "--jsonify",
        ],
        &[],
    );
    assert!(out_json.status.success());
    let parsed: Value = serde_json::from_slice(&out_json.stdout).unwrap();
    assert_eq!(
        parsed["Notes"],
        serde_json::json!(["Rest dough overnight."])
    );
    assert_eq!(parsed["Sections"][1]["Name"], "Dough");
    assert_eq!(
        parsed["Steps"][0]["Comments"],
        serde_json::json!(["keep cold"])
    );
    assert_eq!(
        parsed["Steps"][1]["Comments"],
        serde_json::json!(["or pears"])
    );
    assert_eq!(parsed["Steps"][0]["Ingredients"][1]["Note"], "diced");
}

#[test]
fn regression_wave5_nav_audit_prune_move_and_doctor_filters() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };
    let dir = TempDir::new("wave5_nav_doc");
    let cook_dir = dir.path().join("cook");
    let docs_dir = dir.path().join("docs");
    fs::create_dir_all(cook_dir.join("pastries")).unwrap();
    fs::create_dir_all(docs_dir.join("breads")).unwrap();
    fs::create_dir_all(docs_dir.join("pastries")).unwrap();
    fs::write(docs_dir.join("index.md"), "# Home\n").unwrap();
    fs::write(docs_dir.join("pastries/brioche.md"), "# Brioche\n").unwrap();

    // Legacy `>>` warning + unmapped emoji
    fs::write(
        cook_dir.join("pastries/Brioche.cook"),
        ">> serves: 6\nMix @mystery{1%cup} in #oddpan{1}.\n",
    )
    .unwrap();
    let emoji_path = dir.path().join("emoji.yaml");
    fs::write(
        &emoji_path,
        "emoji:\n  ingredients:\n    - salt:\n        - salt\n",
    )
    .unwrap();

    let nav_path = dir.path().join("zensical.toml");
    fs::write(
        &nav_path,
        r#"[project]
name = "Recipes"
docs_dir = "docs"
nav = [
  { "Home" = "index.md" },
  { "Breads" = [
    { "Brioche" = "breads/brioche.md" },
    { "Ghost" = "breads/ghost.md" },
  ] },
  { "Pastries" = [] },
]
"#,
    )
    .unwrap();

    // 1. doctor --only nav flags broken & missing entries
    let doc_nav = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            &cook_dir.to_string_lossy(),
            "-o",
            &docs_dir.to_string_lossy(),
            "--nav-file",
            &nav_path.to_string_lossy(),
            "doctor",
            "--only",
            "nav",
            "--json",
        ],
        &[],
    );
    assert!(!doc_nav.status.success());
    let nav_json: Value = serde_json::from_slice(&doc_nav.stdout).unwrap();
    assert!(
        nav_json["checks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["category"] == "nav" && c["details"]["kind"] == "broken")
    );
    assert!(
        nav_json["checks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["category"] == "nav" && c["details"]["kind"] == "missing")
    );

    // 2. Render with --prune-nav moves Brioche to Pastries and removes Ghost
    let render = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            &cook_dir.to_string_lossy(),
            "-o",
            &docs_dir.to_string_lossy(),
            "--nav-file",
            &nav_path.to_string_lossy(),
            "--prune-nav",
        ],
        &[],
    );
    assert!(
        render.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&render.stderr)
    );
    let nav_after = fs::read_to_string(&nav_path).unwrap();
    assert!(
        !nav_after.contains("breads/brioche.md"),
        "stale moved entry remained:\n{nav_after}"
    );
    assert!(
        !nav_after.contains("breads/ghost.md"),
        "broken entry not pruned:\n{nav_after}"
    );
    assert!(
        nav_after.contains("pastries/brioche.md"),
        "moved entry missing:\n{nav_after}"
    );
    assert!(nav_after.contains("index.md"));

    // 3. doctor --ignore-warnings and --ignore-rule deprecated_metadata_syntax exit 0
    let doc_ign = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            &cook_dir.to_string_lossy(),
            "doctor",
            "--only",
            "syntax",
            "--strict",
            "--ignore-warnings",
            "--json",
        ],
        &[],
    );
    assert!(
        doc_ign.status.success(),
        "expected exit 0 with --ignore-warnings: {}",
        String::from_utf8_lossy(&doc_ign.stdout)
    );

    let doc_rule = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            &cook_dir.to_string_lossy(),
            "doctor",
            "--only",
            "syntax",
            "--strict",
            "--ignore-rule",
            "deprecated_metadata_syntax",
            "--json",
        ],
        &[],
    );
    assert!(
        doc_rule.status.success(),
        "expected exit 0 ignoring deprecated_metadata_syntax: {}",
        String::from_utf8_lossy(&doc_rule.stdout)
    );

    // 4. --strict-only emojis fails on unmapped emojis while syntax-only passes when not strict
    let doc_strict_emojis = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            &cook_dir.to_string_lossy(),
            "--emoji-file",
            &emoji_path.to_string_lossy(),
            "doctor",
            "--only",
            "syntax,emojis",
            "--strict-only",
            "emojis",
            "--json",
        ],
        &[],
    );
    assert!(!doc_strict_emojis.status.success());
    let emoji_json: Value = serde_json::from_slice(&doc_strict_emojis.stdout).unwrap();
    let emoji_chk = emoji_json["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["category"] == "recipe_emojis")
        .unwrap();
    assert_eq!(
        emoji_chk["details"]["unmapped_ingredients"],
        serde_json::json!(["mystery"])
    );
}

#[test]
fn test_recipe_examples_render_and_pass_doctor() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let examples_dir = manifest_dir.join("recipe-examples");

    // 1. Dry-run renders all example recipes, including the custom template override
    let dry_run = run_cli(
        bin,
        Some(&manifest_dir),
        &["-c", &examples_dir.to_string_lossy(), "--dry-run"],
        &[],
    );
    assert!(
        dry_run.status.success(),
        "dry-run failed: {}",
        String::from_utf8_lossy(&dry_run.stderr)
    );
    let stdout = String::from_utf8_lossy(&dry_run.stdout);
    assert!(
        stdout.contains("Neapolitan Pizza"),
        "missing Neapolitan Pizza output:\n{}",
        stdout
    );
    assert!(
        stdout.contains("Garlic Butter Pasta"),
        "missing Garlic Butter Pasta output:\n{}",
        stdout
    );
    assert!(
        stdout.contains("Sourdough Pancakes"),
        "missing Sourdough Pancakes output:\n{}",
        stdout
    );
    assert!(
        stdout.contains("Custom Template"),
        "missing custom template callout:\n{}",
        stdout
    );

    // 2. Doctor syntax check passes in strict mode
    let doc = run_cli(
        bin,
        Some(&manifest_dir),
        &[
            "-c",
            &examples_dir.to_string_lossy(),
            "doctor",
            "--check-recipes",
            "--only",
            "syntax",
            "--strict",
        ],
        &[],
    );
    assert!(
        doc.status.success(),
        "doctor syntax check failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&doc.stdout),
        String::from_utf8_lossy(&doc.stderr)
    );
}

#[test]
fn regression_wave3_nav_subcommand_and_doctor_rules() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };

    let dir = TempDir::new("wave3_nav_cli");
    let cook = dir.path().join("cook");
    let docs = dir.path().join("docs");
    fs::create_dir_all(cook.join("breads")).unwrap();
    fs::create_dir_all(docs.join("breads")).unwrap();
    fs::create_dir_all(docs.join("notes")).unwrap();

    fs::write(
        cook.join("breads/Sourdough.cook"),
        "---\nservings: 2 loaves\n---\nMix @flour{1%}.\n",
    )
    .unwrap();
    fs::write(cook.join("breads/Rye.cook"), "Bake @flour{500%g}.\n").unwrap();
    fs::write(docs.join("breads/sourdough.md"), "# Sourdough\n").unwrap();
    fs::write(docs.join("breads/rye.md"), "# Rye\n").unwrap();
    fs::write(docs.join("notes/unlinked.md"), "# Unlinked\n").unwrap();

    let nav_path = dir.path().join("zensical.toml");
    let nav_src = "\
[project]
docs_dir = \"docs\"
nav = [
  { Breads = [
    { Sourdough = \"breads/sourdough.md\" },
    { Sourdough = \"breads/sourdough.md\" },
    { Ghost = \"breads/ghost.md\" },
  ] },
]
";
    fs::write(&nav_path, nav_src).unwrap();

    let base_args = [
        "-c",
        &cook.to_string_lossy(),
        "-o",
        &docs.to_string_lossy(),
        "--nav-file",
        &nav_path.to_string_lossy(),
    ];

    // 1. doctor --only syntax emits distinct cooklang-rs rules (#124)
    let doc_syntax = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            &cook.to_string_lossy(),
            "doctor",
            "--only",
            "syntax",
            "--json",
        ],
        &[],
    );
    assert!(doc_syntax.status.success());
    let syntax_json: serde_json::Value = serde_json::from_slice(&doc_syntax.stdout).unwrap();
    let syntax_rules: Vec<&str> = syntax_json["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|c| c["details"]["rule"].as_str())
        .collect();
    assert!(
        syntax_rules.contains(&"unsupported_metadata_value"),
        "syntax_rules: {syntax_rules:?}"
    );
    assert!(
        syntax_rules.contains(&"empty_quantity_unit"),
        "syntax_rules: {syntax_rules:?}"
    );

    // 2. doctor --only nav with nav_missing ignored, nav_duplicate strict, --include-unbacked-docs (#121)
    let doc_nav = run_cli(
        bin,
        Some(dir.path()),
        &[
            base_args[0],
            base_args[1],
            base_args[2],
            base_args[3],
            base_args[4],
            base_args[5],
            "doctor",
            "--only",
            "nav",
            "--ignore-rule",
            "nav_missing",
            "--strict-only",
            "nav_duplicate",
            "--include-unbacked-docs",
            "--json",
        ],
        &[],
    );
    assert!(!doc_nav.status.success());
    let nav_doc_json: serde_json::Value = serde_json::from_slice(&doc_nav.stdout).unwrap();
    assert!(nav_doc_json["checks"].as_array().unwrap().iter().any(|c| {
        c["details"]["rule"] == "nav_unbacked" && c["details"]["rel_path"] == "notes/unlinked.md"
    }));
    assert!(
        !nav_doc_json["checks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["details"]["rule"] == "nav_missing")
    );

    // 3. nav audit --strict --include-unbacked-docs --json (#119)
    let audit_out = run_cli(
        bin,
        Some(dir.path()),
        &[
            base_args[0],
            base_args[1],
            base_args[2],
            base_args[3],
            base_args[4],
            base_args[5],
            "nav",
            "audit",
            "--strict",
            "--include-unbacked-docs",
            "--json",
        ],
        &[],
    );
    assert!(!audit_out.status.success());
    let audit_json: serde_json::Value = serde_json::from_slice(&audit_out.stdout).unwrap();
    assert_eq!(audit_json["healthy"], false);
    assert_eq!(audit_json["broken_entries"].as_array().unwrap().len(), 1);
    assert_eq!(audit_json["duplicate_entries"].as_array().unwrap().len(), 1);
    assert_eq!(audit_json["missing_entries"].as_array().unwrap().len(), 1);
    assert_eq!(
        audit_json["unbacked_docs"],
        serde_json::json!(["notes/unlinked.md"])
    );

    // 4. nav dedupe --dry-run does not modify file; real dedupe removes dup
    let dedupe_dry = run_cli(
        bin,
        Some(dir.path()),
        &[
            "--dry-run",
            base_args[4],
            base_args[5],
            "nav",
            "dedupe",
            "--json",
        ],
        &[],
    );
    assert!(dedupe_dry.status.success());
    assert_eq!(fs::read_to_string(&nav_path).unwrap(), nav_src);

    let dedupe_out = run_cli(
        bin,
        Some(dir.path()),
        &[base_args[4], base_args[5], "nav", "dedupe", "--json"],
        &[],
    );
    assert!(dedupe_out.status.success());
    let dedupe_json: serde_json::Value = serde_json::from_slice(&dedupe_out.stdout).unwrap();
    assert_eq!(dedupe_json["modified"], true);

    // 5. nav prune --dry-run keeps ghost; real prune removes ghost
    let prune_dry = run_cli(
        bin,
        Some(dir.path()),
        &[
            "--dry-run",
            base_args[4],
            base_args[5],
            "nav",
            "prune",
            "--json",
        ],
        &[],
    );
    assert!(prune_dry.status.success());
    assert!(fs::read_to_string(&nav_path).unwrap().contains("ghost.md"));

    let prune_out = run_cli(
        bin,
        Some(dir.path()),
        &[base_args[4], base_args[5], "nav", "prune", "--json"],
        &[],
    );
    assert!(prune_out.status.success());
    assert!(!fs::read_to_string(&nav_path).unwrap().contains("ghost.md"));

    // 6. nav sync --prune adds missing Rye without rendering Markdown
    let sync_out = run_cli(
        bin,
        Some(dir.path()),
        &[
            base_args[0],
            base_args[1],
            base_args[2],
            base_args[3],
            base_args[4],
            base_args[5],
            "nav",
            "sync",
            "--prune",
            "--json",
        ],
        &[],
    );
    assert!(
        sync_out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&sync_out.stderr)
    );
    let final_nav = fs::read_to_string(&nav_path).unwrap();
    assert!(final_nav.contains("breads/rye.md"), "{final_nav}");
    assert_eq!(final_nav.matches("breads/sourdough.md").count(), 1);
    assert!(!final_nav.contains("ghost.md"));
}

#[test]
fn regression_wave4_optimize_png_doctor_flags_and_level() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };

    let dir = TempDir::new("wave4_png_cli");
    let cook = dir.path().join("cook");
    fs::create_dir_all(&cook).unwrap();
    fs::write(cook.join("Soup.cook"), "Boil @water{1%cup}.\n").unwrap();
    let cfg_path = dir.path().join(".cookdocs.toml");
    fs::write(
        &cfg_path,
        "optimize_png = true\noptimize_png_level = 3\nprune_nav = true\n",
    )
    .unwrap();

    // 1. doctor --json emits optimize_png check when optimize_png = true
    let doc_on = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-C",
            &cfg_path.to_string_lossy(),
            "-c",
            &cook.to_string_lossy(),
            "doctor",
            "--json",
        ],
        &[],
    );
    assert!(doc_on.status.success());
    let json_on: serde_json::Value = serde_json::from_slice(&doc_on.stdout).unwrap();
    assert!(
        json_on["checks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["category"] == "optimize_png"),
        "expected optimize_png check: {json_on}"
    );

    // 2. --no-optimize-png disables optimize_png check
    let doc_off = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-C",
            &cfg_path.to_string_lossy(),
            "-c",
            &cook.to_string_lossy(),
            "--no-optimize-png",
            "--no-prune-nav",
            "--optimize-png-level",
            "4",
            "doctor",
            "--json",
        ],
        &[],
    );
    assert!(doc_off.status.success());
    let json_off: serde_json::Value = serde_json::from_slice(&doc_off.stdout).unwrap();
    assert!(
        !json_off["checks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["category"] == "optimize_png"),
        "optimize_png check should be omitted with --no-optimize-png: {json_off}"
    );

    // 3. Invalid --optimize-png-level fails non-zero
    let bad = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            &cook.to_string_lossy(),
            "--optimize-png-level",
            "9",
            "-d",
        ],
        &[],
    );
    assert!(!bad.status.success());
}

#[test]
fn regression_wave5_ingredient_aliases_cross_linking() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };

    let dir = TempDir::new("wave5_ing_aliases_cli");
    let cook = dir.path().join("cook");
    let docs = dir.path().join("docs");
    fs::create_dir_all(cook.join("sauces")).unwrap();
    fs::create_dir_all(cook.join("mains")).unwrap();

    fs::write(
        cook.join("sauces/Vegetarian Terasi.cook"),
        "Toast @terasi{1%tsp} substitute with @miso{1%tbsp}.\n",
    )
    .unwrap();
    fs::write(
        cook.join("sauces/Cashew Crema.cook"),
        "Blend @cashews{1%cup}.\n",
    )
    .unwrap();
    fs::write(
        cook.join("mains/Nasi Goreng.cook"),
        "Fry @shrimp paste{1%tsp} and drizzle @cashew cream{2%tbsp}.\n",
    )
    .unwrap();

    let cfg_path = dir.path().join(".cookdocs.toml");
    fs::write(
        &cfg_path,
        "\
link_dirs = [\"sauces\"]
link_in_steps = true

[ingredient_aliases]
\"vegetarian terasi\" = [\"terasi\", \"shrimp paste\"]
\"cashew-crema\" = [\"cashew cream\"]
",
    )
    .unwrap();

    let out = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-C",
            &cfg_path.to_string_lossy(),
            "-c",
            &cook.to_string_lossy(),
            "-o",
            &docs.to_string_lossy(),
        ],
        &[],
    );
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let main_md = fs::read_to_string(docs.join("mains/nasi-goreng.md")).unwrap();
    assert!(
        main_md.contains("- 1 tsp [shrimp paste](../sauces/vegetarian-terasi.md)"),
        "ingredient list linkRecipe:\n{main_md}"
    );
    assert!(
        main_md.contains("- 2 tbsp [cashew cream](../sauces/cashew-crema.md)"),
        "ingredient list slug alias:\n{main_md}"
    );
    assert!(
        main_md.contains(
            "Fry [shrimp paste](../sauces/vegetarian-terasi.md) and drizzle [cashew cream](../sauces/cashew-crema.md)."
        ),
        "step link_in_steps:\n{main_md}"
    );

    let self_md = fs::read_to_string(docs.join("sauces/vegetarian-terasi.md")).unwrap();
    assert!(
        !self_md.contains("[terasi](vegetarian-terasi.md)"),
        "self-link via alias must be excluded:\n{self_md}"
    );
    assert!(
        self_md.contains("Toast terasi substitute"),
        "self alias stays plain text:\n{self_md}"
    );
}

#[test]
fn regression_wave1_nav_sync_skips_uncompiled_and_preserves_titles_and_valid_paths() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };

    let dir = TempDir::new("wave1_nav_sync_safety");
    let cook = dir.path().join("cook");
    let docs = dir.path().join("docs");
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

    let nav_path = dir.path().join("zensical.toml");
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
]
"#,
    )
    .unwrap();

    let sync_out = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            "cook",
            "-o",
            "docs",
            "--nav-file",
            "zensical.toml",
            "nav",
            "sync",
            "--prune",
            "--json",
        ],
        &[],
    );
    assert!(
        sync_out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&sync_out.stderr)
    );

    let nav_content = fs::read_to_string(&nav_path).unwrap();
    assert!(
        nav_content.contains("main/real-dish.md"),
        "nav_content:\n{nav_content}"
    );
    assert!(
        !nav_content.contains("main/uncompiled-dish.md")
            && !nav_content.contains("Uncompiled Dish"),
        "uncompiled dish should not be inserted:\n{nav_content}"
    );
    assert!(
        !nav_content.contains("main/ghost.md"),
        "ghost should be pruned:\n{nav_content}"
    );
    assert!(
        nav_content.contains("desserts/cake/omas-spekkoek.md")
            && !nav_content.contains("oma's-spekkoek.md"),
        "working path should be preserved:\n{nav_content}"
    );
    assert!(
        nav_content.contains(r#""Big & Bubbly Focaccia""#),
        "curated title should be preserved:\n{nav_content}"
    );

    let audit_out = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            "cook",
            "-o",
            "docs",
            "--nav-file",
            "zensical.toml",
            "nav",
            "audit",
            "--json",
        ],
        &[],
    );
    assert!(
        audit_out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&audit_out.stderr)
    );
    let audit_json: serde_json::Value = serde_json::from_slice(&audit_out.stdout).unwrap();
    assert_eq!(audit_json["healthy"], true, "audit_json: {audit_json}");
    assert!(
        audit_json["broken_entries"].as_array().unwrap().is_empty(),
        "audit_json: {audit_json}"
    );
}

#[test]
fn regression_wave2_nav_audit_filters_doctor_ok_and_no_convert_images() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };

    let dir = TempDir::new("wave2_nav_doctor_cli");
    let cook = dir.path().join("cook");
    let docs = dir.path().join("docs");
    fs::create_dir_all(cook.join("breads")).unwrap();
    fs::create_dir_all(docs.join("breads")).unwrap();
    fs::create_dir_all(docs.join("notes")).unwrap();

    fs::write(cook.join("breads/Sourdough.cook"), "Mix @flour{500%g}.\n").unwrap();
    fs::write(cook.join("breads/Missing.cook"), "Mix @water{300%g}.\n").unwrap();
    fs::write(docs.join("breads/sourdough.md"), "# Sourdough\n").unwrap();
    fs::write(docs.join("breads/missing.md"), "# Missing\n").unwrap();
    fs::write(docs.join("README.md"), "# Docs\n").unwrap();
    fs::write(docs.join("notes/unlinked.md"), "# Note\n").unwrap();

    let cfg_path = dir.path().join(".cookdocs.toml");
    fs::write(&cfg_path, "convert_images = \"webp\"\n").unwrap();

    // #130: --no-convert-images overrides convert_images = "webp" for doctor-only CI
    let doc_no_webp = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-C",
            &cfg_path.to_string_lossy(),
            "--no-convert-images",
            "-c",
            "cook",
            "doctor",
            "--strict",
            "--json",
        ],
        &[],
    );
    assert!(
        doc_no_webp.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&doc_no_webp.stdout),
        String::from_utf8_lossy(&doc_no_webp.stderr)
    );
    let doc_no_webp_json: serde_json::Value = serde_json::from_slice(&doc_no_webp.stdout).unwrap();
    assert!(
        !doc_no_webp_json["checks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["category"] == "convert_images"),
        "expected no convert_images check: {doc_no_webp_json}"
    );

    let nav_path = dir.path().join("zensical.toml");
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

    // #129: nav audit with --ignore-rule, --strict-only, --ignore-unbacked
    let audit_fail = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            "cook",
            "-o",
            "docs",
            "--nav-file",
            "zensical.toml",
            "nav",
            "audit",
            "--include-unbacked-docs",
            "--ignore-rule",
            "nav_missing",
            "--strict-only",
            "nav_duplicate",
            "--ignore-unbacked",
            "notes/**",
            "--json",
        ],
        &[],
    );
    assert!(!audit_fail.status.success());
    let fail_json: serde_json::Value = serde_json::from_slice(&audit_fail.stdout).unwrap();
    assert_eq!(fail_json["healthy"], false, "{fail_json}");
    assert_eq!(fail_json["missing_entries"], serde_json::json!([]));
    assert_eq!(fail_json["unbacked_docs"], serde_json::json!([]));
    assert_eq!(fail_json["duplicate_entries"].as_array().unwrap().len(), 1);

    let audit_ok = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            "cook",
            "-o",
            "docs",
            "--nav-file",
            "zensical.toml",
            "nav",
            "audit",
            "--include-unbacked-docs",
            "--ignore-rule",
            "nav_missing,nav_duplicate",
            "--strict",
            "--ignore-unbacked",
            "notes/**",
            "--json",
        ],
        &[],
    );
    assert!(
        audit_ok.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&audit_ok.stdout),
        String::from_utf8_lossy(&audit_ok.stderr)
    );
    let ok_json: serde_json::Value = serde_json::from_slice(&audit_ok.stdout).unwrap();
    assert_eq!(ok_json["healthy"], true, "{ok_json}");
    assert_eq!(ok_json["broken_entries"], serde_json::json!([]));
    assert_eq!(ok_json["duplicate_entries"], serde_json::json!([]));
    assert_eq!(ok_json["missing_entries"], serde_json::json!([]));
    assert_eq!(ok_json["unbacked_docs"], serde_json::json!([]));

    // #132: doctor --only nav emits [OK] Nav integrity valid: when no findings remain after filtering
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
    let doc_nav_ok = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            "cook",
            "-o",
            "docs",
            "--nav-file",
            "zensical.toml",
            "doctor",
            "--only",
            "nav",
            "--ignore-rule",
            "nav_missing",
        ],
        &[],
    );
    assert!(
        doc_nav_ok.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&doc_nav_ok.stderr)
    );
    let doc_nav_stdout = String::from_utf8_lossy(&doc_nav_ok.stdout);
    assert!(
        doc_nav_stdout.contains("[OK]    Nav integrity valid:"),
        "stdout:\n{doc_nav_stdout}"
    );
}

#[test]
fn regression_wave3_ingredient_alias_doctor_emoji_and_canonical_text() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };

    let dir = TempDir::new("wave3_alias_cli");
    let cook = dir.path().join("cook");
    let docs = dir.path().join("docs");
    fs::create_dir_all(cook.join("sauces")).unwrap();
    fs::create_dir_all(cook.join("mains")).unwrap();
    fs::write(
        cook.join("sauces/Vegetarian Terasi.cook"),
        "Mix @miso{1%tbsp}.\n",
    )
    .unwrap();
    fs::write(
        cook.join("mains/Nasi Goreng.cook"),
        "Fry @shrimp paste{1%tsp}.\n",
    )
    .unwrap();

    let cfg_path = dir.path().join(".cookdocs.toml");
    fs::write(
        &cfg_path,
        "\
link_dirs = [\"sauces\"]
link_in_steps = true
canonical_alias_text = true

[emoji]
ingredients = { \"🦐\" = [\"vegetarian terasi\"] }

[ingredient_aliases]
\"vegetarian terasi\" = [\"shrimp paste\"]
\"vegan terasi\" = [\"belacan\"]
",
    )
    .unwrap();

    // Doctor flags typo'd canonical key
    let doc = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-C",
            &cfg_path.to_string_lossy(),
            "-c",
            "cook",
            "doctor",
            "--json",
        ],
        &[],
    );
    let doc_json: serde_json::Value = serde_json::from_slice(&doc.stdout).unwrap();
    assert!(
        doc_json["checks"].as_array().unwrap().iter().any(|c| {
            c["category"] == "ingredient_aliases"
                && c["details"]["rule"] == "unresolved_ingredient_alias"
                && c["details"]["canonical"] == "vegan terasi"
        }),
        "{doc_json}"
    );

    // Render: canonical display text in ingredient list + steps, emoji fallback for alias
    fs::write(
        cook.join("mains/custom.gotmpl"),
        "{{ range .Ingredients }}{{ emoji \"ingredient\" .Name }} {{ linkRecipe .Name }}\n{{ end }}{{ range .Steps }}{{ .Directions }}\n{{ end }}",
    )
    .unwrap();
    let out = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-C",
            &cfg_path.to_string_lossy(),
            "-c",
            &cook.to_string_lossy(),
            "-o",
            &docs.to_string_lossy(),
            "-t",
            "custom.gotmpl",
            &cook.join("mains/Nasi Goreng.cook").to_string_lossy(),
        ],
        &[],
    );
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let md = fs::read_to_string(docs.join("mains/nasi-goreng.md")).unwrap();
    assert!(
        md.contains("🦐 [Vegetarian Terasi](../sauces/vegetarian-terasi.md)"),
        "md:\n{md}"
    );
    assert!(
        md.contains("Fry [Vegetarian Terasi](../sauces/vegetarian-terasi.md)."),
        "md:\n{md}"
    );
}

#[test]
fn regression_issues_147_148_149_nav_bugfixes() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };

    let dir = TempDir::new("issues_147_148_149_cli");
    let project = dir.path().join("project");
    let external = dir.path().join("external");
    let cook = project.join("cook");
    let docs = project.join("docs");
    fs::create_dir_all(cook.join("breads")).unwrap();
    fs::create_dir_all(cook.join("ingredients/pastry-dough")).unwrap();
    fs::create_dir_all(docs.join("breads")).unwrap();
    fs::create_dir_all(docs.join("ingredients/pastry-dough")).unwrap();
    fs::create_dir_all(&external).unwrap();

    fs::write(cook.join("breads/Bagels.cook"), "Mix @flour{500%g}.\n").unwrap();
    fs::write(cook.join("breads/Sourdough.cook"), "Mix @flour{500%g}.\n").unwrap();
    fs::write(cook.join("breads/Uncompiled.cook"), "Mix @water{300%g}.\n").unwrap();
    fs::write(docs.join("breads/bagels.md"), "# Bagels\n").unwrap();
    fs::write(docs.join("breads/sourdough.md"), "# Sourdough\n").unwrap();
    fs::write(
        docs.join("ingredients/pastry-dough/puff-pastry.md"),
        "# Puff Pastry\n",
    )
    .unwrap();
    fs::write(
        docs.join("ingredients/pastry-dough/handmade-puff-pastry-rough-puff-method.md"),
        "# Handmade Puff Pastry\n",
    )
    .unwrap();
    fs::write(
        docs.join("ingredients/pastry-dough/pâte-à-choux.md"),
        "# Pâte à Choux\n",
    )
    .unwrap();

    let nav_src = r#"[project]
docs_dir = "docs"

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
    let project_nav = project.join("zensical.toml");
    let external_nav = external.join("zensical.toml");
    fs::write(&project_nav, nav_src).unwrap();
    fs::write(&external_nav, nav_src).unwrap();

    let cook_str = cook.to_string_lossy().to_string();
    let docs_str = docs.to_string_lossy().to_string();
    let proj_nav_str = project_nav.to_string_lossy().to_string();
    let ext_nav_str = external_nav.to_string_lossy().to_string();

    // #149: --dry-run and real nav sync report identical changes and keep Pastry Dough untouched
    let dry_sync = run_cli(
        bin,
        Some(&project),
        &[
            "--dry-run",
            "-c",
            &cook_str,
            "-o",
            &docs_str,
            "--nav-file",
            &proj_nav_str,
            "nav",
            "sync",
            "--json",
        ],
        &[],
    );
    assert!(
        dry_sync.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&dry_sync.stderr)
    );
    let dry_json: serde_json::Value = serde_json::from_slice(&dry_sync.stdout).unwrap();
    assert_eq!(
        dry_json["changes"].as_array().unwrap().len(),
        1,
        "{dry_json}"
    );
    assert_eq!(dry_json["changes"][0]["section"], "Breads");
    assert_eq!(fs::read_to_string(&project_nav).unwrap(), nav_src);

    let real_sync = run_cli(
        bin,
        Some(&project),
        &[
            "-c",
            &cook_str,
            "-o",
            &docs_str,
            "--nav-file",
            &proj_nav_str,
            "nav",
            "sync",
            "--json",
        ],
        &[],
    );
    assert!(
        real_sync.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&real_sync.stderr)
    );
    let real_json: serde_json::Value = serde_json::from_slice(&real_sync.stdout).unwrap();
    assert_eq!(real_json["changes"], dry_json["changes"]);
    let synced_content = fs::read_to_string(&project_nav).unwrap();
    assert!(
        synced_content.find("\"Puff Pastry\"").unwrap()
            < synced_content.find("\"Handmade Puff Pastry").unwrap()
            && synced_content.find("\"Handmade Puff Pastry").unwrap()
                < synced_content.find("\"Pâte à Choux\"").unwrap(),
        "untouched section should keep order:\n{synced_content}"
    );

    // #147: nav audit --strict and doctor --only nav --strict converge with Uncompiled.cook present
    let audit_after = run_cli(
        bin,
        Some(&project),
        &[
            "-c",
            &cook_str,
            "-o",
            &docs_str,
            "--nav-file",
            &proj_nav_str,
            "nav",
            "audit",
            "--strict",
            "--json",
        ],
        &[],
    );
    assert!(
        audit_after.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&audit_after.stdout),
        String::from_utf8_lossy(&audit_after.stderr)
    );
    let audit_json: serde_json::Value = serde_json::from_slice(&audit_after.stdout).unwrap();
    assert_eq!(audit_json["healthy"], true, "{audit_json}");
    assert_eq!(audit_json["missing_entries"], serde_json::json!([]));

    let doc_after = run_cli(
        bin,
        Some(&project),
        &[
            "-c",
            &cook_str,
            "-o",
            &docs_str,
            "--nav-file",
            &proj_nav_str,
            "doctor",
            "--only",
            "nav",
            "--strict",
            "--json",
        ],
        &[],
    );
    assert!(
        doc_after.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&doc_after.stdout),
        String::from_utf8_lossy(&doc_after.stderr)
    );

    // #148: external nav file with explicit -o reports 0 broken and preserves entries under nav sync --prune
    let ext_audit = run_cli(
        bin,
        Some(&project),
        &[
            "-c",
            &cook_str,
            "-o",
            &docs_str,
            "--nav-file",
            &ext_nav_str,
            "nav",
            "audit",
            "--json",
        ],
        &[],
    );
    assert!(
        ext_audit.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&ext_audit.stdout),
        String::from_utf8_lossy(&ext_audit.stderr)
    );
    let ext_audit_json: serde_json::Value = serde_json::from_slice(&ext_audit.stdout).unwrap();
    assert_eq!(ext_audit_json["broken_entries"], serde_json::json!([]));

    let ext_prune_sync = run_cli(
        bin,
        Some(&project),
        &[
            "-c",
            &cook_str,
            "-o",
            &docs_str,
            "--nav-file",
            &ext_nav_str,
            "nav",
            "sync",
            "--prune",
            "--json",
        ],
        &[],
    );
    assert!(
        ext_prune_sync.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&ext_prune_sync.stderr)
    );
    let ext_after = fs::read_to_string(&external_nav).unwrap();
    assert!(ext_after.contains("breads/bagels.md"), "{ext_after}");
    assert!(ext_after.contains("breads/sourdough.md"), "{ext_after}");
    assert!(
        ext_after.contains("ingredients/pastry-dough/puff-pastry.md"),
        "{ext_after}"
    );

    // #149: adding a recipe into Pastry Dough sorts with diacritic folding
    fs::write(
        cook.join("ingredients/pastry-dough/Pat-in-the-Pan.cook"),
        "Mix @flour{200%g}.\n",
    )
    .unwrap();
    fs::write(
        docs.join("ingredients/pastry-dough/pat-in-the-pan.md"),
        "# Pat-in-the-Pan\n",
    )
    .unwrap();
    let pastry_sync = run_cli(
        bin,
        Some(&project),
        &[
            "-c",
            &cook_str,
            "-o",
            &docs_str,
            "--nav-file",
            &proj_nav_str,
            "nav",
            "sync",
            "--json",
        ],
        &[],
    );
    assert!(
        pastry_sync.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&pastry_sync.stderr)
    );
    let pastry_after = fs::read_to_string(&project_nav).unwrap();
    let idx_pat = pastry_after.find("\"Pat-in-the-Pan\"").unwrap();
    let idx_choux = pastry_after.find("\"Pâte à Choux\"").unwrap();
    let idx_puff = pastry_after.find("\"Puff Pastry\"").unwrap();
    assert!(
        idx_pat < idx_choux && idx_choux < idx_puff,
        "pastry_after:\n{pastry_after}"
    );
}

#[test]
fn regression_wave1_nav_docs_dir_and_root_prune() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };

    let dir = TempDir::new("wave1_nav_docs_dir_prune");
    let project = dir.path().join("project");
    let external = dir.path().join("external");
    let cook = project.join("cook");
    let docs = project.join("docs");
    fs::create_dir_all(cook.join("breads")).unwrap();
    fs::create_dir_all(docs.join("breads")).unwrap();
    fs::create_dir_all(&external).unwrap();

    fs::write(cook.join("breads/Sourdough.cook"), "Mix @flour{500%g}.\n").unwrap();
    fs::write(docs.join("breads/sourdough.md"), "# Sourdough\n").unwrap();

    let nav_path = external.join("zensical.toml");
    let nav_src = r#"[project]
docs_dir = "docs"

[[project.nav]]
Home = "index.md"

[[project.nav]]
About = "about.md"

[[project.nav]]
Breads = [
  { "Sourdough" = "breads/sourdough.md" },
]
"#;
    fs::write(&nav_path, nav_src).unwrap();

    let cook_str = cook.to_string_lossy().to_string();
    let docs_str = docs.to_string_lossy().to_string();
    let nav_str = nav_path.to_string_lossy().to_string();
    let wrong_out = dir.path().join("nonexistent-out");
    let wrong_out_str = wrong_out.to_string_lossy().to_string();

    // #150: --docs-dir overrides both -o and nav_file's docs_dir across audit/dedupe/sync/prune
    let audit = run_cli(
        bin,
        Some(&project),
        &[
            "-c",
            &cook_str,
            "-o",
            &wrong_out_str,
            "--nav-file",
            &nav_str,
            "nav",
            "--docs-dir",
            &docs_str,
            "audit",
            "--json",
        ],
        &[],
    );
    assert!(
        !audit.status.success(),
        "expected broken Home/About to fail audit"
    );
    let audit_json: serde_json::Value = serde_json::from_slice(&audit.stdout).unwrap();
    let broken_paths: Vec<&str> = audit_json["broken_entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["rel_path"].as_str().unwrap())
        .collect();
    assert_eq!(broken_paths, vec!["index.md", "about.md"], "{audit_json}");

    // Dedupe accepts --docs-dir without failing
    let dedupe = run_cli(
        bin,
        Some(&project),
        &[
            "-c",
            &cook_str,
            "-o",
            &wrong_out_str,
            "--nav-file",
            &nav_str,
            "nav",
            "dedupe",
            "--docs-dir",
            &docs_str,
            "--json",
        ],
        &[],
    );
    assert!(
        dedupe.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&dedupe.stderr)
    );

    // #151: default nav prune removes broken root about.md, preserves index.md with explanation
    let prune_default = run_cli(
        bin,
        Some(&project),
        &[
            "-c",
            &cook_str,
            "-o",
            &wrong_out_str,
            "--nav-file",
            &nav_str,
            "nav",
            "prune",
            "--docs-dir",
            &docs_str,
        ],
        &[],
    );
    assert!(
        prune_default.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&prune_default.stderr)
    );
    let prune_stdout = String::from_utf8_lossy(&prune_default.stdout);
    assert!(
        prune_stdout.contains(
            "preserved (index page; pass --include-index to prune): 'Home' -> 'index.md' ((root))"
        ),
        "stdout:\n{prune_stdout}"
    );
    let after_default = fs::read_to_string(&nav_path).unwrap();
    assert!(!after_default.contains("about.md"), "{after_default}");
    assert!(after_default.contains("index.md"), "{after_default}");
    assert!(
        after_default.contains("breads/sourdough.md"),
        "{after_default}"
    );

    // JSON prune with --include-index removes broken index.md
    let prune_inc = run_cli(
        bin,
        Some(&project),
        &[
            "-c",
            &cook_str,
            "-o",
            &wrong_out_str,
            "--nav-file",
            &nav_str,
            "nav",
            "prune",
            "--docs-dir",
            &docs_str,
            "--include-index",
            "--json",
        ],
        &[],
    );
    assert!(
        prune_inc.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&prune_inc.stderr)
    );
    let inc_json: serde_json::Value = serde_json::from_slice(&prune_inc.stdout).unwrap();
    assert_eq!(inc_json["modified"], true, "{inc_json}");
    assert_eq!(inc_json["preserved_broken"], serde_json::json!([]));

    // Subsequent strict audit passes with 0 broken entries
    let audit_clean = run_cli(
        bin,
        Some(&project),
        &[
            "-c",
            &cook_str,
            "-o",
            &wrong_out_str,
            "--nav-file",
            &nav_str,
            "nav",
            "audit",
            "--docs-dir",
            &docs_str,
            "--strict",
            "--json",
        ],
        &[],
    );
    assert!(
        audit_clean.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&audit_clean.stdout),
        String::from_utf8_lossy(&audit_clean.stderr)
    );
}

#[test]
fn regression_wave3_optional_fixed_ranges_and_cookware_notes() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };

    let dir = TempDir::new("wave3_e2e");
    let cook_dir = dir.path().join("cook");
    fs::create_dir_all(&cook_dir).unwrap();
    fs::write(
        cook_dir.join("Baked Pasta.cook"),
        "\
---\n\
serves: 4\n\
---\n\
Cook @parmesan{100%g}, @salt{=1%tsp}, and @chili{=1—2%tsp} in #skillet|pan{1}(cast iron) and #ramekins{2-3} for ~{20—25%minutes}.\n\
\n\
Top with @?parmesan{50%g}(grated) using #?stand mixer{} and #ramekins{2-3}.\n",
    )
    .unwrap();

    // 1. Default Markdown output via --dry-run
    let dry = run_cli(bin, Some(dir.path()), &["-c", "cook", "-d"], &[]);
    assert!(
        dry.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&dry.stderr)
    );
    let md = String::from_utf8_lossy(&dry.stdout);
    assert!(md.contains("| 25 minutes |"), "md:\n{md}");
    assert!(md.contains("- 100 g parmesan\n"), "md:\n{md}");
    assert!(
        md.contains("- 50 g parmesan, grated (optional)\n"),
        "md:\n{md}"
    );
    assert!(md.contains("- 1 tsp salt\n"), "md:\n{md}");
    assert!(md.contains("- 1-2 tsp chili\n"), "md:\n{md}");
    assert!(md.contains("- 1 skillet, cast iron\n"), "md:\n{md}");
    assert!(md.contains("- 4-6 ramekins\n"), "md:\n{md}");
    assert!(md.contains("- stand mixer (optional)"), "md:\n{md}");
    assert!(md.contains("in pan and"), "md:\n{md}");

    // 2. JSON output via --jsonify
    let json_out = run_cli(bin, Some(dir.path()), &["-c", "cook", "-j"], &[]);
    assert!(
        json_out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&json_out.stderr)
    );
    let parsed: serde_json::Value = serde_json::from_slice(&json_out.stdout).unwrap();
    let timer = &parsed["Steps"][0]["Timers"][0];
    assert_eq!(timer["Duration"], 25.0);
    assert_eq!(timer["DurationRaw"], "20-25");

    let ings = parsed["Ingredients"].as_array().unwrap();
    let req_parmesan = ings
        .iter()
        .find(|i| i["Name"] == "parmesan" && i.get("Optional").is_none())
        .expect("required parmesan without Optional field");
    assert_eq!(req_parmesan["Amount"]["Quantity"], 100.0);
    assert!(req_parmesan["Amount"].get("Fixed").is_none());

    let opt_parmesan = ings
        .iter()
        .find(|i| i["Name"] == "parmesan" && i["Optional"] == true)
        .expect("optional parmesan");
    assert_eq!(opt_parmesan["Amount"]["Quantity"], 50.0);
    assert_eq!(opt_parmesan["Note"], "grated");

    let salt = ings.iter().find(|i| i["Name"] == "salt").unwrap();
    assert_eq!(salt["Amount"]["Fixed"], true);
    let chili = ings.iter().find(|i| i["Name"] == "chili").unwrap();
    assert_eq!(chili["Amount"]["Fixed"], true);
    assert_eq!(chili["Amount"]["QuantityRaw"], "1-2");

    let cw = parsed["Cookware"].as_array().unwrap();
    let skillet = cw.iter().find(|c| c["Name"] == "skillet").unwrap();
    assert_eq!(skillet["Note"], "cast iron");
    assert!(skillet.get("Optional").is_none());
    let ramekins = cw.iter().find(|c| c["Name"] == "ramekins").unwrap();
    assert_eq!(ramekins["QuantityRaw"], "4-6");
    let mixer = cw.iter().find(|c| c["Name"] == "stand mixer").unwrap();
    assert_eq!(mixer["Optional"], true);

    // 3. Custom template scaling respects Fixed quantities and keeps Optional separate
    fs::write(
        cook_dir.join("recipe.md.gotmpl"),
        "{{- range scale 2 .Ingredients }}\n- {{ .Amount.QuantityRaw }} {{ .Amount.Unit }} {{ .Name }}{{ if .Optional }} (optional){{ end }}\n{{- end }}",
    )
    .unwrap();
    let scaled = run_cli(bin, Some(dir.path()), &["-c", "cook", "-d"], &[]);
    assert!(
        scaled.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&scaled.stderr)
    );
    let scaled_md = String::from_utf8_lossy(&scaled.stdout);
    assert!(
        scaled_md.contains("- 200 g parmesan\n"),
        "scaled:\n{scaled_md}"
    );
    assert!(
        scaled_md.contains("- 100 g parmesan (optional)\n"),
        "scaled:\n{scaled_md}"
    );
    assert!(scaled_md.contains("- 1 tsp salt\n"), "scaled:\n{scaled_md}");
    assert!(
        scaled_md.contains("- 1-2 tsp chili"),
        "scaled:\n{scaled_md}"
    );
}

#[test]
fn regression_wave4_metadata_aliases_nested_yaml_servings_and_hard_breaks() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };

    let dir = TempDir::new("wave4_meta_breaks");
    let cook_dir = dir.path().join("cook");
    fs::create_dir_all(&cook_dir).unwrap();
    fs::write(
        cook_dir.join("Pancakes.cook"),
        concat!(
            "---\n",
            "introduction: Crispy golden pancakes.\n",
            "category: Breakfast\n",
            "servings: 6 portions\n",
            "time:\n",
            "  prep: 10 minutes\n",
            "  cook: 15 minutes\n",
            "source:\n",
            "  name: Serious Eats\n",
            "  url: https://example.com/pancakes\n",
            "  author: Kenji\n",
            "---\n",
            "Whisk @flour{1%cup} and @milk{1%cup}.\\\n",
            "Pour onto griddle for ~{15%minutes}.\n",
            "\n",
            "Flip when\n",
            "bubbles form.\n",
        ),
    )
    .unwrap();

    // 1. Default --dry-run Markdown
    let dry = run_cli(bin, Some(dir.path()), &["-c", "cook", "-d"], &[]);
    assert!(
        dry.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&dry.stderr)
    );
    let md = String::from_utf8_lossy(&dry.stdout);
    assert!(md.contains("| 6 portions | 15 minutes |"), "md:\n{md}");
    assert!(
        md.contains("- [Serious Eats](https://example.com/pancakes)"),
        "md:\n{md}"
    );
    assert!(
        md.contains("Whisk flour and milk.\\\nPour onto griddle for 15 minutes."),
        "md:\n{md}"
    );
    assert!(md.contains("Flip when bubbles form."), "md:\n{md}");

    // 2. --jsonify preserves nested Frontmatter and flattens Metadata
    let json_out = run_cli(bin, Some(dir.path()), &["-c", "cook", "-j"], &[]);
    assert!(
        json_out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&json_out.stderr)
    );
    let parsed: serde_json::Value = serde_json::from_slice(&json_out.stdout).unwrap();
    assert!(parsed["Frontmatter"]["source"].is_object());
    assert!(parsed["Frontmatter"]["time"].is_object());
    assert_eq!(
        parsed["Metadata"]["source.url"],
        "https://example.com/pancakes"
    );
    assert_eq!(parsed["Metadata"]["time.prep"], "10 minutes");
    assert_eq!(
        parsed["Steps"][0]["Directions"],
        "Whisk flour and milk.\nPour onto griddle for 15 minutes."
    );

    // 3. Custom template using cook.descriptionSection, canonical aliases, getSource, and scale
    fs::write(
        cook_dir.join("recipe.md.gotmpl"),
        concat!(
            "DESC={{ template \"cook.descriptionSection\" . }}\n",
            "COURSE={{ meta . \"course\" }}\n",
            "PREP={{ meta . \"prep_time\" }}\n",
            "COOK={{ meta . \"cook_time\" }}\n",
            "AUTHOR={{ meta . \"author\" }}\n",
            "SRC={{ getSource .Frontmatter.source }}\n",
            "SCALED={{ (scale 2 .).Metadata.servings }}\n",
        ),
    )
    .unwrap();
    let custom = run_cli(bin, Some(dir.path()), &["-c", "cook", "-d"], &[]);
    assert!(
        custom.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&custom.stderr)
    );
    let custom_md = String::from_utf8_lossy(&custom.stdout);
    assert!(
        custom_md.contains("DESC=Crispy golden pancakes.\n"),
        "custom:\n{custom_md}"
    );
    assert!(
        custom_md.contains("COURSE=Breakfast\n"),
        "custom:\n{custom_md}"
    );
    assert!(
        custom_md.contains("PREP=10 minutes\n"),
        "custom:\n{custom_md}"
    );
    assert!(
        custom_md.contains("COOK=15 minutes\n"),
        "custom:\n{custom_md}"
    );
    assert!(custom_md.contains("AUTHOR=Kenji\n"), "custom:\n{custom_md}");
    assert!(
        custom_md.contains("SRC=[Serious Eats](https://example.com/pancakes)\n"),
        "custom:\n{custom_md}"
    );
    assert!(
        custom_md.contains("SCALED=12 portions"),
        "custom:\n{custom_md}"
    );
}

#[test]
fn test_wave5_recipe_references_note_links_and_note_style() {
    let Some(bin) = bin_if_runnable() else {
        return;
    };
    let dir = TempDir::new("wave5_refs_notes_style");
    let cook = dir.path().join("cook");
    let sauces = cook.join("sauces");
    let mains = cook.join("mains");
    fs::create_dir_all(&sauces).unwrap();
    fs::create_dir_all(&mains).unwrap();

    fs::write(sauces.join("Hollandaise.cook"), "Whisk @egg yolk{2}.\n").unwrap();
    fs::write(sauces.join("Chimichurri.cook"), "Chop @parsley{1%cup}.\n").unwrap();
    fs::write(cook.join("Spinach pie.cook"), "Bake @spinach{200%g}.\n").unwrap();
    fs::write(dir.path().join("outside.cook"), "Secret @salt.\n").unwrap();

    let benedict = mains.join("Eggs Benedict.cook");
    fs::write(
        &benedict,
        concat!(
            "== Assembly ==\n",
            "> [!tip] Make ahead\n",
            "> Pair with [**Spinach** pie](<./Spinach pie.cook>) or [External](https://example.com).\n",
            "\n",
            "Spoon @./sauces/Hollandaise{150%g} and @?./sauces/Chimichurri{} over eggs.\n",
            "\n",
            "> [!warning] Avoid [Bad](javascript:alert(1)), [Escape](../../outside.cook), [Missing](./Nope.cook).\n",
            "\n",
            "Finish with @../sauces/Hollandaise{50%g}.\n",
        ),
    )
    .unwrap();

    // 1. --jsonify: clean Name, Reference, aggregated quantity, optional flag, and Section.Items order
    let json_out = run_cli(
        bin,
        Some(dir.path()),
        &["-c", "cook", "--jsonify", "cook/mains/Eggs Benedict.cook"],
        &[],
    );
    assert!(
        json_out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&json_out.stderr)
    );
    let parsed: Value = serde_json::from_slice(&json_out.stdout).unwrap();
    let ings = parsed["Ingredients"].as_array().unwrap();
    let hollandaise = ings
        .iter()
        .find(|i| i["Name"] == "Hollandaise")
        .expect("Hollandaise ingredient");
    assert_eq!(hollandaise["Reference"], "./sauces/Hollandaise");
    assert_eq!(hollandaise["Amount"]["Quantity"], 200.0);
    let chimichurri = ings
        .iter()
        .find(|i| i["Name"] == "Chimichurri")
        .expect("Chimichurri ingredient");
    assert_eq!(chimichurri["Optional"], true);
    let items = parsed["Sections"][0]["Items"].as_array().unwrap();
    assert_eq!(items.len(), 4);
    assert_eq!(items[0]["Kind"], "note");
    assert_eq!(items[1]["Kind"], "step");
    assert_eq!(items[1]["StepNumber"], 1);
    assert_eq!(items[2]["Kind"], "note");
    assert_eq!(items[3]["Kind"], "step");
    assert_eq!(items[3]["StepNumber"], 2);

    // 2. Default (section) mode
    let sec_out = run_cli(
        bin,
        Some(dir.path()),
        &["-c", "cook", "-d", "cook/mains/Eggs Benedict.cook"],
        &[],
    );
    assert!(
        sec_out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&sec_out.stderr)
    );
    let sec_md = String::from_utf8_lossy(&sec_out.stdout);
    assert!(
        sec_md.contains("- 200 g [Hollandaise](../sauces/hollandaise.md)"),
        "sec_md:\n{sec_md}"
    );
    assert!(
        sec_md.contains("- [Chimichurri](../sauces/chimichurri.md) (optional)"),
        "sec_md:\n{sec_md}"
    );
    assert!(
        sec_md.contains("Spoon [Hollandaise](../sauces/hollandaise.md) and [Chimichurri](../sauces/chimichurri.md)"),
        "sec_md:\n{sec_md}"
    );
    assert!(sec_md.contains("## :memo: Notes"), "sec_md:\n{sec_md}");
    assert!(
        sec_md.contains("[**Spinach** pie](../spinach-pie.md)"),
        "sec_md:\n{sec_md}"
    );
    assert!(
        sec_md.contains("[External](https://example.com)"),
        "sec_md:\n{sec_md}"
    );
    assert!(
        sec_md.contains("Avoid Bad, Escape, Missing."),
        "sec_md:\n{sec_md}"
    );
    assert!(!sec_md.contains("!!! tip"), "sec_md:\n{sec_md}");

    // 3. --note-style admonition
    let adm_out = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            "cook",
            "-d",
            "--note-style",
            "admonition",
            "cook/mains/Eggs Benedict.cook",
        ],
        &[],
    );
    assert!(
        adm_out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&adm_out.stderr)
    );
    let adm_md = String::from_utf8_lossy(&adm_out.stdout);
    assert!(adm_md.contains("## :memo: Notes"), "adm_md:\n{adm_md}");
    assert!(
        adm_md.contains(
            "!!! tip \"Make ahead\"\n\n    Pair with [**Spinach** pie](../spinach-pie.md) or [External](https://example.com)."
        ),
        "adm_md:\n{adm_md}"
    );
    assert!(
        adm_md.contains("!!! warning\n\n    Avoid Bad, Escape, Missing."),
        "adm_md:\n{adm_md}"
    );

    // 4. COOK_DOCS_NOTE_STYLE=inline-admonition
    let inline_out = run_cli(
        bin,
        Some(dir.path()),
        &["-c", "cook", "-d", "cook/mains/Eggs Benedict.cook"],
        &[("COOK_DOCS_NOTE_STYLE", "inline-admonition")],
    );
    assert!(
        inline_out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&inline_out.stderr)
    );
    let inline_md = String::from_utf8_lossy(&inline_out.stdout);
    assert!(
        !inline_md.contains("## :memo: Notes"),
        "inline_md:\n{inline_md}"
    );
    let p_tip = inline_md
        .find("!!! tip \"Make ahead\"")
        .expect("inline tip");
    let p_s1 = inline_md.find("#### Step 1").expect("step 1");
    let p_warn = inline_md.find("!!! warning").expect("inline warning");
    let p_s2 = inline_md.find("#### Step 2").expect("step 2");
    assert!(
        p_tip < p_s1 && p_s1 < p_warn && p_warn < p_s2,
        "order:\n{inline_md}"
    );

    // 5. doctor --check-recipes --only references (valid -> exit 0; broken/escaping -> exit non-zero)
    let doc_ok = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            "cook",
            "doctor",
            "--check-recipes",
            "--only",
            "references",
        ],
        &[],
    );
    assert!(
        doc_ok.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&doc_ok.stdout),
        String::from_utf8_lossy(&doc_ok.stderr)
    );

    fs::write(
        mains.join("Broken.cook"),
        "Add @./sauces/Missing{1%tbsp} and @../../outside{1%tsp}.\n",
    )
    .unwrap();
    let doc_bad = run_cli(
        bin,
        Some(dir.path()),
        &[
            "-c",
            "cook",
            "doctor",
            "--check-recipes",
            "--only",
            "references",
            "--json",
        ],
        &[],
    );
    assert!(!doc_bad.status.success(), "expected non-zero doctor exit");
    let rep: Value = serde_json::from_slice(&doc_bad.stdout).unwrap();
    let ref_errs: Vec<_> = rep["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["category"] == "recipe_references" && c["severity"] == "error")
        .collect();
    assert_eq!(ref_errs.len(), 2, "report: {rep:#?}");
    assert!(
        ref_errs
            .iter()
            .any(|c| c["details"]["reference"] == "./sauces/Missing")
    );
    assert!(
        ref_errs
            .iter()
            .any(|c| c["details"]["reference"] == "../../outside")
    );
}
