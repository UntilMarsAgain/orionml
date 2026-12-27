# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Markdown task lists: GFM `- [ ]` / `- [x]` items (including ordered and nested lists) and GitLab inapplicable `- [~]` items.
- Footnotes: `[^label]` references and `[^label]:` definitions with multi-block bodies, normalized labels, first-reference numbering, wiki-style `[N]` markers, numbered `↑` back-references at the start of each footnote, namespaced IDs in nested markdown slots, and the `::footnotes` block for controlling section placement.
- Reference-style links and images: full `[text][label]`, collapsed `[text][]`, shortcut `[label]`, and `![...]` forms with document-level link reference definitions and literal fallback when undefined.
- Dialect callout syntax: blockquote alerts (`> [!NOTE]`, optional titles and Obsidian `+`/`-` fold markers) and Material/Python-Markdown admonitions (`!!! note`, `???` / `???+`, optional titles and `inline` / `inline end` docking), lowered through the public `callout` template.
- Callout types and aliases: `abstract`, `info`, `todo`, `success`, `question`, `caution`, `important`, `failure`, `bug`, `example`, `quote`, `seealso`, plus `summary` / `tldr`, `hint`, `check` / `done`, `help` / `faq`, `attention`, `fail` / `missing` and `cite`.
- Lucide icon support for callouts through `icon=` (`auto`, `none`, or a Lucide icon name), with CDN mounting in `--full` output.
- `[elseif condition-...]` branches in `::if`, with `[then]` first and optional trailing `[else]`.
- CLI CDN configuration: `--cdn-base URL` and repeatable `--cdn-version LIB=VERSION` for `katex`, `mermaid`, `highlight` and `lucide`; `latest` emits an explicit `@latest` URL.
- WebAssembly/npm bindings (`orionml-wasm`): `OrionParser` with link resolver maps/callbacks, template maps/callbacks, external-template URL loading, custom block callbacks, and structured or HTML render output.
- Default stylesheet and browser script are exposed by the core library (`orionml::assets`), exported as `defaultCss()` / `defaultJs()` from the WASM bindings, and distributed as `orionml-wasm/orionml.css` and `orionml-wasm/orionml.js`.
- npm publishing is integrated into the release-plz release workflow, using the release tag as the package version.
- Dynamic host block expansion in the core library: `HostExpander`, `HostCall` and `Parser::register_host` for host-provided expanders returning OrionML source.

### Changed

- **Breaking:** unified the callout API under `::callout type=...` and removed the `::note`, `::tip`, `::warning`, `::danger` and `::error` standard templates. `tone=`, `mark=` and `default=` were replaced by `type=`, `icon=` and type-derived default titles; `color=`, `class=` and `collapsible=` remain supported.
- **Breaking:** `callout` is an OrionML standard template backed by the OrionML `base-callout` layout template, so CSS and layout live in the template layer and the public callout remains overrideable. The earlier native callout block was removed.
- **Breaking:** template expansion shape control moved from `type=` to `layout=` (for example `::small layout=inline:`), and the reserved template scope variable is now `{{layout}}`. `type` is available as an ordinary template parameter.
- `highlight.js` CDN assets now come from the npm `@highlightjs/cdn-assets` package, sharing the same CDN base as KaTeX, Mermaid and Lucide.
- `::fields` cells render through `::inline`, expanding placeholders such as `{{orionml.version}}` and allowing inline Markdown.

### Fixed

- Moved footnote back-references to the beginning of each footnote definition, supporting both multi-paragraph and block-only footnotes; single references use `↑`, multiple references use sequential `↑1`, `↑2`, … labels.
- Added default dark-theme colors for all callout types.
- Added native browser rendering for GitLab inapplicable task checkboxes (`indeterminate`) and `flow-root` containment so floating/docked callouts participate in layout height.

## [0.1.1] - 2026-12-26

### Added

- Added dynamic crates.io version badges to the README files.

### Changed

