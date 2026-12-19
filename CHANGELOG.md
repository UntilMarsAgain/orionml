# 0.1.0-alpha.2
- Added template pages (`TemplateSource`, `MemoryTemplates`, `Parser::with_templates`) and migrated the 21 standard templates to OrionML files embedded with `include_dir`.
- Added the native `disclose` primitive and `src=` template-page lookup for `::css`, `::js` and `::html`.
- Added block/inline template shape alignment and template-page resource deduplication.
- Added CLI `--template-dir` loading for custom template pages and a template-page example.
- Added `::includeonly` / `::noinclude` context blocks and made template `{{body}}` a late-bound source value carrying the caller environment.
- Unified all template placeholders (`{{name}}`, `{{?name}}`, `{{@name}}`, `{{?@name}}`) to late lexical binding.
- Added `--full` CDN mounting for KaTeX, Mermaid and highlight.js based on rendered features.
- Synced default `orionml.css`/`orionml.js` with deferred assets, explicit themes, code line numbers/highlights and optional Mermaid/KaTeX/highlight.js integration.
- Added structured diagnostics with unknown/problem classes, template names, parameter echo and explicit template-recursion diagnostics; added `::template:name` block names.
- Added CLI `--external-script cdn|none`, document-title detection and `<noscript>` fallback in `--full`; completed the demo with all built-in blocks and standard templates.
- Switched CLI argument parsing to clap.
- Added the `Rendered` render product with resource collection (`styles`, `scripts`, `assets`), outline, feature flags and problem counts.
- Added built-in content and resource blocks: code, mermaid, math, demo, image, video, audio, css, js, html and ignore-heading.
- Added whitelist HTML sanitization with `<markdown>` slots, CSS/JS escaping, script extraction and linked/inline resource modes.
- Added deferred variant-scoped CSS/JS placeholders and expanded the default stylesheet for content blocks and media.
- Added 10 core meta-templates: element, style, text, inline, if, each, rows, problem, guard, variants.
- Replaced the built-in `::error` meta-block with the `::problem` diagnostic primitive.
- Ported 21 standard built-in templates: callout, note, tip, warning, danger, error, aside, banner, hatnote, quote, title, small, signature, indent, fold, flatlist, columns, fields, tabs, theme, navbox.
- Added standard `orionml.css` and `orionml.js` assets; `--full` embeds both.
- Updated README, Chinese README and the demo document.

# 0.1.0-alpha.1
- First preview release: Markdown-style block and inline syntax, call templates, lexical-scope placeholders, HTML renderer and CLI.
