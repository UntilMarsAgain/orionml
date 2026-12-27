# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Added GFM task list support (`- [ ]`, `- [x]`, nested/ordered items) with disabled checkboxes and `contains-task-list` / `task-list-item` classes.
- Added footnote support (`[^label]` references and `[^label]:` definitions) with multi-block definitions, label normalization, first-reference numbering, repeated-reference backrefs, and namespaced IDs in nested markdown slots.
- Added the `::footnotes` built-in block to place the footnote section at a chosen position; without it the section is appended at the end of the document.
- Added Lucide icon support to callouts: `icon=` selects a Lucide icon name (`icon=auto` uses the type default, `icon=none` hides it); `--full` mounts Lucide from jsDelivr alongside KaTeX, Mermaid and highlight.js.
- Added Markdown blockquote alert syntax `> [!NOTE]` (case-insensitive types, optional custom titles and Obsidian `+`/`-` fold markers), lowered through the public `callout` template so template overrides apply. Unknown or malformed alerts remain ordinary blockquotes.
- Added reference-style links and images (`[text][label]`, `[text][]`, `[label]`, and `![...]` forms) with link reference definitions parsed as document definitions and resolved with literal fallback when undefined.
- Added Material/Python-Markdown admonition syntax (`!!! type`, `??? type` / `???+ type` collapsible forms, optional quoted titles, and `inline` / `inline end` docking modifiers), lowered to the public `callout` template; unknown types remain ordinary text.
- Added GitLab inapplicable task list items (`- [~]`) with a distinct disabled checkbox marker and `task-list-item--inapplicable` class.
- Added `[elseif condition-...]` branches to `::if`, with `[then]` first and optional trailing `[else]`.
- Added CLI CDN configuration: `--cdn-base URL` changes the npm-style CDN base, and repeatable `--cdn-version LIB=VERSION` overrides versions for `katex`, `mermaid`, `highlight` and `lucide`; `VERSION=latest` emits an explicit `@latest` URL. highlight.js now uses the npm `@highlightjs/cdn-assets` package so all four share one base URL.

### Fixed

- Moved footnote back-reference links to the beginning of each footnote (inline before the first paragraph, or at the start of block-only footnotes) so multi-block footnotes no longer end with a separate backref line; switched to wiki-style `[1]` reference markers and `↑` / `↑1`, `↑2` numbered back-reference arrows.
- Styled GitLab inapplicable task checkboxes as native browser indeterminate inputs via the default browser script, and added flow-root containment for floating callouts so docked admonitions participate in layout height.
- Added dark-theme color variables for all callout types (`abstract`, `info`, `todo`, `success`, `question`, `caution`, `important`, `failure`, `bug`, `example`, `quote`, `seealso`).
- Changed `::fields` cells to inline rendering so placeholders such as `{{orionml.version}}` and inline Markdown are expanded instead of displayed literally.

### Changed

- **Breaking:** unified the callout API under `::callout type=...`. Removed the `::note`, `::tip`, `::warning`, `::danger` and `::error` standard templates; use `::callout type=note` etc. `tone=`, `mark=` and `default=` were replaced by `type=`, `icon=` and type-derived default titles. Added `abstract`, `info`, `todo`, `success`, `question`, `caution`, `important`, `failure`, `bug`, `example`, `quote`, `seealso` types and aliases (`summary`, `tldr`, `hint`, `check`, `done`, `help`, `faq`, `attention`, `fail`, `missing`, `cite`). Callouts support custom inline Markdown titles and continue to support `color=`, `class=` and `collapsible=`.
- **Breaking:** callout is again an OrionML standard template (`callout.orionml`) backed by an OrionML layout template (`base-callout.orionml`), keeping CSS/layout in OrionML and the public callout overrideable. The previous native callout block was removed.
- **Breaking:** template expansion shape control moved from `type=` to `layout=` (for example `::small layout=inline:`), and the reserved template scope variable is now `{{layout}}`. `type` is free again for ordinary template parameters such as `::callout type=note`.

## [0.1.1](https://github.com/UntilMarsAgain/orionml/compare/v0.1.0...v0.1.1) - 2026-12-26

### Other

- split expansion depth from render recursion budget
- update crates.io installation instructions

- Added dynamic crates.io version badges to the README files.
- Split parse expansion depth (`Parser.max_depth`) from the render-time recursion budget (`RenderContext::with_max_render_depth`, default `DEFAULT_MAX_RENDER_DEPTH = 64`).

