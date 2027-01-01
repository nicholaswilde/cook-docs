use crate::document::FenceState;
use figment::{
    Figment,
    providers::{Format, Yaml},
};
use serde_json::{Map as JsonMap, Value as JsonValue};
use std::collections::{HashMap, HashSet};

pub const BEGIN_MARKER: &str = "<!-- cook-docs:begin -->";
pub const END_MARKER: &str = "<!-- cook-docs:end -->";

/// Non-destructively merge freshly rendered Markdown (`compiled`) into an existing Markdown file
/// (`existing`), preserving manual edits.
///
/// Supports two modes automatically:
/// 1. **Region markers**: if `existing` contains `<!-- cook-docs:begin -->` and
///    `<!-- cook-docs:end -->`, replaces only the content between those markers.
/// 2. **Structure-aware merge**: merges YAML frontmatter (unioning `tags`, keeping manual keys
///    and `hero`), preserves H1 emoji/image embeds, preserves custom `##` sections in relative
///    order, preserves manual `=== "..."` tabs in Ingredients/Instructions, merges `Notes`
///    paragraphs and `Source` bullets, preserves manual admonitions (`!!!`/`???`) and
///    ```` ```mermaid ```` diagrams, and preserves footer reference/footnote definitions.
pub fn merge_markdown(existing: &str, compiled: &str) -> String {
    let existing_norm = existing.replace("\r\n", "\n");
    let compiled_norm = compiled.replace("\r\n", "\n");

    if let Some(merged) = merge_marker_region(&existing_norm, &compiled_norm) {
        return merged;
    }

    merge_structured(&existing_norm, &compiled_norm)
}

fn merge_marker_region(existing: &str, compiled: &str) -> Option<String> {
    let begin_idx = existing.find(BEGIN_MARKER)?;
    let after_begin = begin_idx + BEGIN_MARKER.len();
    let end_rel = existing[after_begin..].find(END_MARKER)?;
    let end_idx = after_begin + end_rel;

    // If compiled output also contains markers, extract only its inner region to stay idempotent.
    // Otherwise strip leading YAML frontmatter so raw `---` blocks are never injected mid-document.
    let inner_compiled = if let Some(cb) = compiled.find(BEGIN_MARKER)
        && let Some(ce_rel) = compiled[cb + BEGIN_MARKER.len()..].find(END_MARKER)
    {
        let start = cb + BEGIN_MARKER.len();
        compiled[start..start + ce_rel].trim_matches('\n')
    } else {
        let (_, body) = split_frontmatter(compiled);
        body.trim_matches('\n')
    };

    let prefix = &existing[..after_begin];
    let suffix = &existing[end_idx..];

    let mut out = String::with_capacity(existing.len() + inner_compiled.len());
    out.push_str(prefix);
    out.push('\n');
    if !inner_compiled.is_empty() {
        out.push_str(inner_compiled);
        out.push('\n');
    }
    out.push_str(suffix);
    if !out.ends_with('\n') {
        out.push('\n');
    }
    Some(out)
}

struct Frontmatter {
    map: JsonMap<String, JsonValue>,
    order: Vec<String>,
}

