use super::*;

#[test]
fn block_errors_render_as_diagnostic_box() {
    assert_eq!(
        render("::missing:"),
        concat!(
            "<div class=\"orionml-template orionml-template--unknown\">\n",
            "<p class=\"orionml-template__head\"><span class=\"orionml-template__badge\">Unknown block</span><code class=\"orionml-template__name\">missing</code></p>\n",
            "<p class=\"orionml-template__why\"></p>\n",
            "<pre><code>::missing:</code></pre>\n",
            "</div>\n",
        )
    );
    let unknown = render("::unknown a=1 b=\"x y\":\n  hidden\n");
    assert!(unknown.contains("orionml-template--unknown"), "{unknown}");
    assert!(
        unknown.contains("<code class=\"orionml-template__name\">unknown</code>"),
        "{unknown}"
    );
    assert!(
        unknown.contains("<code class=\"orionml-template__param\">a=1</code>"),
        "{unknown}"
    );
    assert!(
        unknown.contains("<code class=\"orionml-template__param\">b=x y</code>"),
        "{unknown}"
    );
    let problem = render("::problem name=example why=bad:\n  hidden\n");
    assert!(problem.contains("orionml-template--problem"), "{problem}");
    assert!(
        problem.contains("<code class=\"orionml-template__name\">example</code>"),
        "{problem}"
    );
    assert!(
        problem.contains("<p class=\"orionml-template__why\">bad</p>"),
        "{problem}"
    );
    assert!(!problem.contains("hidden"), "{problem}");
}

#[test]
fn inline_errors_render_as_inline_span() {
    assert_eq!(
        render("x ::missing[]{body} y"),
        "<p>x <span class=\"orionml-inline-error\">Inline content problem: missing</span> y</p>\n"
    );
    assert_eq!(
        render("::problem{detail}"),
        "<p><span class=\"orionml-inline-error\">Inline content problem: detail</span></p>\n"
    );
    assert_eq!(
        render("::x[a"),
        "<p><span class=\"orionml-inline-error\">Inline content problem: inline call arguments are missing the closing `]`</span></p>\n"
    );
}

#[test]
fn headings_render_levels_and_unique_ids() {
    assert_eq!(
        render("# 标题 一\n\n## 二级 ##\n\n# 标题 一\n\n### A *b*!\n"),
        concat!(
            "<h1 id=\"标题-一\">标题 一</h1>\n",
            "<h2 id=\"二级\">二级</h2>\n",
            "<h1 id=\"标题-一-1\">标题 一</h1>\n",
            "<h3 id=\"a-b\">A <em>b</em>!</h3>\n",
        )
    );
    assert_eq!(
        render("# not-a-tag\n"),
        "<h1 id=\"not-a-tag\">not-a-tag</h1>\n"
    );
    assert_eq!(render("#bad\n"), "<p>#bad</p>\n");
}

#[test]
fn fenced_code_blocks_are_raw_and_strip_the_opening_indent() {
    assert_eq!(
        render("```rust\nfn main() {}\n```\n"),
        "<pre><code class=\"language-rust\">fn main() {}\n</code></pre>\n"
    );
    assert_eq!(
        render("  ```\n  *not em* {{missing}} ::missing:\n  ```\n"),
        "<pre><code>*not em* {{missing}} ::missing:\n</code></pre>\n"
    );
    assert_eq!(
        render("~~~ js extra\nlet x = 1;\n~~~\n"),
        "<pre><code class=\"language-js\">let x = 1;\n</code></pre>\n"
    );
    assert_eq!(
        render("```\nunclosed\n"),
        "<pre><code>unclosed\n</code></pre>\n"
    );
}

#[test]
fn horizontal_rules_render_as_hr() {
    assert_eq!(render("---\n\n***\n\n_ _ _\n"), "<hr>\n<hr>\n<hr>\n");
    assert_eq!(render("--\n"), "<p>--</p>\n");
}

