// Small HTML -> Markdown converter for AI replies.
//
// Local models occasionally answer with HTML (`<h2>`, `<b>`, `<ul>`, `<br>`…)
// even when the system prompt asks for Markdown. The chat transcript is drawn
// with egui_commonmark, so those answers used to show raw tags. This module
// turns the common browser tags into their Markdown equivalents before the
// viewer runs; fenced code blocks are copied through untouched so HTML samples
// in code stay code.

use std::borrow::Cow;

/// Converts a model reply that may contain HTML into Markdown.
pub fn to_markdown(input: &str) -> Cow<'_, str> {
    if !input.contains('<') && !input.contains('&') {
        return Cow::Borrowed(input);
    }

    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    let mut in_fence = false;
    let mut in_pre = false;
    let mut skip_until: Option<String> = None;
    let mut current_href: Option<String> = None;
    let mut table = HtmlTableState::default();
    // One entry per open `<span>`/`<font>`: whether its tags were kept because
    // they carry a colour. The chat viewer turns those into coloured text.
    let mut span_stack: Vec<bool> = Vec::new();

    while !rest.is_empty() {
        // Fenced Markdown code is preserved byte for byte.
        if is_line_start(&out) {
            let line_end = rest.find('\n').map_or(rest.len(), |index| index + 1);
            let line = &rest[..line_end];
            let trimmed = line.trim_start();
            if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
                out.push_str(line);
                in_fence = !in_fence;
                rest = &rest[line_end..];
                continue;
            }
            if in_fence {
                out.push_str(line);
                rest = &rest[line_end..];
                continue;
            }
        }

        if let Some(name) = &skip_until {
            let lower = rest.to_ascii_lowercase();
            let needle = format!("</{name}");
            match lower.find(&needle) {
                Some(index) => {
                    let close = rest[index..]
                        .find('>')
                        .map_or(rest.len() - index, |at| at + 1);
                    rest = &rest[index + close..];
                    skip_until = None;
                }
                None => rest = "",
            }
            continue;
        }

        // Inline code spans keep their content as-is.
        if rest.starts_with('`') {
            let ticks = rest.chars().take_while(|ch| *ch == '`').count();
            let marker = "`".repeat(ticks);
            if let Some(index) = rest[ticks..].find(&marker) {
                let end = ticks + index + ticks;
                // Models sometimes put the colour span itself inside inline
                // code (`<span style="color:blue;">…</span>`). Rendering that
                // as code would show the tags, so keep the markup instead.
                let content = &rest[ticks..ticks + index];
                if contains_coloured_span(content) {
                    out.push_str(content);
                } else {
                    out.push_str(&rest[..end]);
                }
                rest = &rest[end..];
                continue;
            }
        }

        if rest.starts_with("<!--") {
            match rest.find("-->") {
                Some(index) => rest = &rest[index + 3..],
                None => rest = "",
            }
            continue;
        }

        if rest.starts_with('<') && looks_like_tag(rest) {
            let Some(close) = rest.find('>') else {
                out.push('<');
                rest = &rest[1..];
                continue;
            };
            let raw = &rest[1..close];
            let (name, closing, self_closing, attrs) = parse_tag(raw);

            if !closing && (name == "script" || name == "style") {
                skip_until = Some(name);
                rest = &rest[close + 1..];
                continue;
            }

            if in_pre && name != "pre" {
                if name == "code" && closing {
                    in_pre = true;
                }
                rest = &rest[close + 1..];
                continue;
            }

            emit_tag(
                &mut out,
                &name,
                closing,
                self_closing,
                attrs,
                &mut current_href,
                &mut in_pre,
                &mut span_stack,
                &mut table,
            );
            rest = &rest[close + 1..];
            continue;
        }

        let ch = rest.chars().next().expect("non-empty");
        out.push(ch);
        rest = &rest[ch.len_utf8()..];
    }

    // An answer that forgot a closing tag must not paint the rest of the
    // transcript.
    for kept in span_stack.drain(..).rev() {
        if kept {
            out.push_str("</span>");
        }
    }

    Cow::Owned(decode_entities(&out))
}

#[derive(Default)]
struct HtmlTableState {
    in_table: bool,
    row_count: usize,
    cell_count: usize,
}

