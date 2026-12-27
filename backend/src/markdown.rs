use ammonia::Builder;
use pulldown_cmark::{Options, Parser, html};
use std::collections::HashSet;

struct ProtectedMath {
    placeholder: String,
    tex: String,
    display: bool,
}

fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 16);
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Extract display (`$$...$$`) and inline (`$...$`) LaTeX expressions before Markdown parsing,
/// skipping fenced and inline code spans so underscores/backslashes inside formulas aren't mangled.
fn protect_math(markdown: &str) -> (String, Vec<ProtectedMath>) {
    let bytes = markdown.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len);
    let mut items: Vec<ProtectedMath> = Vec::new();
    let mut i = 0usize;
    let mut at_line_start = true;

    while i < len {
        // 1. Skip fenced code blocks (``` or ~~~ at start of line)
        if at_line_start {
            let mut ws = i;
            while ws < len && bytes[ws] == b' ' && ws - i < 3 {
                ws += 1;
            }
            if ws + 2 < len && (bytes[ws] == b'`' || bytes[ws] == b'~') {
                let fence_ch = bytes[ws];
                let mut fence_len = 0;
                while ws + fence_len < len && bytes[ws + fence_len] == fence_ch {
                    fence_len += 1;
                }
                if fence_len >= 3 {
                    let mut pos = ws + fence_len;
                    while pos < len && bytes[pos] != b'\n' {
                        pos += 1;
                    }
                    if pos < len {
                        pos += 1;
                    }
                    while pos < len {
                        let line_start = pos;
                        while pos < len && bytes[pos] != b'\n' {
                            pos += 1;
                        }
                        let line_end = pos;
                        if pos < len {
                            pos += 1;
                        }
                        let trimmed = markdown[line_start..line_end].trim_start_matches(' ');
                        if trimmed.len() >= fence_len
                            && trimmed.bytes().take(fence_len).all(|b| b == fence_ch)
                            && trimmed[fence_len..].trim().is_empty()
                        {
                            break;
                        }
                    }
                    out.push_str(&markdown[i..pos]);
                    i = pos;
                    at_line_start = true;
                    continue;
                }
            }
        }

        // 2. Skip inline code spans (`...`)
        if bytes[i] == b'`' {
            let mut ticks = 0;
            while i + ticks < len && bytes[i + ticks] == b'`' {
                ticks += 1;
            }
            let search_start = i + ticks;
            let mut j = search_start;
            let mut found_end = None;
            while j < len {
                if bytes[j] == b'`' {
                    let mut close_ticks = 0;
                    while j + close_ticks < len && bytes[j + close_ticks] == b'`' {
                        close_ticks += 1;
                    }
                    if close_ticks == ticks {
                        found_end = Some(j + close_ticks);
                        break;
                    }
                    j += close_ticks;
                } else {
                    j += 1;
                }
            }
            if let Some(end) = found_end {
                out.push_str(&markdown[i..end]);
                at_line_start = false;
                i = end;
                continue;
            }
            out.push_str(&markdown[i..search_start]);
            at_line_start = false;
            i = search_start;
            continue;
        }

        // 3. Respect escaped dollar sign `\$`
        if bytes[i] == b'\\' && i + 1 < len && bytes[i + 1] == b'$' {
            out.push_str(&markdown[i..i + 2]);
            i += 2;
            at_line_start = false;
            continue;
        }

        // 4. Display math `$$ ... $$`
        if bytes[i] == b'$' && i + 1 < len && bytes[i + 1] == b'$' {
            let content_start = i + 2;
            let mut j = content_start;
            let mut found = None;
            while j + 1 < len {
                if bytes[j] == b'\\' && j + 1 < len {
                    j += 2;
                    continue;
                }
                if bytes[j] == b'$' && bytes[j + 1] == b'$' {
                    found = Some(j);
                    break;
                }
                j += 1;
            }
            if let Some(end) = found {
                let tex = markdown[content_start..end].trim();
                if !tex.is_empty() {
                    let idx = items.len();
                    let placeholder = format!("AMINEMATHDISPLAY{idx}ENDTOKEN");
                    items.push(ProtectedMath {
                        placeholder: placeholder.clone(),
                        tex: tex.to_string(),
                        display: true,
                    });
                    if !at_line_start {
                        out.push('\n');
                    }
                    out.push('\n');
                    out.push_str(&placeholder);
                    out.push_str("\n\n");
                    i = end + 2;
                    at_line_start = false;
                    continue;
                }
            }
        }

        // 5. Inline math `$ ... $` (single-line; allows spaces like `$ test = \frac{test}{test} $`)
        if bytes[i] == b'$' && (i + 1 >= len || bytes[i + 1] != b'$') {
            let content_start = i + 1;
            let mut j = content_start;
            let mut found = None;
            while j < len {
                if bytes[j] == b'\n' {
                    break;
                }
                if bytes[j] == b'\\' && j + 1 < len {
                    j += 2;
                    continue;
                }
                if bytes[j] == b'$' {
                    if j + 1 < len && bytes[j + 1] == b'$' {
                        break;
                    }
                    found = Some(j);
                    break;
                }
                j += 1;
            }
            if let Some(end) = found {
                let tex = markdown[content_start..end].trim();
                if !tex.is_empty() {
                    let idx = items.len();
                    let placeholder = format!("AMINEMATHINLINE{idx}ENDTOKEN");
                    items.push(ProtectedMath {
                        placeholder: placeholder.clone(),
                        tex: tex.to_string(),
                        display: false,
                    });
                    out.push_str(&placeholder);
                    i = end + 1;
                    at_line_start = false;
                    continue;
                }
            }
        }

        let ch = markdown[i..].chars().next().unwrap();
        out.push(ch);
        at_line_start = ch == '\n';
        i += ch.len_utf8();
    }

    (out, items)
}

