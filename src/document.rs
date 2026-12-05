use crate::enrichment::RenderResources;
use crate::types::Recipe;
use gtmpl_ng::{FuncError, Template, Value};
use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

struct ActiveRenderContext {
    resources: Arc<RenderResources>,
    current_output_path: PathBuf,
}

thread_local! {
    static RENDER_CTX: RefCell<Option<ActiveRenderContext>> = const { RefCell::new(None) };
}

struct RenderContextGuard {
    previous: Option<ActiveRenderContext>,
}

impl RenderContextGuard {
    fn enter(resources: Arc<RenderResources>, current_output_path: PathBuf) -> Self {
        let previous = RENDER_CTX.with(|cell| {
            cell.borrow_mut().replace(ActiveRenderContext {
                resources,
                current_output_path,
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
 
{{ template "cook.sourceSection" . }}
"#;

fn get_header_template() -> String {
    r#"{{ define "cook.headerSection" }}# {{ with titleEmoji . }}{{ . }} {{ end }}{{ if .Metadata.title }}{{ .Metadata.title }}{{ else }}{{ .Info.RecipeName }}{{ end }}{{ end }}"#.to_string()
}

fn get_image_template() -> String {
    r#"{{ define "cook.imageSection" }}{{ if .Info.ImageFileName }}![{{ .Info.RecipeName }}](../assets/images/{{ lower .Info.ImageFileName | replace " " "-" }}){{ end }}{{ end }}"#.to_string()
}

fn get_lazy_image_template() -> String {
    r#"{{ define "cook.lazyImageSection" }}{{ if .Info.ImageFileName }}![{{ .Info.RecipeName }}](../assets/images/{{ lower .Info.ImageFileName | replace " " "-" }}){ loading=lazy }{{ end }}{{ end }}"#.to_string()
}

fn get_table_template() -> String {
    r#"{{ define "cook.tableSection" }}{{ if or .Metadata.servings .Metadata.serves }}| :fork_and_knife_with_plate: Serves | :timer_clock: Total Time |
|:----------------------------------:|:-----------------------: |
| {{ if .Metadata.servings }}{{ .Metadata.servings }}{{ else if .Metadata.serves }}{{ .Metadata.serves }}{{ end }} | {{ totalTime .Metadata .Steps }} |{{ else }}| :timer_clock: Total Time |
|:-----------------------: |
| {{ totalTime .Metadata .Steps }} |{{ end }}{{ end }}"#.to_string()
}

fn get_ingredients_template() -> String {
    let item = concat!(
        "- {{ with ingredientEmoji .Name }}{{ . }} {{ end }}",
        "{{ if .Amount.IsNumeric }}",
        "{{ if .Amount.QuantityRaw }}{{ .Amount.QuantityRaw }}{{ else }}{{ round .Amount.Quantity 2 }}{{ end }}",
        "{{ if .Amount.Unit }} {{ .Amount.Unit }}{{ end }}",
        "{{ if $.Config.WeightsFile }}{{ with toGrams .Amount .Name }} ({{ . }} g){{ end }}{{ end }} ",
        "{{ if $.Config.LinkDirs }}{{ linkRecipe .Name }}{{ else }}{{ .Name }}{{ end }}",
        "{{ else if .Amount.Quantity }}",
        "{{ round .Amount.Quantity 2 }}",
        "{{ if .Amount.Unit }} {{ .Amount.Unit }}{{ end }}",
        "{{ if $.Config.WeightsFile }}{{ with toGrams .Amount .Name }} ({{ . }} g){{ end }}{{ end }} ",
        "{{ if $.Config.LinkDirs }}{{ linkRecipe .Name }}{{ else }}{{ .Name }}{{ end }}",
        "{{ else if .Amount.QuantityRaw }}",
        "{{ if .Amount.Unit }}{{ .Amount.QuantityRaw }} {{ .Amount.Unit }} {{ if $.Config.LinkDirs }}{{ linkRecipe .Name }}{{ else }}{{ .Name }}{{ end }}",
        "{{ else }}{{ if $.Config.LinkDirs }}{{ linkRecipe .Name }}{{ else }}{{ .Name }}{{ end }} ({{ .Amount.QuantityRaw }}){{ end }}",
        "{{ else }}",
        "{{ if $.Config.LinkDirs }}{{ linkRecipe .Name }}{{ else }}{{ .Name }}{{ end }}",
        "{{ end }}"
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
    let mut s = String::new();
    s.push_str(r#"{{ define "cook.cookwareHeader" }}## :cooking: Cookware{{ end }}"#);
    s.push_str(r#"{{ define "cook.cookware" }}{{ if .Cookware }}{{- range .Cookware }}"#);
    s.push('\n');
    s.push_str(r#"- {{ with cookwareEmoji .Name }}{{ . }} {{ end }}{{.Quantity}} {{.Name}}{{- end }}{{ else }}{{ range .Steps }}{{- range .Cookware }}"#);
    s.push('\n');
    s.push_str(r#"- {{ with cookwareEmoji .Name }}{{ . }} {{ end }}{{.Quantity}} {{.Name}}{{- end }}{{- end }}{{ end }}{{ end }}"#);
    s.push_str(
        r#"{{ define "cook.cookwareSection" }}{{ if .Cookware }}{{ template "cook.cookwareHeader" . }}"#,
    );
    s.push('\n');
    s.push_str(r#"{{ template "cook.cookware" . }}{{ end }}{{ end }}"#);
    s
}

fn get_steps_template() -> String {
    let mut s = String::new();
    s.push_str(r#"{{ define "cook.stepsHeader" }}## :pencil: Instructions{{ end }}"#);
    s.push_str(r#"{{ define "cook.steps" }}{{ range $i, $a := .Steps }}"#);
    s.push_str("\n\n### Step {{add1 $i}}\n\n");
    s.push_str(r#"{{ wrap $.Config.WordWrap .Directions }}{{- end }}{{ end }}"#);
    s.push_str(r#"{{ define "cook.stepsSection" }}{{ template "cook.stepsHeader" . }}{{ template "cook.steps" . }}{{ end }}"#);
    s
}

fn get_steps_with_quoted_comments_template() -> String {
    let mut s = String::new();
    s.push_str(
        r#"{{ define "cook.stepsWithQuotedCommentsHeader" }}## :pencil: Instructions{{ end }}"#,
    );
    s.push_str(r#"{{ define "cook.stepsWithQuotedComments" }}{{ range $i, $a := .Steps }}"#);
    s.push_str("\n\n### Step {{add1 $i}}\n\n");
    s.push_str(r#"{{ wrap $.Config.WordWrap .Directions }}"#);
    s.push_str("\n\n");
    s.push_str(r#"{{ range .Comments }}"#);
    s.push_str("\n> ");
    s.push_str(r#"{{.}}{{- end }}{{- end }}{{ end }}"#);
    s.push_str(r#"{{ define "cook.stepsWithQuotedCommentsSection" }}{{ template "cook.stepsWithQuotedCommentsHeader" . }}{{ template "cook.stepsWithQuotedComments" . }}{{ end }}"#);
    s
}

fn get_steps_with_admonished_comments_template() -> String {
    let mut s = String::new();
    s.push_str(
        r#"{{ define "cook.stepsWithAdmonishedCommentsHeader" }}## :pencil: Instructions{{ end }}"#,
    );
    s.push_str(r#"{{ define "cook.stepsWithAdmonishedComments" }}{{ range $i, $a := .Steps }}"#);
    s.push_str("\n\n### Step {{add1 $i}}\n\n");
    s.push_str(r#"{{ wrap $.Config.WordWrap .Directions }}"#);
    s.push_str("\n\n");
    s.push_str(r#"{{ range .Comments }}"#);
    s.push_str("\n!!! note\n");
    s.push_str(r#"{{ indent 6 . }}{{- end }}{{- end }}{{ end }}"#);
    s.push_str(r#"{{ define "cook.stepsWithAdmonishedCommentsSection" }}{{ template "cook.stepsWithAdmonishedCommentsHeader" . }}{{ template "cook.stepsWithAdmonishedComments" . }}{{ end }}"#);
    s
}

fn get_source_template() -> String {
    let mut s = String::new();
    s.push_str(r#"{{ define "cook.sourceHeader" }}## :link: Source{{ end }}"#);
    s.push_str(r#"{{- define "cook.source" }}- {{ getSource .Metadata.source }}{{ end }}"#);
    s.push_str(r#"{{ define "cook.sourceSection" }}{{ if .Metadata.source }}"#);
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
    s.push_str(r#"\n- {{ $key }}: {{ $value }}{{ end }}{{ end }}"#);
    s.push_str(r#"{{ define "cook.metadataSection" }}{{ template "cook.metadataHeader" . }}"#);
    s.push('\n');
    s.push_str(r#"{{ template "cook.metadata" . }}{{ end }}"#);
    s
}

fn get_comments_template() -> String {
    let mut s = String::new();
    s.push_str(r#"{{ define "cook.commentsHeader" }}## Comments{{ end }}"#);
    s.push_str(r#"{{ define "cook.comments" }}{{ range .Steps }}{{ range .Comments }}"#);
    s.push_str(r#"\n- {{.}}{{- end }}{{- end }}{{ end }}"#);
    s.push_str(r#"{{ define "cook.commentsSection" }}{{ template "cook.commentsHeader" . }}"#);
    s.push('\n');
    s.push_str(r#"{{ template "cook.comments" . }}{{ end }}"#);
    s
}

fn get_source(source: &str) -> String {
    if (source.starts_with("http://") || source.starts_with("https://")) && !source.contains(' ') {
        format!("<{}>", source)
    } else {
        source.to_string()
    }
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
    let source = match &args[0] {
        Value::String(s) => s.as_str(),
        _ => "",
    };
    Ok(Value::String(get_source(source)))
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
                    let duration = match timer_map.get("Duration") {
                        Some(v) => value_to_f64(v),
                        _ => 0.0,
                    };
                    let unit = match timer_map.get("Unit") {
                        Some(Value::String(s)) => s.as_str(),
                        _ => "",
                    };
                    match unit {
                        "day" | "days" => {
                            sum += duration * 60.0 * 24.0;
                        }
                        "hour" | "hours" => {
                            sum += duration * 60.0;
                        }
                        "minute" | "minutes" => {
                            sum += duration;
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
        format!("{:.2} hours", sum / 60.0)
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
    for paragraph in text.split('\n') {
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
        result.push('\n');
    }
    if !text.ends_with('\n') && result.ends_with('\n') {
        result.pop();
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

fn total_time(args: &[Value]) -> Result<Value, FuncError> {
    if args.is_empty() {
        return Ok(Value::String(String::new()));
    }
    if let Value::Map(map) | Value::Object(map) = &args[0] {
        for (k, v) in map {
            let lower_key = k.to_ascii_lowercase();
            if matches!(
                lower_key.as_str(),
                "total time" | "total_time" | "totaltime"
            ) && let Value::String(s) = v
                && !s.trim().is_empty()
            {
                return Ok(Value::String(s.trim().to_string()));
            }
        }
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
            let meta_title = root
                .get("Metadata")
                .and_then(|v| match v {
                    Value::Map(m) | Value::Object(m) => m.get("title"),
                    _ => None,
                })
                .and_then(|v| match v {
                    Value::String(s) if !s.trim().is_empty() => Some(s.clone()),
                    _ => None,
                });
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

fn extract_amount_fields(val: &Value) -> Option<(f64, String)> {
    let (Value::Map(map) | Value::Object(map)) = val else {
        return None;
    };
    if let Some(Value::Bool(false)) = map.get("IsNumeric") {
        return None;
    }
    let qty = map.get("Quantity").map(value_to_f64).unwrap_or(0.0);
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
            (value_to_f64(qty_val), unit.clone(), name.as_str())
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
        cell.borrow()
            .as_ref()
            .and_then(|ctx| ctx.resources.weights.to_grams(qty, &unit, name))
    });

    Ok(Value::String(
        grams.map(|g| g.to_string()).unwrap_or_default(),
    ))
}

pub(crate) fn format_yaml_from_gtmpl(val: &Value) -> String {
    format_yaml_value(val, 0)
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

fn parse_scale_factor(val: &Value) -> Option<f64> {
    let factor = match val {
        Value::Number(_) => value_to_f64(val),
        Value::String(s) => parse_fraction_or_float(s)?,
        _ => return None,
    };
    (factor.is_finite() && factor > 0.0).then_some(factor)
}

fn prefers_fraction(unit: &str, raw_was_fraction: bool) -> bool {
    if raw_was_fraction {
        return true;
    }
    let u = unit.trim();
    if u.is_empty() {
        return true;
    }
    let converter = cooklang::Converter::bundled();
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
    if !is_numeric {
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

    if let Some((start_s, end_s)) = orig_raw.split_once('-')
        && let (Some(start), Some(end)) = (
            parse_fraction_or_float(start_s),
            parse_fraction_or_float(end_s),
        )
    {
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

fn scale_gtmpl_value(val: &Value, factor: f64) -> Value {
    match val {
        Value::Number(_) => Value::Number(round_clean_f64(value_to_f64(val) * factor).into()),
        Value::String(s) => {
            if let Some((start_s, end_s)) = s.split_once('-')
                && let (Some(start), Some(end)) = (
                    parse_fraction_or_float(start_s),
                    parse_fraction_or_float(end_s),
                )
            {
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
                for field in ["Metadata", "Frontmatter"] {
                    if let Some(Value::Map(meta) | Value::Object(meta)) = map.get(field) {
                        let mut meta_out = meta.clone();
                        for (k, v) in meta {
                            if matches!(k.to_ascii_lowercase().as_str(), "servings" | "serves") {
                                match v {
                                    Value::String(s) => {
                                        if let Some(n) = parse_fraction_or_float(s) {
                                            meta_out.insert(
                                                k.clone(),
                                                Value::String(format_scaled_number(
                                                    n * factor,
                                                    false,
                                                )),
                                            );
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

fn link_recipe_fn(args: &[Value]) -> Result<Value, FuncError> {
    let Some(Value::String(name)) = args.first() else {
        return Ok(Value::String(String::new()));
    };
    let linked = RENDER_CTX.with(|cell| {
        cell.borrow()
            .as_ref()
            .map(|ctx| ctx.resources.links.link(name, &ctx.current_output_path))
    });
    Ok(Value::String(linked.unwrap_or_else(|| name.clone())))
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

fn apply_markdown_format(input: &str) -> String {
    let s = input.replace("\r\n", "\n").replace(" \n", "\n");
    let mut result = String::new();
    let mut newline_count = 0;
    for c in s.chars() {
        if c == '\n' {
            newline_count += 1;
            if newline_count <= 2 {
                result.push(c);
            }
        } else {
            newline_count = 0;
            result.push(c);
        }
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

fn get_documentation_template(
    recipe_search_root: &str,
    recipe_path: &str,
    template_files: &[String],
) -> Result<String, String> {
    let mut template_files_for_recipe = Vec::new();
    let mut template_not_found = false;

    for template_file in template_files {
        let full_template_path =
            resolve_template_path(recipe_search_root, recipe_path, template_file);

        if !full_template_path.exists() || !full_template_path.is_file() {
            log::debug!(
                "Did not find template file {:?} for recipe {}, using default template",
                full_template_path,
                recipe_path
            );
            template_not_found = true;
            continue;
        }

        template_files_for_recipe.push(full_template_path);
    }

    log::debug!(
        "Using template files {:?} for recipe {}",
        template_files,
        recipe_path
    );
    let mut all_template_contents = String::new();

    for file_path in template_files_for_recipe {
        let contents = fs::read_to_string(&file_path)
            .map_err(|e| format!("Failed to read template file {:?}: {}", file_path, e))?;
        all_template_contents.push_str(&contents);
    }

    if template_not_found || template_files.is_empty() || all_template_contents.is_empty() {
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
        get_steps_with_quoted_comments_template(),
        get_steps_with_admonished_comments_template(),
        get_source_template(),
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
            "scale",
            scale_fn as fn(&[Value]) -> Result<Value, FuncError>,
        ),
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

fn copy_or_convert_asset_with(
    src: &Path,
    dest_dir: &Path,
    image_file_name: &str,
    config: &crate::types::Config,
    cwebp_bin: &str,
) {
    if let Err(e) = fs::create_dir_all(dest_dir) {
        log::warn!(
            "Could not create assets directory {}: {}",
            dest_dir.display(),
            e
        );
        return;
    }

    let src_ext = Path::new(image_file_name)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.trim().trim_start_matches('.').to_ascii_lowercase())
        .unwrap_or_default();

    if should_convert_to_webp(&src_ext, config) {
        let dest_name = crate::cook::build_image_slug(image_file_name, "webp");
        if !dest_name.is_empty() {
            let dest = dest_dir.join(&dest_name);
            let quality = config.image_quality.to_string();
            // ponytail: delegates lossy WebP encoding to cwebp to avoid libwebp-sys C cross-compile bloat -> swap to pure-Rust lossy WebP encoder crate once mature
            match std::process::Command::new(cwebp_bin)
                .args(["-q", &quality, "-metadata", "all"])
                .arg(src)
                .arg("-o")
                .arg(&dest)
                .output()
            {
                Ok(out) if out.status.success() => return,
                Ok(out) => {
                    let stderr = String::from_utf8_lossy(&out.stderr);
                    log::warn!(
                        "Failed converting {} to WebP via {} ({}); copying original file instead",
                        src.display(),
                        cwebp_bin,
                        stderr.trim()
                    );
                }
                Err(e) => {
                    log::warn!(
                        "Could not run {} to convert {} to WebP ({}); copying original file instead",
                        cwebp_bin,
                        src.display(),
                        e
                    );
                }
            }
        }
    }

    // Preserve actual source file extension when copying raw bytes
    let dest_name = crate::cook::build_image_slug(image_file_name, "");
    if dest_name.is_empty() {
        return;
    }

    let dest = dest_dir.join(dest_name);
    if let (Ok(src_canon), Ok(dest_canon)) = (src.canonicalize(), dest.canonicalize())
        && src_canon == dest_canon
    {
        return;
    }

    if let Err(e) = fs::copy(src, &dest) {
        log::warn!(
            "Error copying recipe image {} to {}: {}",
            src.display(),
            dest.display(),
            e
        );
    }
}

fn copy_recipe_asset(recipe: &Recipe) {
    if recipe.config.assets_dir.is_empty() || recipe.info.image_file_path.is_empty() {
        return;
    }

    let src = Path::new(&recipe.info.image_file_path);
    if !src.is_file() {
        return;
    }

    copy_or_convert_asset_with(
        src,
        Path::new(&recipe.config.assets_dir),
        &recipe.info.image_file_name,
        &recipe.config,
        "cwebp",
    );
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
        if let Ok(j) = serde_json::to_string_pretty(recipe) {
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

    // 3. Serialize context to json value and then map to gtmpl value
    let json_val = match serde_json::to_value(recipe) {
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

    // 4. Render template with scoped thread-local resources
    let _guard = RenderContextGuard::enter(
        Arc::clone(resources),
        PathBuf::from(&recipe.info.new_recipe_file_path),
    );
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

    // 5. Apply formatting, optionally merge with existing Markdown, and write/print output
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
        copy_recipe_asset(recipe);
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
                        unit: "minutes".to_string(),
                    },
                    Timer {
                        name: "bake".to_string(),
                        duration: 1.0,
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
                        },
                    },
                    Ingredient {
                        name: "salt".to_string(),
                        amount: IngredientAmount {
                            is_numeric: false,
                            quantity: 0.0,
                            quantity_raw: "".to_string(),
                            unit: "".to_string(),
                        },
                    },
                ],
                cookware: vec![Cookware {
                    is_numeric: false,
                    name: "bowl".to_string(),
                    quantity: 1.0,
                    quantity_raw: "".to_string(),
                }],
                comments: vec!["Stir gently".to_string()],
            }],
            ingredients: Vec::new(),
            cookware: vec![Cookware {
                is_numeric: false,
                name: "bowl".to_string(),
                quantity: 1.0,
                quantity_raw: "".to_string(),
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
            Value::String("2.00 hours".to_string())
        );
        assert_eq!(
            sum_timers(&[Value::Array(vec![
                make_step(2.0, "days"),
                make_step(5.0, "sec")
            ])])
            .unwrap(),
            Value::String("2.00 days".to_string())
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
            Value::String("one two\nthree".to_string())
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
        assert!(out_md.contains("1 bowl"));
        assert!(out_md.contains("1.25 hours"));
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
        assert!(custom_md.contains("!!! note\n      Stir gently"));
        assert!(custom_md.contains("## Metadata"));
        assert!(custom_md.contains("## Comments"));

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

        // Built-in cook.ingredients WITHOUT weights_file does not append (96 g) / (454 g)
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
            md_without.contains("- 3.4 oz instant lemon pudding mix"),
            "without weights_file:\n{md_without}"
        );
        assert!(
            md_without.contains("- 1 lb tomatillos"),
            "without weights_file:\n{md_without}"
        );
        assert!(
            !md_without.contains("(96 g)"),
            "without weights_file:\n{md_without}"
        );
        assert!(
            !md_without.contains("(454 g)"),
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
        copy_or_convert_asset_with(
            &jpg_src,
            &assets_fallback,
            "My Pie.jpg",
            &cfg_conv,
            "__nonexistent_cwebp_bin__",
        );
        assert_eq!(
            fs::read(assets_fallback.join("my-pie.jpg")).unwrap(),
            TINY_JPEG
        );
    }
}
