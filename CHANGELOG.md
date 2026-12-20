# 0.1.0
- Added crates.io package metadata (`description`, `repository`, `documentation`, `readme`, `keywords`, `categories` and `rust-version`) to `orionml` and `orionml-cli`, and added a version requirement to the CLI path dependency so both crates can be packaged.
- Fixed render asset deduplication to key on asset kind and content hash, so CSS and JS content with the same hash are not merged.
- Unified nested render depth limits (`::demo` and `<markdown>` slots) under `Parser.max_depth` (default 64), removing the hardcoded 16- and 8-level limits.
- Updated dependencies.

# 0.1.0-rc.1
- Translated built-in page prompts, diagnostics, UI labels and standard-template fallback messages to English; full HTML output does not include a language `<meta>` entry.
- Added built-in environment variables under `orionml.*`, `build.*` and `platform.*`, with UTC/local time fields, platform/toolchain/Git metadata and reserved namespaces; all fields are always defined with empty or `unknown` fallbacks.
- Added browser-bound `runtime.*` placeholders plus the `orionml/src/env.rs` environment catalog, `build.rs` metadata capture, embedded `orionml-env` JSON and `window.OrionML.env` / `OrionML.now()` runtime APIs with declarative time bindings.
- Changed `::image`, `::video` and `::audio` to read media sources from the block body, with descriptions and captions passed as parameters, and removed `src=` from these blocks.
- Added URL, image/video/audio data URI and explicit `encoding=base64` media sources with MIME allowlists, content detection, validation and canonical data URI output.
- Added the `::svg` native meta-template for sanitized inline SVG with accessible descriptions, captions, sizing, alignment and namespaced local IDs.
- Added SVG sanitization for `::svg` and SVG data URI images, stripping scripts, event handlers, styles, external references and unsafe elements.
- Redesigned code blocks to remove highlight.js background and padding overrides, unify code card styles, merge advanced code toolbars and use full-width highlight bands with compact IDE-style line numbers.
- Updated the demo with the new media syntax and inline SVG examples.

# 0.1.0-alpha.2
- Added template pages (`TemplateSource`, `MemoryTemplates`, `Parser::with_templates`) and migrated the 21 standard templates to OrionML files embedded with `include_dir`.
- Added the native `disclose` primitive and `src=` template-page lookup for `::css`, `::js` and `::html`.
- Added block/inline template shape alignment and template-page resource deduplication.
- Added CLI `--template-dir` loading for custom template pages and a template-page example.
- Added `::includeonly` / `::noinclude` context blocks and made template `{{body}}` a late-bound source value carrying the caller environment.
- Unified all template placeholders (`{{name}}` and `{{?name}}`) to late lexical binding, and migrated the legacy `@`-prefixed placeholder syntax.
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