/// Renders Markdown to sanitized HTML on the server using pulldown-cmark + ammonia,
/// preserving inline and display LaTeX expressions for lazy KaTeX rendering in the browser.
pub fn render_safe_html(markdown: &str) -> String {
    let (protected, math_items) = protect_math(markdown);

    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);
    options.insert(Options::ENABLE_FOOTNOTES);

    let parser = Parser::new_ext(&protected, options);
    let mut raw_html = String::with_capacity(protected.len() * 2);
    html::push_html(&mut raw_html, parser);

    let mut allowed_classes = HashSet::new();
    for lang in [
        "language-rust",
        "language-ts",
        "language-typescript",
        "language-js",
        "language-javascript",
        "language-python",
        "language-bash",
        "language-sh",
        "language-json",
        "language-sql",
        "language-html",
        "language-css",
        "language-svelte",
        "language-c",
        "language-cpp",
        "language-go",
        "language-yaml",
        "language-toml",
        "language-latex",
        "language-tex",
        "language-markdown",
        "language-md",
    ] {
        allowed_classes.insert(lang);
    }

    let mut clean = Builder::default()
        .add_allowed_classes("code", allowed_classes)
        .link_rel(Some("noopener noreferrer nofollow"))
        .clean(&raw_html)
        .to_string();

    for item in math_items {
        let escaped = escape_html(&item.tex);
        if item.display {
            let block_html =
                format!(r#"<div class="math-display" data-math="{escaped}">{escaped}</div>"#);
            let wrapped = format!("<p>{}</p>", item.placeholder);
            if clean.contains(&wrapped) {
                clean = clean.replace(&wrapped, &block_html);
            } else {
                clean = clean.replace(&item.placeholder, &block_html);
            }
        } else {
            let inline_html =
                format!(r#"<span class="math-inline" data-math="{escaped}">{escaped}</span>"#);
            clean = clean.replace(&item.placeholder, &inline_html);
        }
    }

    clean
}

#[cfg(test)]
mod tests {
    use super::render_safe_html;

    #[test]
    fn renders_gfm_and_strips_xss() {
        let md = "# Hello\n\n~~strike~~ <script>alert(1)</script> [link](javascript:alert(2))";
        let out = render_safe_html(md);
        assert!(out.contains("<h1>Hello</h1>"));
        assert!(out.contains("<del>strike</del>"));
        assert!(!out.contains("<script"));
        assert!(!out.contains("javascript:"));
    }

    #[test]
    fn preserves_inline_and_display_latex_math_safely() {
        let md = "行内公式 $ test = \\frac{test}{test} $ 以及 $a_1 + a_2 = b_3$。\n\n$$\n\\int_0^\\infty e^{-x^2} dx = \\frac{\\sqrt{\\pi}}{2}\n$$\n\n代码里 `$not_math$` 不应渲染。";
        let out = render_safe_html(md);
        assert!(out.contains(r#"class="math-inline" data-math="test = \frac{test}{test}""#));
        assert!(out.contains(r#"data-math="a_1 + a_2 = b_3""#));
        assert!(!out.contains("<em>1"));
        assert!(out.contains(r#"class="math-display""#));
        assert!(out.contains("<code>$not_math$</code>"));
    }

    #[test]
    fn escapes_html_inside_math_expressions() {
        let md = "$ <img src=x onerror=alert(1)> $";
        let out = render_safe_html(md);
        assert!(!out.contains("<img"));
        assert!(out.contains("&lt;img"));
    }
}
