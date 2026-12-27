<div align="center">

<img src="assets/icon.svg" alt="OrionML" width="96" height="96">

# OrionML

**Simple · Clear · Efficient · Seamlessly Connected**

[中文](README.zh.md) | **English**

Orion Markup Language is a markup language compatible with the common syntax of mainstream Markdown dialects,
with built-in template invocation and wiki-style links, generating complete, secure HTML out of the box.

[![License: MIT](https://img.shields.io/badge/License-MIT-blue)](LICENSE)
![Rust](https://img.shields.io/badge/Rust-2024_edition-F74C00?logo=rust&logoColor=white)
![Version](https://img.shields.io/crates/v/orionml.svg)
![Form](https://img.shields.io/badge/form-CLI_%2B_Library-black)
![AI](https://img.shields.io/badge/AI-assisted-8B5CF6)

</div>

## ✨ At a Glance

All in one file: familiar Markdown writing habits, built-in environment and runtime placeholders, wiki and external links, built-in component blocks.

````orionml
# OrionML: mainstream Markdown dialect compatible, enhanced syntax

**Bold**, `code`, ~~strikethrough~~, ==highlight==, H_2_O.

| Syntax | Demo |
| --- | :---: |
| Table alignment | ✅ |
| Escaped \| pipe | ✅ |

- Built-in environment metadata: built at {{build.datetime.local}}
- Browser local time: {{runtime.datetime.local}}
- Wiki-style links supported: [[Home]]
- External links: [OrionML repository](https://github.com/UntilMarsAgain/orionml)

::callout type=note title=Tip:
  Have a wonderful day!
````

![OrionML rendered output](assets/readme-preview.png)

*↑ The actual rendered result of the source above*

## 🤔 Why OrionML?

OrionML adds a variety of practical features on top of Markdown, while staying more intuitive and easier to use than WikiText.

| Capability                           |       CommonMark       | WikiText |        OrionML         |
|------------------------------------|:----------------------:|:--------:|:----------------------:|
| Headings / Lists / Tables / Code blocks / Images |           ✅           |    ✅    |           ✅           |
| Component reuse                    |           ❌           |    ✅    |           ✅           |
| Wiki-style links                   |           ❌           |    ✅    |           ✅           |
| Interactive components             |           ❌           |    ⚠️    |           ✅           |
| Charts / Formulas / SVG            | Not in the standard, but widely supported |    ⚠️    |           ✅           |
| Single-file rendering              |           ✅           |    ❌    |           ✅           |
| Works out of the box               |           ✅           |    ❌    |           ✅           |
| Programmable                       |           ❌           |    ✅    |           ❌           |
| Page categorization                |           ❌           |    ✅    |           ❌           |
| Widely used                        |           ✅           |    ❌    | Compatible with common syntax across mainstream Markdown dialects |

- ✅: *Fully supported*
- ❌: *Not supported*
- ⚠️: *You write it yourself*

## 🧩 Core Features

- **Markdown dialect compatibility**: native support for the common syntax shared by mainstream Markdown dialects. Zero migration cost for existing documents.
- **Template invocation**: `::name[args]{body}` in both inline and block forms; 17 standard templates and 10 meta-templates ready out of the box; custom template pages can override built-ins.
- **Scopes and placeholders**: `{{name}}` is required, `{{?name}}` is optional. Built-in environment metadata such as `orionml.*`, `build.*`, `platform.*`, and `runtime.*` is included.
- **Content blocks**: callouts, tabs, theme panels, navboxes, code folding, charts and formulas, media and SVG — all declarative blocks, no hand-written HTML.
- **Security and delivery**: whitelist sanitization, URL protocol checks, external link hardening; styles, scripts, and resources are automatically deduplicated and collected, and `--full` outputs a single file.
- **Library + CLI**: embed the Rust library into build pipelines and host applications; the CLI installs and runs right away — both share the same rendering kernel.

## 📦 Built-in Components Overview

<details>
<summary>Expand: 17 standard templates · 10 meta-templates · 16 content/resource blocks</summary>

| Category | Contents |
| --- | --- |
| Callout | `::callout type=...` (built on `base-callout`) with `note` `abstract` `info` `todo` `tip` `success` `question` `warning` `caution` `important` `failure` `danger` `error` `bug` `example` `quote` `seealso`, static and collapsible, Lucide icons, and `> [!NOTE]` blockquote alerts |
| Typography & layout (10) | `aside` `banner` `hatnote` `quote` `title` `small` `signature` `indent` `fold` `flatlist` |
| Collection navigation (5) | `columns` `fields` `tabs` `theme` `navbox` |
| Meta-templates (10) | `::element` `::style` `::text` `::inline` `::if` `::each` `::rows` `::problem` `::guard` `::variants` |
| Content & resource blocks (16) | `::code` `::mermaid` `::math` `::demo` `::image` `::video` `::audio` `::svg` `::css` `::js` `::html` `::disclose` `::footnotes` `::includeonly` `::noinclude` `::ignore-heading` |

</details>

## 🚀 Quick Start

Install from crates.io:

```bash
cargo install orionml-cli
```

Or install from source:

```bash
git clone https://github.com/UntilMarsAgain/orionml.git
cd orionml
cargo install --path orionml-cli
```

Three typical renderings:

```bash
orionml examples/demo.orionml                           # HTML fragment to stdout
orionml --full examples/demo.orionml -o demo.html      # Full document with embedded styles and scripts
orionml -D version=1.0 examples/demo.orionml -o out.html   # Inject a root global variable
```

Embed in Rust:

```rust
use orionml::{parse, render::render_html, Parser};

fn main() {
    let tree = parse("hello **OrionML**\n");
    println!("{}", render_html(&tree));

    let mut parser = Parser::new();
    parser.define_variable("version", "1.2.3").unwrap();
    let tree = parser.parse("Version {{version}}\n");
    println!("{}", render_html(&tree));
}
```

Use in the browser (WebAssembly, built from `orionml-wasm`):

```js
import init, { OrionParser, defaultCss, defaultJs } from "orionml-wasm";
await init();

// Default stylesheet and browser script are also available as
// `orionml-wasm/orionml.css` and `orionml-wasm/orionml.js`.
console.log(defaultCss().length, defaultJs().length);

const parser = new OrionParser();
parser.setLinks({ Home: "/wiki/Home" }); // or setLinkResolver(fn)
parser.setTemplates({ card: "::element tag=div class=card:\n  {{body}}\n" }); // or setTemplateResolver(fn)
await parser.addTemplateFromUrl("https://example.com/templates/note.orionml");
parser.registerBlock("badge", ({ args, body }) => `**${args.tone}: ${body}**`);
console.log(parser.renderHtml("[[Home]] ::badge tone=info[]{hi}"));
```

## ⌨️ CLI Overview

| Option | Purpose |
| --- | --- |
| `-f`, `--full` | Output a complete HTML document: default stylesheet and scripts embedded, with KaTeX / Mermaid / highlight.js mounted on demand |
| `-o`, `--output <FILE>` | Write the result to a file (`-` for stdout) |
| `-D`, `--define <NAME=VALUE>` | Define a root global variable `{{NAME}}` |
| `--link-prefix <PATH>` | Resolve `[[target]]` as `PATH + target` |
| `--template-dir <DIR>` | Load custom template pages (repeatable), layered over the built-in standard library |
| `--external-script <cdn\|none>` | Control whether `--full` mounts external CDN runtime scripts |

Standard input is used when no input file is given or when the file is `-`; exit codes: `0` success, `1` runtime error, `2` argument error.

> [!TIP]
> Ready-made samples live in `examples/`: `demo.orionml` covers all built-in components, and `template-demo.orionml` demonstrates custom template pages.

---

## ✏️ Appendix

- [mdpp](https://github.com/UntilMarsAgain/mdpp) is the early experimental version of this project.
- This project does not yet have complete documentation; the best way to use it is to read the code comments and ask AI for help.

<div align="center">

<img src="assets/icon.svg" alt="OrionML" width="28" height="28">

OrionML · Build your own star map

[Changelog](CHANGELOG.md) · [MIT License](LICENSE)

</div>