/// Removes every tag and returns readable text, used for HTML fragments that
/// reach the commonmark viewer without being converted above.
pub fn plain_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    let mut skipping: Option<&'static str> = None;

    while !rest.is_empty() {
        if let Some(tag) = skipping {
            let lower = rest.to_ascii_lowercase();
            let needle = format!("</{tag}");
            match lower.find(&needle) {
                Some(index) => {
                    let close = rest[index..]
                        .find('>')
                        .map_or(rest.len() - index, |at| at + 1);
                    rest = &rest[index + close..];
                    skipping = None;
                }
                None => break,
            }
            continue;
        }

        if rest.starts_with("<!--") {
            match rest.find("-->") {
                Some(index) => rest = &rest[index + 3..],
                None => break,
            }
            continue;
        }

        if rest.starts_with('<') && looks_like_tag(rest) {
            let Some(close) = rest.find('>') else {
                rest = &rest[1..];
                continue;
            };
            let raw = &rest[1..close];
            let (name, closing, _self_closing, _attrs) = parse_tag(raw);
            if !closing && (name == "script" || name == "style") {
                skipping = Some(if name == "style" { "style" } else { "script" });
            } else if is_block_tag(&name) && !out.ends_with('\n') {
                out.push('\n');
            }
            rest = &rest[close + 1..];
            continue;
        }

        let ch = rest.chars().next().expect("non-empty");
        out.push(ch);
        rest = &rest[ch.len_utf8()..];
    }

    let decoded = decode_entities(&out);
    decoded
        .lines()
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

fn is_line_start(out: &str) -> bool {
    out.is_empty() || out.ends_with('\n')
}

/// True when `<` at the start of `text` opens a tag rather than a prose
/// comparison ("a < b") or a Markdown autolink (`<https://…>`). Unknown tag
/// names are still treated as tags so no raw markup reaches the viewer.
fn looks_like_tag(text: &str) -> bool {
    let Some(rest) = text.strip_prefix('<') else {
        return false;
    };
    if rest.starts_with("!--") || rest.starts_with('?') || rest.starts_with('!') {
        return true;
    }
    let rest = rest.trim_start_matches('/');
    let Some(first) = rest.chars().next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() {
        return false;
    }
    let inside = text
        .find('>')
        .map(|end| &text[1..end])
        .unwrap_or(&text[1..]);
    let has_whitespace = inside.chars().any(char::is_whitespace);
    if !has_whitespace && (inside.contains("://") || inside.contains('@')) {
        return false; // Markdown autolink (`<https://…>` or `<user@host>`)
    }
    true
}

fn is_block_tag(name: &str) -> bool {
    matches!(
        name,
        "p" | "div"
            | "section"
            | "article"
            | "header"
            | "footer"
            | "main"
            | "aside"
            | "nav"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "ul"
            | "ol"
            | "li"
            | "blockquote"
            | "pre"
            | "table"
            | "thead"
            | "tbody"
            | "tfoot"
            | "tr"
            | "details"
            | "summary"
    )
}

/// A `span`/`font` opening tag is kept only when it carries a text colour;
/// everything else is stripped like the other unsupported tags. The viewer
/// understands `style="color: …"` and `color="…"`.
fn coloured_span_opening(attrs: &str) -> Option<String> {
    if let Some(style) = attr(attrs, "style")
        && style_has_color(&style)
    {
        return Some(format!("<span style=\"{}\">", style.replace('"', "'")));
    }
    let color = attr(attrs, "color")?;
    Some(format!(
        "<span style=\"color:{}\">",
        color.replace('"', "'")
    ))
}

fn style_has_color(style: &str) -> bool {
    style.split(';').any(|declaration| {
        declaration
            .split_once(':')
            .is_some_and(|(name, _)| name.trim().eq_ignore_ascii_case("color"))
    })
}

/// True when an inline code span should be unwrapped because it is really HTML
/// markup asking for coloured text.
fn contains_coloured_span(content: &str) -> bool {
    let lower = content.to_ascii_lowercase();
    let has_tag = lower.contains("<span") || lower.contains("<font");
    let closed = lower.contains("</span") || lower.contains("</font");
    has_tag && closed && lower.contains("color")
}

