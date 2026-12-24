use ammonia::Builder;
use pulldown_cmark::{Options, Parser, html};
use std::collections::HashSet;

/// Renders Markdown to sanitized HTML on the server using pulldown-cmark + ammonia,
/// eliminating heavy client-side Markdown parser bundles in the browser.
pub fn render_safe_html(markdown: &str) -> String {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);
    options.insert(Options::ENABLE_FOOTNOTES);

    let parser = Parser::new_ext(markdown, options);
    let mut raw_html = String::with_capacity(markdown.len() * 2);
    html::push_html(&mut raw_html, parser);

    let mut allowed_classes = HashSet::new();
    // Preserve language-* class on <code> for optional lightweight highlighting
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
    ] {
        allowed_classes.insert(lang);
    }

    Builder::default()
        .add_allowed_classes("code", allowed_classes)
        .link_rel(Some("noopener noreferrer nofollow"))
        .clean(&raw_html)
        .to_string()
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
}