## [0.1.0] - 2026-12-26
- Added crates.io package metadata (`description`, `repository`, `documentation`, `readme`, `keywords`, `categories` and `rust-version`) to `orionml` and `orionml-cli`, and added a version requirement to the CLI path dependency so both crates can be packaged.
- Fixed render asset deduplication to key on asset kind and content hash, so CSS and JS content with the same hash are not merged.
- Unified nested render depth limits (`::demo` and `<markdown>` slots) under `Parser.max_depth` (default 64), removing the hardcoded 16- and 8-level limits.
- Removed the legacy `@`-prefixed placeholder syntax (`{{@name}}` / `{{?@name}}`) and migrated standard templates and examples to `{{name}}` / `{{?name}}`.
- Hardened rendering and sanitization: dangerous URL schemes are rejected in Markdown links, images, autolinks and wiki-link targets; user-supplied `aria-*` / `data-orionml-*` attribute names are validated; the `rel="noopener noreferrer"` attribute is emitted in the correct namespace; extracted `<script>` elements keep document order.
- Decoupled raw `::html` template substitution from `<markdown>` slots by capturing each slot's expansion environment at expansion time and rendering it under that environment; `::html js` now processes slots too, and rendered markdown HTML keeps its generated attributes and components (heading IDs, table alignment, math/runtime attributes, SVG and built-in components).
- Added shared URL validation and normalization; media block URLs are now percent-encoded consistently with Markdown links and `::code source=`.
- Moved inline SVG ID prefix allocation to render time using shared per-render state so nested renders cannot produce duplicate local IDs.
- Fixed direct `::callout` calls failing when `collapsible` was omitted, `video` / `audio` rendering without closing tags, blockquote/list lazy continuation swallowing following blocks, loop data parameters passed through placeholder references, and include-only context detection inside loop scopes.
- Unified block parameter validation: unknown and duplicate parameters are diagnosed consistently, while `::css` / `::js` / `::html` still accept arbitrary template variables.
- Removed multi-file concatenation from the CLI; the CLI now accepts at most one `FILE` argument (or standard input when omitted or `-`).
- Renamed generated `mdpp-*` CSS classes, `data-mdpp-*` attributes, `--mdpp-*` custom properties and DOM markers to `orionml-*`.
- Isolated `::demo` rendering from the outer `RenderState` so demo-only resources, feature flags, diagnostics, heading slug counters and variant/SVG sequences cannot leak into the page; the shared render recursion guard still prevents demo self-recursion.
- Fixed `::html js` fragment extraction so it no longer emits a synthetic `<html>` wrapper and preserves external `<script src>` elements; `<markdown>` slots now see `::html` call parameters; inline `tag=auto` renders as `<span>`; media blocks reject conflicting `align=` and invalid non-empty sizes; duplicate and empty variant resources are omitted; changing list marker type starts a new list; WikiLinks are disabled inside link text; `::demo` reports the highlight feature; `# ###` renders as an empty heading.
- Removed the version placeholder from README preview examples and regenerated the preview images so release bumps no longer require new screenshots.
- Updated dependencies.

## [0.1.0-rc.1] - 2026-12-20
- Translated built-in page prompts, diagnostics, UI labels and standard-template fallback messages to English; full HTML output does not include a language `<meta>` entry.
- Added built-in environment variables under `orionml.*`, `build.*` and `platform.*`, with UTC/local time fields, platform/toolchain/Git metadata and reserved namespaces; all fields are always defined with empty or `unknown` fallbacks.
- Added browser-bound `runtime.*` placeholders plus the `orionml/src/env.rs` environment catalog, `build.rs` metadata capture, embedded `orionml-env` JSON and `window.OrionML.env` / `OrionML.now()` runtime APIs with declarative time bindings.
- Changed `::image`, `::video` and `::audio` to read media sources from the block body, with descriptions and captions passed as parameters, and removed `src=` from these blocks.
- Added URL, image/video/audio data URI and explicit `encoding=base64` media sources with MIME allowlists, content detection, validation and canonical data URI output.
- Added the `::svg` native meta-template for sanitized inline SVG with accessible descriptions, captions, sizing, alignment and namespaced local IDs.
- Added SVG sanitization for `::svg` and SVG data URI images, stripping scripts, event handlers, styles, external references and unsafe elements.
- Redesigned code blocks to remove highlight.js background and padding overrides, unify code card styles, merge advanced code toolbars and use full-width highlight bands with compact IDE-style line numbers.
- Updated the demo with the new media syntax and inline SVG examples.

## [0.1.0-alpha.2] - 2026-12-19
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

## [0.1.0-alpha.1] - 2026-12-19
- First preview release: Markdown-style block and inline syntax, call templates, lexical-scope placeholders, HTML renderer and CLI.