fn blank_line(out: &mut String) {
    while out.ends_with(' ') {
        out.pop();
    }
    if out.is_empty() {
        return;
    }
    if !out.ends_with('\n') {
        out.push('\n');
    }
    if !out.ends_with("\n\n") {
        out.push('\n');
    }
}

fn line_break(out: &mut String) {
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_tag(
    out: &mut String,
    name: &str,
    closing: bool,
    self_closing: bool,
    attrs: &str,
    current_href: &mut Option<String>,
    in_pre: &mut bool,
    span_stack: &mut Vec<bool>,
    table: &mut HtmlTableState,
) {
    match name {
        "span" | "font" => {
            if closing {
                if span_stack.pop().unwrap_or(false) {
                    out.push_str("</span>");
                }
            } else if self_closing {
                span_stack.push(false);
            } else if let Some(opening) = coloured_span_opening(attrs) {
                span_stack.push(true);
                out.push_str(&opening);
            } else {
                span_stack.push(false);
            }
        }
        "p" | "div" | "section" | "article" | "header" | "footer" | "main" | "aside" | "nav" => {
            blank_line(out)
        }
        "br" => out.push_str("  \n"),
        "hr" => {
            blank_line(out);
            out.push_str("---\n\n");
        }
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
            if closing {
                blank_line(out);
            } else {
                blank_line(out);
                let level = name.as_bytes()[1] - b'0';
                for _ in 0..level {
                    out.push('#');
                }
                out.push(' ');
            }
        }
        "ul" | "ol" => blank_line(out),
        "li" => {
            if closing {
                line_break(out);
            } else {
                line_break(out);
                out.push_str("- ");
            }
        }
        "blockquote" => {
            if closing {
                line_break(out);
            } else {
                line_break(out);
                out.push_str("> ");
            }
        }
        "pre" => {
            if closing {
                out.push_str("\n```\n\n");
                *in_pre = false;
            } else {
                blank_line(out);
                out.push_str("```\n");
                *in_pre = true;
            }
        }
        "code" => {
            if !*in_pre {
                out.push('`');
            }
        }
        "b" | "strong" => out.push_str("**"),
        "i" | "em" => out.push('*'),
        "s" | "strike" | "del" => out.push_str("~~"),
        "a" => {
            if closing {
                if let Some(href) = current_href.take() {
                    out.push_str("](");
                    out.push_str(&href);
                    out.push(')');
                } else {
                    out.push(']');
                }
            } else if !self_closing {
                let href = attr(attrs, "href").unwrap_or_default();
                *current_href = Some(href);
                out.push('[');
            }
        }
        "img" if !closing => {
            let src = attr(attrs, "src").unwrap_or_default();
            let alt = attr(attrs, "alt").unwrap_or_default();
            out.push_str("![");
            out.push_str(&alt);
            out.push_str("](");
            out.push_str(&src);
            out.push(')');
        }
        "table" => {
            if closing {
                blank_line(out);
                table.in_table = false;
            } else {
                blank_line(out);
                table.in_table = true;
                table.row_count = 0;
                table.cell_count = 0;
            }
        }
        "thead" | "tbody" | "tfoot" => {
            if !table.in_table {
                blank_line(out);
            }
        }
        "tr" if table.in_table => {
            if closing {
                if table.cell_count > 0 {
                    out.push_str(" |\n");
                    if table.row_count == 0 {
                        for cell in 0..table.cell_count {
                            if cell > 0 {
                                out.push_str(" | ");
                            } else {
                                out.push_str("| ");
                            }
                            out.push_str("---");
                        }
                        out.push_str(" |\n");
                    }
                    table.row_count += 1;
                    table.cell_count = 0;
                }
            } else {
                line_break(out);
                table.cell_count = 0;
            }
        }
        "tr" => line_break(out),
        "td" | "th" if table.in_table && !closing => {
            if table.cell_count > 0 {
                out.push_str(" | ");
            } else {
                out.push_str("| ");
            }
            table.cell_count += 1;
        }
        "td" | "th" if table.in_table => {}
        "td" | "th" => {
            if closing {
                out.push_str(" | ");
            } else {
                out.push_str("| ");
            }
        }

        "details" | "summary" => blank_line(out),
        _ => {}
    }
}