- Split parse/expansion depth (`Parser.max_depth`) from the render-time recursion budget (`RenderContext::with_max_render_depth`, default `DEFAULT_MAX_RENDER_DEPTH = 64`).
- Updated crates.io installation instructions.

## [0.1.0] - 2026-12-26

### Added

- Added crates.io package metadata (`description`, `repository`, `documentation`, `readme`, `keywords`, `categories` and `rust-version`) to `orionml` and `orionml-cli`, plus a version requirement on the CLI path dependency.
- Added shared URL validation and normalization; media block URLs are now percent-encoded consistently with Markdown links and `::code source=`.

### Changed

- Unified nested render depth limits (`::demo` and `<markdown>` slots) under `Parser.max_depth` (default 64), removing the hardcoded 16- and 8-level limits.
- Unified block parameter validation: unknown and duplicate parameters are diagnosed consistently, while `::css` / `::js` / `::html` still accept arbitrary template variables.
- Removed multi-file concatenation from the CLI; the CLI accepts at most one `FILE` argument or standard input.
- Renamed generated `mdpp-*` CSS classes, `data-mdpp-*` attributes, `--mdpp-*` custom properties and DOM markers to `orionml-*`.
- Updated dependencies.

### Removed

- Removed the legacy `@`-prefixed placeholder syntax (`{{@name}}` / `{{?@name}}`) and migrated standard templates and examples to `{{name}}` / `{{?name}}`.
- Removed the version placeholder from README preview examples and regenerated preview images so release bumps no longer require new screenshots.

### Fixed

- Fixed render asset deduplication to key on asset kind and content hash, so CSS and JS content with the same hash are not merged.
- Hardened rendering and sanitization: unsafe URL schemes are rejected in Markdown links, images, autolinks and wiki-link targets; user-supplied `aria-*` / `data-orionml-*` attribute names are validated; `rel="noopener noreferrer"` is emitted in the correct namespace; extracted `<script>` elements keep document order.
- Decoupled raw `::html` template substitution from `<markdown>` slots by capturing each slot's expansion environment at expansion time; `::html js` now processes slots too, and rendered markdown HTML keeps generated attributes and components.
- Moved inline SVG ID prefix allocation to render time using shared per-render state so nested renders cannot produce duplicate local IDs.
- Isolated `::demo` rendering from the outer `RenderState` so demo-only resources, feature flags, diagnostics, heading slug counters and variant/SVG sequences cannot leak into the page; the shared render recursion guard still prevents demo self-recursion.
- Fixed direct `::callout` calls failing when `collapsible` was omitted; fixed `video` / `audio` rendering without closing tags; fixed blockquote/list lazy continuation swallowing following blocks; fixed loop data parameters passed through placeholder references and include-only context detection inside loop scopes.
- Fixed `::html js` fragment extraction so it no longer emits a synthetic `<html>` wrapper and preserves external `<script src>` elements; `<markdown>` slots now see `::html` call parameters; inline `tag=auto` renders as `<span>`; media blocks reject conflicting `align=` and invalid non-empty sizes; duplicate and empty variant resources are omitted; changing list marker type starts a new list; WikiLinks are disabled inside link text; `::demo` reports the highlight feature; `# ###` renders as an empty heading.

## [0.1.0-rc.1] - 2026-12-20

### Added

- Added built-in environment variables under `orionml.*`, `build.*` and `platform.*`, with UTC/local time fields, platform/toolchain/Git metadata and reserved namespaces; all fields are always defined with empty or `unknown` fallbacks.
- Added browser-bound `runtime.*` placeholders plus the `orionml/src/env.rs` environment catalog, `build.rs` metadata capture, embedded `orionml-env` JSON and `window.OrionML.env` / `OrionML.now()` runtime APIs with declarative time bindings.
- Added URL, image/video/audio data URI and explicit `encoding=base64` media sources with MIME allowlists, content detection, validation and canonical data URI output.
- Added the `::svg` native meta-template for sanitized inline SVG with accessible descriptions, captions, sizing, alignment and namespaced local IDs.
- Added SVG sanitization for `::svg` and SVG data URI images, stripping scripts, event handlers, styles, external references and unsafe elements.