#[test]
fn lazy_continuation_stops_outside_open_paragraphs() {
    assert_eq!(
        render("> a\n>\noutside\n"),
        "<blockquote>\n<p>a</p>\n</blockquote>\n<p>outside</p>\n"
    );
    assert_eq!(
        render("> # heading\noutside\n"),
        "<blockquote>\n<h1 id=\"heading\">heading</h1>\n</blockquote>\n<p>outside</p>\n"
    );
    assert_eq!(
        render("> ```\n> code\n> ```\noutside\n"),
        "<blockquote>\n<pre><code>code\n</code></pre>\n</blockquote>\n<p>outside</p>\n"
    );
    assert_eq!(
        render("> | a |\n> | - |\noutside\n"),
        "<blockquote>\n<table>\n<thead>\n<tr>\n<th>a</th>\n</tr>\n</thead>\n</table>\n</blockquote>\n<p>outside</p>\n"
    );
    let list = render("- # heading\noutside\n");
    assert!(list.contains("</ul>\n<p>outside</p>\n"), "{list}");
    let code_list = render("- ```\n  code\n  ```\noutside\n");
    assert!(
        code_list.contains("</ul>\n<p>outside</p>\n"),
        "{code_list}"
    );
}

#[test]
fn blockquotes_parse_recursively_and_support_lazy_continuation() {
    assert_eq!(
        render("> 引用\n> 续行\n>\n> 第二段\n"),
        concat!(
            "<blockquote>\n",
            "<p>引用\n续行</p>\n",
            "<p>第二段</p>\n",
            "</blockquote>\n",
        )
    );
    assert_eq!(
        render("> # 标题\n\n> lazy\ncontinued\n"),
        concat!(
            "<blockquote>\n<h1 id=\"标题\">标题</h1>\n</blockquote>\n",
            "<blockquote>\n<p>lazy\ncontinued</p>\n</blockquote>\n",
        )
    );
}

#[test]
fn lists_render_tight_loose_nested_and_ordered_items() {
    assert_eq!(
        render("- a\n- b\n"),
        "<ul>\n<li>a</li>\n<li>b</li>\n</ul>\n"
    );
    assert_eq!(
        render("- a\n\n- b\n"),
        concat!(
            "<ul>\n",
            "<li>\n<p>a</p>\n</li>\n",
            "<li>\n<p>b</p>\n</li>\n",
            "</ul>\n",
        )
    );
    assert_eq!(
        render("3. a\n4. b\n"),
        "<ol start=\"3\">\n<li>a</li>\n<li>b</li>\n</ol>\n"
    );
    assert_eq!(
        render("- a\n  - b\n- c\n"),
        concat!(
            "<ul>\n",
            "<li>a\n<ul>\n<li>b</li>\n</ul>\n</li>\n",
            "<li>c</li>\n",
            "</ul>\n",
        )
    );
    assert_eq!(
        render("- item\n  continuation\n"),
        "<ul>\n<li>item\ncontinuation</li>\n</ul>\n"
    );
}

#[test]
fn pipe_tables_render_alignment_cells_and_escaped_pipes() {
    assert_eq!(
        render("| 左 | 中 | 右 |\n| :--- | :---: | ---: |\n| a | b | c |\n| d |\n"),
        concat!(
            "<table>\n<thead>\n<tr>\n",
            "<th style=\"text-align:left\">左</th>\n",
            "<th style=\"text-align:center\">中</th>\n",
            "<th style=\"text-align:right\">右</th>\n",
            "</tr>\n</thead>\n<tbody>\n<tr>\n",
            "<td style=\"text-align:left\">a</td>\n",
            "<td style=\"text-align:center\">b</td>\n",
            "<td style=\"text-align:right\">c</td>\n",
            "</tr>\n<tr>\n",
            "<td style=\"text-align:left\">d</td>\n",
            "<td style=\"text-align:center\"></td>\n",
            "<td style=\"text-align:right\"></td>\n",
            "</tr>\n</tbody>\n</table>\n",
        )
    );
    assert_eq!(
        render("a | b\n--- | ---\nc \\| d | **e**\n"),
        concat!(
            "<table>\n<thead>\n<tr>\n",
            "<th>a</th>\n<th>b</th>\n",
            "</tr>\n</thead>\n<tbody>\n<tr>\n",
            "<td>c | d</td>\n<td><strong>e</strong></td>\n",
            "</tr>\n</tbody>\n</table>\n",
        )
    );
}