fn parse_tag(raw: &str) -> (String, bool, bool, &str) {
    let raw = raw.trim();
    let closing = raw.starts_with('/');
    let raw = raw.trim_start_matches('/').trim_start();
    let self_closing = raw.ends_with('/');
    let raw = raw.trim_end_matches('/').trim_end();
    let name_end = raw
        .find(|ch: char| ch.is_whitespace() || ch == '/')
        .unwrap_or(raw.len());
    let name = raw[..name_end].to_ascii_lowercase();
    let attrs = raw[name_end..].trim();
    (name, closing, self_closing, attrs)
}

fn attr(attrs: &str, name: &str) -> Option<String> {
    let lower = attrs.to_ascii_lowercase();
    let mut search_from = 0;
    while let Some(index) = lower[search_from..].find(name) {
        let start = search_from + index;
        let before_ok = start == 0
            || attrs[..start]
                .chars()
                .last()
                .is_some_and(|ch| ch.is_whitespace() || ch == '<');
        if !before_ok {
            search_from = start + name.len();
            continue;
        }
        let after = &attrs[start + name.len()..];
        let after = after.trim_start();
        let Some(after) = after.strip_prefix('=') else {
            search_from = start + name.len();
            continue;
        };
        let after = after.trim_start();
        let value = if let Some(quote) = after.chars().next().filter(|ch| *ch == '"' || *ch == '\'')
        {
            let body = &after[1..];
            body[..body.find(quote)?].to_string()
        } else {
            after
                .split(|ch: char| ch.is_whitespace() || ch == '>')
                .next()
                .unwrap_or_default()
                .to_string()
        };
        return Some(decode_entities(&value));
    }
    None
}

fn decode_entities(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(index) = rest.find('&') {
        out.push_str(&rest[..index]);
        let after = &rest[index..];
        let Some(end) = after.find(';') else {
            out.push_str(after);
            return out;
        };
        let entity = &after[1..end];
        let replacement = match entity {
            "nbsp" => " ".to_string(),
            "amp" => "&".to_string(),
            "lt" => "<".to_string(),
            "gt" => ">".to_string(),
            "quot" => "\"".to_string(),
            "apos" | "#39" => "'".to_string(),
            "mdash" => "—".to_string(),
            "ndash" => "–".to_string(),
            "hellip" => "…".to_string(),
            "copy" => "©".to_string(),
            "reg" => "®".to_string(),
            "trade" => "™".to_string(),
            "bull" => "•".to_string(),
            _ => {
                if let Some(hex) = entity
                    .strip_prefix("#x")
                    .or_else(|| entity.strip_prefix("#X"))
                {
                    u32::from_str_radix(hex, 16)
                        .ok()
                        .and_then(char::from_u32)
                        .map(|ch| ch.to_string())
                        .unwrap_or_else(|| after[..=end].to_string())
                } else if let Some(decimal) = entity.strip_prefix('#') {
                    decimal
                        .parse::<u32>()
                        .ok()
                        .and_then(char::from_u32)
                        .map(|ch| ch.to_string())
                        .unwrap_or_else(|| after[..=end].to_string())
                } else {
                    after[..=end].to_string()
                }
            }
        };
        out.push_str(&replacement);
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use super::to_markdown;

    #[test]
    fn plain_markdown_borrows_without_copying() {
        let input = "## Markdown reply\n\nA normal line.";
        assert!(matches!(to_markdown(input), Cow::Borrowed(_)));
    }

    #[test]
    fn decodes_entities_without_html_tags() {
        assert_eq!(to_markdown("Tom &amp; Jerry"), "Tom & Jerry");
    }

    #[test]
    fn converts_html_tables_to_valid_markdown_tables() {
        let markdown = to_markdown(
            "<table><thead><tr><th>Name</th><th>Value</th></tr></thead>\
             <tbody><tr><td>First</td><td>Second</td></tr></tbody></table>",
        );
        let rows: Vec<_> = markdown.lines().filter(|line| !line.is_empty()).collect();

        assert_eq!(
            rows,
            ["| Name | Value |", "| --- | --- |", "| First | Second |"]
        );
    }
}