### Changed

- Translated built-in page prompts, diagnostics, UI labels and standard-template fallback messages to English; full HTML output does not include a language `<meta>` entry.
- Changed `::image`, `::video` and `::audio` to read media sources from the block body, with descriptions and captions passed as parameters, and removed `src=` from these blocks.
- Redesigned code blocks to remove highlight.js background and padding overrides, unify code card styles, merge advanced code toolbars and use full-width highlight bands with compact IDE-style line numbers.
- Updated the demo with the new media syntax and inline SVG examples.

## [0.1.0-alpha.2] - 2026-12-19

### Added

- Added template pages (`TemplateSource`, `MemoryTemplates`, `Parser::with_templates`) and migrated the 21 standard templates to OrionML files embedded with `include_dir`.
- Added the native `disclose` primitive and `src=` template-page lookup for `::css`, `::js` and `::html`.
- Added block/inline template shape alignment and template-page resource deduplication.
- Added CLI `--template-dir` loading for custom template pages and a template-page example.
- Added `::includeonly` / `::noinclude` context blocks and made template `{{body}}` a late-bound source value carrying the caller environment.
- Added `--full` CDN mounting for KaTeX, Mermaid and highlight.js based on rendered features.
- Added structured diagnostics with unknown/problem classes, template names, parameter echo and explicit template-recursion diagnostics; added `::template:name` block names.
- Added CLI `--external-script cdn|none`, document-title detection and `<noscript>` fallback in `--full`; completed the demo with all built-in blocks and standard templates.
- Added the `Rendered` render product with resource collection (`styles`, `scripts`, `assets`), outline, feature flags and problem counts.
- Added built-in content and resource blocks: code, mermaid, math, demo, image, video, audio, css, js, html and ignore-heading.
- Added whitelist HTML sanitization with `<markdown>` slots, CSS/JS escaping, script extraction and linked/inline resource modes.
- Added deferred variant-scoped CSS/JS placeholders and expanded the default stylesheet for content blocks and media.
- Added 10 core meta-templates: element, style, text, inline, if, each, rows, problem, guard, variants.
- Ported 21 standard built-in templates: callout, note, tip, warning, danger, error, aside, banner, hatnote, quote, title, small, signature, indent, fold, flatlist, columns, fields, tabs, theme, navbox.
- Added standard `orionml.css` and `orionml.js` assets; `--full` embeds both.
- Updated README, Chinese README and the demo document.

### Changed

- Unified all template placeholders (`{{name}}` and `{{?name}}`) to late lexical binding, and migrated the legacy `@`-prefixed placeholder syntax.
- Synced default `orionml.css` / `orionml.js` with deferred assets, explicit themes, code line numbers/highlights and optional Mermaid/KaTeX/highlight.js integration.
- Replaced the built-in `::error` meta-block with the `::problem` diagnostic primitive.
- Switched CLI argument parsing to clap.

## [0.1.0-alpha.1] - 2026-12-19

- First preview release: Markdown-style block and inline syntax, call templates, lexical-scope placeholders, HTML renderer and CLI.

[Unreleased]: https://github.com/UntilMarsAgain/orionml/compare/v0.1.1...HEAD
[0.1.1]: https://github.com/UntilMarsAgain/orionml/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/UntilMarsAgain/orionml/compare/v0.1.0-rc.1...v0.1.0
[0.1.0-rc.1]: https://github.com/UntilMarsAgain/orionml/compare/v0.1.0-alpha.2...v0.1.0-rc.1
[0.1.0-alpha.2]: https://github.com/UntilMarsAgain/orionml/compare/v0.1.0-alpha.1...v0.1.0-alpha.2
[0.1.0-alpha.1]: https://github.com/UntilMarsAgain/orionml/releases/tag/v0.1.0-alpha.1
