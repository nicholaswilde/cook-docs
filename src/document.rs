use crate::enrichment::RenderResources;
use crate::types::Recipe;
use gtmpl_ng::{FuncError, Template, Value};
use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

struct ActiveRenderContext {
    resources: Arc<RenderResources>,
    current_recipe_path: PathBuf,
    current_output_path: PathBuf,
    config: crate::types::Config,
}

thread_local! {
    static RENDER_CTX: RefCell<Option<ActiveRenderContext>> = const { RefCell::new(None) };
}

struct RenderContextGuard {
    previous: Option<ActiveRenderContext>,
}

impl RenderContextGuard {
    #[cfg(test)]
    fn enter(resources: Arc<RenderResources>, current_output_path: PathBuf) -> Self {
        let previous = RENDER_CTX.with(|cell| {
            cell.borrow_mut().replace(ActiveRenderContext {
                resources,
                current_recipe_path: PathBuf::new(),
                current_output_path,
                config: crate::types::Config::default(),
            })
        });
        Self { previous }
    }

    fn enter_for_recipe(resources: Arc<RenderResources>, recipe: &Recipe) -> Self {
        let previous = RENDER_CTX.with(|cell| {
            cell.borrow_mut().replace(ActiveRenderContext {
                resources,
                current_recipe_path: PathBuf::from(&recipe.info.recipe_file_path),
                current_output_path: PathBuf::from(&recipe.info.new_recipe_file_path),
                config: recipe.config.clone(),
            })
        });
        Self { previous }
    }
}

impl Drop for RenderContextGuard {
    fn drop(&mut self) {
        RENDER_CTX.with(|cell| {
            *cell.borrow_mut() = self.previous.take();
        });
    }
}

const DEFAULT_DOCUMENTATION_TEMPLATE: &str = r#"{{ template "cook.headerSection" . }}
 
{{ template "cook.lazyImageSection" . }}
 
{{ template "cook.tableSection" . }}
 
{{ template "cook.ingredientsSection" . }}
 
{{ template "cook.cookwareSection" . }}
 
{{ template "cook.stepsSection" . -}}
 
{{ template "cook.notesSection" . -}}
 
{{ template "cook.sourceSection" . }}
"#;

fn get_header_template() -> String {
    r#"{{ define "cook.headerSection" }}# {{ with titleEmoji . }}{{ . }} {{ end }}{{ with meta . "title" }}{{ . }}{{ else }}{{ .Info.RecipeName }}{{ end }}{{ end }}"#.to_string()
}

fn get_image_template() -> String {
    r#"{{ define "cook.imageSection" }}{{ if .Info.ImageFileName }}![{{ .Info.RecipeName }}]({{ if .Info.RelRoot }}{{ .Info.RelRoot }}{{ else }}.{{ end }}/assets/images/{{ if .Info.ImageSlug }}{{ .Info.ImageSlug }}{{ else }}{{ lower .Info.ImageFileName | replace " " "-" }}{{ end }}){{ else if .Info.ImageURL }}![{{ .Info.RecipeName }}]({{ .Info.ImageURL }}){{ end }}{{ end }}"#.to_string()
}

fn get_lazy_image_template() -> String {
    r#"{{ define "cook.lazyImageSection" }}{{ if .Info.ImageFileName }}![{{ .Info.RecipeName }}]({{ if .Info.RelRoot }}{{ .Info.RelRoot }}{{ else }}.{{ end }}/assets/images/{{ if .Info.ImageSlug }}{{ .Info.ImageSlug }}{{ else }}{{ lower .Info.ImageFileName | replace " " "-" }}{{ end }}){ loading=lazy }{{ else if .Info.ImageURL }}![{{ .Info.RecipeName }}]({{ .Info.ImageURL }}){ loading=lazy }{{ end }}{{ end }}"#.to_string()
}

fn get_table_template() -> String {
    r#"{{ define "cook.tableSection" }}{{ with meta . "serves" }}| :fork_and_knife_with_plate: Serves | :timer_clock: Total Time |
|:----------------------------------:|:-----------------------:|
| {{ . }} | {{ totalTime $.Metadata $.Steps }} |{{ else }}| :timer_clock: Total Time |
|:-----------------------:|
| {{ totalTime .Metadata .Steps }} |{{ end }}{{ end }}"#.to_string()
}