#[test]
fn tables_do_not_interrupt_paragraphs() {
    assert_eq!(
        render("para\n| a | b |\n| --- | --- |\n| c | d |\n"),
        "<p>para\n| a | b |\n| --- | --- |\n| c | d |</p>\n"
    );
}

#[test]
fn markdown_blocks_preserve_placeholders_and_embedded_calls() {
    let mut parser = crate::Parser::new();
    parser.define_variable("name", "Orion").unwrap();
    let tree = parser.parse("# Hello {{name}}\n\n- item\n  ::problem why={{name}}:\n");
    let html = crate::render::render_html(&tree);
    assert!(
        html.contains("<h1 id=\"hello-orion\">Hello Orion</h1>"),
        "{html}"
    );
    assert!(html.contains("<li>item"), "{html}");
    assert!(html.contains("Orion"), "{html}");
}

#[test]
fn markdown_blocks_interrupt_paragraphs_according_to_their_rules() {
    assert_eq!(
        render("paragraph\n# heading\n"),
        "<p>paragraph</p>\n<h1 id=\"heading\">heading</h1>\n"
    );
    assert_eq!(
        render("paragraph\n- item\n"),
        "<p>paragraph</p>\n<ul>\n<li>item</li>\n</ul>\n"
    );
    assert_eq!(
        render("paragraph\n2. not a list\n"),
        "<p>paragraph\n2. not a list</p>\n"
    );
    assert_eq!(render("paragraph\n-\n"), "<p>paragraph\n-</p>\n");
}

#[test]
fn heading_slugs_avoid_collisions_and_resource_links_still_work() {
    assert_eq!(
        render("# A\n\n# A\n\n# A-1\n"),
        concat!(
            "<h1 id=\"a\">A</h1>\n",
            "<h1 id=\"a-1\">A</h1>\n",
            "<h1 id=\"a-1-1\">A-1</h1>\n",
        )
    );
    assert_eq!(
        render("# See [[目标|显示]]\n"),
        concat!(
            "<h1 id=\"see-显示\">See ",
            "<a class=\"orionml-wikilink orionml-wikilink--missing\" data-orionml-doc=\"目标\" ",
            "data-orionml-missing=\"true\">显示</a></h1>\n",
        )
    );
}

#[test]
fn nested_markdown_containers_keep_their_children() {
    assert_eq!(
        render("> > nested\n"),
        "<blockquote>\n<blockquote>\n<p>nested</p>\n</blockquote>\n</blockquote>\n"
    );
    assert_eq!(
        render("- a\n\n  b\n"),
        concat!("<ul>\n", "<li>\n<p>a</p>\n<p>b</p>\n</li>\n", "</ul>\n",)
    );
}

#[test]
fn list_marker_changes_start_new_lists() {
    assert_eq!(
        render("- a\n* b\n"),
        "<ul>\n<li>a</li>\n</ul>\n<ul>\n<li>b</li>\n</ul>\n"
    );
    assert_eq!(
        render("1. a\n2) b\n"),
        "<ol>\n<li>a</li>\n</ol>\n<ol start=\"2\">\n<li>b</li>\n</ol>\n"
    );
    assert_eq!(
        render("- a\n2. b\n"),
        "<ul>\n<li>a</li>\n</ul>\n<ol start=\"2\">\n<li>b</li>\n</ol>\n"
    );
}

#[test]
fn heading_closing_sequence_with_only_hashes_is_empty() {
    assert_eq!(render("# ###\n"), "<h1 id=\"section\"></h1>\n");
}

#[test]
fn table_body_rows_stop_at_new_blocks() {
    assert_eq!(
        render("a | b\n--- | ---\nc | d\n# heading\n"),
        concat!(
            "<table>\n<thead>\n<tr>\n<th>a</th>\n<th>b</th>\n",
            "</tr>\n</thead>\n<tbody>\n<tr>\n<td>c</td>\n<td>d</td>\n",
            "</tr>\n</tbody>\n</table>\n",
            "<h1 id=\"heading\">heading</h1>\n",
        )
    );
}