fn extract_yaml_key_order(yaml_text: &str) -> Vec<String> {
    let mut order = Vec::new();
    for line in yaml_text.lines() {
        if line.starts_with(char::is_whitespace) {
            continue;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('-') {
            continue;
        }
        if let Some((raw_key, _)) = trimmed.split_once(':') {
            let key = raw_key
                .trim()
                .trim_matches(|c| c == '"' || c == '\'')
                .to_string();
            if !key.is_empty() && !order.contains(&key) {
                order.push(key);
            }
        }
    }
    order
}

fn split_frontmatter(content: &str) -> (Option<Frontmatter>, &str) {
    let Some(rest) = content
        .strip_prefix("---\n")
        .or_else(|| content.strip_prefix("---\r\n"))
    else {
        return (None, content);
    };

    let mut offset = 0usize;
    for line in rest.split_inclusive('\n') {
        if line.trim() == "---" {
            let yaml_text = &rest[..offset];
            let body = rest[offset + line.len()..].trim_start_matches('\n');
            if yaml_text.trim().is_empty() {
                return (
                    Some(Frontmatter {
                        map: JsonMap::new(),
                        order: Vec::new(),
                    }),
                    body,
                );
            }
            if let Ok(JsonValue::Object(map)) = Figment::new()
                .merge(Yaml::string(yaml_text))
                .extract::<JsonValue>()
            {
                let order = extract_yaml_key_order(yaml_text);
                return (Some(Frontmatter { map, order }), body);
            }
            return (None, content);
        }
        offset += line.len();
    }

    (None, content)
}

fn is_empty_json_value(v: &JsonValue) -> bool {
    match v {
        JsonValue::Null => true,
        JsonValue::String(s) => s.trim().is_empty(),
        _ => false,
    }
}

fn tag_already_present(existing: &[JsonValue], candidate: &JsonValue) -> bool {
    match candidate {
        JsonValue::String(s) => {
            let low = s.to_ascii_lowercase();
            existing.iter().any(|item| match item {
                JsonValue::String(es) => es.to_ascii_lowercase() == low,
                _ => false,
            })
        }
        _ => existing.contains(candidate),
    }
}

fn merge_frontmatter(
    existing: Option<Frontmatter>,
    compiled: Option<Frontmatter>,
) -> Option<Vec<(String, JsonValue)>> {
    if existing.is_none() && compiled.is_none() {
        return None;
    }

    let mut key_order: Vec<String> = Vec::new();
    let mut push_key = |k: &str| {
        if !key_order.iter().any(|existing_k| existing_k == k) {
            key_order.push(k.to_string());
        }
    };

    let (ex_map, ex_order) = existing.map(|f| (f.map, f.order)).unwrap_or_default();
    let (co_map, co_order) = compiled.map(|f| (f.map, f.order)).unwrap_or_default();

    for k in &ex_order {
        if ex_map.contains_key(k) {
            push_key(k);
        }
    }
    let mut ex_rest: Vec<&String> = ex_map.keys().collect();
    ex_rest.sort();
    for k in ex_rest {
        push_key(k);
    }
    for k in &co_order {
        if co_map.contains_key(k) {
            push_key(k);
        }
    }
    let mut co_rest: Vec<&String> = co_map.keys().collect();
    co_rest.sort();
    for k in co_rest {
        push_key(k);
    }

    let mut merged: Vec<(String, JsonValue)> = Vec::with_capacity(key_order.len());
    for k in key_order {
        match (ex_map.get(&k), co_map.get(&k)) {
            (Some(ex_val), Some(co_val)) if k == "tags" => {
                let mut combined = match ex_val {
                    JsonValue::Array(arr) => arr.clone(),
                    _ => Vec::new(),
                };
                if let JsonValue::Array(new_tags) = co_val {
                    for tag in new_tags {
                        if !tag_already_present(&combined, tag) {
                            combined.push(tag.clone());
                        }
                    }
                }
                merged.push((k, JsonValue::Array(combined)));
            }
            // Preserve existing manual frontmatter values unless null or blank string
            (Some(ex_val), Some(co_val)) => {
                if !is_empty_json_value(ex_val) {
                    merged.push((k, ex_val.clone()));
                } else {
                    merged.push((k, co_val.clone()));
                }
            }
            (Some(ex_val), None) => merged.push((k, ex_val.clone())),
            (None, Some(co_val)) => merged.push((k, co_val.clone())),
            (None, None) => {}
        }
    }

    Some(merged)
}

fn format_frontmatter_yaml(entries: &[(String, JsonValue)]) -> String {
    if entries.is_empty() {
        return "---\n---\n\n".to_string();
    }
    let body = entries
        .iter()
        .map(|(k, v)| {
            crate::document::format_yaml_map_entry(
                k,
                &crate::document::json_to_gtmpl_value(v.clone()),
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    format!("---\n{body}\n---\n\n")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum StandardSection {
    Ingredients,
    Cookware,
    Instructions,
    Notes,
    Source,
    Metadata,
    Comments,
}

fn classify_h2(heading: &str) -> Option<StandardSection> {
    let low = heading.to_ascii_lowercase();
    if low.contains("ingredients") {
        Some(StandardSection::Ingredients)
    } else if low.contains("cookware") {
        Some(StandardSection::Cookware)
    } else if low.contains("instructions") || low.contains("steps") {
        Some(StandardSection::Instructions)
    } else if low.contains("source") {
        Some(StandardSection::Source)
    } else if low.contains("metadata") {
        Some(StandardSection::Metadata)
    } else if low.contains("comments") {
        Some(StandardSection::Comments)
    } else if let Some(rest) = heading.trim().strip_prefix("## ") {
        let (_, title) = strip_leading_emoji(rest.trim());
        (title.trim().eq_ignore_ascii_case("notes")).then_some(StandardSection::Notes)
    } else {
        None
    }
}

fn is_ref_def(line: &str) -> Option<String> {
    let trimmed = line.trim_end();
    if !trimmed.starts_with('[') || trimmed.starts_with("[^") {
        return None;
    }
    let close = trimmed.find("]:")?;
    let label = &trimmed[..=close];
    if label.len() <= 2 || label.contains('\n') {
        return None;
    }
    let after = &trimmed[close + 2..];
    if after.is_empty() || !after.starts_with(char::is_whitespace) {
        return None;
    }
    Some(label.to_string())
}

fn is_footnote_def(line: &str) -> Option<String> {
    if !line.starts_with("[^") {
        return None;
    }
    let close = line.find("]:")?;
    let label = &line[..=close];
    (label.len() > 3).then(|| label.to_string())
}

fn extract_footer_defs(lines: &[String]) -> (Vec<String>, Vec<(String, String)>) {
    let mut defs = Vec::new();
    let mut keep = Vec::new();
    let mut i = 0;
    let mut fence = FenceState::default();

    while i < lines.len() {
        let line = &lines[i];
        if fence.feed(line) || fence.is_in_fence() {
            keep.push(line.clone());
            i += 1;
            continue;
        }
        if let Some(label) = is_footnote_def(line) {
            let mut block = vec![line.clone()];
            i += 1;
            while i < lines.len() {
                let nxt = &lines[i];
                let is_continuation = nxt.starts_with("    ")
                    || nxt.starts_with('\t')
                    || (nxt.trim().is_empty()
                        && i + 1 < lines.len()
                        && (lines[i + 1].starts_with("    ") || lines[i + 1].starts_with('\t')));
                if is_continuation {
                    block.push(nxt.clone());
                    i += 1;
                } else {
                    break;
                }
            }
            defs.push((label, block.join("\n").trim_end().to_string()));
            continue;
        }
        if let Some(label) = is_ref_def(line) {
            defs.push((label, line.trim().to_string()));
            i += 1;
            continue;
        }
        keep.push(line.clone());
        i += 1;
    }

    while keep.last().is_some_and(|l| l.trim().is_empty()) {
        keep.pop();
    }
    (keep, defs)
}

fn split_h2_sections(lines: &[String]) -> (Vec<String>, Vec<(String, Vec<String>)>) {
    let mut preamble = Vec::new();
    let mut sections = Vec::new();
    let mut cur_heading: Option<String> = None;
    let mut cur_lines: Vec<String> = Vec::new();
    let mut fence = FenceState::default();

    for line in lines {
        let was_in_fence = fence.is_in_fence();
        let toggled = fence.feed(line);
        if !was_in_fence && !toggled && line.starts_with("## ") {
            if let Some(h) = cur_heading.take() {
                sections.push((h, std::mem::take(&mut cur_lines)));
            } else {
                preamble = std::mem::take(&mut cur_lines);
            }
            cur_heading = Some(line.trim().to_string());
        } else {
            cur_lines.push(line.clone());
        }
    }

    if let Some(h) = cur_heading {
        sections.push((h, cur_lines));
    } else {
        preamble = cur_lines;
    }

    (preamble, sections)
}

fn strip_leading_emoji(rest: &str) -> (Option<&str>, &str) {
    if let Some(after_colon) = rest.strip_prefix(':')
        && let Some(end_colon) = after_colon.find(':')
        && end_colon > 0
    {
        let token = &rest[..=end_colon + 1];
        let valid_shortcode = token[1..token.len() - 1]
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '+'));
        if valid_shortcode {
            let title = rest[end_colon + 2..].trim();
            return (Some(token), title);
        }
    }
    if let Some((tok, after)) = rest.split_once(char::is_whitespace) {
        let title = after.trim();
        let is_unicode_emoji =
            !tok.is_empty() && !tok.is_ascii() && tok.chars().all(|c| !c.is_alphabetic());
        if is_unicode_emoji && !title.is_empty() {
            return (Some(tok), title);
        }
    }
    (None, rest)
}

fn parse_h1(line: &str) -> Option<(Option<&str>, &str)> {
    let rest = line.trim().strip_prefix("# ")?.trim();
    Some(strip_leading_emoji(rest))
}

fn is_image_embed(line: &str) -> bool {
    let s = line.trim();
    if !s.starts_with("![") {
        return false;
    }
    let Some(alt_end) = s.find(']') else {
        return false;
    };
    let rest = &s[alt_end + 1..];
    rest.starts_with('(') || rest.starts_with('[')
}

fn extract_image_ref_key(line: &str) -> Option<String> {
    let s = line.trim();
    if !s.starts_with("![") {
        return None;
    }
    let alt_end = s.find(']')?;
    let rest = &s[alt_end + 1..];
    if let Some(after_open) = rest.strip_prefix('[') {
        let close = after_open.find(']')?;
        if close > 0 {
            return Some(format!("[{}]", &after_open[..close]));
        }
        let alt = &s[2..alt_end];
        if !alt.is_empty() {
            return Some(format!("[{alt}]"));
        }
    }
    None
}

fn body_references_key(lines: &[String], key: &str) -> bool {
    let key_lower = key.to_ascii_lowercase();
    if key_lower.len() <= 2 {
        return false;
    }
    let mut fence = FenceState::default();
    for line in lines {
        if fence.feed(line) || fence.is_in_fence() {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        let mut search_from = 0;
        while let Some(rel) = lower[search_from..].find(&key_lower) {
            let start = search_from + rel;
            let after = &lower[start + key_lower.len()..];
            if !after.starts_with('(') && !after.starts_with(':') {
                return true;
            }
            search_from = start + key_lower.len();
        }
    }
    false
}

fn non_preamble_image_body_references_key(lines: &[String], key: &str) -> bool {
    let key_lower = key.to_ascii_lowercase();
    if key_lower.len() <= 2 {
        return false;
    }
    let mut fence = FenceState::default();
    let mut in_preamble = true;
    for line in lines {
        if fence.feed(line) || fence.is_in_fence() {
            continue;
        }
        if in_preamble && line.starts_with("## ") {
            in_preamble = false;
        }
        if in_preamble && is_image_embed(line) {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        let mut search_from = 0;
        while let Some(rel) = lower[search_from..].find(&key_lower) {
            let start = search_from + rel;
            let after = &lower[start + key_lower.len()..];
            if !after.starts_with('(') && !after.starts_with(':') {
                return true;
            }
            search_from = start + key_lower.len();
        }
    }
    false
}

fn allocate_unique_ref_key(old_key: &str, used_keys: &HashSet<String>) -> String {
    if old_key.starts_with("[^") && old_key.ends_with(']') {
        let mut n = 1usize;
        loop {
            let cand = format!("[^{n}]");
            if !used_keys.contains(&cand.to_ascii_lowercase()) {
                return cand;
            }
            n += 1;
        }
    }
    let inner = old_key
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or("");
    if !inner.is_empty() && inner.chars().all(|c| c.is_ascii_digit()) {
        let mut n = 1usize;
        loop {
            let cand = format!("[{n}]");
            if !used_keys.contains(&cand.to_ascii_lowercase()) {
                return cand;
            }
            n += 1;
        }
    }
    let mut n = 2usize;
    loop {
        let cand = format!("[{inner}-{n}]");
        if !used_keys.contains(&cand.to_ascii_lowercase()) {
            return cand;
        }
        n += 1;
    }
}

fn rewrite_ref_occurrences(lines: &mut [String], old_key: &str, new_key: &str) {
    let key_lower = old_key.to_ascii_lowercase();
    let key_len = old_key.len();
    if key_len <= 2 {
        return;
    }
    let mut fence = FenceState::default();
    for line in lines.iter_mut() {
        if fence.feed(line) || fence.is_in_fence() {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if !lower.contains(&key_lower) {
            continue;
        }
        let mut out = String::with_capacity(line.len());
        let mut cursor = 0usize;
        while let Some(rel) = lower[cursor..].find(&key_lower) {
            let start = cursor + rel;
            let end = start + key_len;
            let after = &lower[end..];
            out.push_str(&line[cursor..start]);
            if !after.starts_with('(') && !after.starts_with(':') {
                out.push_str(new_key);
            } else {
                out.push_str(&line[start..end]);
            }
            cursor = end;
        }
        out.push_str(&line[cursor..]);
        *line = out;
    }
}

fn resolve_ref_collisions(
    ex_lines: &mut [String],
    ex_defs: &mut [(String, String)],
    co_defs: &[(String, String)],
    co_has_image: bool,
    ex_image_ref_keys: &HashSet<String>,
) {
    let co_def_map: HashMap<String, &str> = co_defs
        .iter()
        .map(|(k, b)| (k.to_ascii_lowercase(), b.trim()))
        .collect();
    let mut used_keys: HashSet<String> = co_defs
        .iter()
        .chain(ex_defs.iter())
        .map(|(k, _)| k.to_ascii_lowercase())
        .collect();

    for (ex_key, ex_block) in ex_defs.iter_mut() {
        let k_lower = ex_key.to_ascii_lowercase();
        let Some(co_block) = co_def_map.get(&k_lower) else {
            continue;
        };
        if ex_block.trim() == *co_block {
            continue;
        }
        if co_has_image
            && ex_image_ref_keys.contains(&k_lower)
            && !non_preamble_image_body_references_key(ex_lines, ex_key)
        {
            continue;
        }
        let new_key = allocate_unique_ref_key(ex_key, &used_keys);
        used_keys.insert(new_key.to_ascii_lowercase());
        rewrite_ref_occurrences(ex_lines, ex_key, &new_key);
        let old_prefix = format!("{ex_key}:");
        let new_prefix = format!("{new_key}:");
        if let Some(rest) = ex_block.strip_prefix(&old_prefix) {
            *ex_block = format!("{new_prefix}{rest}");
        }
        *ex_key = new_key;
    }
}

fn extract_urls(text: &str) -> Vec<String> {
    let mut urls = Vec::new();
    let mut idx = 0;
    while idx < text.len() {
        let slice = &text[idx..];
        let next_pos = slice
            .find("https://")
            .into_iter()
            .chain(slice.find("http://"))
            .min();
        let Some(pos) = next_pos else {
            break;
        };
        let start = idx + pos;
        let tail = &text[start..];
        let end_rel = tail
            .find(|c: char| c.is_whitespace() || matches!(c, ')' | '>' | '"' | '\''))
            .unwrap_or(tail.len());
        let url = tail[..end_rel].trim_end_matches('/').to_string();
        if !url.is_empty() {
            urls.push(url);
        }
        idx = start + end_rel.max(1);
    }
    urls
}

fn merge_source_lines(
    existing: &[String],
    compiled: &[String],
    existing_defs: &[(String, String)],
) -> Vec<String> {
    let existing_bullets: Vec<String> = existing
        .iter()
        .map(|l| l.trim().to_string())
        .filter(|l| l.starts_with("- "))
        .collect();
    let compiled_bullets: Vec<String> = compiled
        .iter()
        .map(|l| l.trim().to_string())
        .filter(|l| l.starts_with("- "))
        .collect();

    if existing_bullets.is_empty() {
        return compiled.to_vec();
    }

    let mut seen_urls: HashSet<String> = HashSet::new();
    let mut seen_texts: HashSet<String> = HashSet::new();
    for b in &existing_bullets {
        seen_texts.insert(b.to_ascii_lowercase());
        for url in extract_urls(b) {
            seen_urls.insert(url);
        }
        // Resolve reference-style links like `- [Title][1]` against existing footer defs
        for (ref_label, def_block) in existing_defs {
            if b.contains(ref_label.as_str()) {
                for url in extract_urls(def_block) {
                    seen_urls.insert(url);
                }
            }
        }
    }

    let mut merged = existing_bullets;
    for b in compiled_bullets {
        let urls = extract_urls(&b);
        if !urls.is_empty() && urls.iter().any(|u| seen_urls.contains(u)) {
            continue;
        }
        if seen_texts.contains(&b.to_ascii_lowercase()) {
            continue;
        }
        merged.push(b);
    }

    let mut out = Vec::with_capacity(merged.len() + 2);
    out.push(String::new());
    out.extend(merged);
    out.push(String::new());
    out
}

fn split_markdown_blocks(lines: &[String]) -> Vec<Vec<String>> {
    let mut blocks = Vec::new();
    let mut current: Vec<String> = Vec::new();
    let mut fence = FenceState::default();
    let mut i = 0;

    while i < lines.len() {
        let line = &lines[i];
        let was_in_fence = fence.is_in_fence();
        let toggled = fence.feed(line);
        if was_in_fence || toggled {
            current.push(line.clone());
            i += 1;
            continue;
        }
        if line.trim().is_empty() {
            let in_admonition = current
                .first()
                .is_some_and(|first| is_admonition_start(first));
            let next_indented = i + 1 < lines.len()
                && (lines[i + 1].starts_with("    ") || lines[i + 1].starts_with('\t'));
            if in_admonition && next_indented {
                current.push(line.clone());
            } else if !current.is_empty() {
                while current.last().is_some_and(|l| l.trim().is_empty()) {
                    current.pop();
                }
                if !current.is_empty() {
                    blocks.push(std::mem::take(&mut current));
                }
            }
            i += 1;
            continue;
        }
        current.push(line.clone());
        i += 1;
    }

    while current.last().is_some_and(|l| l.trim().is_empty()) {
        current.pop();
    }
    if !current.is_empty() {
        blocks.push(current);
    }
    blocks
}

fn merge_notes_lines(
    existing: &[String],
    compiled: &[String],
    known_ref_keys: &HashSet<String>,
) -> Vec<String> {
    let ex_blocks = split_markdown_blocks(existing);
    if ex_blocks.is_empty() {
        return compiled.to_vec();
    }
    let co_blocks = split_markdown_blocks(compiled);

    let mut seen: HashSet<String> = ex_blocks
        .iter()
        .map(|blk| normalize_note_for_dedup(&blk.join("\n"), known_ref_keys))
        .collect();
    let mut merged = ex_blocks;
    for blk in co_blocks {
        let key = normalize_note_for_dedup(&blk.join("\n"), known_ref_keys);
        if !key.is_empty() && seen.insert(key) {
            merged.push(blk);
        }
    }

    let mut out = vec![String::new()];
    for (idx, blk) in merged.into_iter().enumerate() {
        if idx > 0 {
            out.push(String::new());
        }
        out.extend(blk);
    }
    out.push(String::new());
    out
}

fn is_admonition_start(line: &str) -> bool {
    line.starts_with("!!! ") || line.starts_with("??? ") || line.starts_with("???+ ")
}

fn is_mermaid_start(line: &str) -> bool {
    if let Some((_, _, info)) = FenceState::parse_fence(line) {
        let lang = info.split_whitespace().next().unwrap_or("");
        return lang.eq_ignore_ascii_case("mermaid");
    }
    false
}

fn extract_manual_blocks(lines: &[String]) -> Vec<(String, String)> {
    let mut blocks = Vec::new();
    let mut current_heading = "__top__".to_string();
    let mut i = 0;
    let mut fence = FenceState::default();

    while i < lines.len() {
        let line = &lines[i];
        if fence.is_in_fence() {
            fence.feed(line);
            i += 1;
            continue;
        }
        if is_mermaid_start(line) && fence.feed(line) {
            let start = i;
            i += 1;
            while i < lines.len() {
                let closed = fence.feed(&lines[i]);
                i += 1;
                if closed {
                    break;
                }
            }
            let block = lines[start..i].join("\n").trim_end().to_string();
            blocks.push((current_heading.clone(), block));
            continue;
        }
        if fence.feed(line) {
            i += 1;
            continue;
        }
        if line.starts_with("## ") || line.starts_with("### ") {
            current_heading = line.trim().to_string();
            i += 1;
            continue;
        }

        if is_admonition_start(line) {
            let start = i;
            i += 1;
            while i < lines.len() {
                let nxt = &lines[i];
                let is_continuation = nxt.starts_with("    ")
                    || nxt.starts_with('\t')
                    || (nxt.trim().is_empty()
                        && i + 1 < lines.len()
                        && (lines[i + 1].starts_with("    ") || lines[i + 1].starts_with('\t')));
                if is_continuation {
                    i += 1;
                } else {
                    break;
                }
            }
            let block = lines[start..i].join("\n").trim_end().to_string();
            blocks.push((current_heading.clone(), block));
            continue;
        }

        i += 1;
    }

    blocks
}

fn collapse_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn find_link_text_close(s: &str, start: usize) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut j = start;
    while j < bytes.len() {
        match bytes[j] {
            b'\\' => {
                if let Some(ch) = s[j + 1..].chars().next() {
                    j += 1 + ch.len_utf8();
                } else {
                    j += 1;
                }
            }
            b'[' => return None,
            b']' => return Some(j),
            _ => j += 1,
        }
    }
    None
}

/// Replace inline (`[text](url)`), full/collapsed reference (`[text][id]` / `[text][]`),
/// and known shortcut reference (`[text]`) Markdown links with their display text so
/// equivalent notes deduplicate consistently. Optionally records referenced keys.
fn strip_markdown_links_and_refs(
    s: &str,
    known_ref_keys: &HashSet<String>,
    mut ref_keys_out: Option<&mut HashSet<String>>,
) -> String {
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'['
            && (i == 0 || bytes[i - 1] != b'!')
            && let Some(close) = find_link_text_close(s, i + 1)
        {
            let text = &s[i + 1..close];
            let after = close + 1;
            if after < bytes.len() && bytes[after] == b'(' {
                let mut depth = 1usize;
                let mut j = after + 1;
                while j < bytes.len() && depth > 0 {
                    match bytes[j] {
                        b'\\' if j + 1 < bytes.len() => {
                            j += 1;
                            if let Some(ch) = s[j..].chars().next() {
                                j += ch.len_utf8();
                            }
                            continue;
                        }
                        b'(' => depth += 1,
                        b')' => depth -= 1,
                        _ => {}
                    }
                    j += 1;
                }
                if depth == 0 {
                    out.push_str(text);
                    i = j;
                    continue;
                }
            } else if after < bytes.len()
                && bytes[after] == b'['
                && let Some(ref_close_rel) = s[after + 1..].find(']')
            {
                let ref_id = &s[after + 1..after + 1 + ref_close_rel];
                if !ref_id.contains('\n') && !ref_id.contains('[') {
                    let ref_key = if ref_id.is_empty() {
                        format!("[{}]", text.to_ascii_lowercase())
                    } else {
                        format!("[{}]", ref_id.to_ascii_lowercase())
                    };
                    if let Some(out_refs) = ref_keys_out.as_deref_mut()
                        && !ref_key.starts_with("[^")
                    {
                        out_refs.insert(ref_key);
                    }
                    out.push_str(text);
                    i = after + 1 + ref_close_rel + 1;
                    continue;
                }
            } else {
                let shortcut_key = format!("[{}]", text.to_ascii_lowercase());
                if !shortcut_key.starts_with("[^") && known_ref_keys.contains(&shortcut_key) {
                    if let Some(out_refs) = ref_keys_out.as_deref_mut() {
                        out_refs.insert(shortcut_key);
                    }
                    out.push_str(text);
                    i = after;
                    continue;
                }
            }
        }
        let ch = s[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }

    out
}

fn strip_markdown_links(s: &str, known_ref_keys: &HashSet<String>) -> String {
    strip_markdown_links_and_refs(s, known_ref_keys, None)
}

fn normalize_note_for_dedup(s: &str, known_ref_keys: &HashSet<String>) -> String {
    collapse_ws(&strip_markdown_links(s, known_ref_keys))
}

fn preserve_manual_blocks(
    lines: Vec<String>,
    blocks: Vec<(String, String)>,
    known_ref_keys: &HashSet<String>,
    dropped_ref_keys: &mut HashSet<String>,
) -> Vec<String> {
    if blocks.is_empty() {
        return lines;
    }

    let joined = lines.join("\n");
    let current_norm = collapse_ws(&joined);
    let current_note_norm = normalize_note_for_dedup(&joined, known_ref_keys);
    let pending: Vec<(String, String)> = blocks
        .into_iter()
        .filter(|(_, block)| {
            let is_admonition = block.lines().next().is_some_and(is_admonition_start);
            if is_admonition {
                let mut blk_refs = HashSet::new();
                let norm = collapse_ws(&strip_markdown_links_and_refs(
                    block,
                    known_ref_keys,
                    Some(&mut blk_refs),
                ));
                if current_note_norm.contains(&norm) {
                    dropped_ref_keys.extend(blk_refs);
                    false
                } else {
                    true
                }
            } else {
                !current_norm.contains(&collapse_ws(block))
            }
        })
        .collect();
    if pending.is_empty() {
        return lines;
    }

    let existing_headings: HashSet<String> = {
        let mut set = HashSet::new();
        let mut fence = FenceState::default();
        for l in &lines {
            if fence.feed(l) || fence.is_in_fence() {
                continue;
            }
            if l.starts_with("## ") || l.starts_with("### ") {
                set.insert(l.trim().to_string());
            }
        }
        set
    };

    let mut by_anchor: HashMap<String, Vec<String>> = HashMap::new();
    let mut fallback_before_source: Vec<String> = Vec::new();

    for (anchor, block) in pending {
        if existing_headings.contains(&anchor) && !anchor.to_ascii_lowercase().contains("source") {
            by_anchor.entry(anchor).or_default().push(block);
        } else {
            fallback_before_source.push(block);
        }
    }

    let mut out = Vec::new();
    let mut i = 0;
    let mut inserted_fallback = false;
    let mut fence = FenceState::default();

    while i < lines.len() {
        let line = &lines[i];
        if fence.feed(line) || fence.is_in_fence() {
            out.push(line.clone());
            i += 1;
            continue;
        }
        let trimmed = line.trim();

        if trimmed.starts_with("## ")
            && classify_h2(trimmed) == Some(StandardSection::Source)
            && !inserted_fallback
        {
            for blk in &fallback_before_source {
                if out.last().is_some_and(|l: &String| !l.trim().is_empty()) {
                    out.push(String::new());
                }
                out.extend(blk.lines().map(str::to_string));
                out.push(String::new());
            }
            inserted_fallback = true;
        }

        out.push(line.clone());
        if let Some(anchor_blocks) = by_anchor.get(trimmed) {
            i += 1;
            while i < lines.len() {
                let nxt = &lines[i];
                let was_in_fence = fence.is_in_fence();
                let toggled = fence.feed(nxt);
                if !was_in_fence && !toggled && (nxt.starts_with("## ") || nxt.starts_with("### "))
                {
                    break;
                }
                out.push(nxt.clone());
                i += 1;
            }
            for blk in anchor_blocks {
                if out.last().is_some_and(|l: &String| !l.trim().is_empty()) {
                    out.push(String::new());
                }
                out.extend(blk.lines().map(str::to_string));
                out.push(String::new());
            }
            continue;
        }

        i += 1;
    }

    if !fallback_before_source.is_empty() && !inserted_fallback {
        for blk in &fallback_before_source {
            if out.last().is_some_and(|l: &String| !l.trim().is_empty()) {
                out.push(String::new());
            }
            out.extend(blk.lines().map(str::to_string));
            out.push(String::new());
        }
    }

    out
}

fn has_content_tabs(lines: &[String]) -> bool {
    lines.iter().any(|l| l.trim_start().starts_with("=== \""))
}

fn extract_manual_preamble_blocks(
    ex_preamble: &[String],
    co_preamble_has_table: bool,
    new_preamble: &[String],
    co_lines: &[String],
    known_ref_keys: &HashSet<String>,
    dropped_ref_keys: &mut HashSet<String>,
) -> Vec<Vec<String>> {
    let existing_norm = collapse_ws(&new_preamble.join("\n"));
    let compiled_note_norm = normalize_note_for_dedup(&co_lines.join("\n"), known_ref_keys);
    let mut blocks = Vec::new();
    let mut current: Vec<String> = Vec::new();
    let mut fence = FenceState::default();

    let flush = |cur: &mut Vec<String>, out: &mut Vec<Vec<String>>| {
        if !cur.is_empty() {
            let norm = collapse_ws(&cur.join("\n"));
            if !norm.is_empty() && !existing_norm.contains(&norm) {
                out.push(std::mem::take(cur));
            } else {
                cur.clear();
            }
        }
    };

    let mut i = 0;
    while i < ex_preamble.len() {
        let line = &ex_preamble[i];
        if fence.feed(line) || fence.is_in_fence() {
            current.push(line.clone());
            i += 1;
            continue;
        }
        if is_admonition_start(line) {
            flush(&mut current, &mut blocks);
            let start = i;
            i += 1;
            while i < ex_preamble.len() {
                let nxt = &ex_preamble[i];
                let is_continuation = nxt.starts_with("    ")
                    || nxt.starts_with('\t')
                    || (nxt.trim().is_empty()
                        && i + 1 < ex_preamble.len()
                        && (ex_preamble[i + 1].starts_with("    ")
                            || ex_preamble[i + 1].starts_with('\t')));
                if is_continuation {
                    i += 1;
                } else {
                    break;
                }
            }
            let mut blk: Vec<String> = ex_preamble[start..i].to_vec();
            while blk.last().is_some_and(|l| l.trim().is_empty()) {
                blk.pop();
            }
            let mut blk_refs = HashSet::new();
            let norm = collapse_ws(&strip_markdown_links_and_refs(
                &blk.join("\n"),
                known_ref_keys,
                Some(&mut blk_refs),
            ));
            if !norm.is_empty() && !compiled_note_norm.contains(&norm) {
                blocks.push(blk);
            } else {
                dropped_ref_keys.extend(blk_refs);
            }
            continue;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            flush(&mut current, &mut blocks);
            i += 1;
            continue;
        }
        if parse_h1(line).is_some()
            || is_image_embed(line)
            || (co_preamble_has_table && trimmed.starts_with('|'))
        {
            flush(&mut current, &mut blocks);
            i += 1;
            continue;
        }
        current.push(line.clone());
        i += 1;
    }
    flush(&mut current, &mut blocks);
    blocks
}

fn merge_structured(existing: &str, compiled: &str) -> String {
    let (ex_fm, ex_body) = split_frontmatter(existing);
    let (co_fm, co_body) = split_frontmatter(compiled);
    let merged_fm = merge_frontmatter(ex_fm, co_fm);

    let ex_raw_lines: Vec<String> = ex_body.lines().map(str::to_string).collect();
    let co_raw_lines: Vec<String> = co_body.lines().map(str::to_string).collect();

    let (mut ex_lines, mut ex_defs) = extract_footer_defs(&ex_raw_lines);
    let (co_lines, co_defs) = extract_footer_defs(&co_raw_lines);

    // Pre-scan preambles for image refs so reference-link collisions are resolved before splitting/merging
    let (pre_ex_preamble, _) = split_h2_sections(&ex_lines);
    let (co_preamble, co_sections) = split_h2_sections(&co_lines);
    let mut ex_image_ref_keys: HashSet<String> = HashSet::new();
    for l in &pre_ex_preamble {
        if is_image_embed(l)
            && let Some(ref_key) = extract_image_ref_key(l)
        {
            ex_image_ref_keys.insert(ref_key.to_ascii_lowercase());
        }
    }
    let co_has_image = co_preamble.iter().any(|l| is_image_embed(l));
    resolve_ref_collisions(
        &mut ex_lines,
        &mut ex_defs,
        &co_defs,
        co_has_image,
        &ex_image_ref_keys,
    );

    let known_ref_keys: HashSet<String> = ex_defs
        .iter()
        .chain(co_defs.iter())
        .filter(|(k, _)| !k.starts_with("[^"))
        .map(|(k, _)| k.to_ascii_lowercase())
        .collect();
    let mut dropped_admonition_ref_keys: HashSet<String> = HashSet::new();

    let (ex_preamble, ex_sections) = split_h2_sections(&ex_lines);

    // 1. Preserve H1 emoji, image embed, and manual preamble prose from existing preamble
    let mut ex_h1_emoji: Option<String> = None;
    let mut ex_image_line: Option<String> = None;
    for l in &ex_preamble {
        if let Some((Some(emoji), _)) = parse_h1(l) {
            ex_h1_emoji = Some(emoji.to_string());
        } else if is_image_embed(l) {
            ex_image_line = Some(l.trim().to_string());
        }
    }

    let mut new_preamble = Vec::new();
    for l in &co_preamble {
        if let Some((co_emoji, title)) = parse_h1(l) {
            if co_emoji.is_none()
                && let Some(ref emoji) = ex_h1_emoji
            {
                new_preamble.push(format!("# {emoji} {title}"));
            } else {
                new_preamble.push(l.clone());
            }
            if !co_has_image && let Some(ref img) = ex_image_line {
                new_preamble.push(String::new());
                new_preamble.push(img.clone());
            }
            continue;
        }
        new_preamble.push(l.clone());
    }

    let co_preamble_has_table = co_preamble.iter().any(|l| l.trim().starts_with('|'));
    let manual_preamble_blocks = extract_manual_preamble_blocks(
        &ex_preamble,
        co_preamble_has_table,
        &new_preamble,
        &co_lines,
        &known_ref_keys,
        &mut dropped_admonition_ref_keys,
    );
    if !manual_preamble_blocks.is_empty() {
        let mut insert_at = new_preamble.len();
        if let Some(tbl_idx) = new_preamble.iter().position(|l| l.trim().starts_with('|')) {
            insert_at = tbl_idx;
        }
        let mut inserted = Vec::new();
        for blk in manual_preamble_blocks {
            if !inserted.is_empty() {
                inserted.push(String::new());
            }
            inserted.extend(blk);
        }
        inserted.push(String::new());
        if insert_at > 0 && !new_preamble[insert_at - 1].trim().is_empty() {
            inserted.insert(0, String::new());
        }
        new_preamble.splice(insert_at..insert_at, inserted);
    }

    // 2. Partition existing sections into Notes, Source, manual tabs, and custom sections
    let co_headings_lower: HashSet<String> = co_sections
        .iter()
        .map(|(h, _)| h.to_ascii_lowercase())
        .collect();
    let mut ex_notes: Option<(String, Vec<String>)> = None;
    let mut ex_notes_after_source = false;
    let mut ex_source: Option<(String, Vec<String>)> = None;
    let mut ex_tab_sections: HashMap<StandardSection, (String, Vec<String>)> = HashMap::new();
    let mut custom_before_source: Vec<(String, Vec<String>)> = Vec::new();
    let mut custom_after_source: Vec<(String, Vec<String>)> = Vec::new();
    let mut seen_source = false;

    for (heading, sec_lines) in &ex_sections {
        match classify_h2(heading) {
            Some(StandardSection::Notes) => {
                if let Some((_, ref mut prev)) = ex_notes {
                    *prev = merge_notes_lines(prev, sec_lines, &known_ref_keys);
                } else {
                    ex_notes_after_source = seen_source;
                    ex_notes = Some((heading.clone(), sec_lines.clone()));
                }
            }
            Some(StandardSection::Source) => {
                seen_source = true;
                ex_source = Some((heading.clone(), sec_lines.clone()));
            }
            Some(kind @ (StandardSection::Ingredients | StandardSection::Instructions)) => {
                if has_content_tabs(sec_lines) {
                    ex_tab_sections.insert(kind, (heading.clone(), sec_lines.clone()));
                }
            }
            Some(_) => {}
            None => {
                if !co_headings_lower.contains(&heading.to_ascii_lowercase()) {
                    if seen_source {
                        custom_after_source.push((heading.clone(), sec_lines.clone()));
                    } else {
                        custom_before_source.push((heading.clone(), sec_lines.clone()));
                    }
                }
            }
        }
    }

    // 3. Rebuild sections from compiled, preserving manual tabs, notes, source links, and custom sections
    let mut merged_sections: Vec<(String, Vec<String>)> = Vec::new();
    let has_compiled_notes = co_sections
        .iter()
        .any(|(h, _)| classify_h2(h) == Some(StandardSection::Notes));
    let has_compiled_source = co_sections
        .iter()
        .any(|(h, _)| classify_h2(h) == Some(StandardSection::Source));

    for (heading, sec_lines) in co_sections {
        let kind = classify_h2(&heading);
        if let Some(k @ (StandardSection::Ingredients | StandardSection::Instructions)) = kind
            && let Some(existing_tabbed) = ex_tab_sections.get(&k)
            && !has_content_tabs(&sec_lines)
        {
            log::info!(
                "Preserved manual content tabs in '{}' (pass --force to overwrite)",
                heading
            );
            merged_sections.push(existing_tabbed.clone());
            continue;
        }

        if kind == Some(StandardSection::Notes) {
            if let Some((_, ref ex_note_lines)) = ex_notes {
                merged_sections.push((
                    heading,
                    merge_notes_lines(ex_note_lines, &sec_lines, &known_ref_keys),
                ));
            } else {
                merged_sections.push((heading, sec_lines));
            }
            continue;
        }

        if kind == Some(StandardSection::Source) {
            merged_sections.append(&mut custom_before_source);
            if !has_compiled_notes
                && !ex_notes_after_source
                && let Some((ex_h, ex_n)) = ex_notes.take()
                && !split_markdown_blocks(&ex_n).is_empty()
            {
                merged_sections.push((ex_h, ex_n));
            }
            if let Some((_, ref ex_src_lines)) = ex_source {
                merged_sections.push((
                    heading,
                    merge_source_lines(ex_src_lines, &sec_lines, &ex_defs),
                ));
            } else {
                merged_sections.push((heading, sec_lines));
            }
            merged_sections.append(&mut custom_after_source);
            if !has_compiled_notes
                && ex_notes_after_source
                && let Some((ex_h, ex_n)) = ex_notes.take()
                && !split_markdown_blocks(&ex_n).is_empty()
            {
                merged_sections.push((ex_h, ex_n));
            }
            continue;
        }

        merged_sections.push((heading, sec_lines));
    }

    if !has_compiled_source {
        merged_sections.extend(custom_before_source);
        if !has_compiled_notes
            && !ex_notes_after_source
            && let Some((ex_h, ex_n)) = ex_notes.take()
            && !split_markdown_blocks(&ex_n).is_empty()
        {
            merged_sections.push((ex_h, ex_n));
        }
        if let Some((ex_h, ex_src_lines)) = ex_source {
            merged_sections.push((ex_h, ex_src_lines));
        }
        merged_sections.extend(custom_after_source);
        if !has_compiled_notes
            && ex_notes_after_source
            && let Some((ex_h, ex_n)) = ex_notes.take()
            && !split_markdown_blocks(&ex_n).is_empty()
        {
            merged_sections.push((ex_h, ex_n));
        }
    }

    let mut body_lines = new_preamble;
    for (heading, sec_lines) in merged_sections {
        if body_lines.last().is_some_and(|l| !l.trim().is_empty()) {
            body_lines.push(String::new());
        }
        body_lines.push(heading);
        body_lines.extend(sec_lines);
    }

    // 4. Preserve manual admonitions and Mermaid diagrams from existing body
    let manual_blocks = extract_manual_blocks(&ex_lines);
    body_lines = preserve_manual_blocks(
        body_lines,
        manual_blocks,
        &known_ref_keys,
        &mut dropped_admonition_ref_keys,
    );

    // 5. Merge footer reference / footnote definitions without duplicates or orphaned refs
    let mut merged_defs = co_defs;
    let mut seen_def_keys: HashSet<String> = merged_defs
        .iter()
        .map(|(k, _)| k.to_ascii_lowercase())
        .collect();
    for (k, block) in ex_defs {
        let k_lower = k.to_ascii_lowercase();
        if seen_def_keys.contains(&k_lower) {
            continue;
        }
        if ((co_has_image && ex_image_ref_keys.contains(&k_lower))
            || dropped_admonition_ref_keys.contains(&k_lower))
            && !body_references_key(&body_lines, &k)
        {
            continue;
        }
        seen_def_keys.insert(k_lower);
        merged_defs.push((k, block));
    }

    // Assemble final document and normalize consecutive blank lines cleanly
    let mut out = String::new();
    if let Some(ref fm) = merged_fm {
        out.push_str(&format_frontmatter_yaml(fm));
    }
    out.push_str(&body_lines.join("\n"));
    if !merged_defs.is_empty() {
        if !out.ends_with("\n\n") {
            if !out.ends_with('\n') {
                out.push('\n');
            }
            out.push('\n');
        }
        for (idx, (_, block)) in merged_defs.iter().enumerate() {
            if idx > 0 {
                out.push('\n');
            }
            out.push_str(block);
        }
    }

    let formatted = crate::document::normalize_markdown_spacing(&out);
    let trimmed = formatted.trim_end_matches('\n');
    format!("{trimmed}\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_merge_marker_region_preserves_surrounding_and_is_idempotent() {
        let existing = "\
---
comments: true
custom_note: keep me
---
# Custom Header

Intro paragraph written manually.

<!-- cook-docs:begin -->
OLD GENERATED CONTENT
<!-- cook-docs:end -->

## Personal Notes

Do not touch this section!
";
        let compiled = "## :salt: Ingredients\n\n- 2 cups flour\n";

        let merged1 = merge_markdown(existing, compiled);
        assert!(merged1.contains("custom_note: keep me"));
        assert!(merged1.contains("Intro paragraph written manually."));
        assert!(merged1.contains("- 2 cups flour"));
        assert!(!merged1.contains("OLD GENERATED CONTENT"));
        assert!(merged1.contains("## Personal Notes\n\nDo not touch this section!"));

        // Idempotent on second merge
        let merged2 = merge_markdown(&merged1, compiled);
        assert_eq!(merged1, merged2);

        // Compiled containing markers itself does not duplicate markers
        let compiled_with_markers =
            format!("preamble\n{BEGIN_MARKER}\n- 3 cups flour\n{END_MARKER}\ntrailer\n");
        let merged3 = merge_markdown(&merged1, &compiled_with_markers);
        assert_eq!(merged3.matches(BEGIN_MARKER).count(), 1);
        assert_eq!(merged3.matches(END_MARKER).count(), 1);
        assert!(merged3.contains("- 3 cups flour"));
    }

    #[test]
    fn test_merge_structured_preserves_frontmatter_sections_admonitions_mermaid_tabs_and_defs() {
        let existing = "\
---
comments: true
hero: assets/images/custom-bread.webp
rating: 5
tags:
  - bread
  - favorite
---

# :bread: Sourdough Loaf

![Sourdough Loaf](../assets/images/custom-bread.webp){ loading=lazy }

| :fork_and_knife_with_plate: Serves | :timer_clock: Total Time |
|:----------------------------------:|:-----------------------: |
| 8 | 4 hours |

## :salt: Ingredients

=== \"1x Batch\"

    - 500 g flour

=== \"1/2 Batch\"

    - 250 g flour

## :cooking: Cookware

- 1 old bowl

## :pencil: Instructions

### Step 1

Old step text.

!!! tip \"Pro Tip\"
    Use cold water in summer.

## :calendar: Schedule

```mermaid
flowchart LR
  Mix --> Bulk --> Bake
```

## :link: Source

- [Artisan Bread Guide][1]

## :memo: Tasting Notes

Great crust with steam[^1].

[1]: https://example.com/sourdough
[^1]: Tested at 450F.
";

        let compiled = "\
---
comments: true
tags:
  - bread
  - sourdough
---

# Sourdough Loaf

| :fork_and_knife_with_plate: Serves | :timer_clock: Total Time |
|:----------------------------------:|:-----------------------: |
| 8 | 4 hours |

## :salt: Ingredients

- 500 g bread flour

## :cooking: Cookware

- 1 dutch oven

## :pencil: Instructions

### Step 1

Mix bread flour and water thoroughly.

## :link: Source

- <https://example.com/sourdough>
- <https://example.com/extra-ref>
";

        let merged = merge_markdown(existing, compiled);

        // Frontmatter: unioned tags, preserved manual hero & rating
        assert!(
            merged.contains("hero: assets/images/custom-bread.webp"),
            "merged:\n{merged}"
        );
        assert!(merged.contains("rating: 5"), "merged:\n{merged}");
        assert!(merged.contains("- bread"), "merged:\n{merged}");
        assert!(merged.contains("- favorite"), "merged:\n{merged}");
        assert!(merged.contains("- sourdough"), "merged:\n{merged}");

        // H1 emoji & image embed preserved
        assert!(
            merged.contains("# :bread: Sourdough Loaf"),
            "merged:\n{merged}"
        );
        assert!(
            merged
                .contains("![Sourdough Loaf](../assets/images/custom-bread.webp){ loading=lazy }"),
            "merged:\n{merged}"
        );

        // Manual tabs preserved in Ingredients
        assert!(merged.contains("=== \"1/2 Batch\""), "merged:\n{merged}");

        // Standard non-tabbed sections updated from compiled
        assert!(merged.contains("- 1 dutch oven"), "merged:\n{merged}");
        assert!(!merged.contains("- 1 old bowl"), "merged:\n{merged}");
        assert!(
            merged.contains("Mix bread flour and water thoroughly."),
            "merged:\n{merged}"
        );

        // Admonition preserved under ### Step 1
        assert!(
            merged.contains("!!! tip \"Pro Tip\"\n    Use cold water in summer."),
            "merged:\n{merged}"
        );

        // Custom sections & Mermaid diagram preserved in relative order around Source
        assert!(
            merged.contains("## :calendar: Schedule"),
            "merged:\n{merged}"
        );
        assert!(
            merged.contains("```mermaid\nflowchart LR\n  Mix --> Bulk --> Bake\n```"),
            "merged:\n{merged}"
        );
        assert!(
            merged.contains("## :memo: Tasting Notes"),
            "merged:\n{merged}"
        );
        let sched_pos = merged.find("## :calendar: Schedule").unwrap();
        let src_pos = merged.find("## :link: Source").unwrap();
        let notes_pos = merged.find("## :memo: Tasting Notes").unwrap();
        assert!(sched_pos < src_pos && src_pos < notes_pos);

        // Source merged without duplicating existing URL, appending new URL
        assert!(
            merged.contains("- [Artisan Bread Guide][1]"),
            "merged:\n{merged}"
        );
        assert!(
            merged.contains("- <https://example.com/extra-ref>"),
            "merged:\n{merged}"
        );
        assert_eq!(merged.matches("https://example.com/sourdough").count(), 1);

        // Reference link & footnote preserved
        assert!(
            merged.contains("[1]: https://example.com/sourdough"),
            "merged:\n{merged}"
        );
        assert!(
            merged.contains("[^1]: Tested at 450F."),
            "merged:\n{merged}"
        );

        // Strictly idempotent on repeated merge
        let merged_again = merge_markdown(&merged, compiled);
        assert_eq!(merged, merged_again);
    }

    #[test]
    fn test_merge_without_frontmatter_does_not_inject_frontmatter() {
        let existing = "\
# Soup

## :salt: Ingredients

- 1 cup water

## Notes

Serve hot.
";
        let compiled = "\
# Soup

## :salt: Ingredients

- 2 cups water
";
        let merged = merge_markdown(existing, compiled);
        assert!(!merged.starts_with("---"));
        assert!(merged.contains("- 2 cups water"));
        assert!(merged.contains("## Notes\n\nServe hot."));
        assert_eq!(merged, merge_markdown(&merged, compiled));
    }

    #[test]
    fn test_merge_drops_orphaned_image_ref_def_and_preserves_referenced() {
        // 1. Existing [1] ref image + compiled inline image -> drops orphaned [1]: def
        let existing_ref = "\
# :bread: Bagels

![Bagels][1]{ loading=lazy }

## :salt: Ingredients

- 500 g flour

## :link: Source

- [King Arthur][2]

[1]: <../assets/images/bagels.webp>
[2]: https://example.com/bagels
[^1]: Boiled in barley malt water.
";
        let compiled_inline = "\
# :bread: Bagels

![Bagels](../assets/images/bagels.webp){ loading=lazy }

## :salt: Ingredients

- 500 g bread flour

## :link: Source

- <https://example.com/bagels>
";
        let merged_inline = merge_markdown(existing_ref, compiled_inline);
        assert!(
            merged_inline.contains("![Bagels](../assets/images/bagels.webp){ loading=lazy }"),
            "merged:\n{merged_inline}"
        );
        assert!(
            !merged_inline.contains("[1]: <../assets/images/bagels.webp>"),
            "orphan [1]: should be dropped:\n{merged_inline}"
        );
        assert!(
            merged_inline.contains("[2]: https://example.com/bagels"),
            "unrelated ref [2]: should be preserved:\n{merged_inline}"
        );
        assert!(
            merged_inline.contains("[^1]: Boiled in barley malt water."),
            "footnote should be preserved:\n{merged_inline}"
        );
        assert_eq!(
            merged_inline,
            merge_markdown(&merged_inline, compiled_inline)
        );

        // 2. Existing [1] ref image + compiled [1] ref image -> updates [1]: cleanly
        let existing_old_ref = "\
# Bagels

![Bagels][1]{ loading=lazy }

## :salt: Ingredients

- 500 g flour

[1]: <../assets/images/old-bagels.webp>
";
        let compiled_new_ref = "\
# Bagels

![Bagels][1]{ loading=lazy }

## :salt: Ingredients

- 500 g bread flour

[1]: <../assets/images/new-bagels.webp>
";
        let merged_ref = merge_markdown(existing_old_ref, compiled_new_ref);
        assert!(
            merged_ref.contains("[1]: <../assets/images/new-bagels.webp>"),
            "merged:\n{merged_ref}"
        );
        assert!(
            !merged_ref.contains("old-bagels.webp"),
            "old ref should be replaced:\n{merged_ref}"
        );
        assert_eq!(merged_ref.matches("[1]:").count(), 1);

        // 3. Existing [1] ref image + [1] also referenced in body text -> preserves [1]:
        let existing_shared_ref = "\
# Bagels

![Bagels][1]{ loading=lazy }

## :salt: Ingredients

- 500 g flour

## :memo: Notes

Compare against [the original photo][1] for crust color.

[1]: <../assets/images/bagels.webp>
";
        let merged_shared = merge_markdown(existing_shared_ref, compiled_inline);
        assert!(
            merged_shared.contains("[1]: <../assets/images/bagels.webp>"),
            "referenced [1]: in body must be preserved:\n{merged_shared}"
        );

        // 4. Existing [1] ref image + compiled without image -> preserves both embed and [1]:
        let compiled_no_img = "\
# Bagels

## :salt: Ingredients

- 500 g bread flour
";
        let merged_no_img = merge_markdown(existing_old_ref, compiled_no_img);
        assert!(
            merged_no_img.contains("![Bagels][1]{ loading=lazy }"),
            "merged:\n{merged_no_img}"
        );
        assert!(
            merged_no_img.contains("[1]: <../assets/images/old-bagels.webp>"),
            "merged:\n{merged_no_img}"
        );
    }

    #[test]
    fn test_merge_preserves_refs_preamble_frontmatter_order_and_unicode_emoji() {
        let existing = "\
---
rating: 5
comments: false
tags:
  - Bread
  - favorite
---

# 🥧 Pie

A comforting homemade pie passed down in our family.

## :salt: Ingredients

- 2 cups flour

## :link: Source

- [Grandma's Pie][1]

[1]: <https://example.com/pie>
";

        let compiled = "\
---
comments: true
tags:
  - bread
  - dessert
---

# Pie

![Pie][1]{ loading=lazy }

| :fork_and_knife_with_plate: Serves | :timer_clock: Total Time |
|:----------------------------------:|:-----------------------: |
| 8 | 1 hour |

## :salt: Ingredients

- 2 cups all-purpose flour

## :link: Source

- <https://example.com/new-source>

[1]: <./assets/images/pie.webp>
";

        let merged = merge_markdown(existing, compiled);

        // Frontmatter: order preserved (rating -> comments -> tags), manual comments: false kept,
        // tags deduplicated case-insensitively keeping existing casing
        let rating_pos = merged.find("rating: 5").unwrap();
        let comments_pos = merged.find("comments: false").unwrap();
        let tags_pos = merged.find("tags:").unwrap();
        assert!(
            rating_pos < comments_pos && comments_pos < tags_pos,
            "frontmatter order lost:\n{merged}"
        );
        assert!(
            !merged.contains("comments: true"),
            "manual comments: false was clobbered:\n{merged}"
        );
        assert_eq!(merged.matches("  - Bread").count(), 1);
        assert!(
            !merged.contains("  - bread"),
            "case-insensitive tag dedupe failed:\n{merged}"
        );
        assert!(merged.contains("  - favorite"));
        assert!(merged.contains("  - dessert"));

        // Unicode H1 emoji & intro prose preserved
        assert!(merged.contains("# 🥧 Pie"), "merged:\n{merged}");
        assert!(
            merged.contains("A comforting homemade pie passed down in our family."),
            "preamble prose deleted:\n{merged}"
        );

        // Reference collision resolved: compiled hero keeps [1], Grandma's Pie renumbered to [2]
        assert!(
            merged.contains("![Pie][1]{ loading=lazy }"),
            "merged:\n{merged}"
        );
        assert!(
            merged.contains("[1]: <./assets/images/pie.webp>"),
            "merged:\n{merged}"
        );
        assert!(
            merged.contains("- [Grandma's Pie][2]"),
            "source link not renumbered:\n{merged}"
        );
        assert!(
            merged.contains("[2]: <https://example.com/pie>"),
            "source def not renumbered:\n{merged}"
        );

        // Idempotent on second merge
        let merged_again = merge_markdown(&merged, compiled);
        assert_eq!(merged, merged_again);
    }

    #[test]
    fn test_merge_marker_region_strips_compiled_frontmatter() {
        let existing = "\
---
comments: false
---
# Custom Header

<!-- cook-docs:begin -->
OLD
<!-- cook-docs:end -->
";
        let compiled = "\
---
comments: true
tags:
  - pie
---
# Pie

## :salt: Ingredients

- 1 apple
";
        let merged = merge_markdown(existing, compiled);
        assert!(
            merged.contains("comments: false"),
            "existing frontmatter lost:\n{merged}"
        );
        assert!(
            !merged.contains("comments: true"),
            "compiled frontmatter leaked into marker region:\n{merged}"
        );
        assert_eq!(
            merged.matches("---").count(),
            2,
            "unexpected frontmatter delimiters mid-document:\n{merged}"
        );
        assert!(merged.contains("- 1 apple"));
    }

    #[test]
    fn test_merge_respects_code_fences_in_manual_blocks_and_sections() {
        let existing = "\
# Soup

## :salt: Ingredients

- 1 cup water

## :memo: Notes

```markdown
## Fake Heading

!!! note
    inside code fence


keep blanks
```

~~~text
!!! tip
    inside tilde fence
~~~
";
        let compiled = "\
# Soup

## :salt: Ingredients

- 2 cups water
";
        let merged = merge_markdown(existing, compiled);
        assert!(
            merged.contains(
                "```markdown\n## Fake Heading\n\n!!! note\n    inside code fence\n\n\nkeep blanks\n```"
            ),
            "code fence content altered or misparsed:\n{merged}"
        );
        assert!(
            merged.contains("~~~text\n!!! tip\n    inside tilde fence\n~~~"),
            "tilde fence content altered:\n{merged}"
        );
        assert_eq!(
            merged.matches("!!! note").count(),
            1,
            "admonition inside fence was duplicated:\n{merged}"
        );
        assert_eq!(merged, merge_markdown(&merged, compiled));
    }

    #[test]
    fn test_merge_classifies_and_merges_notes_section() {
        // 1. Existing `## Notes` + compiled `## :memo: Notes` -> single heading, both paragraphs, idempotent
        let existing_plain = "\
# Soup

## :salt: Ingredients

- 1 cup water

## Notes

Manual serving tip.
";
        let compiled_with_notes = "\
# Soup

## :salt: Ingredients

- 2 cups water

## :memo: Notes

Compiled prep note.
";
        let merged = merge_markdown(existing_plain, compiled_with_notes);
        assert_eq!(
            merged.matches("## :memo: Notes").count(),
            1,
            "expected single ## :memo: Notes:\n{merged}"
        );
        assert!(
            !merged.contains("\n## Notes"),
            "duplicate plain ## Notes should not remain:\n{merged}"
        );
        assert!(merged.contains("Manual serving tip."), "merged:\n{merged}");
        assert!(merged.contains("Compiled prep note."), "merged:\n{merged}");
        assert_eq!(merged, merge_markdown(&merged, compiled_with_notes));

        // 2. Existing manual `## :memo: Notes` + compiled `## :memo: Notes` -> merges without clobbering
        let existing_memo = "\
# Soup

## :salt: Ingredients

- 1 cup water

## :memo: Notes

Family variation note.
";
        let merged_memo = merge_markdown(existing_memo, compiled_with_notes);
        assert_eq!(merged_memo.matches("## :memo: Notes").count(), 1);
        assert!(
            merged_memo.contains("Family variation note."),
            "merged:\n{merged_memo}"
        );
        assert!(
            merged_memo.contains("Compiled prep note."),
            "merged:\n{merged_memo}"
        );
        assert_eq!(
            merged_memo,
            merge_markdown(&merged_memo, compiled_with_notes)
        );

        // 3. Previously duplicated `## :memo: Notes` + `## Notes` self-heals into one section
        let existing_duped = "\
# Soup

## :salt: Ingredients

- 1 cup water

## :memo: Notes

First note.

## Notes

Second note.
";
        let merged_duped = merge_markdown(existing_duped, compiled_with_notes);
        assert_eq!(
            merged_duped.matches("## :memo: Notes").count(),
            1,
            "merged:\n{merged_duped}"
        );
        assert!(
            !merged_duped.contains("\n## Notes"),
            "merged:\n{merged_duped}"
        );
        assert!(
            merged_duped.contains("First note."),
            "merged:\n{merged_duped}"
        );
        assert!(
            merged_duped.contains("Second note."),
            "merged:\n{merged_duped}"
        );
        assert!(
            merged_duped.contains("Compiled prep note."),
            "merged:\n{merged_duped}"
        );

        // 4. Custom `* Notes` headings remain separate custom sections
        let existing_custom = "\
# Soup

## :salt: Ingredients

- 1 cup water

## Personal Notes

Keep me separate.

## :memo: Tasting Notes

Bright and citrusy.
";
        let merged_custom = merge_markdown(existing_custom, compiled_with_notes);
        assert!(
            merged_custom.contains("## :memo: Notes\n\nCompiled prep note."),
            "merged:\n{merged_custom}"
        );
        assert!(
            merged_custom.contains("## Personal Notes\n\nKeep me separate."),
            "merged:\n{merged_custom}"
        );
        assert!(
            merged_custom.contains("## :memo: Tasting Notes\n\nBright and citrusy."),
            "merged:\n{merged_custom}"
        );

        // 5. Fenced code block inside existing `## :memo: Notes` survives merge with compiled notes
        let existing_fenced = "\
# Soup

## :salt: Ingredients

- 1 cup water

## :memo: Notes

```markdown
Line A


Line B
```
";
        let merged_fenced = merge_markdown(existing_fenced, compiled_with_notes);
        assert!(
            merged_fenced.contains("```markdown\nLine A\n\n\nLine B\n```"),
            "merged:\n{merged_fenced}"
        );
        assert!(
            merged_fenced.contains("Compiled prep note."),
            "merged:\n{merged_fenced}"
        );

        // 6. Empty `## :memo: Notes` stub is dropped when compiled has no Notes
        let existing_empty = "\
# Soup

## :salt: Ingredients

- 1 cup water

## :memo: Notes

";
        let compiled_no_notes = "\
# Soup

## :salt: Ingredients

- 2 cups water
";
        let merged_empty = merge_markdown(existing_empty, compiled_no_notes);
        assert!(
            !merged_empty.contains("## :memo: Notes"),
            "empty stub should be dropped:\n{merged_empty}"
        );
    }

    #[test]
    fn test_strip_markdown_links_and_normalize_note_for_dedup() {
        let empty_refs = HashSet::new();
        assert_eq!(
            normalize_note_for_dedup(
                "!!! note\n\n    See [Tofu Mayonnaise](tofu-mayonnaise.md) for a vegan alternative.",
                &empty_refs
            ),
            "!!! note See Tofu Mayonnaise for a vegan alternative."
        );
        assert_eq!(
            normalize_note_for_dedup(
                "!!! note\n\n    See [Tofu Mayonnaise][2] for a vegan alternative.",
                &empty_refs
            ),
            "!!! note See Tofu Mayonnaise for a vegan alternative."
        );
        assert_eq!(
            normalize_note_for_dedup(
                "!!! note\n\n    See [Tofu Mayonnaise][] for a vegan alternative.",
                &empty_refs
            ),
            "!!! note See Tofu Mayonnaise for a vegan alternative."
        );
        assert_eq!(
            normalize_note_for_dedup(
                "!!! note\n\n    See Tofu Mayonnaise for a vegan alternative.",
                &empty_refs
            ),
            "!!! note See Tofu Mayonnaise for a vegan alternative."
        );
        // Balanced parentheses and escaped parens in inline URLs
        assert_eq!(
            strip_markdown_links(
                "See [Mayo](https://en.wikipedia.org/wiki/Mayo_(sauce))—tasty.",
                &empty_refs
            ),
            "See Mayo—tasty."
        );
        assert_eq!(
            strip_markdown_links(r"See [Mayo](https://example.com/a\)b) now.", &empty_refs),
            "See Mayo now."
        );
        // Unclosed outer bracket does not swallow inner link
        assert_eq!(
            strip_markdown_links(
                "Note [see [Tofu Mayonnaise](tofu-mayonnaise.md)",
                &empty_refs
            ),
            "Note [see Tofu Mayonnaise"
        );
        // Known shortcut reference link is stripped while plain bracketed text stays untouched
        let mut known = HashSet::new();
        known.insert("[tofu mayonnaise]".to_string());
        assert_eq!(
            strip_markdown_links(
                "Optional [WIP] see [Tofu Mayonnaise] and ![alt](img.png) note",
                &known
            ),
            "Optional [WIP] see Tofu Mayonnaise and ![alt](img.png) note"
        );
        // Plain bracketed text and image embeds remain untouched
        assert_eq!(
            strip_markdown_links("Optional [WIP] ![alt](img.png) note", &empty_refs),
            "Optional [WIP] ![alt](img.png) note"
        );
    }

    #[test]
    fn test_merge_deduplicates_inline_admonition_links_vs_ref_links_and_bare_text() {
        let existing = "\
# Egg Mayo

!!! note

    See [Tofu Mayonnaise][2] for a vegan alternative.

## :salt: Ingredients

- 2 eggs

[2]: tofu-mayonnaise.md
";
        // 1. Compiled inline link matches existing reference-style link
        let compiled_inline = "\
# Egg Mayo

!!! note

    See [Tofu Mayonnaise](tofu-mayonnaise.md) for a vegan alternative.

!!! note

    Made with hard-boiled eggs—no raw eggs, oil, or dairy.

## :salt: Ingredients

- 2 eggs
";
        let merged_inline = merge_markdown(existing, compiled_inline);
        assert_eq!(
            merged_inline.matches("!!! note").count(),
            2,
            "expected 2 notes after deduping inline vs ref link:\n{merged_inline}"
        );
        assert_eq!(
            merged_inline.matches("Tofu Mayonnaise").count(),
            1,
            "expected single Tofu Mayonnaise after dedup:\n{merged_inline}"
        );
        assert!(
            !merged_inline.contains("[Tofu Mayonnaise][2]"),
            "duplicate ref-link body should be dropped:\n{merged_inline}"
        );
        assert!(
            !merged_inline.contains("[2]: tofu-mayonnaise.md"),
            "orphaned ref def should be pruned:\n{merged_inline}"
        );
        assert_eq!(
            merged_inline,
            merge_markdown(&merged_inline, compiled_inline)
        );

        // 2. Compiled bare text matches existing reference-style link (issue #155 repro)
        let compiled_bare = "\
# Egg Mayo

!!! note

    See Tofu Mayonnaise for a vegan alternative.

!!! note

    Made with hard-boiled eggs—no raw eggs, oil, or dairy.

## :salt: Ingredients

- 2 eggs
";
        let merged_bare = merge_markdown(existing, compiled_bare);
        assert_eq!(
            merged_bare.matches("!!! note").count(),
            2,
            "expected 2 notes after deduping bare text vs ref link:\n{merged_bare}"
        );
        assert_eq!(
            merged_bare.matches("Tofu Mayonnaise").count(),
            1,
            "expected single Tofu Mayonnaise after dedup:\n{merged_bare}"
        );
        assert!(
            !merged_bare.contains("[Tofu Mayonnaise][2]"),
            "duplicate ref-link body should be dropped:\n{merged_bare}"
        );
        assert!(
            !merged_bare.contains("[2]: tofu-mayonnaise.md"),
            "orphaned ref def should be pruned:\n{merged_bare}"
        );
        assert_eq!(merged_bare, merge_markdown(&merged_bare, compiled_bare));

        // 3. Different link text is preserved (not falsely deduplicated)
        let compiled_different = "\
# Egg Mayo

!!! note

    See [Vegan Aioli](vegan-aioli.md) for a vegan alternative.

## :salt: Ingredients

- 2 eggs
";
        let merged_diff = merge_markdown(existing, compiled_different);
        assert_eq!(
            merged_diff.matches("!!! note").count(),
            2,
            "expected distinct notes to both be kept:\n{merged_diff}"
        );
        assert!(
            merged_diff.contains("[Tofu Mayonnaise][2]"),
            "distinct ref-link note should be preserved:\n{merged_diff}"
        );
        assert!(
            merged_diff.contains("[2]: tofu-mayonnaise.md"),
            "still-referenced def should be preserved:\n{merged_diff}"
        );
        assert_eq!(
            merged_diff,
            merge_markdown(&merged_diff, compiled_different)
        );
    }

    #[test]
    fn test_merge_deduplicates_admonitions_across_preamble_instructions_and_prunes_orphans() {
        // 1. Preamble admonition vs compiled inline-admonition under Instructions
        let existing_preamble = "\
# Egg Mayo

!!! note

    See [Tofu Mayonnaise][2] for a vegan alternative.

## :salt: Ingredients

- 2 eggs

## :pencil: Instructions

1. Boil eggs.

[2]: tofu-mayonnaise.md
";
        let compiled_instructions = "\
# Egg Mayo

## :salt: Ingredients

- 2 eggs

## :pencil: Instructions

!!! note

    See [Tofu Mayonnaise](tofu-mayonnaise.md) for a vegan alternative.

1. Boil eggs.
";
        let merged_cross = merge_markdown(existing_preamble, compiled_instructions);
        assert_eq!(
            merged_cross.matches("!!! note").count(),
            1,
            "expected preamble admonition deduped against Instructions:\n{merged_cross}"
        );
        assert_eq!(
            merged_cross.matches("Tofu Mayonnaise").count(),
            1,
            "expected single Tofu Mayonnaise across preamble/Instructions:\n{merged_cross}"
        );
        assert!(
            !merged_cross.contains("[2]: tofu-mayonnaise.md"),
            "orphaned [2] def should be pruned:\n{merged_cross}"
        );
        assert_eq!(
            merged_cross,
            merge_markdown(&merged_cross, compiled_instructions)
        );

        // 2. Deduped admonition ref preserved when still referenced in Source
        let existing_shared_ref = "\
# Egg Mayo

## :salt: Ingredients

- 2 eggs

## :pencil: Instructions

!!! note

    See [Tofu Mayonnaise][2] for a vegan alternative.

1. Boil eggs.

## :link: Source

- [Tofu Mayonnaise][2]

[2]: tofu-mayonnaise.md
";
        let compiled_shared_ref = "\
# Egg Mayo

## :salt: Ingredients

- 2 eggs

## :pencil: Instructions

!!! note

    See [Tofu Mayonnaise](tofu-mayonnaise.md) for a vegan alternative.

1. Boil eggs.

## :link: Source
";
        let merged_shared = merge_markdown(existing_shared_ref, compiled_shared_ref);
        assert_eq!(
            merged_shared.matches("!!! note").count(),
            1,
            "expected single admonition:\n{merged_shared}"
        );
        assert!(
            merged_shared.contains("[2]: tofu-mayonnaise.md"),
            "ref [2] still used in Source must be preserved:\n{merged_shared}"
        );
        assert_eq!(
            merged_shared,
            merge_markdown(&merged_shared, compiled_shared_ref)
        );

        // 3. Shortcut reference link inside admonition deduped and orphaned def pruned
        let existing_shortcut = "\
# Egg Mayo

## :salt: Ingredients

- 2 eggs

## :pencil: Instructions

!!! note

    See [Tofu Mayonnaise] for a vegan alternative.

1. Boil eggs.

[Tofu Mayonnaise]: tofu-mayonnaise.md
";
        let merged_shortcut = merge_markdown(existing_shortcut, compiled_instructions);
        assert_eq!(
            merged_shortcut.matches("!!! note").count(),
            1,
            "expected shortcut ref admonition deduped:\n{merged_shortcut}"
        );
        assert_eq!(
            merged_shortcut.matches("Tofu Mayonnaise").count(),
            1,
            "expected single Tofu Mayonnaise for shortcut ref:\n{merged_shortcut}"
        );
        assert!(
            !merged_shortcut.contains("[Tofu Mayonnaise]: tofu-mayonnaise.md"),
            "orphaned shortcut ref def should be pruned:\n{merged_shortcut}"
        );
        assert_eq!(
            merged_shortcut,
            merge_markdown(&merged_shortcut, compiled_instructions)
        );
    }

    #[test]
    fn test_merge_notes_section_deduplicates_inline_vs_reference_links() {
        let existing = "\
# Salad

## :salt: Ingredients

- 1 lettuce

## :memo: Notes

See [Tofu Mayonnaise][2] for a vegan alternative.

[2]: tofu-mayonnaise.md
";
        let compiled = "\
# Salad

## :salt: Ingredients

- 1 lettuce

## :memo: Notes

See [Tofu Mayonnaise](tofu-mayonnaise.md) for a vegan alternative.

Serve chilled.
";
        let merged = merge_markdown(existing, compiled);
        assert_eq!(
            merged.matches("Tofu Mayonnaise").count(),
            1,
            "expected Notes section link note to be deduplicated:\n{merged}"
        );
        assert!(merged.contains("Serve chilled."), "merged:\n{merged}");
        assert_eq!(merged, merge_markdown(&merged, compiled));
    }
}