fn get_ingredients_template() -> String {
    let item = concat!(
        "- {{ with ingredientEmoji .Name }}{{ . }} {{ end }}",
        "{{ if .Amount.IsNumeric }}",
        "{{ if .Amount.QuantityRaw }}{{ .Amount.QuantityRaw }}{{ else }}{{ round .Amount.Quantity 2 }}{{ end }}",
        "{{ if .Amount.Unit }} {{ .Amount.Unit }}{{ end }}",
        "{{ with toGrams .Amount .Name }} ({{ . }} g){{ end }} ",
        "{{ linkRecipe .Name .Reference }}{{ if .Note }}, {{ .Note }}{{ end }}",
        "{{ else if .Amount.Quantity }}",
        "{{ round .Amount.Quantity 2 }}",
        "{{ if .Amount.Unit }} {{ .Amount.Unit }}{{ end }}",
        "{{ with toGrams .Amount .Name }} ({{ . }} g){{ end }} ",
        "{{ linkRecipe .Name .Reference }}{{ if .Note }}, {{ .Note }}{{ end }}",
        "{{ else if .Amount.QuantityRaw }}",
        "{{ if .Amount.Unit }}{{ .Amount.QuantityRaw }} {{ .Amount.Unit }} {{ linkRecipe .Name .Reference }}{{ if .Note }}, {{ .Note }}{{ end }}",
        "{{ else }}{{ linkRecipe .Name .Reference }} ({{ .Amount.QuantityRaw }}){{ if .Note }}, {{ .Note }}{{ end }}{{ end }}",
        "{{ else }}",
        "{{ linkRecipe .Name .Reference }}{{ if .Note }}, {{ .Note }}{{ end }}",
        "{{ end }}{{ if .Optional }} (optional){{ end }}"
    );
    let mut s = String::new();
    s.push_str(r#"{{ define "cook.ingredientsHeader" }}## :salt: Ingredients{{ end }}"#);
    s.push_str(r#"{{ define "cook.ingredients" }}{{ if .Ingredients }}{{- range .Ingredients }}"#);
    s.push('\n');
    s.push_str(item);
    s.push_str(r#"{{- end }}{{ else }}{{ range .Steps }}{{- range .Ingredients }}"#);
    s.push('\n');
    s.push_str(item);
    s.push_str(r#"{{- end }}{{- end }}{{ end }}{{ end }}"#);
    s.push_str(
        r#"{{ define "cook.ingredientsSection" }}{{ template "cook.ingredientsHeader" . }}"#,
    );
    s.push('\n');
    s.push_str(r#"{{ template "cook.ingredients" . }}{{ end }}"#);
    s
}

fn get_cookware_template() -> String {
    let item = concat!(
        "- {{ with cookwareEmoji .Name }}{{ . }} {{ end }}",
        "{{ if .IsNumeric }}",
        "{{ if .QuantityRaw }}{{ .QuantityRaw }}{{ else }}{{ round .Quantity 2 }}{{ end }} {{ .Name }}",
        "{{ else if .QuantityRaw }}",
        "{{ .QuantityRaw }} {{ .Name }}",
        "{{ else }}",
        "{{ .Name }}",
        "{{ end }}{{ if .Note }}, {{ .Note }}{{ end }}{{ if .Optional }} (optional){{ end }}"
    );
    let mut s = String::new();
    s.push_str(r#"{{ define "cook.cookwareHeader" }}## :cooking: Cookware{{ end }}"#);
    s.push_str(r#"{{ define "cook.cookware" }}{{ if .Cookware }}{{- range .Cookware }}"#);
    s.push('\n');
    s.push_str(item);
    s.push_str(r#"{{- end }}{{ else }}{{ range .Steps }}{{- range .Cookware }}"#);
    s.push('\n');
    s.push_str(item);
    s.push_str(r#"{{- end }}{{- end }}{{ end }}{{ end }}"#);
    s.push_str(
        r#"{{ define "cook.cookwareSection" }}{{ if .Cookware }}{{ template "cook.cookwareHeader" . }}"#,
    );
    s.push('\n');
    s.push_str(r#"{{ template "cook.cookware" . }}{{ end }}{{ end }}"#);
    s
}

fn build_steps_template(name: &str, step_suffix: &str) -> String {
    let mut s = String::new();
    s.push_str(&format!(
        r#"{{{{ define "{name}Header" }}}}## :pencil: Instructions{{{{ end }}}}"#
    ));
    s.push_str(&format!(
        r#"{{{{ define "{name}" }}}}{{{{ if .Sections }}}}{{{{ range $sec := .Sections }}}}"#
    ));
    s.push_str(r#"{{ if and (eq $.Config.NoteStyle "inline-admonition") $sec.Items }}"#);
    s.push_str(r#"{{ if $sec.Name }}"#);
    s.push_str("\n\n### {{ $sec.Name }}");
    s.push_str(r#"{{ range $item := $sec.Items }}"#);
    s.push_str(r#"{{ if eq $item.Kind "note" }}"#);
    s.push_str("\n\n{{ admonition $item.Note }}");
    s.push_str(r#"{{ else }}{{ $s := $item.Step }}"#);
    s.push_str("\n\n#### Step {{ $item.StepNumber }}\n\n");
    s.push_str(r#"{{ wrap $.Config.WordWrap $s.Directions }}"#);
    s.push_str(step_suffix);
    s.push_str(r#"{{ end }}{{- end }}"#);
    s.push_str(r#"{{ else }}"#);
    s.push_str(r#"{{ range $item := $sec.Items }}"#);
    s.push_str(r#"{{ if eq $item.Kind "note" }}"#);
    s.push_str("\n\n{{ admonition $item.Note }}");
    s.push_str(r#"{{ else }}{{ $s := $item.Step }}"#);
    s.push_str("\n\n### Step {{ $item.StepNumber }}\n\n");
    s.push_str(r#"{{ wrap $.Config.WordWrap $s.Directions }}"#);
    s.push_str(step_suffix);
    s.push_str(r#"{{ end }}{{- end }}"#);
    s.push_str(r#"{{ end }}"#);
    s.push_str(r#"{{ else }}"#);
    s.push_str(r#"{{ if $sec.Name }}"#);
    s.push_str("\n\n### {{ $sec.Name }}");
    s.push_str(r#"{{ range $i, $s := $sec.Steps }}"#);
    s.push_str("\n\n#### Step {{ add1 $i }}\n\n");
    s.push_str(r#"{{ wrap $.Config.WordWrap $s.Directions }}"#);
    s.push_str(step_suffix);
    s.push_str(r#"{{- end }}"#);
    s.push_str(r#"{{ else }}"#);
    s.push_str(r#"{{ range $i, $s := $sec.Steps }}"#);
    s.push_str("\n\n### Step {{ add1 $i }}\n\n");
    s.push_str(r#"{{ wrap $.Config.WordWrap $s.Directions }}"#);
    s.push_str(step_suffix);
    s.push_str(r#"{{- end }}"#);
    s.push_str(r#"{{ end }}{{ end }}{{- end }}"#);
    s.push_str(r#"{{ else }}{{ range $i, $s := .Steps }}"#);
    s.push_str("\n\n### Step {{ add1 $i }}\n\n");
    s.push_str(r#"{{ wrap $.Config.WordWrap $s.Directions }}"#);
    s.push_str(step_suffix);
    s.push_str(r#"{{- end }}{{ end }}{{ end }}"#);
    s.push_str(&format!(
        r#"{{{{ define "{name}Section" }}}}{{{{ template "{name}Header" . }}}}{{{{ template "{name}" . }}}}{{{{ end }}}}"#
    ));
    s
}

fn get_steps_template() -> String {
    build_steps_template("cook.steps", "")
}

fn get_notes_template() -> String {
    let mut s = String::new();
    s.push_str(r#"{{ define "cook.sectionNotes" }}{{ range .Notes }}"#);
    s.push_str("\n\n{{ . }}");
    s.push_str(r#"{{ end }}{{ end }}"#);
    s.push_str(r#"{{ define "cook.notesHeader" }}## :memo: Notes{{ end }}"#);
    s.push_str(r#"{{ define "cook.notes" }}{{ range .Notes }}"#);
    s.push_str("\n\n");
    s.push_str(
        r#"{{ if eq $.Config.NoteStyle "admonition" }}{{ admonition . }}{{ else }}{{ . }}{{ end }}{{ end }}{{ end }}"#,
    );
    s.push_str(
        r#"{{ define "cook.notesSection" }}{{ if and .Notes (ne $.Config.NoteStyle "inline-admonition") }}"#,
    );
    s.push_str("\n\n");
    s.push_str(
        r#"{{ template "cook.notesHeader" . }}{{ template "cook.notes" . }}{{ end }}{{ end }}"#,
    );
    s
}

fn get_steps_with_quoted_comments_template() -> String {
    build_steps_template(
        "cook.stepsWithQuotedComments",
        r#"{{ range $s.Comments }}

> {{ . }}{{- end }}"#,
    )
}

fn get_steps_with_admonished_comments_template() -> String {
    build_steps_template(
        "cook.stepsWithAdmonishedComments",
        r#"{{ range $s.Comments }}

!!! note

{{ indent 4 . }}{{- end }}"#,
    )
}

fn get_source_template() -> String {
    let mut s = String::new();
    s.push_str(r#"{{ define "cook.sourceHeader" }}## :link: Source{{ end }}"#);
    s.push_str(r#"{{- define "cook.source" }}- {{ getSource (meta . "source") }}{{ end }}"#);
    s.push_str(r#"{{ define "cook.sourceSection" }}{{ if meta . "source" }}"#);
    s.push_str("\n\n");
    s.push_str(r#"{{ template "cook.sourceHeader" . }}"#);
    s.push_str("\n\n");
    s.push_str(r#"{{ template "cook.source" . }}{{ end }}{{ end }}"#);
    s
}

fn get_metadata_template() -> String {
    let mut s = String::new();
    s.push_str(r#"{{ define "cook.metadataHeader" }}## Metadata{{ end }}"#);
    s.push_str(r#"{{ define "cook.metadata" }}{{ range $key, $value := .Metadata }}"#);
    s.push_str("\n- {{ $key }}: {{ $value }}{{ end }}{{ end }}");
    s.push_str(r#"{{ define "cook.metadataSection" }}{{ template "cook.metadataHeader" . }}"#);
    s.push('\n');
    s.push_str(r#"{{ template "cook.metadata" . }}{{ end }}"#);
    s
}

fn get_comments_template() -> String {
    let mut s = String::new();
    s.push_str(r#"{{ define "cook.commentsHeader" }}## Comments{{ end }}"#);
    s.push_str(r#"{{ define "cook.comments" }}{{ range .Steps }}{{ range .Comments }}"#);
    s.push_str("\n- {{.}}{{- end }}{{- end }}{{ end }}");
    s.push_str(r#"{{ define "cook.commentsSection" }}{{ template "cook.commentsHeader" . }}"#);
    s.push('\n');
    s.push_str(r#"{{ template "cook.comments" . }}{{ end }}"#);
    s
}

fn get_description_template() -> String {
    let mut s = String::new();
    s.push_str(
        r#"{{ define "cook.description" }}{{ with meta . "description" }}{{ wrap $.Config.WordWrap . }}{{ end }}{{ end }}"#,
    );
    s.push_str(
        r#"{{ define "cook.descriptionSection" }}{{ if meta . "description" }}{{ template "cook.description" . }}{{ end }}{{ end }}"#,
    );
    s
}

fn get_source(source: &str) -> String {
    if (source.starts_with("http://") || source.starts_with("https://")) && !source.contains(' ') {
        format!("<{}>", source)
    } else {
        source.to_string()
    }
}

fn format_source_fields(
    name: Option<&str>,
    url: Option<&str>,
    author: Option<&str>,
    wrap_bare_url: bool,
) -> Option<String> {
    fn clean(opt: Option<&str>) -> Option<&str> {
        opt.map(str::trim).filter(|s| !s.is_empty())
    }
    match (clean(name), clean(url), clean(author)) {
        (Some(n), Some(u), _) => Some(format!("[{n}]({u})")),
        (None, Some(u), Some(a)) => Some(format!("[{a}]({u})")),
        (None, Some(u), None) => Some(if wrap_bare_url {
            get_source(u)
        } else {
            u.to_string()
        }),
        (Some(n), None, Some(a)) => Some(format!("{n} ({a})")),
        (Some(n), None, None) => Some(n.to_string()),
        (None, None, Some(a)) => Some(a.to_string()),
        (None, None, None) => None,
    }
}

fn format_source_map(
    map: &std::collections::HashMap<String, Value>,
    wrap_bare_url: bool,
) -> Option<String> {
    let field = |target: &str| -> Option<String> {
        map.iter().find_map(|(k, v)| {
            if !k.trim().eq_ignore_ascii_case(target) {
                return None;
            }
            match v {
                Value::String(s) => Some(s.trim().to_string()).filter(|t| !t.is_empty()),
                Value::Number(n) => Some(n.to_string()),
                Value::Bool(b) => Some(b.to_string()),
                _ => None,
            }
        })
    };
    let name = field("name");
    let url = field("url");
    let author = field("author");
    format_source_fields(
        name.as_deref(),
        url.as_deref(),
        author.as_deref(),
        wrap_bare_url,
    )
}

fn value_to_f64(v: &Value) -> f64 {
    if let Value::Number(n) = v {
        if let Some(f) = n.as_f64() {
            f
        } else if let Some(i) = n.as_i64() {
            i as f64
        } else if let Some(u) = n.as_u64() {
            u as f64
        } else {
            0.0
        }
    } else {
        0.0
    }
}

fn get_source_fn(args: &[Value]) -> Result<Value, FuncError> {
    if args.is_empty() {
        return Ok(Value::String(String::new()));
    }
    let out = match &args[0] {
        Value::String(s) => get_source(s),
        Value::Map(m) | Value::Object(m) => format_source_map(m, true).unwrap_or_default(),
        _ => String::new(),
    };
    Ok(Value::String(out))
}

fn sum_timers(args: &[Value]) -> Result<Value, FuncError> {
    if args.is_empty() {
        return Ok(Value::String("0 minutes".to_string()));
    }
    let steps = match &args[0] {
        Value::Array(arr) => arr,
        _ => {
            return Err(FuncError::Generic(
                "sumTimers expects an array of steps".to_string(),
            ));
        }
    };

    let mut sum = 0.0;
    for step in steps {
        if let Some(Value::Array(timers)) = match step {
            Value::Map(m) => m.get("Timers"),
            _ => None,
        } {
            for timer in timers {
                if let Value::Map(timer_map) = timer {
                    let parsed_duration = match timer_map.get("Duration") {
                        Some(Value::String(s)) => parse_range_bounds(s)
                            .map(|(lo, hi)| lo.max(hi))
                            .or_else(|| parse_fraction_or_float(s))
                            .unwrap_or(0.0),
                        Some(v) => value_to_f64(v),
                        _ => 0.0,
                    };
                    let duration = if parsed_duration > 0.0 {
                        parsed_duration
                    } else {
                        match timer_map.get("DurationRaw") {
                            Some(Value::String(s)) => parse_range_bounds(s)
                                .map(|(lo, hi)| lo.max(hi))
                                .or_else(|| parse_fraction_or_float(s))
                                .unwrap_or(0.0),
                            _ => parsed_duration,
                        }
                    };
                    let unit = match timer_map.get("Unit") {
                        Some(Value::String(s)) => s.trim().to_ascii_lowercase(),
                        _ => String::new(),
                    };
                    match unit.as_str() {
                        "day" | "days" | "d" => {
                            sum += duration * 60.0 * 24.0;
                        }
                        "hour" | "hours" | "hr" | "hrs" | "h" => {
                            sum += duration * 60.0;
                        }
                        "minute" | "minutes" | "min" | "mins" | "m" => {
                            sum += duration;
                        }
                        "second" | "seconds" | "sec" | "secs" | "s" => {
                            sum += duration / 60.0;
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    let res = if sum > 1440.0 {
        format!("{:.2} days", sum / 1440.0)
    } else if sum > 60.0 {
        // #133: human-readable "X hours Y minutes" instead of decimal hours
        let total_mins = sum.round() as i64;
        let (hours, mins) = (total_mins / 60, total_mins % 60);
        let plural = |n: i64, unit: &str| {
            if n == 1 {
                format!("1 {unit}")
            } else {
                format!("{n} {unit}s")
            }
        };
        if mins == 0 {
            plural(hours, "hour")
        } else {
            format!("{} {}", plural(hours, "hour"), plural(mins, "minute"))
        }
    } else if sum > 0.0 && sum < 1.0 {
        let secs = (sum * 60.0).round() as i64;
        if secs == 1 {
            "1 second".to_string()
        } else {
            format!("{secs} seconds")
        }
    } else {
        format!("{:.0} minutes", sum)
    };
    Ok(Value::String(res))
}

fn lower(args: &[Value]) -> Result<Value, FuncError> {
    if args.is_empty() {
        return Ok(Value::String(String::new()));
    }
    let s = match &args[0] {
        Value::String(s) => s.to_lowercase(),
        _ => String::new(),
    };
    Ok(Value::String(s))
}

fn replace(args: &[Value]) -> Result<Value, FuncError> {
    if args.len() < 3 {
        return Ok(Value::String(String::new()));
    }
    let old = match &args[0] {
        Value::String(s) => s.as_str(),
        _ => "",
    };
    let new = match &args[1] {
        Value::String(s) => s.as_str(),
        _ => "",
    };
    let input = match &args[2] {
        Value::String(s) => s.as_str(),
        _ => "",
    };
    Ok(Value::String(input.replace(old, new)))
}

fn round(args: &[Value]) -> Result<Value, FuncError> {
    if args.is_empty() {
        return Ok(Value::String(String::new()));
    }
    let val = value_to_f64(&args[0]);
    let decimals = if args.len() > 1 {
        match &args[1] {
            Value::Number(n) => n.as_i64().unwrap_or(0) as usize,
            _ => 0,
        }
    } else {
        0
    };
    let formatted = format!("{:.*}", decimals, val);
    let rounded_val = formatted.parse::<f64>().unwrap_or(val);
    Ok(Value::Number(rounded_val.into()))
}

fn add1(args: &[Value]) -> Result<Value, FuncError> {
    if args.is_empty() {
        return Ok(Value::Number(1.into()));
    }
    let val = match &args[0] {
        Value::Number(n) => n.as_i64().unwrap_or(0),
        _ => 0,
    };
    Ok(Value::Number((val + 1).into()))
}

fn find_markdown_link_end(s: &str, open_bracket: usize) -> Option<usize> {
    let tail = s.get(open_bracket..)?;
    let mut chars = tail.char_indices().peekable();
    if chars.next()?.1 != '[' {
        return None;
    }

    let mut depth = 1usize;
    let mut close_bracket = None;
    while let Some((off, ch)) = chars.next() {
        match ch {
            '\\' => {
                chars.next();
            }
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    close_bracket = Some(off);
                    break;
                }
            }
            _ => {}
        }
    }
    close_bracket?;

    if chars.next()?.1 != '(' {
        return None;
    }

    let mut paren_depth = 1usize;
    while let Some((off, ch)) = chars.next() {
        match ch {
            '\\' => {
                chars.next();
            }
            '(' => paren_depth += 1,
            ')' => {
                paren_depth -= 1;
                if paren_depth == 0 {
                    return Some(open_bracket + off + ch.len_utf8());
                }
            }
            _ => {}
        }
    }
    None
}

fn split_wrap_tokens(paragraph: &str) -> Vec<&str> {
    let mut tokens = Vec::new();
    let mut idx = 0usize;
    let len = paragraph.len();

    while idx < len {
        let Some(first) = paragraph[idx..].chars().next() else {
            break;
        };
        if first.is_whitespace() {
            idx += first.len_utf8();
            continue;
        }

        let start = idx;
        while idx < len {
            let ch = paragraph[idx..].chars().next().unwrap();
            if ch.is_whitespace() {
                break;
            }
            if ch == '['
                && let Some(link_end) = find_markdown_link_end(paragraph, idx)
            {
                idx = link_end;
                continue;
            }
            idx += ch.len_utf8();
        }
        if idx > start {
            tokens.push(&paragraph[start..idx]);
        }
    }

    tokens
}

fn wrap(args: &[Value]) -> Result<Value, FuncError> {
    if args.len() < 2 {
        return Ok(args
            .first()
            .cloned()
            .unwrap_or(Value::String(String::new())));
    }
    let limit = match &args[0] {
        Value::Number(n) => n.as_i64().unwrap_or(120) as usize,
        _ => 120,
    };
    let text = match &args[1] {
        Value::String(s) => s.as_str(),
        _ => "",
    };

    let mut result = String::new();
    let paragraphs: Vec<&str> = text.split('\n').collect();
    for (idx, paragraph) in paragraphs.iter().enumerate() {
        let mut current_line = String::new();
        for word in split_wrap_tokens(paragraph) {
            if current_line.is_empty() {
                current_line.push_str(word);
            } else if current_line.len() + 1 + word.len() > limit {
                result.push_str(&current_line);
                result.push('\n');
                current_line = word.to_string();
            } else {
                current_line.push(' ');
                current_line.push_str(word);
            }
        }
        result.push_str(&current_line);
        if idx + 1 < paragraphs.len() {
            if !current_line.is_empty()
                && !paragraphs[idx + 1].trim().is_empty()
                && !current_line.ends_with('\\')
            {
                result.push_str("\\\n");
            } else {
                result.push('\n');
            }
        }
    }
    if text.ends_with('\n') {
        result.push('\n');
    }
    Ok(Value::String(result))
}

fn indent(args: &[Value]) -> Result<Value, FuncError> {
    if args.len() < 2 {
        return Ok(Value::String(String::new()));
    }
    let spaces_count = match &args[0] {
        Value::Number(n) => n.as_i64().unwrap_or(0) as usize,
        _ => 0,
    };
    let text = match &args[1] {
        Value::String(s) => s.as_str(),
        _ => "",
    };
    let padding = " ".repeat(spaces_count);
    let mut result = String::new();
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            result.push('\n');
        }
        if !line.is_empty() {
            result.push_str(&padding);
            result.push_str(line);
        }
    }
    Ok(Value::String(result))
}

fn lookup_meta_value(target: &Value, requested: &str) -> Option<String> {
    with_metadata_aliases(|aliases| {
        let (Value::Map(map) | Value::Object(map)) = target else {
            return None;
        };
        let (meta_map, fm_map) = match (map.get("Metadata"), map.get("Frontmatter")) {
            (Some(Value::Map(m) | Value::Object(m)), Some(Value::Map(f) | Value::Object(f))) => {
                (Some(m), Some(f))
            }
            (Some(Value::Map(m) | Value::Object(m)), _) => (Some(m), None),
            _ => (None, None),
        };
        if meta_map.is_some() {
            if let Some(m) = meta_map
                && let Some(found) = aliases.lookup_in_gtmpl(m, requested)
            {
                return Some(found);
            }
            if let Some(f) = fm_map
                && let Some(found) = aliases.lookup_in_gtmpl(f, requested)
            {
                return Some(found);
            }
        } else if let Some(found) = aliases.lookup_in_gtmpl(map, requested) {
            return Some(found);
        }

        if aliases.canonical_key(requested) == "source" {
            let map_lookup = |m: &std::collections::HashMap<String, Value>| {
                m.iter().find_map(|(k, v)| {
                    if k.trim().eq_ignore_ascii_case("source")
                        && let Value::Map(src) | Value::Object(src) = v
                    {
                        format_source_map(src, false)
                    } else {
                        None
                    }
                })
            };
            if let Some(f) = fm_map
                && let Some(formatted) = map_lookup(f)
            {
                return Some(formatted);
            }
            if meta_map.is_none()
                && let Some(formatted) = map_lookup(map)
            {
                return Some(formatted);
            }
            let lookup_key = |key: &str| {
                if meta_map.is_some() {
                    meta_map
                        .and_then(|m| aliases.lookup_in_gtmpl(m, key))
                        .or_else(|| fm_map.and_then(|f| aliases.lookup_in_gtmpl(f, key)))
                } else {
                    aliases.lookup_in_gtmpl(map, key)
                }
            };
            let name = lookup_key("source.name");
            let url = lookup_key("source.url");
            let author = lookup_key("source.author");
            return format_source_fields(name.as_deref(), url.as_deref(), author.as_deref(), false);
        }
        None
    })
}

fn meta_fn(args: &[Value]) -> Result<Value, FuncError> {
    if args.len() < 2 {
        return Ok(Value::String(String::new()));
    }
    let Value::String(requested) = &args[1] else {
        return Ok(Value::String(String::new()));
    };
    Ok(Value::String(
        lookup_meta_value(&args[0], requested).unwrap_or_default(),
    ))
}

fn with_metadata_aliases<R>(f: impl FnOnce(&crate::enrichment::MetadataAliases) -> R) -> R {
    RENDER_CTX.with(|cell| {
        if let Some(ctx) = cell.borrow().as_ref() {
            f(&ctx.resources.metadata_aliases)
        } else {
            let defaults = crate::enrichment::MetadataAliases::default();
            f(&defaults)
        }
    })
}

fn total_time(args: &[Value]) -> Result<Value, FuncError> {
    if args.is_empty() {
        return Ok(Value::String(String::new()));
    }
    if let Value::Map(map) | Value::Object(map) = &args[0]
        && let Some(found) =
            with_metadata_aliases(|aliases| aliases.lookup_in_gtmpl(map, "total_time"))
    {
        return Ok(Value::String(found));
    }
    if args.len() >= 2 {
        sum_timers(&args[1..])
    } else {
        sum_timers(args)
    }
}

fn yaml_scalar(s: &str) -> String {
    let lower = s.to_ascii_lowercase();
    let needs_quote = s.is_empty()
        || s != s.trim()
        || matches!(
            lower.as_str(),
            "true" | "false" | "null" | "~" | "yes" | "no" | "on" | "off"
        )
        || s.parse::<f64>().is_ok()
        || s.starts_with([
            ':', '-', '?', '[', ']', '{', '}', '#', '&', '*', '!', '|', '>', '\'', '"', '%', '@',
            '`',
        ])
        || s.contains(": ")
        || s.contains(" #")
        || s.contains('\n')
        || s.contains('\r')
        || s.contains('\t');

    if needs_quote {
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

fn format_yaml_value(val: &Value, indent: usize) -> String {
    let pad = " ".repeat(indent);
    match val {
        Value::Nil | Value::NoValue => "null".to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => yaml_scalar(s),
        Value::Array(items) => {
            if items.is_empty() {
                return "[]".to_string();
            }
            let mut lines = Vec::with_capacity(items.len());
            for item in items {
                match item {
                    Value::Array(_) | Value::Map(_) | Value::Object(_) => {
                        let nested = format_yaml_value(item, indent + 2);
                        let trimmed = nested
                            .strip_prefix(&" ".repeat(indent + 2))
                            .unwrap_or(&nested);
                        lines.push(format!("{pad}- {trimmed}"));
                    }
                    _ => lines.push(format!("{pad}- {}", format_yaml_value(item, indent + 2))),
                }
            }
            lines.join("\n")
        }
        Value::Map(map) | Value::Object(map) => {
            if map.is_empty() {
                return "{}".to_string();
            }
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            let mut lines = Vec::with_capacity(keys.len());
            for k in keys {
                let v = &map[k];
                let key_str = yaml_scalar(k);
                match v {
                    Value::Array(a) if !a.is_empty() => {
                        lines.push(format!(
                            "{pad}{key_str}:\n{}",
                            format_yaml_value(v, indent + 2)
                        ));
                    }
                    Value::Map(m) | Value::Object(m) if !m.is_empty() => {
                        lines.push(format!(
                            "{pad}{key_str}:\n{}",
                            format_yaml_value(v, indent + 2)
                        ));
                    }
                    _ => lines.push(format!(
                        "{pad}{key_str}: {}",
                        format_yaml_value(v, indent + 2)
                    )),
                }
            }
            lines.join("\n")
        }
        _ => yaml_scalar(&val.to_string()),
    }
}

fn to_yaml(args: &[Value]) -> Result<Value, FuncError> {
    if args.is_empty() || matches!(args[0], Value::Nil | Value::NoValue) {
        return Ok(Value::String(String::new()));
    }
    Ok(Value::String(format_yaml_value(&args[0], 0)))
}

fn to_yaml_field(args: &[Value]) -> Result<Value, FuncError> {
    if args.len() < 2 {
        return Ok(Value::String(String::new()));
    }
    let key = match &args[0] {
        Value::String(s) => s.as_str(),
        _ => return Ok(Value::String(String::new())),
    };
    let val = &args[1];
    if matches!(val, Value::Nil | Value::NoValue) {
        return Ok(Value::String(format!("{}:", yaml_scalar(key))));
    }
    Ok(Value::String(format_yaml_map_entry(key, val)))
}

fn emoji_fn(args: &[Value]) -> Result<Value, FuncError> {
    if args.is_empty() {
        return Ok(Value::String(String::new()));
    }
    let (category, name) = if args.len() >= 2 {
        let cat = match &args[0] {
            Value::String(s) => s.as_str(),
            _ => "",
        };
        let n = match &args[1] {
            Value::String(s) => s.as_str(),
            _ => "",
        };
        (Some(cat), n)
    } else {
        let n = match &args[0] {
            Value::String(s) => s.as_str(),
            _ => "",
        };
        (None, n)
    };
    if name.is_empty() {
        return Ok(Value::String(String::new()));
    }

    let found = RENDER_CTX.with(|cell| {
        let borrow = cell.borrow();
        let ctx = borrow.as_ref()?;
        match category.map(|c| c.to_ascii_lowercase()).as_deref() {
            Some("ingredient" | "ingredients") => ctx.resources.emoji.lookup_ingredient(name),
            Some("cookware") => ctx.resources.emoji.lookup_cookware(name),
            Some("title" | "titles") => ctx.resources.emoji.lookup_title(name, &[]),
            Some("category" | "categories") => {
                ctx.resources.emoji.lookup_category(&[name.to_string()])
            }
            _ => ctx.resources.emoji.lookup_any(name),
        }
        .map(str::to_string)
    });

    Ok(Value::String(found.unwrap_or_default()))
}

fn ingredient_emoji_fn(args: &[Value]) -> Result<Value, FuncError> {
    let Some(Value::String(name)) = args.first() else {
        return Ok(Value::String(String::new()));
    };
    let found = RENDER_CTX.with(|cell| {
        cell.borrow()
            .as_ref()
            .and_then(|ctx| ctx.resources.emoji.lookup_ingredient(name))
            .map(str::to_string)
    });
    Ok(Value::String(found.unwrap_or_default()))
}

fn cookware_emoji_fn(args: &[Value]) -> Result<Value, FuncError> {
    let Some(Value::String(name)) = args.first() else {
        return Ok(Value::String(String::new()));
    };
    let found = RENDER_CTX.with(|cell| {
        cell.borrow()
            .as_ref()
            .and_then(|ctx| ctx.resources.emoji.lookup_cookware(name))
            .map(str::to_string)
    });
    Ok(Value::String(found.unwrap_or_default()))
}

fn extract_string_list(val: &Value) -> Vec<String> {
    match val {
        Value::Array(items) => items
            .iter()
            .filter_map(|v| match v {
                Value::String(s) if !s.trim().is_empty() => Some(s.clone()),
                _ => None,
            })
            .collect(),
        Value::String(s) if !s.trim().is_empty() => vec![s.clone()],
        _ => Vec::new(),
    }
}

fn title_emoji_fn(args: &[Value]) -> Result<Value, FuncError> {
    let (title, categories) = match args {
        [Value::Map(root) | Value::Object(root), ..] => {
            let meta_title = lookup_meta_value(&args[0], "title");
            let info_map = root.get("Info").and_then(|v| match v {
                Value::Map(m) | Value::Object(m) => Some(m),
                _ => None,
            });
            let recipe_name = info_map
                .and_then(|m| m.get("RecipeName"))
                .and_then(|v| match v {
                    Value::String(s) => Some(s.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            let cats = info_map
                .and_then(|m| m.get("Categories"))
                .map(extract_string_list)
                .unwrap_or_default();
            (meta_title.unwrap_or(recipe_name), cats)
        }
        [Value::String(title), cats_val, ..] => (title.clone(), extract_string_list(cats_val)),
        [Value::String(title)] => (title.clone(), Vec::new()),
        _ => return Ok(Value::String(String::new())),
    };

    let found = RENDER_CTX.with(|cell| {
        cell.borrow()
            .as_ref()
            .and_then(|ctx| ctx.resources.emoji.lookup_title(&title, &categories))
            .map(str::to_string)
    });
    Ok(Value::String(found.unwrap_or_default()))
}

enum ParsedQuantity {
    Single(f64),
    Range(f64, f64),
}

fn extract_amount_fields(val: &Value) -> Option<(ParsedQuantity, String)> {
    let (Value::Map(map) | Value::Object(map)) = val else {
        return None;
    };
    if let Some(Value::Bool(false)) = map.get("IsNumeric") {
        return None;
    }
    let qty = match map.get("QuantityRaw") {
        Some(Value::String(raw)) => parse_range_bounds(raw)
            .map(|(lo, hi)| ParsedQuantity::Range(lo, hi))
            .unwrap_or_else(|| {
                ParsedQuantity::Single(map.get("Quantity").map(value_to_f64).unwrap_or(0.0))
            }),
        _ => ParsedQuantity::Single(map.get("Quantity").map(value_to_f64).unwrap_or(0.0)),
    };
    let unit = match map.get("Unit") {
        Some(Value::String(s)) => s.clone(),
        _ => String::new(),
    };
    Some((qty, unit))
}

fn to_grams_fn(args: &[Value]) -> Result<Value, FuncError> {
    let (qty, unit, name) = match args {
        // 2-arg form: `toGrams .Amount .Name`
        [amount_val, Value::String(name), ..]
            if matches!(amount_val, Value::Map(_) | Value::Object(_)) =>
        {
            let Some((q, u)) = extract_amount_fields(amount_val) else {
                return Ok(Value::String(String::new()));
            };
            (q, u, name.as_str())
        }
        // 3-arg form: `toGrams .Amount.Quantity .Amount.Unit .Name`
        [qty_val, Value::String(unit), Value::String(name), ..] => {
            let q = match qty_val {
                Value::String(s) => parse_range_bounds(s)
                    .map(|(lo, hi)| ParsedQuantity::Range(lo, hi))
                    .or_else(|| parse_fraction_or_float(s).map(ParsedQuantity::Single))
                    .unwrap_or_else(|| ParsedQuantity::Single(value_to_f64(qty_val))),
                _ => ParsedQuantity::Single(value_to_f64(qty_val)),
            };
            (q, unit.clone(), name.as_str())
        }
        // 1-arg form: `toGrams .` (Ingredient map containing Amount and Name)
        [Value::Map(ing) | Value::Object(ing)] => {
            let Some(amount_val) = ing.get("Amount") else {
                return Ok(Value::String(String::new()));
            };
            let Some((q, u)) = extract_amount_fields(amount_val) else {
                return Ok(Value::String(String::new()));
            };
            let Some(Value::String(name)) = ing.get("Name") else {
                return Ok(Value::String(String::new()));
            };
            (q, u, name.as_str())
        }
        _ => return Ok(Value::String(String::new())),
    };

    let grams = RENDER_CTX.with(|cell| {
        let borrowed = cell.borrow();
        let ctx = borrowed.as_ref()?;
        match qty {
            ParsedQuantity::Single(q) => ctx
                .resources
                .weights
                .to_grams(q, &unit, name)
                .map(|g| g.to_string()),
            ParsedQuantity::Range(lo, hi) => {
                match (
                    ctx.resources.weights.to_grams(lo, &unit, name),
                    ctx.resources.weights.to_grams(hi, &unit, name),
                ) {
                    (Some(a), Some(b)) if a == b => Some(a.to_string()),
                    (Some(a), Some(b)) => Some(format!("{a}-{b}")),
                    _ => None,
                }
            }
        }
    });

    Ok(Value::String(grams.unwrap_or_default()))
}

pub(crate) fn format_yaml_map_entry(key: &str, val: &Value) -> String {
    let key_str = yaml_scalar(key);
    match val {
        Value::Array(a) if !a.is_empty() => {
            format!("{key_str}:\n{}", format_yaml_value(val, 2))
        }
        Value::Map(m) | Value::Object(m) if !m.is_empty() => {
            format!("{key_str}:\n{}", format_yaml_value(val, 2))
        }
        _ => format!("{key_str}: {}", format_yaml_value(val, 2)),
    }
}

pub(crate) fn json_to_gtmpl_value(val: serde_json::Value) -> Value {
    json_to_gtmpl(val)
}

pub(crate) fn normalize_markdown_spacing(input: &str) -> String {
    apply_markdown_format(input)
}

fn parse_fraction_or_float(raw: &str) -> Option<f64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let parse_piece = |s: &str| -> Option<f64> {
        if let Some((n, d)) = s.split_once('/') {
            let num: f64 = n.trim().parse().ok()?;
            let den: f64 = d.trim().parse().ok()?;
            (den != 0.0).then_some(num / den)
        } else {
            s.parse::<f64>().ok()
        }
    };
    let mut parts = trimmed.split_whitespace();
    let first = parse_piece(parts.next()?)?;
    match (parts.next(), parts.next()) {
        (None, _) => Some(first),
        (Some(second), None) if second.contains('/') => Some(first + parse_piece(second)?),
        _ => None,
    }
}

fn parse_range_bounds(raw: &str) -> Option<(f64, f64)> {
    let trimmed = raw.trim();
    let (start_s, end_s) = trimmed
        .split_once('-')
        .or_else(|| trimmed.split_once('–'))
        .or_else(|| trimmed.split_once('—'))?;
    let start = parse_fraction_or_float(start_s)?;
    let end = parse_fraction_or_float(end_s)?;
    (start.is_finite() && end.is_finite() && start >= 0.0 && end >= 0.0).then_some((start, end))
}

fn parse_scale_factor(val: &Value) -> Option<f64> {
    let factor = match val {
        Value::Number(_) => value_to_f64(val),
        Value::String(s) => parse_fraction_or_float(s)?,
        _ => return None,
    };
    (factor.is_finite() && factor > 0.0).then_some(factor)
}

fn bundled_converter() -> &'static cooklang::Converter {
    static CONVERTER: std::sync::OnceLock<cooklang::Converter> = std::sync::OnceLock::new();
    CONVERTER.get_or_init(cooklang::Converter::bundled)
}

fn prefers_fraction(unit: &str, raw_was_fraction: bool) -> bool {
    if raw_was_fraction {
        return true;
    }
    let u = unit.trim();
    if u.is_empty() {
        return true;
    }
    let converter = bundled_converter();
    let found = converter
        .find_unit(u)
        .or_else(|| converter.find_unit(&u.to_ascii_lowercase()));
    matches!(
        found.and_then(|unit_info| unit_info.system),
        Some(cooklang::convert::System::Imperial)
    )
}

fn format_scaled_number(val: f64, prefer_fraction: bool) -> String {
    let snapped = (val * 1e5).round() / 1e5;
    if (snapped - snapped.round()).abs() < 1e-4 {
        return format!("{}", snapped.round() as i64);
    }
    if prefer_fraction
        && snapped > 0.0
        && let Some(cooklang::quantity::Number::Fraction {
            whole, num, den, ..
        }) = cooklang::quantity::Number::new_approx(snapped, 0.02, 8, 100)
    {
        if num == 0 {
            return whole.to_string();
        }
        if whole == 0 {
            return format!("{num}/{den}");
        }
        return format!("{whole} {num}/{den}");
    }
    let s = format!("{:.2}", snapped);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn round_clean_f64(val: f64) -> f64 {
    let formatted = format!("{:.4}", val);
    formatted.parse::<f64>().unwrap_or(val)
}

fn scale_amount_map(
    map: &std::collections::HashMap<String, Value>,
    factor: f64,
) -> std::collections::HashMap<String, Value> {
    let mut out = map.clone();
    let is_numeric = matches!(map.get("IsNumeric"), Some(Value::Bool(true)));
    let is_fixed = matches!(map.get("Fixed"), Some(Value::Bool(true)));
    if !is_numeric || is_fixed {
        return out;
    }

    let orig_qty = map.get("Quantity").map(value_to_f64).unwrap_or(0.0);
    let orig_raw = match map.get("QuantityRaw") {
        Some(Value::String(s)) => s.clone(),
        _ => String::new(),
    };
    let unit = match map.get("Unit") {
        Some(Value::String(s)) => s.clone(),
        _ => String::new(),
    };

    let raw_was_fraction = orig_raw.contains('/');
    let prefer_frac = prefers_fraction(&unit, raw_was_fraction);

    if let Some((start, end)) = parse_range_bounds(&orig_raw) {
        let s_scaled = start * factor;
        let e_scaled = end * factor;
        out.insert(
            "Quantity".to_string(),
            Value::Number(round_clean_f64(s_scaled).into()),
        );
        out.insert(
            "QuantityRaw".to_string(),
            Value::String(format!(
                "{}-{}",
                format_scaled_number(s_scaled, prefer_frac),
                format_scaled_number(e_scaled, prefer_frac)
            )),
        );
        return out;
    }

    let base = parse_fraction_or_float(&orig_raw).unwrap_or(orig_qty);
    let scaled = base * factor;
    out.insert(
        "Quantity".to_string(),
        Value::Number(round_clean_f64(scaled).into()),
    );
    out.insert(
        "QuantityRaw".to_string(),
        Value::String(format_scaled_number(scaled, prefer_frac)),
    );
    out
}

fn scale_servings_string(raw: &str, factor: f64) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some((start, end)) = parse_range_bounds(trimmed) {
        let prefer_frac = trimmed.contains('/');
        return Some(format!(
            "{}-{}",
            format_scaled_number(start * factor, prefer_frac),
            format_scaled_number(end * factor, prefer_frac)
        ));
    }
    if let Some(n) = parse_fraction_or_float(trimmed) {
        return Some(format_scaled_number(n * factor, false));
    }

    let mut ws_positions = Vec::new();
    let mut prev_ws = false;
    for (idx, ch) in trimmed.char_indices() {
        if ch.is_ascii_whitespace() {
            if !prev_ws {
                ws_positions.push(idx);
                if ws_positions.len() >= 4 {
                    break;
                }
            }
            prev_ws = true;
        } else {
            prev_ws = false;
        }
    }
    for split_idx in ws_positions.into_iter().rev() {
        let prefix = trimmed[..split_idx].trim_end();
        let suffix = &trimmed[split_idx..];
        if let Some((start, end)) = parse_range_bounds(prefix) {
            let prefer_frac = prefix.contains('/');
            return Some(format!(
                "{}-{}{}",
                format_scaled_number(start * factor, prefer_frac),
                format_scaled_number(end * factor, prefer_frac),
                suffix
            ));
        }
        if let Some(n) = parse_fraction_or_float(prefix) {
            return Some(format!(
                "{}{}",
                format_scaled_number(n * factor, false),
                suffix
            ));
        }
    }
    None
}

fn scale_gtmpl_value(val: &Value, factor: f64) -> Value {
    match val {
        Value::Number(_) => Value::Number(round_clean_f64(value_to_f64(val) * factor).into()),
        Value::String(s) => {
            if let Some((start, end)) = parse_range_bounds(s) {
                let prefer_frac = s.contains('/');
                return Value::String(format!(
                    "{}-{}",
                    format_scaled_number(start * factor, prefer_frac),
                    format_scaled_number(end * factor, prefer_frac)
                ));
            }
            if let Some(num) = parse_fraction_or_float(s) {
                Value::String(format_scaled_number(num * factor, s.contains('/')))
            } else {
                Value::String(s.clone())
            }
        }
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|item| scale_gtmpl_value(item, factor))
                .collect(),
        ),
        Value::Map(map) | Value::Object(map) => {
            // 1. Amount map (`IsNumeric`, `Quantity`, `QuantityRaw`, `Unit`)
            if map.contains_key("Quantity") && map.contains_key("IsNumeric") {
                return Value::Map(scale_amount_map(map, factor));
            }
            // 2. Ingredient map (`Name`, `Amount`)
            if let Some(amt) = map.get("Amount") {
                let mut out = map.clone();
                out.insert("Amount".to_string(), scale_gtmpl_value(amt, factor));
                return Value::Map(out);
            }
            // 3. Recipe map (`Steps` / `Ingredients` / `Metadata` / `Frontmatter`)
            if map.contains_key("Steps") || map.contains_key("Ingredients") {
                let mut out = map.clone();
                if let Some(ings) = map.get("Ingredients") {
                    out.insert("Ingredients".to_string(), scale_gtmpl_value(ings, factor));
                }
                if let Some(Value::Array(steps)) = map.get("Steps") {
                    let scaled_steps = steps
                        .iter()
                        .map(|step| {
                            if let Value::Map(sm) | Value::Object(sm) = step {
                                let mut sm_out = sm.clone();
                                if let Some(step_ings) = sm.get("Ingredients") {
                                    sm_out.insert(
                                        "Ingredients".to_string(),
                                        scale_gtmpl_value(step_ings, factor),
                                    );
                                }
                                Value::Map(sm_out)
                            } else {
                                step.clone()
                            }
                        })
                        .collect();
                    out.insert("Steps".to_string(), Value::Array(scaled_steps));
                }
                if let Some(Value::Array(sections)) = map.get("Sections") {
                    let scaled_sections = sections
                        .iter()
                        .map(|sec| {
                            if let Value::Map(sec_m) | Value::Object(sec_m) = sec {
                                let mut sec_out = sec_m.clone();
                                if let Some(Value::Array(sec_steps)) = sec_m.get("Steps") {
                                    let scaled_sec_steps = sec_steps
                                        .iter()
                                        .map(|step| {
                                            if let Value::Map(sm) | Value::Object(sm) = step {
                                                let mut sm_out = sm.clone();
                                                if let Some(step_ings) = sm.get("Ingredients") {
                                                    sm_out.insert(
                                                        "Ingredients".to_string(),
                                                        scale_gtmpl_value(step_ings, factor),
                                                    );
                                                }
                                                Value::Map(sm_out)
                                            } else {
                                                step.clone()
                                            }
                                        })
                                        .collect();
                                    sec_out.insert(
                                        "Steps".to_string(),
                                        Value::Array(scaled_sec_steps),
                                    );
                                }
                                Value::Map(sec_out)
                            } else {
                                sec.clone()
                            }
                        })
                        .collect();
                    out.insert("Sections".to_string(), Value::Array(scaled_sections));
                }
                for field in ["Metadata", "Frontmatter"] {
                    if let Some(Value::Map(meta) | Value::Object(meta)) = map.get(field) {
                        let mut meta_out = meta.clone();
                        for (k, v) in meta {
                            if with_metadata_aliases(|aliases| aliases.is_servings_key(k)) {
                                match v {
                                    Value::String(s) => {
                                        if let Some(scaled) = scale_servings_string(s, factor) {
                                            meta_out.insert(k.clone(), Value::String(scaled));
                                        }
                                    }
                                    Value::Number(_) => {
                                        let scaled = value_to_f64(v) * factor;
                                        if (scaled - scaled.round()).abs() < 1e-4 {
                                            meta_out.insert(
                                                k.clone(),
                                                Value::Number((scaled.round() as i64).into()),
                                            );
                                        } else {
                                            meta_out.insert(
                                                k.clone(),
                                                Value::Number(round_clean_f64(scaled).into()),
                                            );
                                        }
                                    }
                                    _ => {}
                                }
                            }
                        }
                        out.insert(field.to_string(), Value::Map(meta_out));
                    }
                }
                return Value::Map(out);
            }
            Value::Map(map.clone())
        }
        other => other.clone(),
    }
}

fn scale_fn(args: &[Value]) -> Result<Value, FuncError> {
    if args.len() < 2 {
        return Ok(args.last().cloned().unwrap_or(Value::Nil));
    }
    let Some(factor) = parse_scale_factor(&args[0]) else {
        return Err(FuncError::Generic(
            "scale expects a positive numeric factor (e.g. 0.5, 2, or \"1/2\")".to_string(),
        ));
    };
    Ok(scale_gtmpl_value(&args[1], factor))
}

fn is_known_admonition_type(kind: &str) -> bool {
    matches!(
        kind,
        "note"
            | "tip"
            | "warning"
            | "info"
            | "caution"
            | "important"
            | "abstract"
            | "summary"
            | "tldr"
            | "todo"
            | "hint"
            | "success"
            | "check"
            | "done"
            | "question"
            | "help"
            | "faq"
            | "failure"
            | "fail"
            | "missing"
            | "danger"
            | "error"
            | "bug"
            | "example"
            | "quote"
            | "cite"
    )
}

pub(crate) fn has_callout_prefix(line: &str) -> bool {
    let trimmed = line.trim();
    if let Some(rest) = trimmed.strip_prefix("[!")
        && let Some(close) = rest.find(']')
    {
        let raw_kind = rest[..close].trim().to_ascii_lowercase();
        return is_known_admonition_type(&raw_kind);
    }
    false
}

fn format_admonition(raw: &str) -> String {
    let trimmed = raw.trim();
    let (kind, title, body) = if let Some(rest) = trimmed.strip_prefix("[!")
        && let Some(close) = rest.find(']')
    {
        let raw_kind = rest[..close].trim().to_ascii_lowercase();
        if is_known_admonition_type(&raw_kind) {
            let after = &rest[close + 1..];
            if let Some((first_line, rest_lines)) = after.split_once('\n') {
                let t = first_line.trim();
                (raw_kind, (!t.is_empty()).then_some(t), rest_lines.trim())
            } else {
                let after_trim = after.trim_start();
                if let Some(quoted_rest) = after_trim.strip_prefix('"')
                    && let Some(end_q) = quoted_rest.find('"')
                    && !quoted_rest[..end_q].trim().is_empty()
                {
                    (
                        raw_kind,
                        Some(quoted_rest[..end_q].trim()),
                        quoted_rest[end_q + 1..].trim(),
                    )
                } else {
                    (raw_kind, None, after_trim.trim())
                }
            }
        } else {
            ("note".to_string(), None, trimmed)
        }
    } else {
        ("note".to_string(), None, trimmed)
    };

    let mut out = match title {
        Some(t) => format!("!!! {kind} \"{}\"", t.replace('"', "\\\"")),
        None => format!("!!! {kind}"),
    };
    if !body.is_empty() {
        out.push_str("\n\n");
        for (i, line) in body.split('\n').enumerate() {
            if i > 0 {
                out.push('\n');
            }
            if !line.is_empty() {
                out.push_str("    ");
                out.push_str(line);
            }
        }
    }
    out
}

fn admonition_fn(args: &[Value]) -> Result<Value, FuncError> {
    let Some(Value::String(text)) = args.first() else {
        return Ok(Value::String(String::new()));
    };
    Ok(Value::String(format_admonition(text)))
}

fn link_recipe_fn(args: &[Value]) -> Result<Value, FuncError> {
    let (name, reference) = match args {
        [Value::String(n), Value::String(r), ..] => (n.as_str(), r.as_str()),
        [Value::String(n), ..] => (n.as_str(), ""),
        [Value::Map(m) | Value::Object(m)] => {
            let n = match m.get("Name") {
                Some(Value::String(s)) => s.as_str(),
                _ => return Ok(Value::String(String::new())),
            };
            let r = match m.get("Reference") {
                Some(Value::String(s)) => s.as_str(),
                _ => "",
            };
            (n, r)
        }
        _ => return Ok(Value::String(String::new())),
    };
    let linked = RENDER_CTX.with(|cell| {
        let borrow = cell.borrow();
        let ctx = borrow.as_ref()?;
        if !reference.trim().is_empty() {
            return crate::enrichment::resolve_recipe_reference_markdown_link(
                reference,
                &ctx.current_recipe_path,
                &ctx.current_output_path,
                &ctx.config,
            )
            .map(|rel| crate::enrichment::format_markdown_link(name, &rel));
        }
        Some(ctx.resources.links.link(name, &ctx.current_output_path))
    });
    Ok(Value::String(linked.unwrap_or_else(|| name.to_string())))
}

fn json_to_gtmpl(val: serde_json::Value) -> Value {
    match val {
        serde_json::Value::Null => Value::Nil,
        serde_json::Value::Bool(b) => Value::Bool(b),
        serde_json::Value::Number(num) => {
            if let Some(i) = num.as_i64() {
                Value::Number(i.into())
            } else if let Some(u) = num.as_u64() {
                Value::Number((u as i64).into())
            } else if let Some(f) = num.as_f64() {
                Value::Number(f.into())
            } else {
                Value::Nil
            }
        }
        serde_json::Value::String(s) => Value::String(s),
        serde_json::Value::Array(arr) => {
            let mapped = arr.into_iter().map(json_to_gtmpl).collect();
            Value::Array(mapped)
        }
        serde_json::Value::Object(obj) => {
            let mut map = std::collections::HashMap::new();
            for (k, v) in obj {
                map.insert(k, json_to_gtmpl(v));
            }
            Value::Map(map)
        }
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct FenceState(Option<(char, usize)>);

impl FenceState {
    pub(crate) fn is_in_fence(&self) -> bool {
        self.0.is_some()
    }

    pub(crate) fn parse_fence(line: &str) -> Option<(char, usize, &str)> {
        let trimmed = line.trim_start();
        let leading_spaces = line.len() - trimmed.len();
        if leading_spaces > 3 {
            return None;
        }
        let mut chars = trimmed.chars();
        let ch = chars.next()?;
        if ch != '`' && ch != '~' {
            return None;
        }
        let count = trimmed.chars().take_while(|&c| c == ch).count();
        if count < 3 {
            return None;
        }
        let info = &trimmed[count..];
        Some((ch, count, info))
    }

    /// Feed a line into the fence tracker. Returns `true` if this line opened or closed a fence.
    pub(crate) fn feed(&mut self, line: &str) -> bool {
        let Some((ch, count, info)) = Self::parse_fence(line) else {
            return false;
        };
        match self.0 {
            None => {
                if ch == '`' && info.contains('`') {
                    return false;
                }
                self.0 = Some((ch, count));
                true
            }
            Some((open_ch, open_len)) => {
                if ch == open_ch && count >= open_len && info.trim().is_empty() {
                    self.0 = None;
                    true
                } else {
                    false
                }
            }
        }
    }
}

fn apply_markdown_format(input: &str) -> String {
    let s = input.replace("\r\n", "\n");
    let has_trailing_nl = s.ends_with('\n');
    let mut lines: Vec<&str> = s.split('\n').collect();
    if has_trailing_nl {
        lines.pop();
    }

    let mut fence = FenceState::default();
    let mut out_lines: Vec<&str> = Vec::with_capacity(lines.len());
    let mut consecutive_blanks = 0usize;

    for line in lines {
        if fence.is_in_fence() {
            fence.feed(line);
            out_lines.push(line);
            consecutive_blanks = 0;
            continue;
        }
        if fence.feed(line) {
            out_lines.push(line.trim_end_matches([' ', '\t']));
            consecutive_blanks = 0;
            continue;
        }
        let cleaned = line.trim_end_matches([' ', '\t']);
        if cleaned.is_empty() {
            consecutive_blanks += 1;
            if consecutive_blanks <= 1 {
                out_lines.push("");
            }
        } else {
            consecutive_blanks = 0;
            out_lines.push(cleaned);
        }
    }

    let mut result = out_lines.join("\n");
    if has_trailing_nl {
        result.push('\n');
    }
    result
}

/// Resolve a single configured template entry to its on-disk path.
/// Base filenames walk up parent directories toward `recipe_search_root` (inclusive).
pub(crate) fn resolve_template_path(
    recipe_search_root: &str,
    recipe_path: &str,
    template_file: &str,
) -> PathBuf {
    if crate::cook::is_relative_path(template_file) {
        Path::new(recipe_search_root).join(template_file)
    } else if crate::cook::is_base_filename(template_file) {
        let parent = Path::new(recipe_path)
            .parent()
            .unwrap_or_else(|| Path::new(""));
        let search_root_raw = if recipe_search_root.is_empty() {
            Path::new(".")
        } else {
            Path::new(recipe_search_root)
        };
        let search_root_canon = search_root_raw
            .canonicalize()
            .unwrap_or_else(|_| search_root_raw.to_path_buf());
        let start_dir = parent
            .canonicalize()
            .unwrap_or_else(|_| parent.to_path_buf());

        if start_dir.starts_with(&search_root_canon) {
            let mut cursor: Option<&Path> = Some(&start_dir);
            while let Some(dir) = cursor {
                let candidate = dir.join(template_file);
                if candidate.is_file() {
                    return candidate;
                }
                if dir == search_root_canon {
                    break;
                }
                cursor = dir.parent();
            }
        }

        parent.join(template_file)
    } else {
        PathBuf::from(template_file)
    }
}

pub(crate) fn resolve_template_paths_for_recipe(
    recipe_search_root: &str,
    recipe_path: &str,
    template_files: &[String],
) -> Vec<PathBuf> {
    let mut resolved = Vec::new();
    for template_file in template_files {
        let full_template_path =
            resolve_template_path(recipe_search_root, recipe_path, template_file);
        if full_template_path.exists() && full_template_path.is_file() {
            resolved.push(full_template_path);
        } else {
            log::debug!(
                "Did not find template file {:?} for recipe {}",
                full_template_path,
                recipe_path
            );
        }
    }
    resolved
}

fn get_documentation_template(
    recipe_search_root: &str,
    recipe_path: &str,
    template_files: &[String],
) -> Result<String, String> {
    let template_files_for_recipe =
        resolve_template_paths_for_recipe(recipe_search_root, recipe_path, template_files);
    let missing_any = template_files_for_recipe.len() < template_files.len();

    log::debug!(
        "Using template files {:?} for recipe {}",
        template_files,
        recipe_path
    );
    let mut all_template_contents = String::new();

    for file_path in &template_files_for_recipe {
        let contents = fs::read_to_string(file_path)
            .map_err(|e| format!("Failed to read template file {:?}: {}", file_path, e))?;
        all_template_contents.push_str(&contents);
    }

    if missing_any && !template_files_for_recipe.is_empty() {
        log::warn!(
            "Some configured template files were not found for recipe {}; using loaded template(s)",
            recipe_path
        );
    }

    if template_files_for_recipe.is_empty() || all_template_contents.is_empty() {
        all_template_contents.push_str(DEFAULT_DOCUMENTATION_TEMPLATE);
    }

    Ok(all_template_contents)
}

fn get_documentation_templates(
    recipe_search_root: &str,
    recipe_path: &str,
    template_files: &[String],
) -> Result<Vec<String>, String> {
    let doc_template = get_documentation_template(recipe_search_root, recipe_path, template_files)?;
    Ok(vec![
        get_header_template(),
        get_image_template(),
        get_lazy_image_template(),
        get_table_template(),
        get_ingredients_template(),
        get_cookware_template(),
        get_steps_template(),
        get_notes_template(),
        get_steps_with_quoted_comments_template(),
        get_steps_with_admonished_comments_template(),
        get_source_template(),
        get_description_template(),
        get_metadata_template(),
        get_comments_template(),
        doc_template,
    ])
}

/// Load, register helper functions, and compile documentation templates for a recipe.
pub(crate) fn build_documentation_template(
    recipe_search_root: &str,
    recipe_path: &str,
    template_files: &[String],
) -> Result<Template, String> {
    let mut doc_template = Template::default();
    doc_template.add_funcs(&[
        (
            "getSource",
            get_source_fn as fn(&[Value]) -> Result<Value, FuncError>,
        ),
        (
            "sumTimers",
            sum_timers as fn(&[Value]) -> Result<Value, FuncError>,
        ),
        (
            "totalTime",
            total_time as fn(&[Value]) -> Result<Value, FuncError>,
        ),
        (
            "toYaml",
            to_yaml as fn(&[Value]) -> Result<Value, FuncError>,
        ),
        (
            "toYamlField",
            to_yaml_field as fn(&[Value]) -> Result<Value, FuncError>,
        ),
        (
            "emoji",
            emoji_fn as fn(&[Value]) -> Result<Value, FuncError>,
        ),
        (
            "ingredientEmoji",
            ingredient_emoji_fn as fn(&[Value]) -> Result<Value, FuncError>,
        ),
        (
            "cookwareEmoji",
            cookware_emoji_fn as fn(&[Value]) -> Result<Value, FuncError>,
        ),
        (
            "titleEmoji",
            title_emoji_fn as fn(&[Value]) -> Result<Value, FuncError>,
        ),
        (
            "toGrams",
            to_grams_fn as fn(&[Value]) -> Result<Value, FuncError>,
        ),
        (
            "linkRecipe",
            link_recipe_fn as fn(&[Value]) -> Result<Value, FuncError>,
        ),
        (
            "admonition",
            admonition_fn as fn(&[Value]) -> Result<Value, FuncError>,
        ),
        (
            "scale",
            scale_fn as fn(&[Value]) -> Result<Value, FuncError>,
        ),
        ("meta", meta_fn as fn(&[Value]) -> Result<Value, FuncError>),
        ("lower", lower as fn(&[Value]) -> Result<Value, FuncError>),
        (
            "replace",
            replace as fn(&[Value]) -> Result<Value, FuncError>,
        ),
        ("round", round as fn(&[Value]) -> Result<Value, FuncError>),
        ("add1", add1 as fn(&[Value]) -> Result<Value, FuncError>),
        ("wrap", wrap as fn(&[Value]) -> Result<Value, FuncError>),
        ("indent", indent as fn(&[Value]) -> Result<Value, FuncError>),
    ]);

    let templates_list =
        get_documentation_templates(recipe_search_root, recipe_path, template_files)?;
    for t in templates_list {
        doc_template
            .parse(t)
            .map_err(|e| format!("Failed to parse template: {e}"))?;
    }

    Ok(doc_template)
}

fn should_convert_to_webp(src_ext: &str, config: &crate::types::Config) -> bool {
    if config.convert_images != "webp" || src_ext.is_empty() || src_ext == "webp" {
        return false;
    }
    if !config.image_ext_map.is_empty() {
        return config
            .image_ext_map
            .get(src_ext)
            .is_some_and(|target| target == "webp");
    }
    matches!(src_ext, "jpg" | "jpeg")
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct AssetCopyOutcome {
    dest_name: String,
    fell_back: bool,
}

fn is_asset_up_to_date(src: &Path, dest: &Path) -> bool {
    let Ok(src_meta) = fs::metadata(src) else {
        return false;
    };
    let Ok(dest_meta) = fs::metadata(dest) else {
        return false;
    };
    if !dest_meta.is_file() || dest_meta.len() == 0 {
        return false;
    }
    match (src_meta.modified(), dest_meta.modified()) {
        (Ok(src_mtime), Ok(dest_mtime)) => dest_mtime >= src_mtime,
        _ => false,
    }
}

static RECOVERY_COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn decode_lenient_jpeg_to_pnm(src: &Path) -> Result<Vec<u8>, String> {
    use zune_jpeg::JpegDecoder;
    use zune_jpeg::zune_core::bytestream::ZCursor;
    use zune_jpeg::zune_core::colorspace::ColorSpace;
    use zune_jpeg::zune_core::options::DecoderOptions;

    let bytes = fs::read(src).map_err(|e| format!("read failed: {e}"))?;
    let options = DecoderOptions::default()
        .jpeg_set_out_colorspace(ColorSpace::RGB)
        .set_strict_mode(false);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(&bytes), options);
    let pixels = decoder
        .decode()
        .map_err(|e| format!("JPEG decode failed: {e:?}"))?;
    let info = decoder
        .info()
        .ok_or_else(|| "missing JPEG image dimensions".to_string())?;
    let w = info.width as usize;
    let h = info.height as usize;
    if w == 0 || h == 0 {
        return Err("invalid JPEG dimensions".to_string());
    }
    let cs = decoder.output_colorspace();
    let (magic, expected_len) = match cs {
        Some(ColorSpace::RGB) => ("P6", w.saturating_mul(h).saturating_mul(3)),
        Some(ColorSpace::Luma) => ("P5", w.saturating_mul(h)),
        other => return Err(format!("unsupported decoded colorspace: {other:?}")),
    };
    if pixels.len() < expected_len {
        return Err(format!(
            "decoded buffer too short ({} < {})",
            pixels.len(),
            expected_len
        ));
    }
    let header = format!("{magic}\n{w} {h}\n255\n");
    let mut out = Vec::with_capacity(header.len() + expected_len);
    out.extend_from_slice(header.as_bytes());
    out.extend_from_slice(&pixels[..expected_len]);
    Ok(out)
}

fn convert_truncated_jpeg_to_webp(
    src: &Path,
    dest: &Path,
    cwebp_bin: &str,
    quality: &str,
) -> Result<(), String> {
    let pnm = decode_lenient_jpeg_to_pnm(src)?;
    let id = RECOVERY_COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let tmp_pnm = std::env::temp_dir().join(format!(
        "cook_docs_jpeg_recover_{}_{id}.ppm",
        std::process::id()
    ));
    fs::write(&tmp_pnm, &pnm).map_err(|e| format!("write temp PNM failed: {e}"))?;
    let result = std::process::Command::new(cwebp_bin)
        .args(["-q", quality])
        .arg(&tmp_pnm)
        .arg("-o")
        .arg(dest)
        .output();
    let _ = fs::remove_file(&tmp_pnm);
    match result {
        Ok(out) if out.status.success() => Ok(()),
        Ok(out) => Err(format!(
            "cwebp PNM encode failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )),
        Err(e) => Err(format!("could not invoke {cwebp_bin}: {e}")),
    }
}

fn copy_or_convert_asset_with(
    src: &Path,
    dest_dir: &Path,
    image_file_name: &str,
    config: &crate::types::Config,
    cwebp_bin: &str,
) -> Option<AssetCopyOutcome> {
    copy_or_convert_asset_with_bins(src, dest_dir, image_file_name, config, cwebp_bin, "oxipng")
}

fn copy_or_convert_asset_with_bins(
    src: &Path,
    dest_dir: &Path,
    image_file_name: &str,
    config: &crate::types::Config,
    cwebp_bin: &str,
    oxipng_bin: &str,
) -> Option<AssetCopyOutcome> {
    if let Err(e) = fs::create_dir_all(dest_dir) {
        log::warn!(
            "Could not create assets directory {}: {}",
            dest_dir.display(),
            e
        );
        return None;
    }

    let src_ext = Path::new(image_file_name)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.trim().trim_start_matches('.').to_ascii_lowercase())
        .unwrap_or_default();

    let mut fell_back = false;
    if should_convert_to_webp(&src_ext, config) {
        let dest_name = crate::cook::build_image_slug(image_file_name, "webp");
        if !dest_name.is_empty() {
            let dest = dest_dir.join(&dest_name);
            if !config.force && is_asset_up_to_date(src, &dest) {
                log::debug!(
                    "Skipping up-to-date WebP asset {} (newer than {})",
                    dest.display(),
                    src.display()
                );
                return Some(AssetCopyOutcome {
                    dest_name,
                    fell_back: false,
                });
            }
            let existed_before = dest.exists();
            let quality = config.image_quality.to_string();
            // ponytail: delegates lossy WebP encoding to cwebp to avoid libwebp-sys C cross-compile bloat -> swap to pure-Rust lossy WebP encoder crate once mature
            match std::process::Command::new(cwebp_bin)
                .args(["-q", &quality, "-metadata", "all"])
                .arg(src)
                .arg("-o")
                .arg(&dest)
                .output()
            {
                Ok(out) if out.status.success() => {
                    return Some(AssetCopyOutcome {
                        dest_name,
                        fell_back: false,
                    });
                }
                Ok(out) => {
                    let stderr = String::from_utf8_lossy(&out.stderr);
                    if matches!(src_ext.as_str(), "jpg" | "jpeg") {
                        match convert_truncated_jpeg_to_webp(src, &dest, cwebp_bin, &quality) {
                            Ok(()) => {
                                log::info!(
                                    "Recovered truncated JPEG {} via pure-Rust decoder and converted to WebP",
                                    src.display()
                                );
                                return Some(AssetCopyOutcome {
                                    dest_name,
                                    fell_back: false,
                                });
                            }
                            Err(recover_err) => {
                                if !existed_before {
                                    let _ = fs::remove_file(&dest);
                                }
                                log::warn!(
                                    "Failed converting {} to WebP via {} ({}); pure-Rust JPEG recovery also failed ({}); copying original file instead",
                                    src.display(),
                                    cwebp_bin,
                                    stderr.trim(),
                                    recover_err
                                );
                                fell_back = true;
                            }
                        }
                    } else {
                        if !existed_before {
                            let _ = fs::remove_file(&dest);
                        }
                        log::warn!(
                            "Failed converting {} to WebP via {} ({}); copying original file instead",
                            src.display(),
                            cwebp_bin,
                            stderr.trim()
                        );
                        fell_back = true;
                    }
                }
                Err(e) => {
                    if !existed_before {
                        let _ = fs::remove_file(&dest);
                    }
                    log::warn!(
                        "Could not run {} to convert {} to WebP ({}); copying original file instead",
                        cwebp_bin,
                        src.display(),
                        e
                    );
                    fell_back = true;
                }
            }
        }
    }

    // Preserve actual source file extension when copying or optimizing PNG bytes
    let dest_name = crate::cook::build_image_slug(image_file_name, "");
    if dest_name.is_empty() {
        return None;
    }

    let dest = dest_dir.join(&dest_name);
    if let (Ok(src_canon), Ok(dest_canon)) = (src.canonicalize(), dest.canonicalize())
        && src_canon == dest_canon
    {
        return Some(AssetCopyOutcome {
            dest_name,
            fell_back,
        });
    }

    if src_ext == "png" && config.optimize_png {
        if !config.force && is_asset_up_to_date(src, &dest) {
            log::debug!(
                "Skipping up-to-date PNG asset {} (newer than {})",
                dest.display(),
                src.display()
            );
            return Some(AssetCopyOutcome {
                dest_name,
                fell_back,
            });
        }
        let existed_before = dest.exists();
        let mut cmd = std::process::Command::new(oxipng_bin);
        if let Some(level) = config.optimize_png_level {
            cmd.args(["-o", &level.to_string()]);
        }
        // ponytail: delegates PNG optimization to external oxipng CLI to keep compile times/binary small -> embed oxipng crate if offline single-binary optimization is needed
        match cmd
            .args(["--strip", "safe", "--out"])
            .arg(&dest)
            .arg(src)
            .output()
        {
            Ok(out) if out.status.success() => {
                return Some(AssetCopyOutcome {
                    dest_name,
                    fell_back,
                });
            }
            Ok(out) => {
                if !existed_before {
                    let _ = fs::remove_file(&dest);
                }
                let stderr = String::from_utf8_lossy(&out.stderr);
                log::warn!(
                    "Failed optimizing PNG {} via {} ({}); copying original file instead",
                    src.display(),
                    oxipng_bin,
                    stderr.trim()
                );
            }
            Err(e) => {
                if !existed_before {
                    let _ = fs::remove_file(&dest);
                }
                log::warn!(
                    "Could not run {} to optimize PNG {} ({}); copying original file instead",
                    oxipng_bin,
                    src.display(),
                    e
                );
            }
        }
    }

    if let Err(e) = fs::copy(src, &dest) {
        log::warn!(
            "Error copying recipe image {} to {}: {}",
            src.display(),
            dest.display(),
            e
        );
        return None;
    }

    Some(AssetCopyOutcome {
        dest_name,
        fell_back,
    })
}

fn copy_recipe_asset(recipe: &Recipe) -> Option<AssetCopyOutcome> {
    if recipe.config.assets_dir.is_empty() || recipe.info.image_file_path.is_empty() {
        return None;
    }

    let src = Path::new(&recipe.info.image_file_path);
    if !src.is_file() {
        return None;
    }

    copy_or_convert_asset_with(
        src,
        Path::new(&recipe.config.assets_dir),
        &recipe.info.image_file_name,
        &recipe.config,
        "cwebp",
    )
}

pub fn print_documentation(recipe: &Recipe) {
    let resources = Arc::new(RenderResources::from_config(&recipe.config));
    print_documentation_with_resources(recipe, &resources);
}

pub fn print_documentation_with_resources(recipe: &Recipe, resources: &Arc<RenderResources>) {
    let _ = try_print_documentation_with_resources(recipe, resources);
}

pub(crate) fn try_print_documentation_with_resources(
    recipe: &Recipe,
    resources: &Arc<RenderResources>,
) -> bool {
    if recipe.config.jsonify {
        let json_out = if recipe.config.json_array {
            serde_json::to_string_pretty(&[recipe])
        } else {
            serde_json::to_string_pretty(recipe)
        };
        if let Ok(j) = json_out {
            println!("{}", j);
        }
        return true;
    }

    log::info!(
        "Generating markdown file for recipe {}",
        recipe.info.new_recipe_file_path
    );

    let doc_template = match build_documentation_template(
        &recipe.config.recipe_search_root,
        &recipe.info.recipe_file_path,
        &recipe.config.template_files,
    ) {
        Ok(t) => t,
        Err(e) => {
            log::warn!(
                "Error preparing template for {}: {}",
                recipe.info.recipe_file_path,
                e
            );
            return false;
        }
    };

    // 3. Copy/convert companion asset before rendering so ImageSlug matches actual written file on fallback
    let effective_recipe: std::borrow::Cow<'_, Recipe> = if !recipe.config.dry_run
        && let Some(outcome) = copy_recipe_asset(recipe)
        && outcome.fell_back
        && outcome.dest_name != recipe.info.image_slug
    {
        let mut updated = recipe.clone();
        updated.info.image_slug = outcome.dest_name;
        std::borrow::Cow::Owned(updated)
    } else {
        std::borrow::Cow::Borrowed(recipe)
    };

    // 4. Serialize context to json value and then map to gtmpl value
    let json_val = match serde_json::to_value(effective_recipe.as_ref()) {
        Ok(v) => v,
        Err(e) => {
            log::warn!(
                "Error serializing recipe to JSON for {}: {}",
                recipe.info.recipe_file_path,
                e
            );
            return false;
        }
    };
    let gtmpl_context_value = json_to_gtmpl(json_val);
    let gtmpl_context = gtmpl_ng::Context::from(gtmpl_context_value);

    // 5. Render template with scoped thread-local resources
    let _guard = RenderContextGuard::enter_for_recipe(Arc::clone(resources), recipe);
    let rendered = match doc_template.render(&gtmpl_context) {
        Ok(out) => out,
        Err(e) => {
            log::warn!(
                "Error executing template {}: {}",
                recipe.info.recipe_file_path,
                e
            );
            return false;
        }
    };

    // 6. Apply formatting, optionally merge with existing Markdown, and write/print output
    let formatted = apply_markdown_format(&rendered);
    let out_path = Path::new(&recipe.info.new_recipe_file_path);
    let final_output = if recipe.config.merge && !recipe.config.force && out_path.is_file() {
        match fs::read_to_string(out_path) {
            Ok(existing) => crate::merge::merge_markdown(&existing, &formatted),
            Err(e) => {
                log::warn!(
                    "Could not read existing markdown file {} for merge, overwriting: {}",
                    out_path.display(),
                    e
                );
                formatted
            }
        }
    } else {
        formatted
    };

    if recipe.config.dry_run {
        println!("{}", final_output);
    } else {
        if let Err(e) = out_path.parent().map(fs::create_dir_all).unwrap_or(Ok(())) {
            log::warn!(
                "Could not create parent directory for recipe markdown file {}, skipping recipe: {}",
                recipe.info.new_recipe_file_path,
                e
            );
            return false;
        }
        if let Err(e) = fs::write(out_path, final_output) {
            log::warn!(
                "Error generating documentation file for recipe {}: {}",
                recipe.info.new_recipe_file_path,
                e
            );
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Config, Cookware, Info, Ingredient, IngredientAmount, Step, Timer};
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(prefix: &str) -> Self {
            let id = COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "cook_docs_doc_{}_{}_{}",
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

    fn sample_recipe(dir: &Path, dry_run: bool, jsonify: bool) -> Recipe {
        let mut metadata = HashMap::new();
        metadata.insert("servings".to_string(), "4".to_string());
        metadata.insert(
            "source".to_string(),
            "https://example.com/recipe".to_string(),
        );

        Recipe {
            steps: vec![Step {
                directions: "Mix flour and water thoroughly for a smooth batter".to_string(),
                timers: vec![
                    Timer {
                        name: "prep".to_string(),
                        duration: 15.0,
                        duration_raw: "15".to_string(),
                        unit: "minutes".to_string(),
                    },
                    Timer {
                        name: "bake".to_string(),
                        duration: 1.0,
                        duration_raw: "1".to_string(),
                        unit: "hour".to_string(),
                    },
                ],
                ingredients: vec![
                    Ingredient {
                        name: "flour".to_string(),
                        amount: IngredientAmount {
                            is_numeric: true,
                            quantity: 250.256,
                            quantity_raw: "250.256".to_string(),
                            unit: "g".to_string(),
                            fixed: false,
                        },
                        note: String::new(),
                        optional: false,
                        reference: String::new(),
                    },
                    Ingredient {
                        name: "salt".to_string(),
                        amount: IngredientAmount {
                            is_numeric: false,
                            quantity: 0.0,
                            quantity_raw: "".to_string(),
                            unit: "".to_string(),
                            fixed: false,
                        },
                        note: String::new(),
                        optional: false,
                        reference: String::new(),
                    },
                ],
                cookware: vec![Cookware {
                    is_numeric: false,
                    name: "bowl".to_string(),
                    quantity: 1.0,
                    quantity_raw: "".to_string(),
                    note: String::new(),
                    optional: false,
                }],
                comments: vec!["Stir gently".to_string()],
            }],
            sections: Vec::new(),
            notes: Vec::new(),
            ingredients: Vec::new(),
            cookware: vec![Cookware {
                is_numeric: false,
                name: "bowl".to_string(),
                quantity: 1.0,
                quantity_raw: "".to_string(),
                note: String::new(),
                optional: false,
            }],
            metadata,
            frontmatter: std::collections::BTreeMap::new(),
            config: Config {
                dry_run,
                jsonify,
                recipe_search_root: dir.to_string_lossy().to_string(),
                word_wrap: 25,
                ..Config::default()
            },
            info: Info {
                image_file_name: "My Recipe.png".to_string(),
                image_file_path: dir.join("My Recipe.png").to_string_lossy().to_string(),
                image_slug: "my-recipe.png".to_string(),
                image_url: String::new(),
                new_recipe_file_path: dir.join("my-recipe.md").to_string_lossy().to_string(),
                recipe_name: "My Recipe".to_string(),
                recipe_slug: "my-recipe".to_string(),
                recipe_file_path: dir.join("My Recipe.cook").to_string_lossy().to_string(),
                rel_root: ".".to_string(),
                categories: Vec::new(),
                default_tags: Vec::new(),
                tags: Vec::new(),
            },
        }
    }

    #[test]
    fn test_template_helper_functions() {
        assert_eq!(get_source("https://example.com"), "<https://example.com>");
        assert_eq!(get_source("http://example.com"), "<http://example.com>");
        assert_eq!(get_source("Grandma's book"), "Grandma's book");
        assert_eq!(
            get_source("https://ex.com with space"),
            "https://ex.com with space"
        );

        assert_eq!(get_source_fn(&[]).unwrap(), Value::String(String::new()));
        assert_eq!(
            get_source_fn(&[Value::Number(1.into())]).unwrap(),
            Value::String(String::new())
        );
        assert_eq!(
            get_source_fn(&[Value::String("https://a.test".to_string())]).unwrap(),
            Value::String("<https://a.test>".to_string())
        );

        assert_eq!(value_to_f64(&Value::Number(5i64.into())), 5.0);
        assert_eq!(value_to_f64(&Value::Number(2.5f64.into())), 2.5);
        assert_eq!(value_to_f64(&Value::Bool(true)), 0.0);

        assert_eq!(
            lower(&[Value::String("HeLLo".to_string())]).unwrap(),
            Value::String("hello".to_string())
        );
        assert_eq!(lower(&[]).unwrap(), Value::String(String::new()));

        assert_eq!(
            replace(&[
                Value::String(" ".to_string()),
                Value::String("-".to_string()),
                Value::String("a b c".to_string()),
            ])
            .unwrap(),
            Value::String("a-b-c".to_string())
        );
        assert_eq!(replace(&[]).unwrap(), Value::String(String::new()));

        assert_eq!(
            round(&[Value::Number(1.2345f64.into()), Value::Number(2i64.into())]).unwrap(),
            Value::Number(1.23f64.into())
        );
        assert_eq!(
            round(&[Value::Number(1.6f64.into())]).unwrap(),
            Value::Number(2.0f64.into())
        );
        assert_eq!(round(&[]).unwrap(), Value::String(String::new()));

        assert_eq!(add1(&[]).unwrap(), Value::Number(1i64.into()));
        assert_eq!(
            add1(&[Value::Number(4i64.into())]).unwrap(),
            Value::Number(5i64.into())
        );
    }

    #[test]
    fn test_sum_timers_units_and_errors() {
        assert_eq!(
            sum_timers(&[]).unwrap(),
            Value::String("0 minutes".to_string())
        );
        assert!(sum_timers(&[Value::Bool(false)]).is_err());

        let make_step = |d: f64, u: &str| {
            let mut tm = HashMap::new();
            tm.insert("Duration".to_string(), Value::Number(d.into()));
            tm.insert("Unit".to_string(), Value::String(u.to_string()));
            let mut step = HashMap::new();
            step.insert("Timers".to_string(), Value::Array(vec![Value::Map(tm)]));
            Value::Map(step)
        };

        assert_eq!(
            sum_timers(&[Value::Array(vec![make_step(30.0, "minutes")])]).unwrap(),
            Value::String("30 minutes".to_string())
        );
        assert_eq!(
            sum_timers(&[Value::Array(vec![make_step(2.0, "hours")])]).unwrap(),
            Value::String("2 hours".to_string())
        );
        assert_eq!(
            sum_timers(&[Value::Array(vec![
                make_step(2.0, "days"),
                make_step(5.0, "sec")
            ])])
            .unwrap(),
            Value::String("2.00 days".to_string())
        );
        assert_eq!(
            sum_timers(&[Value::Array(vec![
                make_step(10.0, "mins"),
                make_step(5.0, "Minutes"),
                make_step(1.0, "hr"),
                make_step(30.0, "sec"),
            ])])
            .unwrap(),
            Value::String("1 hour 16 minutes".to_string())
        );
        assert_eq!(
            sum_timers(&[Value::Array(vec![
                make_step(1.0, "HOURS"),
                make_step(2.0, "hrs"),
            ])])
            .unwrap(),
            Value::String("3 hours".to_string())
        );
        assert_eq!(
            sum_timers(&[Value::Array(vec![make_step(2.0, "DAYS")])]).unwrap(),
            Value::String("2.00 days".to_string())
        );
        assert_eq!(
            sum_timers(&[Value::Array(vec![make_step(30.0, "seconds")])]).unwrap(),
            Value::String("30 seconds".to_string())
        );
        // #133: mixed hour + minute ranges (upper bounds 2 h + 30 min)
        assert_eq!(
            sum_timers(&[Value::Array(vec![
                make_step(2.0, "hours"),
                make_step(30.0, "minutes"),
            ])])
            .unwrap(),
            Value::String("2 hours 30 minutes".to_string())
        );
        assert_eq!(
            sum_timers(&[Value::Array(vec![
                make_step(1.0, "hour"),
                make_step(1.0, "minute"),
            ])])
            .unwrap(),
            Value::String("1 hour 1 minute".to_string())
        );
        assert_eq!(
            sum_timers(&[Value::Array(vec![make_step(1.0, "s")])]).unwrap(),
            Value::String("1 second".to_string())
        );
    }

    #[test]
    fn test_wrap_indent_json_and_format() {
        assert_eq!(wrap(&[]).unwrap(), Value::String(String::new()));
        assert_eq!(
            wrap(&[
                Value::Number(10i64.into()),
                Value::String("one two three four".to_string()),
            ])
            .unwrap(),
            Value::String("one two\nthree four".to_string())
        );
        assert_eq!(
            wrap(&[
                Value::Number(10i64.into()),
                Value::String("one two\nthree".to_string()),
            ])
            .unwrap(),
            Value::String("one two\\\nthree".to_string())
        );

        assert_eq!(indent(&[]).unwrap(), Value::String(String::new()));
        assert_eq!(
            indent(&[
                Value::Number(2i64.into()),
                Value::String("a\n\nb".to_string()),
            ])
            .unwrap(),
            Value::String("  a\n\n  b".to_string())
        );

        let mapped = json_to_gtmpl(serde_json::json!({
            "nil": null,
            "b": true,
            "i": -3,
            "u": u64::MAX,
            "f": 1.5,
            "s": "ok",
            "arr": [1, 2]
        }));
        assert!(matches!(mapped, Value::Map(_)));

        assert_eq!(apply_markdown_format("a \nb\n\n\n\nc"), "a\nb\n\nc");
        assert_eq!(apply_markdown_format("a \r\n\r\n\r\nb\r\n"), "a\n\nb\n");
    }

    #[test]
    fn test_template_loading_and_built_in_sections() {
        let dir = TempDir::new("templates");
        let recipe_path = dir.0.join("My Recipe.cook");
        fs::write(&recipe_path, "").unwrap();

        let default_tpl = get_documentation_template(
            &dir.0.to_string_lossy(),
            &recipe_path.to_string_lossy(),
            &[],
        )
        .unwrap();
        assert!(default_tpl.contains("cook.headerSection"));

        let custom_base = dir.0.join("recipe.md.gotmpl");
        fs::write(&custom_base, "CUSTOM").unwrap();
        let loaded = get_documentation_template(
            &dir.0.to_string_lossy(),
            &recipe_path.to_string_lossy(),
            &["recipe.md.gotmpl".to_string()],
        )
        .unwrap();
        assert_eq!(loaded, "CUSTOM");

        fs::create_dir_all(dir.0.join("tpl")).unwrap();
        fs::write(dir.0.join("tpl/rel.gotmpl"), "REL").unwrap();
        let rel_loaded = get_documentation_template(
            &dir.0.to_string_lossy(),
            &recipe_path.to_string_lossy(),
            &["./tpl/rel.gotmpl".to_string()],
        )
        .unwrap();
        assert_eq!(rel_loaded, "REL");

        let direct = dir.0.join("direct.gotmpl");
        fs::write(&direct, "DIRECT").unwrap();
        let direct_loaded = get_documentation_template(
            &dir.0.to_string_lossy(),
            &recipe_path.to_string_lossy(),
            &[direct.to_string_lossy().to_string()],
        )
        .unwrap();
        assert_eq!(direct_loaded, "DIRECT");

        let err = get_documentation_template(
            &dir.0.to_string_lossy(),
            &recipe_path.to_string_lossy(),
            &[dir.0.to_string_lossy().to_string()],
        );
        assert!(err.is_ok());

        let partial = get_documentation_template(
            &dir.0.to_string_lossy(),
            &recipe_path.to_string_lossy(),
            &["recipe.md.gotmpl".to_string(), "missing.gotmpl".to_string()],
        )
        .unwrap();
        assert_eq!(partial, "CUSTOM");
        assert!(!partial.contains("cook.headerSection"));

        let fallback = get_documentation_template(
            &dir.0.to_string_lossy(),
            &recipe_path.to_string_lossy(),
            &["missing.gotmpl".to_string()],
        )
        .unwrap();
        assert!(fallback.contains("cook.headerSection"));
    }

    #[test]
    fn test_print_documentation_writes_renders_and_handles_errors() {
        let dir = TempDir::new("render");
        let recipe = sample_recipe(&dir.0, false, false);
        print_documentation(&recipe);
        let out_md = fs::read_to_string(&recipe.info.new_recipe_file_path).unwrap();
        assert!(out_md.contains("# My Recipe"));
        assert!(out_md.contains("my-recipe.png"));
        assert!(out_md.contains("250.256 g flour"));
        assert!(out_md.contains("- salt\n"));
        assert!(!out_md.contains("some salt"));
        assert!(out_md.contains("- bowl\n"));
        assert!(out_md.contains("1 hour 15 minutes"));
        assert!(out_md.contains("<https://example.com/recipe>"));

        let mut custom_recipe = sample_recipe(&dir.0, false, false);
        let tpl = dir.0.join("all.gotmpl");
        fs::write(
            &tpl,
            r#"{{ template "cook.imageSection" . }}
{{ template "cook.stepsWithQuotedCommentsSection" . }}
{{ template "cook.stepsWithAdmonishedCommentsSection" . }}
{{ template "cook.metadataSection" . }}
{{ template "cook.commentsSection" . }}"#,
        )
        .unwrap();
        custom_recipe.config.template_files = vec!["all.gotmpl".to_string()];
        custom_recipe.metadata.remove("servings");
        custom_recipe
            .metadata
            .insert("serves".to_string(), "2".to_string());
        print_documentation(&custom_recipe);
        let custom_md = fs::read_to_string(&custom_recipe.info.new_recipe_file_path).unwrap();
        assert!(custom_md.contains("> Stir gently"));
        assert!(custom_md.contains("!!! note\n\n    Stir gently"));
        assert!(custom_md.contains("## Metadata\n\n- "));
        assert!(custom_md.contains("## Comments\n\n- Stir gently"));
        assert!(
            !custom_md.contains(r"\n- "),
            "unexpected literal \\n in:\n{custom_md}"
        );

        let dry = sample_recipe(&dir.0, true, false);
        print_documentation(&dry);

        let json = sample_recipe(&dir.0, false, true);
        print_documentation(&json);

        let mut bad_tpl = sample_recipe(&dir.0, false, false);
        fs::write(&tpl, "{{ invalid").unwrap();
        bad_tpl.config.template_files = vec!["all.gotmpl".to_string()];
        print_documentation(&bad_tpl);

        let mut bad_out = sample_recipe(&dir.0, false, false);
        let blocking_file = dir.0.join("blocker");
        fs::write(&blocking_file, "x").unwrap();
        bad_out.info.new_recipe_file_path =
            blocking_file.join("out.md").to_string_lossy().to_string();
        print_documentation(&bad_out);
    }

    #[test]
    fn test_template_helpers_fallback_and_edge_cases() {
        // u64 value_to_f64 branch (value > i64::MAX so as_f64 still succeeds or exercises fallback)
        assert_eq!(value_to_f64(&Value::Number(42u64.into())), 42.0);
        assert_eq!(value_to_f64(&Value::Nil), 0.0);

        // Non-string argument fallbacks across helpers
        assert_eq!(
            lower(&[Value::Bool(true)]).unwrap(),
            Value::String(String::new())
        );
        assert_eq!(
            replace(&[
                Value::Bool(true),
                Value::Bool(false),
                Value::Number(1.into())
            ])
            .unwrap(),
            Value::String(String::new())
        );
        assert_eq!(
            round(&[
                Value::Number(1.6f64.into()),
                Value::String("bad".to_string()),
            ])
            .unwrap(),
            Value::Number(2.0f64.into())
        );
        assert_eq!(
            add1(&[Value::String("bad".to_string())]).unwrap(),
            Value::Number(1i64.into())
        );
        assert_eq!(
            wrap(&[Value::String("solo".to_string())]).unwrap(),
            Value::String("solo".to_string())
        );
        assert_eq!(
            wrap(&[Value::String("bad".to_string()), Value::Bool(false)]).unwrap(),
            Value::String(String::new())
        );
        assert_eq!(
            wrap(&[
                Value::Number(10i64.into()),
                Value::String("ends with newline\n".to_string()),
            ])
            .unwrap(),
            Value::String("ends with\nnewline\n\n".to_string())
        );
        assert_eq!(
            indent(&[Value::String("bad".to_string()), Value::Bool(false)]).unwrap(),
            Value::String(String::new())
        );

        // sum_timers with non-map step, non-map timer, missing Duration/Unit
        let mut empty_timer = HashMap::new();
        empty_timer.insert("Other".to_string(), Value::Bool(true));
        let mut step_with_weird_timers = HashMap::new();
        step_with_weird_timers.insert(
            "Timers".to_string(),
            Value::Array(vec![Value::Nil, Value::Map(empty_timer)]),
        );
        assert_eq!(
            sum_timers(&[Value::Array(vec![
                Value::String("not-a-map".to_string()),
                Value::Map(step_with_weird_timers),
            ])])
            .unwrap(),
            Value::String("0 minutes".to_string())
        );

        // resolve_template_path with root path whose parent() is None
        assert_eq!(
            resolve_template_path(".", "/", "recipe.md.gotmpl"),
            PathBuf::from("recipe.md.gotmpl")
        );
    }

    #[test]
    fn test_print_documentation_render_and_write_error_paths() {
        let dir = TempDir::new("render_errs");

        // 1. Template parses cleanly but fails at execution time (sumTimers expects array)
        let bad_exec_tpl = dir.0.join("bad_exec.gotmpl");
        fs::write(&bad_exec_tpl, r#"{{ sumTimers "not-an-array" }}"#).unwrap();
        let mut exec_err_recipe = sample_recipe(&dir.0, false, false);
        exec_err_recipe.config.template_files = vec!["bad_exec.gotmpl".to_string()];
        print_documentation(&exec_err_recipe);
        assert!(!Path::new(&exec_err_recipe.info.new_recipe_file_path).exists());

        // 2. fs::write error when target output path is an existing directory
        let out_is_dir = dir.0.join("out_as_dir.md");
        fs::create_dir_all(&out_is_dir).unwrap();
        let mut write_err_recipe = sample_recipe(&dir.0, false, false);
        write_err_recipe.info.new_recipe_file_path = out_is_dir.to_string_lossy().to_string();
        print_documentation(&write_err_recipe);
        assert!(out_is_dir.is_dir());

        // 3. Unreadable template file error (Unix non-root)
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let unreadable = dir.0.join("secret.gotmpl");
            fs::write(&unreadable, "# secret").unwrap();
            fs::set_permissions(&unreadable, fs::Permissions::from_mode(0o000)).unwrap();
            if fs::read_to_string(&unreadable).is_err() {
                let err = get_documentation_template(
                    &dir.0.to_string_lossy(),
                    &dir.0.join("Dish.cook").to_string_lossy(),
                    &["secret.gotmpl".to_string()],
                )
                .unwrap_err();
                assert!(err.contains("Failed to read template file"));
            }
            let _ = fs::set_permissions(&unreadable, fs::Permissions::from_mode(0o644));
        }
    }

    #[test]
    fn test_total_time_and_to_yaml_helpers() {
        // totalTime prefers metadata total time, otherwise falls back to sumTimers
        let mut meta = std::collections::HashMap::new();
        meta.insert(
            "Total Time".to_string(),
            Value::String("2 hours".to_string()),
        );
        let steps = Value::Array(vec![]);
        assert_eq!(
            total_time(&[Value::Map(meta), steps.clone()]).unwrap(),
            Value::String("2 hours".to_string())
        );
        assert_eq!(
            total_time(&[Value::Map(std::collections::HashMap::new()), steps]).unwrap(),
            Value::String("0 minutes".to_string())
        );
        assert_eq!(total_time(&[]).unwrap(), Value::String(String::new()));

        // toYaml handles empty/nil, scalars (plain + quoted), lists, and nested maps
        assert_eq!(to_yaml(&[]).unwrap(), Value::String(String::new()));
        assert_eq!(
            to_yaml(&[Value::Nil]).unwrap(),
            Value::String(String::new())
        );
        assert_eq!(
            to_yaml(&[Value::String(":pie: Tart".to_string())]).unwrap(),
            Value::String("\":pie: Tart\"".to_string())
        );
        assert_eq!(
            to_yaml(&[Value::String("true".to_string())]).unwrap(),
            Value::String("\"true\"".to_string())
        );
        assert_eq!(
            to_yaml(&[Value::Array(vec![])]).unwrap(),
            Value::String("[]".to_string())
        );
        let mut map = std::collections::HashMap::new();
        map.insert("comments".to_string(), Value::Bool(true));
        map.insert("serves".to_string(), Value::Number(8i64.into()));
        map.insert(
            "tags".to_string(),
            Value::Array(vec![
                Value::String("bread".to_string()),
                Value::String("quick: easy".to_string()),
            ]),
        );
        let yaml = to_yaml(&[Value::Map(map)]).unwrap();
        assert_eq!(
            yaml,
            Value::String(
                "comments: true\nserves: 8\ntags:\n  - bread\n  - \"quick: easy\"".to_string()
            )
        );
    }

    #[test]
    fn test_enrichment_template_helpers_and_default_rendering() {
        let dir = TempDir::new("enrich_render");
        let cook_dir = dir.0.join("cook");
        let out_dir = dir.0.join("docs");
        fs::create_dir_all(cook_dir.join("mains")).unwrap();
        fs::create_dir_all(cook_dir.join("sauces")).unwrap();

        let pizza_cook = cook_dir.join("mains/Pizza.cook");
        let sauce_cook = cook_dir.join("sauces/Pizza Sauce.cook");
        fs::write(
            &pizza_cook,
            "Mix @all-purpose flour{2%cups}, @pizza sauce{1%cup}, and @salt in #bowl{1}.\n",
        )
        .unwrap();
        fs::write(&sauce_cook, "Simmer @tomatoes{2%cups} in #pot{1}.\n").unwrap();

        let emoji_path = dir.0.join("emoji.yaml");
        fs::write(
            &emoji_path,
            "emoji:\n  ingredients:\n    - ear_of_rice:\n        - all-purpose flour\n    - tomato:\n        - pizza sauce\n  cookware:\n    - bowl_with_spoon:\n        - bowl\n",
        )
        .unwrap();

        let weights_path = dir.0.join("weights.yaml");
        fs::write(&weights_path, "all-purpose flour: 120\npizza sauce: 245\n").unwrap();

        let cfg = Config {
            ignore_file: String::new(),
            recipe_search_root: cook_dir.to_string_lossy().to_string(),
            output_dir: out_dir.to_string_lossy().to_string(),
            emoji_file: emoji_path.to_string_lossy().to_string(),
            weights_file: weights_path.to_string_lossy().to_string(),
            link_dirs: vec!["sauces".to_string()],
            ..Config::default()
        };

        let pizza = crate::cook::parse_file(&pizza_cook.to_string_lossy(), &cfg).unwrap();
        print_documentation(&pizza);
        let rendered = fs::read_to_string(out_dir.join("mains/pizza.md")).unwrap();
        assert!(
            rendered.contains("- :ear_of_rice: 2 cups (240 g) all-purpose flour"),
            "rendered:\n{rendered}"
        );
        assert!(
            rendered.contains("- :tomato: 1 cup (245 g) [pizza sauce](../sauces/pizza-sauce.md)"),
            "rendered:\n{rendered}"
        );
        assert!(rendered.contains("- salt\n"), "rendered:\n{rendered}");
        assert!(!rendered.contains("- some salt"), "rendered:\n{rendered}");
        assert!(
            rendered.contains("- :bowl_with_spoon: 1 bowl"),
            "rendered:\n{rendered}"
        );

        // Self-link excluded when rendering Pizza Sauce itself
        let sauce = crate::cook::parse_file(&sauce_cook.to_string_lossy(), &cfg).unwrap();
        print_documentation(&sauce);
        let sauce_md = fs::read_to_string(out_dir.join("sauces/pizza-sauce.md")).unwrap();
        assert!(!sauce_md.contains("pizza-sauce.md"));

        // Direct template function calls (custom template using emoji, toGrams 3-arg, linkRecipe)
        let custom_tpl = cook_dir.join("custom.gotmpl");
        fs::write(
            &custom_tpl,
            r#"{{ range .Steps }}{{ range .Ingredients }}{{ emoji "ingredient" .Name }}|{{ toGrams .Amount.Quantity .Amount.Unit .Name }}|{{ linkRecipe .Name }}
{{ end }}{{ range .Cookware }}{{ emoji "cookware" .Name }}|{{ emoji .Name }}
{{ end }}{{ end }}"#,
        )
        .unwrap();
        let mut custom_cfg = cfg.clone();
        custom_cfg.template_files = vec!["custom.gotmpl".to_string()];
        let pizza2 = crate::cook::parse_file(&pizza_cook.to_string_lossy(), &custom_cfg).unwrap();
        print_documentation(&pizza2);
        let custom_md = fs::read_to_string(out_dir.join("mains/pizza.md")).unwrap();
        assert!(
            custom_md.contains(":ear_of_rice:|240|all-purpose flour"),
            "custom:\n{custom_md}"
        );
        assert!(
            custom_md.contains(":tomato:|245|[pizza sauce](../sauces/pizza-sauce.md)"),
            "custom:\n{custom_md}"
        );
        assert!(
            custom_md.contains(":bowl_with_spoon:|:bowl_with_spoon:"),
            "custom:\n{custom_md}"
        );

        // Edge cases when called without active context or invalid args
        assert_eq!(emoji_fn(&[]).unwrap(), Value::String(String::new()));
        assert_eq!(
            ingredient_emoji_fn(&[]).unwrap(),
            Value::String(String::new())
        );
        assert_eq!(
            cookware_emoji_fn(&[]).unwrap(),
            Value::String(String::new())
        );
        assert_eq!(to_grams_fn(&[]).unwrap(), Value::String(String::new()));
        assert_eq!(link_recipe_fn(&[]).unwrap(), Value::String(String::new()));
        assert_eq!(
            link_recipe_fn(&[Value::String("plain".to_string())]).unwrap(),
            Value::String("plain".to_string())
        );
    }

    #[test]
    fn test_imperial_mass_to_grams_rendering_and_weights_file_guard() {
        let dir = TempDir::new("imperial_mass_render");
        let cook_dir = dir.0.join("cook");
        let out_with_weights = dir.0.join("docs_with_weights");
        let out_without_weights = dir.0.join("docs_without_weights");
        let out_custom = dir.0.join("docs_custom");
        fs::create_dir_all(&cook_dir).unwrap();

        let recipe_cook = cook_dir.join("Lemon Pudding.cook");
        fs::write(
            &recipe_cook,
            "Whisk @instant lemon pudding mix{3.4%oz}, @tomatillos{1%lb}, and @sugar{50%g} in #bowl{1}.\n",
        )
        .unwrap();

        let weights_path = dir.0.join("weights.yaml");
        fs::write(&weights_path, "sugar: 200\n").unwrap();

        // Built-in cook.ingredients WITH weights_file converts unmapped oz/lb and skips metric g
        let cfg_with = Config {
            ignore_file: String::new(),
            recipe_search_root: cook_dir.to_string_lossy().to_string(),
            output_dir: out_with_weights.to_string_lossy().to_string(),
            weights_file: weights_path.to_string_lossy().to_string(),
            ..Config::default()
        };
        let parsed_with =
            crate::cook::parse_file(&recipe_cook.to_string_lossy(), &cfg_with).unwrap();
        print_documentation(&parsed_with);
        let md_with = fs::read_to_string(out_with_weights.join("lemon-pudding.md")).unwrap();
        assert!(
            md_with.contains("- 3.4 oz (96 g) instant lemon pudding mix"),
            "with weights_file:\n{md_with}"
        );
        assert!(
            md_with.contains("- 1 lb (454 g) tomatillos"),
            "with weights_file:\n{md_with}"
        );
        assert!(
            md_with.contains("- 50 g sugar"),
            "with weights_file:\n{md_with}"
        );

        // Built-in cook.ingredients WITHOUT weights_file still converts imperial mass oz/lb
        // while leaving metric g and unmapped volumes unconverted
        let cfg_without = Config {
            ignore_file: String::new(),
            recipe_search_root: cook_dir.to_string_lossy().to_string(),
            output_dir: out_without_weights.to_string_lossy().to_string(),
            ..Config::default()
        };
        let parsed_without =
            crate::cook::parse_file(&recipe_cook.to_string_lossy(), &cfg_without).unwrap();
        print_documentation(&parsed_without);
        let md_without = fs::read_to_string(out_without_weights.join("lemon-pudding.md")).unwrap();
        assert!(
            md_without.contains("- 3.4 oz (96 g) instant lemon pudding mix"),
            "without weights_file:\n{md_without}"
        );
        assert!(
            md_without.contains("- 1 lb (454 g) tomatillos"),
            "without weights_file:\n{md_without}"
        );
        assert!(
            md_without.contains("- 50 g sugar"),
            "without weights_file:\n{md_without}"
        );

        // Custom template calling toGrams directly WITHOUT weights_file still emits 96 for 3.4 oz
        let custom_tpl = cook_dir.join("custom.gotmpl");
        fs::write(
            &custom_tpl,
            "{{ range .Ingredients }}{{ .Name }}={{ toGrams .Amount .Name }}\n{{ end }}",
        )
        .unwrap();
        let cfg_custom = Config {
            ignore_file: String::new(),
            recipe_search_root: cook_dir.to_string_lossy().to_string(),
            output_dir: out_custom.to_string_lossy().to_string(),
            template_files: vec!["custom.gotmpl".to_string()],
            ..Config::default()
        };
        let parsed_custom =
            crate::cook::parse_file(&recipe_cook.to_string_lossy(), &cfg_custom).unwrap();
        print_documentation(&parsed_custom);
        let md_custom = fs::read_to_string(out_custom.join("lemon-pudding.md")).unwrap();
        assert!(
            md_custom.contains("instant lemon pudding mix=96"),
            "custom without weights_file:\n{md_custom}"
        );
        assert!(
            md_custom.contains("tomatillos=454"),
            "custom without weights_file:\n{md_custom}"
        );
        assert!(
            md_custom.contains("sugar=\n"),
            "custom without weights_file:\n{md_custom}"
        );
    }

    #[test]
    fn test_scale_helper_and_merge_mode_rendering() {
        // Direct scale helper checks: numbers, fractions, ranges, non-numeric, invalid factor
        assert_eq!(
            scale_fn(&[Value::Number(0.5f64.into()), Value::Number(4i64.into())]).unwrap(),
            Value::Number(2.0f64.into())
        );
        assert_eq!(
            scale_fn(&[
                Value::String("1/2".to_string()),
                Value::String("1 1/2".to_string()),
            ])
            .unwrap(),
            Value::String("3/4".to_string())
        );
        assert_eq!(
            scale_fn(&[Value::Number(2i64.into()), Value::String("1-2".to_string()),]).unwrap(),
            Value::String("2-4".to_string())
        );
        assert!(scale_fn(&[Value::Number(0.0f64.into()), Value::Number(1i64.into())]).is_err());
        assert!(
            scale_fn(&[Value::String("bad".to_string()), Value::Number(1i64.into()),]).is_err()
        );

        let dir = TempDir::new("scale_merge");
        let cook_path = dir.0.join("Muffins.cook");
        fs::write(
            &cook_path,
            "\
---
serves: 12
---
Mix @flour{1 1/2%cups}, @milk{200%ml}, @butter{1-2%tbsp}, and @salt in #bowl{1}.

Dust with @flour{1/2%cup} in #bowl{1}.
",
        )
        .unwrap();

        let tpl_path = dir.0.join("scaled.gotmpl");
        fs::write(
            &tpl_path,
            r#"{{ template "cook.headerSection" . }}

## :salt: Ingredients

=== "1x ({{ .Metadata.serves }})"
{{- range .Ingredients }}
    - {{ if .Amount.QuantityRaw }}{{ .Amount.QuantityRaw }}{{ if .Amount.Unit }} {{ .Amount.Unit }}{{ end }}{{ else }}some{{ end }} {{ .Name }}
{{- end }}

=== "1/2 Batch ({{ (scale 0.5 .).Metadata.serves }})"
{{- range scale 0.5 .Ingredients }}
    - {{ if .Amount.QuantityRaw }}{{ .Amount.QuantityRaw }}{{ if .Amount.Unit }} {{ .Amount.Unit }}{{ end }}{{ else }}some{{ end }} {{ .Name }}
{{- end }}

=== "2x Batch"
{{- range scale 2 .Ingredients }}
    - {{ if .Amount.QuantityRaw }}{{ .Amount.QuantityRaw }}{{ if .Amount.Unit }} {{ .Amount.Unit }}{{ end }}{{ else }}some{{ end }} {{ .Name }}
{{- end }}
"#,
        )
        .unwrap();

        let cfg = Config {
            ignore_file: String::new(),
            recipe_search_root: dir.0.to_string_lossy().to_string(),
            template_files: vec!["scaled.gotmpl".to_string()],
            ..Config::default()
        };
        let recipe = crate::cook::parse_file(&cook_path.to_string_lossy(), &cfg).unwrap();
        print_documentation(&recipe);
        let md = fs::read_to_string(dir.0.join("muffins.md")).unwrap();
        assert!(md.contains("=== \"1x (12)\""), "md:\n{md}");
        assert!(md.contains("- 2 cups flour"), "md:\n{md}");
        assert!(md.contains("=== \"1/2 Batch (6)\""), "md:\n{md}");
        assert!(md.contains("- 1 cups flour"), "md:\n{md}");
        assert!(md.contains("- 100 ml milk"), "md:\n{md}");
        assert!(md.contains("- 1/2-1 tbsp butter"), "md:\n{md}");
        assert!(md.contains("- some salt"), "md:\n{md}");
        assert!(md.contains("- 4 cups flour"), "md:\n{md}");
        assert!(md.contains("- 2-4 tbsp butter"), "md:\n{md}");
    }

    #[test]
    fn test_title_emoji_helper_and_header_section() {
        let dir = TempDir::new("title_emoji");
        let cook_dir = dir.0.join("cook");
        let out_dir = dir.0.join("docs");
        fs::create_dir_all(cook_dir.join("desserts/cake")).unwrap();
        fs::create_dir_all(cook_dir.join("desserts/pie")).unwrap();
        fs::create_dir_all(cook_dir.join("mains")).unwrap();
        fs::create_dir_all(cook_dir.join("breads")).unwrap();

        let explicit_cook = cook_dir.join("desserts/pie/Lemon Tart.cook");
        fs::write(
            &explicit_cook,
            "---\ntitle: \":pie: Lemon Tart\"\n---\nBake @lemon{2}.\n",
        )
        .unwrap();

        let unicode_cook = cook_dir.join("mains/Margherita.cook");
        fs::write(
            &unicode_cook,
            "---\ntitle: \"🍕 Margherita\"\n---\nBake @flour{2%cups}.\n",
        )
        .unwrap();

        let title_word_cook = cook_dir.join("mains/Pepperoni Pizza.cook");
        fs::write(&title_word_cook, "Bake @flour{2%cups}.\n").unwrap();

        let nested_cat_cook = cook_dir.join("desserts/cake/Grandma Special.cook");
        fs::write(&nested_cat_cook, "Bake @flour{2%cups}.\n").unwrap();

        let parent_cat_cook = cook_dir.join("desserts/pie/House Favorite.cook");
        fs::write(&parent_cat_cook, "Bake @flour{2%cups}.\n").unwrap();

        let bread_cook = cook_dir.join("breads/Country Loaf.cook");
        fs::write(&bread_cook, "Bake @flour{500%g}.\n").unwrap();

        // 1. Unconfigured default: no emoji prefix added
        let plain_cfg = Config {
            ignore_file: String::new(),
            recipe_search_root: cook_dir.to_string_lossy().to_string(),
            output_dir: out_dir.to_string_lossy().to_string(),
            ..Config::default()
        };
        let plain =
            crate::cook::parse_file(&title_word_cook.to_string_lossy(), &plain_cfg).unwrap();
        print_documentation(&plain);
        let plain_md = fs::read_to_string(out_dir.join("mains/pepperoni-pizza.md")).unwrap();
        assert!(
            plain_md.starts_with("# Pepperoni Pizza\n"),
            "plain:\n{plain_md}"
        );

        // 2. Configured emoji_file with titles, ingredients, and categories
        let emoji_path = dir.0.join("emoji.toml");
        fs::write(
            &emoji_path,
            "\
[emoji.titles]
pizza = [\"pizza\", \"calzone\"]

[emoji.ingredients]
lemon = [\"lemon\"]

[emoji.categories]
breads = \":bread:\"
desserts = \"cake\"
\"desserts/cake\" = \":birthday:\"
",
        )
        .unwrap();

        let cfg = Config {
            emoji_file: emoji_path.to_string_lossy().to_string(),
            ..plain_cfg.clone()
        };

        // Explicit leading :shortcode: preserved (no-op, no double emoji)
        let r_explicit = crate::cook::parse_file(&explicit_cook.to_string_lossy(), &cfg).unwrap();
        print_documentation(&r_explicit);
        let md_explicit = fs::read_to_string(out_dir.join("desserts/pie/lemon-tart.md")).unwrap();
        assert!(
            md_explicit.starts_with("# :pie: Lemon Tart\n"),
            "explicit:\n{md_explicit}"
        );

        // Explicit leading Unicode emoji preserved
        let r_unicode = crate::cook::parse_file(&unicode_cook.to_string_lossy(), &cfg).unwrap();
        print_documentation(&r_unicode);
        let md_unicode = fs::read_to_string(out_dir.join("mains/margherita.md")).unwrap();
        assert!(
            md_unicode.starts_with("# 🍕 Margherita\n"),
            "unicode:\n{md_unicode}"
        );

        // Title word match ("Pepperoni Pizza" -> :pizza:)
        let r_word = crate::cook::parse_file(&title_word_cook.to_string_lossy(), &cfg).unwrap();
        print_documentation(&r_word);
        let md_word = fs::read_to_string(out_dir.join("mains/pepperoni-pizza.md")).unwrap();
        assert!(
            md_word.starts_with("# :pizza: Pepperoni Pizza\n"),
            "word:\n{md_word}"
        );

        // Nested category fallback ("desserts/cake" -> :birthday:)
        let r_nested = crate::cook::parse_file(&nested_cat_cook.to_string_lossy(), &cfg).unwrap();
        print_documentation(&r_nested);
        let md_nested =
            fs::read_to_string(out_dir.join("desserts/cake/grandma-special.md")).unwrap();
        assert!(
            md_nested.starts_with("# :birthday: Grandma Special\n"),
            "nested:\n{md_nested}"
        );

        // Parent category fallback ("desserts/pie" -> falls back to "desserts" -> :cake:)
        let r_parent = crate::cook::parse_file(&parent_cat_cook.to_string_lossy(), &cfg).unwrap();
        print_documentation(&r_parent);
        let md_parent = fs::read_to_string(out_dir.join("desserts/pie/house-favorite.md")).unwrap();
        assert!(
            md_parent.starts_with("# :cake: House Favorite\n"),
            "parent:\n{md_parent}"
        );

        // Top-level category fallback ("breads" -> :bread:)
        let r_bread = crate::cook::parse_file(&bread_cook.to_string_lossy(), &cfg).unwrap();
        print_documentation(&r_bread);
        let md_bread = fs::read_to_string(out_dir.join("breads/country-loaf.md")).unwrap();
        assert!(
            md_bread.starts_with("# :bread: Country Loaf\n"),
            "bread:\n{md_bread}"
        );

        // Direct custom template invocation of titleEmoji with . / RecipeName / Categories
        let custom_tpl = cook_dir.join("title_custom.gotmpl");
        fs::write(
            &custom_tpl,
            "whole={{ titleEmoji . }}|name={{ titleEmoji .Info.RecipeName }}|pair={{ titleEmoji .Info.RecipeName .Info.Categories }}\n",
        )
        .unwrap();
        let mut custom_cfg = cfg;
        custom_cfg.template_files = vec!["title_custom.gotmpl".to_string()];
        let r_custom =
            crate::cook::parse_file(&nested_cat_cook.to_string_lossy(), &custom_cfg).unwrap();
        print_documentation(&r_custom);
        let md_custom =
            fs::read_to_string(out_dir.join("desserts/cake/grandma-special.md")).unwrap();
        assert!(
            md_custom.contains("whole=:birthday:|name=|pair=:birthday:"),
            "custom:\n{md_custom}"
        );
    }

    #[test]
    fn test_default_ingredients_and_cookware_formatting() {
        let dir = TempDir::new("default_fmt_77");
        let cook_dir = dir.0.join("cook");
        let out_dir = dir.0.join("docs");
        fs::create_dir_all(&cook_dir).unwrap();

        // Recipe with fractions, summed fractions, range+unit text, text-only, bare ingredient, and NO cookware
        let no_cw = cook_dir.join("Dressing.cook");
        fs::write(
            &no_cw,
            "\
Whisk @olive oil{1/4%cup}, @vinegar{1/3%cup}, @broth{1 1/2%cups}, @flour{1/2%cup}, @agave{0.25 to 0.5%cup}, @salt{pinch}, and @neutral oil{}.

Add @flour{1/4%cup}.
",
        )
        .unwrap();

        // Recipe WITH cookware still renders cookware section
        let with_cw = cook_dir.join("Soup.cook");
        fs::write(&with_cw, "Boil @water{2%cups} in #pot{1}.\n").unwrap();

        let cfg = Config {
            ignore_file: String::new(),
            recipe_search_root: cook_dir.to_string_lossy().to_string(),
            output_dir: out_dir.to_string_lossy().to_string(),
            ..Config::default()
        };

        let r_no_cw = crate::cook::parse_file(&no_cw.to_string_lossy(), &cfg).unwrap();
        print_documentation(&r_no_cw);
        let md_no_cw = fs::read_to_string(out_dir.join("dressing.md")).unwrap();
        assert!(
            md_no_cw.contains("- 1/4 cup olive oil\n"),
            "md:\n{md_no_cw}"
        );
        assert!(md_no_cw.contains("- 1/3 cup vinegar\n"), "md:\n{md_no_cw}");
        assert!(md_no_cw.contains("- 1 1/2 cups broth\n"), "md:\n{md_no_cw}");
        assert!(md_no_cw.contains("- 3/4 cup flour\n"), "md:\n{md_no_cw}");
        assert!(
            md_no_cw.contains("- 0.25 to 0.5 cup agave\n"),
            "md:\n{md_no_cw}"
        );
        assert!(md_no_cw.contains("- salt (pinch)\n"), "md:\n{md_no_cw}");
        assert!(md_no_cw.contains("- neutral oil\n"), "md:\n{md_no_cw}");
        assert!(
            !md_no_cw.contains("- some neutral oil"),
            "unexpected 'some ' prefix:\n{md_no_cw}"
        );
        assert!(
            !md_no_cw.contains("## :cooking: Cookware"),
            "empty cookware heading should be omitted:\n{md_no_cw}"
        );

        let r_with_cw = crate::cook::parse_file(&with_cw.to_string_lossy(), &cfg).unwrap();
        print_documentation(&r_with_cw);
        let md_with_cw = fs::read_to_string(out_dir.join("soup.md")).unwrap();
        assert!(
            md_with_cw.contains("## :cooking: Cookware\n\n- 1 pot\n"),
            "md:\n{md_with_cw}"
        );
    }

    #[test]
    fn test_wrap_preserves_markdown_links_intact() {
        let input = "Spread warm [sourdough starter](../breads/sourdough-starter.md). Then rest.";
        let wrapped = wrap(&[Value::Number(32.into()), Value::String(input.to_string())]).unwrap();
        let Value::String(out) = wrapped else {
            panic!("expected string");
        };
        assert!(
            out.lines()
                .any(|line| line.contains("[sourdough starter](../breads/sourdough-starter.md).")),
            "expected Markdown link to stay unbroken on one line, got:\n{out}"
        );

        // Bare non-link brackets still wrap normally on whitespace
        let bare = "Mix [1 of 3] cups of flour carefully";
        let wrapped_bare =
            wrap(&[Value::Number(10.into()), Value::String(bare.to_string())]).unwrap();
        let Value::String(out_bare) = wrapped_bare else {
            panic!("expected string");
        };
        assert!(
            out_bare.contains('\n'),
            "expected bare brackets to wrap:\n{out_bare}"
        );
    }

    #[test]
    fn test_copy_or_convert_asset_extension_aware() {
        const TINY_JPEG: &[u8] = &[
            0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, 0x4A, 0x46, 0x49, 0x46, 0x00, 0x01, 0x01, 0x01,
            0x00, 0x48, 0x00, 0x48, 0x00, 0x00, 0xFF, 0xDB, 0x00, 0x43, 0x00, 0xFF, 0xFF, 0xFF,
            0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
            0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
            0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
            0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
            0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xC0, 0x00, 0x0B, 0x08, 0x00, 0x01, 0x00, 0x01,
            0x01, 0x01, 0x11, 0x00, 0xFF, 0xC4, 0x00, 0x14, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x09, 0xFF, 0xC4,
            0x00, 0x14, 0x10, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xDA, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00,
            0x3F, 0x00, 0xD2, 0xCF, 0x20, 0xFF, 0xD9,
        ];

        let dir = TempDir::new("copy_convert_asset");
        let src_dir = dir.0.join("src");
        let assets_raw = dir.0.join("assets_raw");
        let assets_conv = dir.0.join("assets_conv");
        let assets_fallback = dir.0.join("assets_fallback");
        fs::create_dir_all(&src_dir).unwrap();

        let jpg_src = src_dir.join("My Pie.jpg");
        let png_src = src_dir.join("My Cake.png");
        let webp_src = src_dir.join("My Bread.webp");
        fs::write(&jpg_src, TINY_JPEG).unwrap();
        fs::write(&png_src, b"raw-png-bytes").unwrap();
        fs::write(&webp_src, b"raw-webp-bytes").unwrap();

        // 1. Slug-only image_ext_map copies raw bytes with original extensions
        let mut map = std::collections::BTreeMap::new();
        map.insert("jpg".to_string(), "webp".to_string());
        let cfg_raw = crate::types::Config {
            assets_dir: assets_raw.to_string_lossy().to_string(),
            image_ext_map: map,
            ..crate::types::Config::default()
        };
        copy_or_convert_asset_with(&jpg_src, &assets_raw, "My Pie.jpg", &cfg_raw, "cwebp");
        copy_or_convert_asset_with(&png_src, &assets_raw, "My Cake.png", &cfg_raw, "cwebp");
        assert!(assets_raw.join("my-pie.jpg").is_file());
        assert!(!assets_raw.join("my-pie.webp").exists());
        assert_eq!(
            fs::read(assets_raw.join("my-cake.png")).unwrap(),
            b"raw-png-bytes"
        );

        // 2. convert_images = "webp" leaves .png and .webp untouched; converts .jpg if cwebp present
        let cfg_conv = crate::types::Config {
            assets_dir: assets_conv.to_string_lossy().to_string(),
            convert_images: "webp".to_string(),
            image_quality: 82,
            ..crate::types::Config::default()
        };
        copy_or_convert_asset_with(&png_src, &assets_conv, "My Cake.png", &cfg_conv, "cwebp");
        copy_or_convert_asset_with(&webp_src, &assets_conv, "My Bread.webp", &cfg_conv, "cwebp");
        assert_eq!(
            fs::read(assets_conv.join("my-cake.png")).unwrap(),
            b"raw-png-bytes"
        );
        assert_eq!(
            fs::read(assets_conv.join("my-bread.webp")).unwrap(),
            b"raw-webp-bytes"
        );

        let has_cwebp = std::process::Command::new("cwebp")
            .arg("-version")
            .output()
            .is_ok_and(|o| o.status.success());
        if has_cwebp {
            copy_or_convert_asset_with(&jpg_src, &assets_conv, "My Pie.jpg", &cfg_conv, "cwebp");
            let webp_out = fs::read(assets_conv.join("my-pie.webp")).unwrap();
            assert!(webp_out.len() >= 12);
            assert_eq!(&webp_out[..4], b"RIFF");
            assert_eq!(&webp_out[8..12], b"WEBP");
            assert!(!assets_conv.join("my-pie.jpg").exists());
        }

        // 3. Missing converter binary falls back to copying raw source file safely
        let fallback_outcome = copy_or_convert_asset_with(
            &jpg_src,
            &assets_fallback,
            "My Pie.jpg",
            &cfg_conv,
            "__nonexistent_cwebp_bin__",
        )
        .unwrap();
        assert_eq!(fallback_outcome.dest_name, "my-pie.jpg");
        assert!(fallback_outcome.fell_back);
        assert_eq!(
            fs::read(assets_fallback.join("my-pie.jpg")).unwrap(),
            TINY_JPEG
        );
        assert!(!assets_fallback.join("my-pie.webp").exists());
    }

    #[test]
    fn test_apply_markdown_format_respects_code_fences_and_trailing_spaces() {
        let input = "Line   \n\n\nAfter\t \n```markdown  \n!!! note\n\n\n  keep  \n```\n~~~\n\n\n  tilde  \n~~~\nEnd  \n";
        let expected = "Line\n\nAfter\n```markdown\n!!! note\n\n\n  keep  \n```\n~~~\n\n\n  tilde  \n~~~\nEnd\n";
        assert_eq!(apply_markdown_format(input), expected);
    }

    #[test]
    fn test_asset_mtime_skip_force_and_optimize_png_fallback() {
        use std::time::{Duration, SystemTime};

        let dir = TempDir::new("asset_mtime_opt");
        let src_dir = dir.0.join("src");
        let assets = dir.0.join("assets");
        fs::create_dir_all(&src_dir).unwrap();
        fs::create_dir_all(&assets).unwrap();

        let t_old = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let t_new = t_old + Duration::from_secs(100);

        let jpg_src = src_dir.join("Pie.jpg");
        fs::write(&jpg_src, b"not-a-real-jpeg").unwrap();
        fs::File::options()
            .write(true)
            .open(&jpg_src)
            .unwrap()
            .set_modified(t_old)
            .unwrap();

        let webp_dest = assets.join("pie.webp");
        fs::write(&webp_dest, b"UP-TO-DATE-WEBP").unwrap();
        fs::File::options()
            .write(true)
            .open(&webp_dest)
            .unwrap()
            .set_modified(t_new)
            .unwrap();

        let cfg = Config {
            assets_dir: assets.to_string_lossy().to_string(),
            convert_images: "webp".to_string(),
            ..Config::default()
        };

        // 1. Up-to-date .webp skips cwebp entirely even when binary is missing
        let skip_outcome = copy_or_convert_asset_with(
            &jpg_src,
            &assets,
            "Pie.jpg",
            &cfg,
            "__nonexistent_cwebp_bin__",
        )
        .unwrap();
        assert_eq!(skip_outcome.dest_name, "pie.webp");
        assert!(!skip_outcome.fell_back);
        assert_eq!(fs::read(&webp_dest).unwrap(), b"UP-TO-DATE-WEBP");

        // 2. Stale .webp (older mtime than src) invokes cwebp and falls back
        fs::File::options()
            .write(true)
            .open(&webp_dest)
            .unwrap()
            .set_modified(t_old - Duration::from_secs(10))
            .unwrap();
        let stale_outcome = copy_or_convert_asset_with(
            &jpg_src,
            &assets,
            "Pie.jpg",
            &cfg,
            "__nonexistent_cwebp_bin__",
        )
        .unwrap();
        assert_eq!(stale_outcome.dest_name, "pie.jpg");
        assert!(stale_outcome.fell_back);

        // 3. Zero-byte .webp is treated as stale
        fs::write(&webp_dest, b"").unwrap();
        fs::File::options()
            .write(true)
            .open(&webp_dest)
            .unwrap()
            .set_modified(t_new)
            .unwrap();
        let empty_outcome = copy_or_convert_asset_with(
            &jpg_src,
            &assets,
            "Pie.jpg",
            &cfg,
            "__nonexistent_cwebp_bin__",
        )
        .unwrap();
        assert!(empty_outcome.fell_back);

        // 4. --force bypasses mtime skip even when .webp is newer and non-empty
        fs::write(&webp_dest, b"UP-TO-DATE-WEBP").unwrap();
        fs::File::options()
            .write(true)
            .open(&webp_dest)
            .unwrap()
            .set_modified(t_new)
            .unwrap();
        let force_cfg = Config {
            force: true,
            ..cfg.clone()
        };
        let force_outcome = copy_or_convert_asset_with(
            &jpg_src,
            &assets,
            "Pie.jpg",
            &force_cfg,
            "__nonexistent_cwebp_bin__",
        )
        .unwrap();
        assert!(force_outcome.fell_back);

        // 5. optimize_png = true skips up-to-date PNG and falls back cleanly when oxipng is missing
        let png_src = src_dir.join("Cake.png");
        fs::write(&png_src, b"raw-png-bytes").unwrap();
        fs::File::options()
            .write(true)
            .open(&png_src)
            .unwrap()
            .set_modified(t_old)
            .unwrap();

        let png_dest = assets.join("cake.png");
        fs::write(&png_dest, b"EXISTING-OPT-PNG").unwrap();
        fs::File::options()
            .write(true)
            .open(&png_dest)
            .unwrap()
            .set_modified(t_new)
            .unwrap();

        let png_cfg = Config {
            assets_dir: assets.to_string_lossy().to_string(),
            optimize_png: true,
            ..Config::default()
        };
        let png_skip = copy_or_convert_asset_with_bins(
            &png_src,
            &assets,
            "Cake.png",
            &png_cfg,
            "cwebp",
            "__nonexistent_oxipng_bin__",
        )
        .unwrap();
        assert_eq!(png_skip.dest_name, "cake.png");
        assert_eq!(fs::read(&png_dest).unwrap(), b"EXISTING-OPT-PNG");

        let png_force_cfg = Config {
            force: true,
            ..png_cfg
        };
        let png_fallback = copy_or_convert_asset_with_bins(
            &png_src,
            &assets,
            "Cake.png",
            &png_force_cfg,
            "cwebp",
            "__nonexistent_oxipng_bin__",
        )
        .unwrap();
        assert_eq!(png_fallback.dest_name, "cake.png");
        assert_eq!(fs::read(&png_dest).unwrap(), b"raw-png-bytes");
    }

    #[test]
    fn test_corrupt_jpeg_updates_image_slug_in_rendered_markdown() {
        let dir = TempDir::new("corrupt_jpeg_slug");
        let recipe_path = dir.0.join("Pie.cook");
        let jpg_path = dir.0.join("Pie.jpg");
        let assets_dir = dir.0.join("assets");
        let out_md = dir.0.join("pie.md");
        let tpl_path = dir.0.join("img.gotmpl");

        fs::write(&recipe_path, "Bake @apples{2}.\n").unwrap();
        fs::write(&jpg_path, b"corrupt-jpeg-data").unwrap();
        fs::write(
            &tpl_path,
            "![{{ .Info.RecipeName }}](assets/{{ .Info.ImageSlug }})\n",
        )
        .unwrap();

        let mut recipe = sample_recipe(&dir.0, false, false);
        recipe.info.recipe_name = "Pie".to_string();
        recipe.info.recipe_file_path = recipe_path.to_string_lossy().to_string();
        recipe.info.new_recipe_file_path = out_md.to_string_lossy().to_string();
        recipe.info.image_file_path = jpg_path.to_string_lossy().to_string();
        recipe.info.image_file_name = "Pie.jpg".to_string();
        recipe.info.image_slug = "pie.webp".to_string();
        recipe.config.recipe_search_root = dir.0.to_string_lossy().to_string();
        recipe.config.assets_dir = assets_dir.to_string_lossy().to_string();
        recipe.config.convert_images = "webp".to_string();
        recipe.config.template_files = vec!["img.gotmpl".to_string()];
        recipe.config.dry_run = false;

        let resources = Arc::new(RenderResources::from_config(&recipe.config));
        assert!(try_print_documentation_with_resources(&recipe, &resources));

        let md = fs::read_to_string(&out_md).unwrap();
        assert!(
            md.contains("assets/pie.jpg"),
            "expected fallback .jpg link, got:\n{md}"
        );
        assert!(
            !md.contains("assets/pie.webp"),
            "must not emit broken .webp link, got:\n{md}"
        );
        assert!(assets_dir.join("pie.jpg").is_file());
        assert!(!assets_dir.join("pie.webp").exists());
    }

    #[test]
    fn test_builtin_image_templates_fall_back_to_metadata_image_url() {
        let dir = TempDir::new("image_url_tpl");
        let cook_dir = dir.0.join("cook");
        let out_dir = dir.0.join("docs");
        fs::create_dir_all(&cook_dir).unwrap();
        let path = cook_dir.join("Soup.cook");
        fs::write(
            &path,
            "---\nimage: https://example.com/soup.jpg\n---\nBoil @water{1%l}.\n",
        )
        .unwrap();

        let cfg = Config {
            ignore_file: String::new(),
            recipe_search_root: cook_dir.to_string_lossy().to_string(),
            output_dir: out_dir.to_string_lossy().to_string(),
            ..Config::default()
        };
        let resources = Arc::new(RenderResources::from_config(&cfg));
        let recipe =
            crate::cook::parse_file_with_links(&path.to_string_lossy(), &cfg, None).unwrap();
        assert!(try_print_documentation_with_resources(&recipe, &resources));

        let md = fs::read_to_string(out_dir.join("soup.md")).unwrap();
        assert!(
            md.contains("![Soup](https://example.com/soup.jpg){ loading=lazy }"),
            "md:\n{md}"
        );

        let tpl_path = dir.0.join("image-only.gotmpl");
        fs::write(&tpl_path, r#"{{ template "cook.imageSection" . }}"#).unwrap();
        let non_lazy_cfg = Config {
            template_files: vec![tpl_path.to_string_lossy().to_string()],
            ..cfg
        };
        let non_lazy_resources = Arc::new(RenderResources::from_config(&non_lazy_cfg));
        let non_lazy_recipe =
            crate::cook::parse_file_with_links(&path.to_string_lossy(), &non_lazy_cfg, None)
                .unwrap();
        assert!(try_print_documentation_with_resources(
            &non_lazy_recipe,
            &non_lazy_resources
        ));

        let non_lazy_md = fs::read_to_string(out_dir.join("soup.md")).unwrap();
        assert!(
            non_lazy_md.contains("![Soup](https://example.com/soup.jpg)"),
            "md:\n{non_lazy_md}"
        );
        assert!(
            !non_lazy_md.contains("{ loading=lazy }"),
            "md:\n{non_lazy_md}"
        );
    }

    #[test]
    fn test_wave3_builtin_image_ingredients_and_cookware_templates() {
        let dir = TempDir::new("wave3_builtins");
        let cook_dir = dir.0.join("cook");
        let out_dir = dir.0.join("docs");
        let cake_dir = cook_dir.join("desserts/cake");
        fs::create_dir_all(&cake_dir).unwrap();

        let pesto_path = cook_dir.join("Pesto.cook");
        fs::write(&pesto_path, "Blend @basil{2%cups}.\n").unwrap();

        let cake_path = cake_dir.join("Choc Cake.cook");
        fs::write(cake_dir.join("Choc Cake.jpg"), b"placeholder-jpg").unwrap();
        fs::write(
            &cake_path,
            "Mix @butter{8%oz}, @flour{1%lbs}, and @pesto{2%tbsp} in #skillet{large}, #pot{2}, #pan{1-2}, and #bowl.\n",
        )
        .unwrap();

        let cfg = Config {
            ignore_file: String::new(),
            recipe_search_root: cook_dir.to_string_lossy().to_string(),
            output_dir: out_dir.to_string_lossy().to_string(),
            convert_images: "webp".to_string(),
            ..Config::default()
        };

        let resources = Arc::new(RenderResources::from_config(&cfg));
        let recipe =
            crate::cook::parse_file_with_links(&cake_path.to_string_lossy(), &cfg, None).unwrap();
        assert!(try_print_documentation_with_resources(&recipe, &resources));

        let md = fs::read_to_string(out_dir.join("desserts/cake/choc-cake.md")).unwrap();
        assert!(
            md.contains("![Choc Cake](../../assets/images/choc-cake.webp){ loading=lazy }"),
            "md:\n{md}"
        );
        assert!(md.contains("- 8 oz (227 g) butter"), "md:\n{md}");
        assert!(md.contains("- 1 lbs (454 g) flour"), "md:\n{md}");
        assert!(
            md.contains("- 2 tbsp [pesto](../../pesto.md)"),
            "expected all-dirs linkRecipe in md:\n{md}"
        );
        assert!(md.contains("- large skillet\n"), "md:\n{md}");
        assert!(md.contains("- 2 pot\n"), "md:\n{md}");
        assert!(md.contains("- 1-2 pan\n"), "md:\n{md}");
        assert!(md.contains("- bowl\n"), "md:\n{md}");
    }

    #[test]
    fn test_wave4_metadata_aliases_and_cooklang_sections_notes_comments() {
        let dir = TempDir::new("wave4_meta_sec");
        let cook_path = dir.0.join("Pie.cook");
        fs::write(
            &cook_path,
            "\
---
Serving Size: 4
total_time: 45 min
yield: 1 pie
---
> Rest dough overnight for flaky layers.

== Dough ==
Mix @flour{2%cups} and @onion{1}(diced). -- keep cold

== Filling ==
Simmer @apples{4}(peeled) [- or pears -] for ~{15%minutes}.
",
        )
        .unwrap();

        let mut cfg = Config {
            ignore_file: String::new(),
            recipe_search_root: dir.0.to_string_lossy().to_string(),
            ..Config::default()
        };
        cfg.metadata_aliases
            .insert("serves".to_string(), vec!["yield".to_string()]);

        let resources = Arc::new(RenderResources::from_config(&cfg));
        let recipe =
            crate::cook::parse_file_with_links(&cook_path.to_string_lossy(), &cfg, None).unwrap();
        assert!(try_print_documentation_with_resources(&recipe, &resources));

        let md = fs::read_to_string(dir.0.join("pie.md")).unwrap();
        assert!(md.contains("| 4 | 45 min |"), "table:\n{md}");
        assert!(md.contains("- 1 onion, diced\n"), "onion note:\n{md}");
        assert!(md.contains("- 4 apples, peeled\n"), "apples note:\n{md}");
        assert!(md.contains("### Dough\n\n#### Step 1\n\n"), "dough:\n{md}");
        assert!(
            md.contains("### Filling\n\n#### Step 1\n\n"),
            "filling:\n{md}"
        );
        assert!(
            md.contains("## :memo: Notes\n\nRest dough overnight for flaky layers."),
            "notes:\n{md}"
        );

        let custom_tpl = dir.0.join("meta_comments.gotmpl");
        fs::write(
            &custom_tpl,
            "serves={{ meta . \"serves\" }}|scaled={{ meta (scale 2 .) \"serves\" }}|scaled_size={{ index (scale 2 .).Metadata \"Serving Size\" }}\n{{ template \"cook.stepsWithQuotedCommentsSection\" . }}\n{{ template \"cook.stepsWithAdmonishedCommentsSection\" . }}\n",
        )
        .unwrap();
        let mut custom_cfg = cfg;
        custom_cfg.template_files = vec!["meta_comments.gotmpl".to_string()];
        let custom_recipe =
            crate::cook::parse_file_with_links(&cook_path.to_string_lossy(), &custom_cfg, None)
                .unwrap();
        assert!(try_print_documentation_with_resources(
            &custom_recipe,
            &resources
        ));
        let custom_md = fs::read_to_string(dir.0.join("pie.md")).unwrap();
        assert!(
            custom_md.contains("serves=4|scaled=8|scaled_size=8"),
            "meta/scale:\n{custom_md}"
        );
        assert!(
            custom_md.contains("### Dough\n\n#### Step 1\n\n"),
            "quoted/admonished dough section:\n{custom_md}"
        );
        assert!(
            custom_md.contains("### Filling\n\n#### Step 1\n\n"),
            "quoted/admonished filling section:\n{custom_md}"
        );
        assert!(custom_md.contains("> keep cold"), "quoted:\n{custom_md}");
        assert!(
            custom_md.contains("!!! note\n\n    or pears"),
            "admonished:\n{custom_md}"
        );
    }

    #[test]
    fn test_wave1_comment_step_sections_and_admonition_indent() {
        let dir = TempDir::new("wave1_comment_sections");
        let tpl = dir.0.join("comments.gotmpl");
        fs::write(
            &tpl,
            "{{ template \"cook.stepsWithQuotedCommentsSection\" . }}\n\n{{ template \"cook.stepsWithAdmonishedCommentsSection\" . }}\n",
        )
        .unwrap();

        let mut recipe = sample_recipe(&dir.0, false, false);
        recipe.config.template_files = vec!["comments.gotmpl".to_string()];
        recipe.sections = vec![
            crate::types::Section {
                name: String::new(),
                notes: vec![],
                items: vec![],
                steps: vec![Step {
                    directions: "Preheat oven.".to_string(),
                    timers: vec![],
                    ingredients: vec![],
                    cookware: vec![],
                    comments: vec!["First line\nSecond line".to_string()],
                }],
            },
            crate::types::Section {
                name: "Sauce".to_string(),
                notes: vec![],
                items: vec![],
                steps: vec![Step {
                    directions: "Simmer gently.".to_string(),
                    timers: vec![],
                    ingredients: vec![],
                    cookware: vec![],
                    comments: vec!["Watch heat".to_string(), "Season to taste".to_string()],
                }],
            },
        ];

        print_documentation(&recipe);
        let md = fs::read_to_string(&recipe.info.new_recipe_file_path).unwrap();
        assert!(md.contains("### Step 1\n\nPreheat oven."), "md:\n{md}");
        assert!(
            md.contains("### Sauce\n\n#### Step 1\n\nSimmer gently."),
            "md:\n{md}"
        );
        assert!(
            md.contains("!!! note\n\n    First line\n    Second line"),
            "4-space multiline admonition:\n{md}"
        );
        assert!(
            md.contains("> Watch heat\n\n> Season to taste"),
            "multiple quoted comments:\n{md}"
        );
        assert!(
            md.contains("!!! note\n\n    Watch heat\n\n!!! note\n\n    Season to taste"),
            "multiple admonitions:\n{md}"
        );
        assert!(
            !md.contains("!!! note\n      "),
            "6-space indent must not appear:\n{md}"
        );
    }

    #[test]
    fn test_wave1_header_and_source_use_meta_helper() {
        let dir = TempDir::new("wave1_meta_header_source");
        let tpl = dir.0.join("hs.gotmpl");
        fs::write(
            &tpl,
            "{{ template \"cook.headerSection\" . }}\n{{ template \"cook.sourceSection\" . }}\n",
        )
        .unwrap();

        let emoji_path = dir.0.join("emoji.toml");
        fs::write(
            &emoji_path,
            "[emoji.titles]\nbowl_with_spoon = [\"soup\"]\nstew = [\"stew\"]\n",
        )
        .unwrap();

        let mut cfg = Config {
            ignore_file: String::new(),
            recipe_search_root: dir.0.to_string_lossy().to_string(),
            template_files: vec!["hs.gotmpl".to_string()],
            emoji_file: emoji_path.to_string_lossy().to_string(),
            ..Config::default()
        };
        cfg.metadata_aliases
            .insert("source".to_string(), vec!["origin".to_string()]);
        cfg.metadata_aliases
            .insert("title".to_string(), vec!["heading".to_string()]);

        // Capitalized keys
        let cook_cap = dir.0.join("cap.cook");
        fs::write(
            &cook_cap,
            "---\nTitle: Cap Soup\nSource: https://example.com/cap\n---\nBoil @water{1%cup}.\n",
        )
        .unwrap();
        let resources = Arc::new(RenderResources::from_config(&cfg));
        let recipe_cap =
            crate::cook::parse_file_with_links(&cook_cap.to_string_lossy(), &cfg, None).unwrap();
        assert!(try_print_documentation_with_resources(
            &recipe_cap,
            &resources
        ));
        let md_cap = fs::read_to_string(dir.0.join("cap.md")).unwrap();
        assert!(
            md_cap.contains("# :bowl_with_spoon: Cap Soup"),
            "cap header:\n{md_cap}"
        );
        assert!(
            md_cap.contains("## :link: Source\n\n- <https://example.com/cap>"),
            "cap source:\n{md_cap}"
        );

        // Configured metadata_aliases
        let cook_alias = dir.0.join("alias.cook");
        fs::write(
            &cook_alias,
            "---\nheading: Alias Stew\norigin: Grandma Notebook\n---\nSimmer @water{1%cup}.\n",
        )
        .unwrap();
        let recipe_alias =
            crate::cook::parse_file_with_links(&cook_alias.to_string_lossy(), &cfg, None).unwrap();
        assert!(try_print_documentation_with_resources(
            &recipe_alias,
            &resources
        ));
        let md_alias = fs::read_to_string(dir.0.join("alias.md")).unwrap();
        assert!(
            md_alias.contains("# :stew: Alias Stew"),
            "alias header:\n{md_alias}"
        );
        assert!(
            md_alias.contains("## :link: Source\n\n- Grandma Notebook"),
            "alias source:\n{md_alias}"
        );
    }

    #[test]
    fn test_wave1_table_section_no_trailing_pipe_space() {
        let dir = TempDir::new("wave1_table_pipes");
        let tpl = dir.0.join("table.gotmpl");
        fs::write(&tpl, "{{ template \"cook.tableSection\" . }}\n").unwrap();

        let mut with_serves = sample_recipe(&dir.0, false, false);
        with_serves.config.template_files = vec!["table.gotmpl".to_string()];
        print_documentation(&with_serves);
        let md_serves = fs::read_to_string(&with_serves.info.new_recipe_file_path).unwrap();
        assert!(
            md_serves.contains("|:----------------------------------:|:-----------------------:|"),
            "with serves:\n{md_serves}"
        );
        assert!(!md_serves.contains(": |"), "with serves:\n{md_serves}");

        let mut no_serves = sample_recipe(&dir.0, false, false);
        no_serves.config.template_files = vec!["table.gotmpl".to_string()];
        no_serves.metadata.remove("servings");
        no_serves.metadata.remove("serves");
        print_documentation(&no_serves);
        let md_no_serves = fs::read_to_string(&no_serves.info.new_recipe_file_path).unwrap();
        assert!(
            md_no_serves.contains("|:-----------------------:|"),
            "without serves:\n{md_no_serves}"
        );
        assert!(
            !md_no_serves.contains(": |"),
            "without serves:\n{md_no_serves}"
        );
    }

    #[test]
    fn test_wave2_sum_timers_uses_range_upper_bound() {
        let dir = TempDir::new("wave2_timer_ranges");
        let cfg = Config {
            ignore_file: String::new(),
            recipe_search_root: dir.0.to_string_lossy().to_string(),
            ..Config::default()
        };
        let resources = Arc::new(RenderResources::from_config(&cfg));

        let single_path = dir.0.join("Single.cook");
        fs::write(&single_path, "Bake @flour{1%cup} for ~{7-8%minutes}.\n").unwrap();
        let single =
            crate::cook::parse_file_with_links(&single_path.to_string_lossy(), &cfg, None).unwrap();
        assert!(try_print_documentation_with_resources(&single, &resources));
        let single_md = fs::read_to_string(dir.0.join("single.md")).unwrap();
        assert!(
            single_md.contains("| 8 minutes |"),
            "table should use upper bound:\n{single_md}"
        );
        assert!(
            single_md.contains("for 7-8 minutes."),
            "step should preserve range:\n{single_md}"
        );

        let multi_path = dir.0.join("Multi.cook");
        fs::write(
            &multi_path,
            "Bake @flour{1%cup} for ~{7-8%minutes}, then rest ~{10-12%minutes}.\n",
        )
        .unwrap();
        let multi =
            crate::cook::parse_file_with_links(&multi_path.to_string_lossy(), &cfg, None).unwrap();
        assert!(try_print_documentation_with_resources(&multi, &resources));
        let multi_md = fs::read_to_string(dir.0.join("multi.md")).unwrap();
        assert!(
            multi_md.contains("| 20 minutes |"),
            "multi range sum:\n{multi_md}"
        );

        let sec_path = dir.0.join("Sec.cook");
        fs::write(&sec_path, "Sear @butter{1%tbsp} for ~{30-45%seconds}.\n").unwrap();
        let sec =
            crate::cook::parse_file_with_links(&sec_path.to_string_lossy(), &cfg, None).unwrap();
        assert!(try_print_documentation_with_resources(&sec, &resources));
        let sec_md = fs::read_to_string(dir.0.join("sec.md")).unwrap();
        assert!(
            sec_md.contains("| 45 seconds |"),
            "seconds range sum:\n{sec_md}"
        );

        let mut timer = std::collections::HashMap::new();
        timer.insert("Duration".to_string(), Value::String("7-8".to_string()));
        timer.insert("Unit".to_string(), Value::String("minutes".to_string()));
        let mut step = std::collections::HashMap::new();
        step.insert("Timers".to_string(), Value::Array(vec![Value::Map(timer)]));
        assert_eq!(
            sum_timers(&[Value::Array(vec![Value::Map(step)])]).unwrap(),
            Value::String("8 minutes".to_string())
        );
    }

    #[test]
    fn test_wave2_to_grams_converts_quantity_ranges() {
        let dir = TempDir::new("wave2_to_grams_ranges");
        let weights_path = dir.0.join("weights.yaml");
        fs::write(&weights_path, "flour: 120\n").unwrap();

        let cook_path = dir.0.join("Bread.cook");
        fs::write(
            &cook_path,
            "Mix @flour{1-2%cups}, @butter{2-3%oz}, @salt{1-2%tsp}, and @flour{100-200%g}.\n",
        )
        .unwrap();
        let frac_path = dir.0.join("Frac.cook");
        fs::write(&frac_path, "Whisk @flour{1/2-3/4%cup}.\n").unwrap();

        let cfg = Config {
            ignore_file: String::new(),
            recipe_search_root: dir.0.to_string_lossy().to_string(),
            weights_file: weights_path.to_string_lossy().to_string(),
            ..Config::default()
        };
        let resources = Arc::new(RenderResources::from_config(&cfg));

        let bread =
            crate::cook::parse_file_with_links(&cook_path.to_string_lossy(), &cfg, None).unwrap();
        assert!(try_print_documentation_with_resources(&bread, &resources));
        let bread_md = fs::read_to_string(dir.0.join("bread.md")).unwrap();
        assert!(
            bread_md.contains("- 1-2 cups (120-240 g) flour"),
            "flour range:\n{bread_md}"
        );
        assert!(
            bread_md.contains("- 2-3 oz (57-85 g) butter"),
            "imperial mass range:\n{bread_md}"
        );
        assert!(
            bread_md.contains("- 1-2 tsp salt\n"),
            "excluded small unit should not convert:\n{bread_md}"
        );
        assert!(
            bread_md.contains("- 100-200 g flour"),
            "metric range should not convert:\n{bread_md}"
        );

        let frac =
            crate::cook::parse_file_with_links(&frac_path.to_string_lossy(), &cfg, None).unwrap();
        assert!(try_print_documentation_with_resources(&frac, &resources));
        let frac_md = fs::read_to_string(dir.0.join("frac.md")).unwrap();
        assert!(
            frac_md.contains("- 1/2-3/4 cup (60-90 g) flour"),
            "fraction range:\n{frac_md}"
        );

        let tpl = dir.0.join("ranges.gotmpl");
        fs::write(
            &tpl,
            "three={{ toGrams \"1-2\" \"cups\" \"flour\" }}\n{{ range .Ingredients }}one={{ toGrams . }}\n{{ end }}{{ range (scale 2 .).Ingredients }}scaled={{ .Amount.QuantityRaw }} {{ .Amount.Unit }} ({{ toGrams .Amount .Name }} g) {{ .Name }}\n{{ end }}",
        )
        .unwrap();
        let mut tpl_cfg = cfg;
        tpl_cfg.template_files = vec!["ranges.gotmpl".to_string()];
        let range_only_path = dir.0.join("Flour.cook");
        fs::write(&range_only_path, "Add @flour{1-2%cups}.\n").unwrap();
        let range_recipe =
            crate::cook::parse_file_with_links(&range_only_path.to_string_lossy(), &tpl_cfg, None)
                .unwrap();
        assert!(try_print_documentation_with_resources(
            &range_recipe,
            &resources
        ));
        let custom_md = fs::read_to_string(dir.0.join("flour.md")).unwrap();
        assert!(custom_md.contains("three=120-240\n"), "3-arg:\n{custom_md}");
        assert!(custom_md.contains("one=120-240\n"), "1-arg:\n{custom_md}");
        assert!(
            custom_md.contains("scaled=2-4 cups (240-480 g) flour"),
            "scaled range:\n{custom_md}"
        );
    }

    #[test]
    fn test_wave4_truncated_jpeg_recovery_and_oxipng_level() {
        const VALID_8X8_JPEG: &[u8] = &[
            0xff, 0xd8, 0xff, 0xe0, 0x00, 0x10, 0x4a, 0x46, 0x49, 0x46, 0x00, 0x01, 0x01, 0x00,
            0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0xff, 0xdb, 0x00, 0x43, 0x00, 0x06, 0x04, 0x05,
            0x06, 0x05, 0x04, 0x06, 0x06, 0x05, 0x06, 0x07, 0x07, 0x06, 0x08, 0x0a, 0x10, 0x0a,
            0x0a, 0x09, 0x09, 0x0a, 0x14, 0x0e, 0x0f, 0x0c, 0x10, 0x17, 0x14, 0x18, 0x18, 0x17,
            0x14, 0x16, 0x16, 0x1a, 0x1d, 0x25, 0x1f, 0x1a, 0x1b, 0x23, 0x1c, 0x16, 0x16, 0x20,
            0x2c, 0x20, 0x23, 0x26, 0x27, 0x29, 0x2a, 0x29, 0x19, 0x1f, 0x2d, 0x30, 0x2d, 0x28,
            0x30, 0x25, 0x28, 0x29, 0x28, 0xff, 0xdb, 0x00, 0x43, 0x01, 0x07, 0x07, 0x07, 0x0a,
            0x08, 0x0a, 0x13, 0x0a, 0x0a, 0x13, 0x28, 0x1a, 0x16, 0x1a, 0x28, 0x28, 0x28, 0x28,
            0x28, 0x28, 0x28, 0x28, 0x28, 0x28, 0x28, 0x28, 0x28, 0x28, 0x28, 0x28, 0x28, 0x28,
            0x28, 0x28, 0x28, 0x28, 0x28, 0x28, 0x28, 0x28, 0x28, 0x28, 0x28, 0x28, 0x28, 0x28,
            0x28, 0x28, 0x28, 0x28, 0x28, 0x28, 0x28, 0x28, 0x28, 0x28, 0x28, 0x28, 0x28, 0x28,
            0x28, 0x28, 0x28, 0x28, 0xff, 0xc0, 0x00, 0x11, 0x08, 0x00, 0x08, 0x00, 0x08, 0x03,
            0x01, 0x22, 0x00, 0x02, 0x11, 0x01, 0x03, 0x11, 0x01, 0xff, 0xc4, 0x00, 0x1f, 0x00,
            0x00, 0x01, 0x05, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b,
            0xff, 0xc4, 0x00, 0xb5, 0x10, 0x00, 0x02, 0x01, 0x03, 0x03, 0x02, 0x04, 0x03, 0x05,
            0x05, 0x04, 0x04, 0x00, 0x00, 0x01, 0x7d, 0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05,
            0x12, 0x21, 0x31, 0x41, 0x06, 0x13, 0x51, 0x61, 0x07, 0x22, 0x71, 0x14, 0x32, 0x81,
            0x91, 0xa1, 0x08, 0x23, 0x42, 0xb1, 0xc1, 0x15, 0x52, 0xd1, 0xf0, 0x24, 0x33, 0x62,
            0x72, 0x82, 0x09, 0x0a, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x25, 0x26, 0x27, 0x28, 0x29,
            0x2a, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48,
            0x49, 0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x63, 0x64, 0x65, 0x66,
            0x67, 0x68, 0x69, 0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x83, 0x84,
            0x85, 0x86, 0x87, 0x88, 0x89, 0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99,
            0x9a, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5,
            0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca,
            0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xe1, 0xe2, 0xe3, 0xe4, 0xe5,
            0xe6, 0xe7, 0xe8, 0xe9, 0xea, 0xf1, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9,
            0xfa, 0xff, 0xc4, 0x00, 0x1f, 0x01, 0x00, 0x03, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01,
            0x01, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05,
            0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0xff, 0xc4, 0x00, 0xb5, 0x11, 0x00, 0x02, 0x01,
            0x02, 0x04, 0x04, 0x03, 0x04, 0x07, 0x05, 0x04, 0x04, 0x00, 0x01, 0x02, 0x77, 0x00,
            0x01, 0x02, 0x03, 0x11, 0x04, 0x05, 0x21, 0x31, 0x06, 0x12, 0x41, 0x51, 0x07, 0x61,
            0x71, 0x13, 0x22, 0x32, 0x81, 0x08, 0x14, 0x42, 0x91, 0xa1, 0xb1, 0xc1, 0x09, 0x23,
            0x33, 0x52, 0xf0, 0x15, 0x62, 0x72, 0xd1, 0x0a, 0x16, 0x24, 0x34, 0xe1, 0x25, 0xf1,
            0x17, 0x18, 0x19, 0x1a, 0x26, 0x27, 0x28, 0x29, 0x2a, 0x35, 0x36, 0x37, 0x38, 0x39,
            0x3a, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4a, 0x53, 0x54, 0x55, 0x56, 0x57,
            0x58, 0x59, 0x5a, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6a, 0x73, 0x74, 0x75,
            0x76, 0x77, 0x78, 0x79, 0x7a, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8a,
            0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6,
            0xa7, 0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xc2,
            0xc3, 0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7,
            0xd8, 0xd9, 0xda, 0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea, 0xf2, 0xf3,
            0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9, 0xfa, 0xff, 0xda, 0x00, 0x0c, 0x03, 0x01, 0x00,
            0x02, 0x11, 0x03, 0x11, 0x00, 0x3f, 0x00, 0x8a, 0x8a, 0x28, 0xaf, 0x8f, 0x3e, 0xf8,
            0xff, 0xd9,
        ];

        let dir = TempDir::new("wave4_images");
        let trunc_jpg = dir.0.join("Pie.jpg");
        // Drop trailing EOI marker (0xFF 0xD9) and last scan byte to simulate truncated JPEG
        fs::write(&trunc_jpg, &VALID_8X8_JPEG[..VALID_8X8_JPEG.len() - 3]).unwrap();

        let pnm = decode_lenient_jpeg_to_pnm(&trunc_jpg).expect("lenient JPEG decode failed");
        assert!(pnm.starts_with(b"P6\n8 8\n255\n"));
        assert_eq!(pnm.len(), b"P6\n8 8\n255\n".len() + 8 * 8 * 3);

        let bad_jpg = dir.0.join("Bad.jpg");
        fs::write(&bad_jpg, b"not-a-jpeg").unwrap();
        assert!(decode_lenient_jpeg_to_pnm(&bad_jpg).is_err());

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;

            // Mock cwebp fails on .jpg inputs and succeeds on recovered .ppm inputs
            let mock_cwebp = dir.0.join("mock_cwebp.sh");
            fs::write(
                &mock_cwebp,
                "#!/bin/sh\nout=\"\"\nprev=\"\"\nfor a in \"$@\"; do\n  if [ \"$prev\" = \"-o\" ]; then out=\"$a\"; fi\n  prev=\"$a\"\n  case \"$a\" in *.jpg|*.jpeg) exit 1 ;; esac\ndone\nprintf 'RIFFxxxxWEBP' > \"$out\"\n",
            )
            .unwrap();
            let mut perms = fs::metadata(&mock_cwebp).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&mock_cwebp, perms).unwrap();

            let cfg_webp = Config {
                convert_images: "webp".to_string(),
                image_quality: 80,
                ..Config::default()
            };
            let assets = dir.0.join("assets");
            let outcome = copy_or_convert_asset_with_bins(
                &trunc_jpg,
                &assets,
                "Pie.jpg",
                &cfg_webp,
                &mock_cwebp.to_string_lossy(),
                "oxipng",
            )
            .unwrap();
            assert_eq!(outcome.dest_name, "pie.webp");
            assert!(!outcome.fell_back);
            assert!(assets.join("pie.webp").exists());

            // Real cwebp end-to-end check when available on PATH
            if std::process::Command::new("cwebp")
                .arg("-version")
                .output()
                .is_ok_and(|o| o.status.success())
            {
                let real_dest = assets.join("pie-real.webp");
                convert_truncated_jpeg_to_webp(&trunc_jpg, &real_dest, "cwebp", "80").unwrap();
                let webp_bytes = fs::read(&real_dest).unwrap();
                assert!(webp_bytes.starts_with(b"RIFF"));
                assert_eq!(&webp_bytes[8..12], b"WEBP");
            }

            // Mock oxipng records invoked flags to verify -o 4 is passed before --strip safe
            let png_src = dir.0.join("Cake.png");
            fs::write(&png_src, b"fake-png").unwrap();
            let args_log = dir.0.join("oxipng_args.txt");
            let mock_oxipng = dir.0.join("mock_oxipng.sh");
            fs::write(
                &mock_oxipng,
                format!(
                    "#!/bin/sh\nprintf '%s\\n' \"$*\" > \"{}\"\nout=\"\"\nprev=\"\"\nfor a in \"$@\"; do\n  if [ \"$prev\" = \"--out\" ]; then out=\"$a\"; fi\n  prev=\"$a\"\n  last=\"$a\"\ndone\ncp \"$last\" \"$out\"\n",
                    args_log.display()
                ),
            )
            .unwrap();
            let mut ox_perms = fs::metadata(&mock_oxipng).unwrap().permissions();
            ox_perms.set_mode(0o755);
            fs::set_permissions(&mock_oxipng, ox_perms).unwrap();

            let cfg_png = Config {
                optimize_png: true,
                optimize_png_level: Some(4),
                ..Config::default()
            };
            let png_outcome = copy_or_convert_asset_with_bins(
                &png_src,
                &assets,
                "Cake.png",
                &cfg_png,
                "cwebp",
                &mock_oxipng.to_string_lossy(),
            )
            .unwrap();
            assert_eq!(png_outcome.dest_name, "cake.png");
            let recorded = fs::read_to_string(&args_log).unwrap();
            assert!(
                recorded.starts_with("-o 4 --strip safe --out "),
                "recorded oxipng args: {recorded:?}"
            );
        }
    }

    #[test]
    fn test_optional_and_cookware_note_default_template_rendering() {
        let dir = TempDir::new("opt_cw_note_tpl");
        let recipe_path = dir.0.join("Optional Note.cook");
        fs::write(
            &recipe_path,
            "\
Toss @parmesan{100%g} in #skillet{1}(cast iron).\n\
\n\
Top with @?parmesan{50%g}(grated), @?garnish, #?stand mixer{}, and #?pot{1}(heavy).\n",
        )
        .unwrap();

        let cfg = Config {
            recipe_search_root: dir.0.to_string_lossy().to_string(),
            ..Config::default()
        };
        let resources = Arc::new(RenderResources::from_config(&cfg));
        let parsed = crate::cook::parse_file(&recipe_path.to_string_lossy(), &cfg).unwrap();
        assert!(try_print_documentation_with_resources(&parsed, &resources));
        let md = fs::read_to_string(&parsed.info.new_recipe_file_path).unwrap();

        assert!(md.contains("- 100 g parmesan\n"), "md:\n{md}");
        assert!(
            md.contains("- 50 g parmesan, grated (optional)\n"),
            "md:\n{md}"
        );
        assert!(md.contains("- garnish (optional)\n"), "md:\n{md}");
        assert!(md.contains("- 1 skillet, cast iron\n"), "md:\n{md}");
        assert!(md.contains("- stand mixer (optional)\n"), "md:\n{md}");
        assert!(md.contains("- 1 pot, heavy (optional)"), "md:\n{md}");
        assert!(!md.contains("parmesan, ("), "unexpected comma:\n{md}");
        assert!(!md.contains("100 g parmesan (optional)"), "md:\n{md}");
        assert!(!md.contains("1 skillet, cast iron (optional)"), "md:\n{md}");
    }

    #[test]
    fn test_scale_respects_fixed_quantities() {
        let dir = TempDir::new("scale_fixed");
        let recipe_path = dir.0.join("Scale Fixed.cook");
        fs::write(
            &recipe_path,
            "\
---\n\
serves: 4\n\
---\n\
Mix @flour{2%cups}, @salt{=1%tsp}, @pepper{=1-2%tsp}, and @garlic{=1%tsp} with @garlic{1%tsp}.\n",
        )
        .unwrap();

        let tpl_path = dir.0.join("recipe.md.gotmpl");
        fs::write(
            &tpl_path,
            "\
2X:\n\
{{- range scale 2 .Ingredients }}\n\
- {{ .Amount.QuantityRaw }} {{ .Amount.Unit }} {{ .Name }}{{ if .Amount.Fixed }} [fixed]{{ end }}\n\
{{- end }}\n\
HALF_SERVES={{ (scale 0.5 .).Metadata.serves }}\n\
{{- range (scale 0.5 .).Ingredients }}\n\
* {{ .Amount.QuantityRaw }} {{ .Amount.Unit }} {{ .Name }}\n\
{{- end }}\n",
        )
        .unwrap();

        let cfg = Config {
            recipe_search_root: dir.0.to_string_lossy().to_string(),
            template_files: vec!["recipe.md.gotmpl".to_string()],
            ..Config::default()
        };
        let resources = Arc::new(RenderResources::from_config(&cfg));
        let parsed = crate::cook::parse_file(&recipe_path.to_string_lossy(), &cfg).unwrap();
        assert!(try_print_documentation_with_resources(&parsed, &resources));
        let md = fs::read_to_string(&parsed.info.new_recipe_file_path).unwrap();

        assert!(md.contains("- 4 cups flour\n"), "md:\n{md}");
        assert!(md.contains("- 1 tsp salt [fixed]\n"), "md:\n{md}");
        assert!(md.contains("- 1-2 tsp pepper [fixed]\n"), "md:\n{md}");
        assert!(md.contains("- 1 tsp garlic [fixed]\n"), "md:\n{md}");
        assert!(md.contains("- 2 tsp garlic\n"), "md:\n{md}");
        assert!(md.contains("HALF_SERVES=2\n"), "md:\n{md}");
        assert!(md.contains("* 1 cups flour\n"), "md:\n{md}");
        assert!(md.contains("* 1 tsp salt\n"), "md:\n{md}");
        assert!(md.contains("* 1-2 tsp pepper\n"), "md:\n{md}");
    }

    #[test]
    fn test_em_dash_range_bounds_and_timer_duration_raw() {
        assert_eq!(parse_range_bounds("1—2"), Some((1.0, 2.0)));
        assert_eq!(parse_range_bounds("1/2—1 1/2"), Some((0.5, 1.5)));

        assert_eq!(
            scale_fn(&[Value::Number(2.into()), Value::String("1—2".to_string())]).unwrap(),
            Value::String("2-4".to_string())
        );

        // toGrams handles em-dash range
        let dir = TempDir::new("em_dash_grams");
        let weights_path = dir.0.join("weights.yaml");
        fs::write(&weights_path, "flour: 120\n").unwrap();
        let cfg = Config {
            recipe_search_root: dir.0.to_string_lossy().to_string(),
            weights_file: weights_path.to_string_lossy().to_string(),
            ..Config::default()
        };
        let resources = Arc::new(RenderResources::from_config(&cfg));
        let _guard = RenderContextGuard::enter(resources, dir.0.join("out.md"));
        let mut amt = HashMap::new();
        amt.insert("IsNumeric".to_string(), Value::Bool(true));
        amt.insert("Quantity".to_string(), Value::Number(1.0.into()));
        amt.insert("QuantityRaw".to_string(), Value::String("1—2".to_string()));
        amt.insert("Unit".to_string(), Value::String("cups".to_string()));
        assert_eq!(
            to_grams_fn(&[Value::Map(amt), Value::String("flour".to_string())]).unwrap(),
            Value::String("120-240".to_string())
        );
        drop(_guard);

        // sumTimers handles em-dash Duration string and DurationRaw fallback
        let mut t1 = HashMap::new();
        t1.insert("Duration".to_string(), Value::String("7—8".to_string()));
        t1.insert("Unit".to_string(), Value::String("minutes".to_string()));
        let mut s1 = HashMap::new();
        s1.insert("Timers".to_string(), Value::Array(vec![Value::Map(t1)]));
        assert_eq!(
            sum_timers(&[Value::Array(vec![Value::Map(s1)])]).unwrap(),
            Value::String("8 minutes".to_string())
        );

        let mut t2 = HashMap::new();
        t2.insert("DurationRaw".to_string(), Value::String("5—10".to_string()));
        t2.insert("Unit".to_string(), Value::String("minutes".to_string()));
        let mut s2 = HashMap::new();
        s2.insert("Timers".to_string(), Value::Array(vec![Value::Map(t2)]));
        assert_eq!(
            sum_timers(&[Value::Array(vec![Value::Map(s2)])]).unwrap(),
            Value::String("10 minutes".to_string())
        );

        // Custom template renders Timer.DurationRaw
        let recipe_path = dir.0.join("Timer Raw.cook");
        fs::write(&recipe_path, "Bake for ~{25—30%minutes}.\n").unwrap();
        let tpl_path = dir.0.join("recipe.md.gotmpl");
        fs::write(
            &tpl_path,
            "{{ range .Steps }}{{ range .Timers }}{{ .DurationRaw }} {{ .Unit }}{{ end }}{{ end }}",
        )
        .unwrap();
        let tpl_cfg = Config {
            recipe_search_root: dir.0.to_string_lossy().to_string(),
            template_files: vec!["recipe.md.gotmpl".to_string()],
            ..Config::default()
        };
        let tpl_resources = Arc::new(RenderResources::from_config(&tpl_cfg));
        let parsed = crate::cook::parse_file(&recipe_path.to_string_lossy(), &tpl_cfg).unwrap();
        assert!(try_print_documentation_with_resources(
            &parsed,
            &tpl_resources
        ));
        let md = fs::read_to_string(&parsed.info.new_recipe_file_path).unwrap();
        assert_eq!(md.trim(), "25-30 minutes");
    }

    #[test]
    fn test_nested_source_dotted_meta_and_description_section() {
        let dir = TempDir::new("nested_source_desc");
        let recipe_path = dir.0.join("Nested.cook");
        fs::write(
            &recipe_path,
            concat!(
                "---\n",
                "introduction: Crispy golden pancakes.\n",
                "category: Breakfast\n",
                "picture: pancakes.jpg\n",
                "source:\n",
                "  name: Serious Eats\n",
                "  url: https://example.com/pancakes\n",
                "  author: Kenji\n",
                "time:\n",
                "  prep: 10 minutes\n",
                "  cook: 15 minutes\n",
                "---\n",
                "Cook for ~{15%minutes}.\n",
            ),
        )
        .unwrap();

        let tpl_path = dir.0.join("recipe.md.gotmpl");
        fs::write(
            &tpl_path,
            "\
DESC={{ template \"cook.descriptionSection\" . }}\n\
SRC={{ meta . \"source\" }}\n\
GETSRC={{ getSource .Frontmatter.source }}\n\
URL={{ meta . \"source.url\" }}\n\
NAME={{ meta . \"source.name\" }}\n\
AUTHOR={{ meta . \"author\" }}\n\
SAUTHOR={{ meta . \"source.author\" }}\n\
PREP={{ meta . \"prep_time\" }}\n\
TPREP={{ meta . \"time.prep\" }}\n\
COOK={{ meta . \"cook_time\" }}\n\
TCOOK={{ meta . \"time.cook\" }}\n\
COURSE={{ meta . \"course\" }}\n\
IMG={{ meta . \"image\" }}\n\
TOTAL={{ totalTime .Metadata .Steps }}\n",
        )
        .unwrap();

        let cfg = Config {
            recipe_search_root: dir.0.to_string_lossy().to_string(),
            template_files: vec!["recipe.md.gotmpl".to_string()],
            ..Config::default()
        };
        let resources = Arc::new(RenderResources::from_config(&cfg));
        let parsed = crate::cook::parse_file(&recipe_path.to_string_lossy(), &cfg).unwrap();
        assert!(try_print_documentation_with_resources(&parsed, &resources));
        let md = fs::read_to_string(&parsed.info.new_recipe_file_path).unwrap();

        assert!(md.contains("DESC=Crispy golden pancakes.\n"), "md:\n{md}");
        assert!(
            md.contains("SRC=[Serious Eats](https://example.com/pancakes)\n"),
            "md:\n{md}"
        );
        assert!(
            md.contains("GETSRC=[Serious Eats](https://example.com/pancakes)\n"),
            "md:\n{md}"
        );
        assert!(
            md.contains("URL=https://example.com/pancakes\n"),
            "md:\n{md}"
        );
        assert!(md.contains("NAME=Serious Eats\n"), "md:\n{md}");
        assert!(md.contains("AUTHOR=Kenji\n"), "md:\n{md}");
        assert!(md.contains("SAUTHOR=Kenji\n"), "md:\n{md}");
        assert!(md.contains("PREP=10 minutes\n"), "md:\n{md}");
        assert!(md.contains("TPREP=10 minutes\n"), "md:\n{md}");
        assert!(md.contains("COOK=15 minutes\n"), "md:\n{md}");
        assert!(md.contains("TCOOK=15 minutes\n"), "md:\n{md}");
        assert!(md.contains("COURSE=Breakfast\n"), "md:\n{md}");
        assert!(md.contains("IMG=pancakes.jpg\n"), "md:\n{md}");
        assert!(md.contains("TOTAL=15 minutes"), "md:\n{md}");

        // totalTime resolves new canonical total_time aliases: time required, duration
        let mut meta_tr = HashMap::new();
        meta_tr.insert(
            "time required".to_string(),
            Value::String("45 min".to_string()),
        );
        assert_eq!(
            total_time(&[Value::Map(meta_tr), Value::Array(vec![])]).unwrap(),
            Value::String("45 min".to_string())
        );
        let mut meta_dur = HashMap::new();
        meta_dur.insert("duration".to_string(), Value::String("1 hour".to_string()));
        assert_eq!(
            total_time(&[Value::Map(meta_dur), Value::Array(vec![])]).unwrap(),
            Value::String("1 hour".to_string())
        );

        // Structured source variants: url-only and name+author-only
        let mut url_only = HashMap::new();
        url_only.insert(
            "url".to_string(),
            Value::String("https://example.com/only".to_string()),
        );
        assert_eq!(
            get_source_fn(&[Value::Map(url_only)]).unwrap(),
            Value::String("<https://example.com/only>".to_string())
        );
        let mut name_author = HashMap::new();
        name_author.insert(
            "name".to_string(),
            Value::String("The Food Lab".to_string()),
        );
        name_author.insert("author".to_string(), Value::String("Kenji".to_string()));
        assert_eq!(
            get_source_fn(&[Value::Map(name_author)]).unwrap(),
            Value::String("The Food Lab (Kenji)".to_string())
        );
    }

    #[test]
    fn test_to_yaml_field_helper() {
        let s = |v: &str| Value::String(v.to_string());
        let call = |k: &str, v: Value| match to_yaml_field(&[s(k), v]).unwrap() {
            Value::String(out) => out,
            other => panic!("unexpected {other:?}"),
        };
        assert_eq!(call("title", s("Tart")), "title: Tart");
        assert_eq!(call("k", Value::Nil), "k:");
        assert_eq!(call("k", Value::NoValue), "k:");
        assert_eq!(call("k", Value::Array(vec![])), "k: []");
        assert_eq!(call("k", Value::Map(HashMap::new())), "k: {}");
        assert_eq!(call("k", Value::Object(HashMap::new())), "k: {}");
        assert_eq!(
            call("tags", Value::Array(vec![s("a"), s("b")])),
            "tags:\n  - a\n  - b"
        );
        let mut m = HashMap::new();
        m.insert("author".to_string(), s("Kenji"));
        assert_eq!(
            call("source", Value::Map(m.clone())),
            "source:\n  author: Kenji"
        );
        assert_eq!(call("source", Value::Object(m)), "source:\n  author: Kenji");
        // Keys with YAML-special characters are quoted
        assert_eq!(call("a: b", s("x")), "\"a: b\": x");
        assert_eq!(call("true", s("x")), "\"true\": x");
        // Invalid arguments render as an empty string
        assert_eq!(to_yaml_field(&[]).unwrap(), s(""));
        assert_eq!(to_yaml_field(&[s("k")]).unwrap(), s(""));
        assert_eq!(to_yaml_field(&[Value::Nil, s("v")]).unwrap(), s(""));
    }

    #[test]
    fn test_to_yaml_field_frontmatter_range_template() {
        let dir = TempDir::new("to_yaml_field_range");
        let recipe_path = dir.0.join("Range.cook");
        fs::write(
            &recipe_path,
            "---\nservings: 4\nsource:\n  author: Kenji\n  name: The Food Lab\n---\nMix @flour{1%cup}.\n",
        )
        .unwrap();
        let tpl_path = dir.0.join("recipe.md.gotmpl");
        fs::write(
            &tpl_path,
            "{{ range $k, $v := .Frontmatter }}{{ toYamlField $k $v }}\n{{ end }}",
        )
        .unwrap();
        let cfg = Config {
            recipe_search_root: dir.0.to_string_lossy().to_string(),
            template_files: vec!["recipe.md.gotmpl".to_string()],
            ..Config::default()
        };
        let resources = Arc::new(RenderResources::from_config(&cfg));
        let parsed = crate::cook::parse_file(&recipe_path.to_string_lossy(), &cfg).unwrap();
        assert!(try_print_documentation_with_resources(&parsed, &resources));
        let md = fs::read_to_string(&parsed.info.new_recipe_file_path).unwrap();
        assert!(md.contains("servings: 4"), "md:\n{md}");
        assert!(
            md.contains("source:\n  author: Kenji\n  name: The Food Lab"),
            "md:\n{md}"
        );
    }

    #[test]
    fn test_scale_servings_preserves_unit_suffix() {
        let dir = TempDir::new("scale_servings_units");
        let recipe_path = dir.0.join("Units.cook");
        fs::write(
            &recipe_path,
            "---\n\
servings: 6 portions\n\
yield: 1 1/2 dozen\n\
serves: 4-6 servings\n\
---\n\
Mix @flour{1%cup}.\n",
        )
        .unwrap();

        let tpl_path = dir.0.join("recipe.md.gotmpl");
        fs::write(
            &tpl_path,
            "\
2X_SERVINGS={{ (scale 2 .).Metadata.servings }}\n\
HALF_SERVINGS={{ (scale 0.5 .).Metadata.servings }}\n\
2X_YIELD={{ (scale 2 .).Metadata.yield }}\n\
2X_SERVES={{ (scale 2 .).Metadata.serves }}\n\
2X_FM_SERVINGS={{ (scale 2 .).Frontmatter.servings }}\n",
        )
        .unwrap();

        let cfg = Config {
            recipe_search_root: dir.0.to_string_lossy().to_string(),
            template_files: vec!["recipe.md.gotmpl".to_string()],
            ..Config::default()
        };
        let resources = Arc::new(RenderResources::from_config(&cfg));
        let parsed = crate::cook::parse_file(&recipe_path.to_string_lossy(), &cfg).unwrap();
        assert!(try_print_documentation_with_resources(&parsed, &resources));
        let md = fs::read_to_string(&parsed.info.new_recipe_file_path).unwrap();

        assert!(md.contains("2X_SERVINGS=12 portions\n"), "md:\n{md}");
        assert!(md.contains("HALF_SERVINGS=3 portions\n"), "md:\n{md}");
        assert!(md.contains("2X_YIELD=3 dozen\n"), "md:\n{md}");
        assert!(md.contains("2X_SERVES=8-12 servings\n"), "md:\n{md}");
        assert!(md.contains("2X_FM_SERVINGS=12 portions"), "md:\n{md}");

        // Direct checks for em-dash range and non-numeric leading text
        let make_recipe = |val: &str| {
            let mut m = HashMap::new();
            m.insert("servings".to_string(), Value::String(val.to_string()));
            let mut r = HashMap::new();
            r.insert("Metadata".to_string(), Value::Map(m));
            r.insert("Steps".to_string(), Value::Array(vec![]));
            Value::Map(r)
        };
        let em = scale_gtmpl_value(&make_recipe("4—6 servings"), 2.0);
        let Value::Map(em_r) = em else { panic!() };
        let Value::Map(em_m) = &em_r["Metadata"] else {
            panic!()
        };
        assert_eq!(em_m["servings"], Value::String("8-12 servings".to_string()));

        let non = scale_gtmpl_value(&make_recipe("about 4 servings"), 2.0);
        let Value::Map(non_r) = non else { panic!() };
        let Value::Map(non_m) = &non_r["Metadata"] else {
            panic!()
        };
        assert_eq!(
            non_m["servings"],
            Value::String("about 4 servings".to_string())
        );
    }

    #[test]
    fn test_wrap_preserves_cooklang_hard_line_breaks() {
        assert_eq!(
            wrap(&[
                Value::Number(40i64.into()),
                Value::String("Line 1\nLine 2".to_string()),
            ])
            .unwrap(),
            Value::String("Line 1\\\nLine 2".to_string())
        );
        assert_eq!(
            wrap(&[
                Value::Number(20i64.into()),
                Value::String("Very long first line that wraps here\nSecond line".to_string()),
            ])
            .unwrap(),
            Value::String("Very long first line\nthat wraps here\\\nSecond line".to_string())
        );
        assert_eq!(
            wrap(&[
                Value::Number(40i64.into()),
                Value::String("Para 1\n\nPara 2".to_string()),
            ])
            .unwrap(),
            Value::String("Para 1\n\nPara 2".to_string())
        );

        let dir = TempDir::new("hard_break_md");
        let recipe_path = dir.0.join("Breaks.cook");
        fs::write(&recipe_path, "Line 1\\\nLine 2\n").unwrap();
        let cfg = Config {
            recipe_search_root: dir.0.to_string_lossy().to_string(),
            ..Config::default()
        };
        let resources = Arc::new(RenderResources::from_config(&cfg));
        let parsed = crate::cook::parse_file(&recipe_path.to_string_lossy(), &cfg).unwrap();
        assert!(try_print_documentation_with_resources(&parsed, &resources));
        let md = fs::read_to_string(&parsed.info.new_recipe_file_path).unwrap();
        assert!(md.contains("Line 1\\\nLine 2"), "md:\n{md}");
    }

    #[test]
    fn test_admonition_helper_and_note_style_modes() {
        assert_eq!(
            format_admonition("Plain note."),
            "!!! note\n\n    Plain note."
        );
        assert_eq!(
            format_admonition("[!tip] Keep chilled."),
            "!!! tip\n\n    Keep chilled."
        );
        assert_eq!(
            format_admonition("[!WARNING] Do not boil."),
            "!!! warning\n\n    Do not boil."
        );
        assert_eq!(
            format_admonition("[!caution] Hot oil."),
            "!!! caution\n\n    Hot oil."
        );
        assert_eq!(
            format_admonition("[!important] Rest first."),
            "!!! important\n\n    Rest first."
        );
        assert_eq!(
            format_admonition("[!info] Prep ahead."),
            "!!! info\n\n    Prep ahead."
        );
        assert_eq!(
            format_admonition("[!tip] \"Make ahead\" Keep chilled."),
            "!!! tip \"Make ahead\"\n\n    Keep chilled."
        );
        assert_eq!(
            format_admonition("[!tip] Make ahead\nKeep chilled."),
            "!!! tip \"Make ahead\"\n\n    Keep chilled."
        );

        let dir = TempDir::new("wave5_note_styles");
        let cook = dir.0.join("cook");
        let sauces = cook.join("sauces");
        let mains = cook.join("mains");
        fs::create_dir_all(&sauces).unwrap();
        fs::create_dir_all(&mains).unwrap();
        fs::write(sauces.join("Hollandaise.cook"), "Whisk @egg yolk{2}.\n").unwrap();
        let recipe_path = mains.join("Benedict.cook");
        fs::write(
            &recipe_path,
            concat!(
                "== Assembly ==\n",
                "> [!tip] Make ahead\n",
                "> Warm plates first.\n",
                "\n",
                "Poach @egg{2}.\n",
                "\n",
                "> [!warning] Do not boil @./sauces/Hollandaise{100%g}.\n",
                "\n",
                "Spoon @./sauces/Hollandaise{100%g} over eggs.\n",
            ),
        )
        .unwrap();

        // 1. Default section mode
        let cfg_sec = Config {
            recipe_search_root: cook.to_string_lossy().to_string(),
            ignore_file: String::new(),
            note_style: "section".to_string(),
            ..Config::default()
        };
        let res_sec = Arc::new(RenderResources::from_config(&cfg_sec));
        let parsed_sec = crate::cook::parse_file(&recipe_path.to_string_lossy(), &cfg_sec).unwrap();
        assert!(try_print_documentation_with_resources(
            &parsed_sec,
            &res_sec
        ));
        let md_sec = fs::read_to_string(&parsed_sec.info.new_recipe_file_path).unwrap();
        assert!(md_sec.contains("## :memo: Notes"), "sec:\n{md_sec}");
        assert!(
            md_sec.contains("[!tip] Make ahead\nWarm plates first."),
            "sec:\n{md_sec}"
        );
        assert!(!md_sec.contains("!!! tip"), "sec:\n{md_sec}");
        assert!(
            md_sec.contains("- 100 g [Hollandaise](../sauces/hollandaise.md)"),
            "sec:\n{md_sec}"
        );

        // 2. Bottom admonition mode
        let cfg_adm = Config {
            note_style: "admonition".to_string(),
            ..cfg_sec.clone()
        };
        let res_adm = Arc::new(RenderResources::from_config(&cfg_adm));
        let parsed_adm = crate::cook::parse_file(&recipe_path.to_string_lossy(), &cfg_adm).unwrap();
        assert!(try_print_documentation_with_resources(
            &parsed_adm,
            &res_adm
        ));
        let md_adm = fs::read_to_string(&parsed_adm.info.new_recipe_file_path).unwrap();
        assert!(md_adm.contains("## :memo: Notes"), "adm:\n{md_adm}");
        assert!(
            md_adm.contains("!!! tip \"Make ahead\"\n\n    Warm plates first."),
            "adm:\n{md_adm}"
        );
        assert!(md_adm.contains("!!! warning\n\n"), "adm:\n{md_adm}");

        // 3. Inline admonition mode preserves exact source order and omits bottom Notes
        let cfg_inline = Config {
            note_style: "inline-admonition".to_string(),
            ..cfg_sec
        };
        let res_inline = Arc::new(RenderResources::from_config(&cfg_inline));
        let parsed_inline =
            crate::cook::parse_file(&recipe_path.to_string_lossy(), &cfg_inline).unwrap();
        assert!(try_print_documentation_with_resources(
            &parsed_inline,
            &res_inline
        ));
        let md_inline = fs::read_to_string(&parsed_inline.info.new_recipe_file_path).unwrap();
        assert!(
            !md_inline.contains("## :memo: Notes"),
            "inline:\n{md_inline}"
        );
        assert!(
            md_inline.contains("!!! tip \"Make ahead\"\n\n    Warm plates first."),
            "inline:\n{md_inline}"
        );
        let p_tip = md_inline.find("!!! tip").expect("inline tip");
        let p_s1 = md_inline.find("#### Step 1").expect("step 1");
        let p_warn = md_inline.find("!!! warning").expect("inline warning");
        let p_s2 = md_inline.find("#### Step 2").expect("step 2");
        assert!(
            p_tip < p_s1 && p_s1 < p_warn && p_warn < p_s2,
            "order:\n{md_inline}"
        );

        // 4. cook.sectionNotes partial renders Section.Notes
        let tpl = cook.join("sec_notes.gotmpl");
        fs::write(
            &tpl,
            "{{ range .Sections }}{{ template \"cook.sectionNotes\" . }}{{ end }}",
        )
        .unwrap();
        let cfg_sn = Config {
            template_files: vec!["sec_notes.gotmpl".to_string()],
            ..cfg_inline
        };
        let res_sn = Arc::new(RenderResources::from_config(&cfg_sn));
        let parsed_sn = crate::cook::parse_file(&recipe_path.to_string_lossy(), &cfg_sn).unwrap();
        assert!(try_print_documentation_with_resources(&parsed_sn, &res_sn));
        let md_sn = fs::read_to_string(&parsed_sn.info.new_recipe_file_path).unwrap();
        assert!(
            md_sn.contains("[!tip] Make ahead\nWarm plates first."),
            "sn:\n{md_sn}"
        );
    }
}
