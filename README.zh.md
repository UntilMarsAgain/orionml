<div align="center">

<img src="assets/icon.svg" alt="OrionML" width="96" height="96">

# OrionML

**简洁・清晰・高效・紧密联系**

**中文** | [English](README.md)

猎户座标记语言是一门兼容主流 Markdown 方言常用语法的标记语言，内建模板调用、wiki 风格链接，
可开箱即用地生成完整、安全的 HTML。

[![License: MIT](https://img.shields.io/badge/License-MIT-blue)](LICENSE)
![Rust](https://img.shields.io/badge/Rust-2024_edition-F74C00?logo=rust&logoColor=white)
![Version](https://img.shields.io/crates/v/orionml.svg)
![Form](https://img.shields.io/badge/form-CLI_%2B_Library-black)
![AI](https://img.shields.io/badge/AI-assisted-8B5CF6)

</div>

## ✨ 一眼看懂

同一个文件里:Markdown 的书写习惯、内建环境与运行时占位符、wiki 与外部链接、内建组件块。

````orionml
# OrionML：兼容主流 Markdown 方言、增强语法

**加粗**、`代码`、~~删除线~~、==高亮==、H_2_O。

| 语法 | 演示 |
| --- | :---: |
| 表格对齐 | ✅ |
| 转义 \| 管道 | ✅ |

- 内建环境元数据：构建于 {{build.datetime.local}}
- 浏览器当前时间：{{runtime.datetime.local}}
- 支持wiki风格链接：[[首页]]
- 外部链接:[OrionML 仓库](https://github.com/UntilMarsAgain/orionml)

::callout type=note title=提示:
  祝你生活愉快！
````

![OrionML 渲染效果](assets/readme-preview-zh.png)

*↑ 上方源码的真实渲染结果*

## 🤔 为什么是 OrionML?

OrionML 在 Markdown 的基础上添加了多种实用功能，相比于 WikiText 又更加直观、易用。

| 能力                               |       CommonMark       | WikiText |        OrionML         |
|------------------------------------|:----------------------:|:--------:|:----------------------:|
| 标题 / 列表 / 表格 / 代码块 / 图片 |           ✅           |    ✅    |           ✅           |
| 组件复用                           |           ❌           |    ✅    |           ✅           |
| wiki风格链接                       |           ❌           |    ✅    |           ✅           |
| 交互组件                           |           ❌           |    ⚠️    |           ✅           |
| 图表 / 公式 / SVG                  | 标准未包含，但普遍支持 |    ⚠️    |           ✅           |
| 单文件渲染                         |           ✅           |    ❌    |           ✅           |
| 开箱即用                           |           ✅           |    ❌    |           ✅           |
| 可编程                             |           ❌           |    ✅    |           ❌           |
| 页面分类                           |           ❌           |    ✅    |           ❌           |
| 广泛使用                           |           ✅           |    ❌    | 兼容主流 Markdown 方言的常用语法 |

- ✅：*完全支持*
- ❌：*不支持*
- ⚠️：*需自行编写*

## 🧩 核心特性

- **Markdown 方言兼容**：原生支持主流 Markdown 方言的常用语法，存量文档零迁移成本。
- **模板调用**：`::name[args]{body}` 行内/块级双形态；17 个标准模板与 10 个元模板开箱即用；自定义模板页可覆盖内置。
- **作用域与占位符**：`{{name}}` 必填、`{{?name}}` 可选。附带`orionml.*`、`build.*`、`platform.*`、`runtime.*` 等内建环境元数据。
- **内容块**：提示框、选项卡、主题面板、导航框、代码折叠、图表公式、媒体与 SVG，全部声明式块，不手写 HTML。
- **安全与交付**：白名单净化、URL 协议检查、外链加固；样式、脚本与资源自动去重收集，`--full` 输出单文件。
- **库 + CLI 双形态**：Rust 库嵌入构建管线与宿主应用，CLI 即装即用，共用同一渲染内核。

## 📦 内置组件一览

<details>
<summary>展开：17 个标准模板 · 10 个元模板 · 16 个内容/资源块</summary>

| 类别 | 内容 |
| --- | --- |
| 提示框 | `::callout type=...`（由 `base-callout` 提供布局），支持 `note` `abstract` `info` `todo` `tip` `success` `question` `warning` `caution` `important` `failure` `danger` `error` `bug` `example` `quote` `seealso`，静态与可折叠，使用 Lucide 图标，并支持 `> [!NOTE]` 块引用提示框 |
| 排版布局（10） | `aside` `banner` `hatnote` `quote` `title` `small` `signature` `indent` `fold` `flatlist` |
| 集合导航（5） | `columns` `fields` `tabs` `theme` `navbox` |
| 元模板（10） | `::element` `::style` `::text` `::inline` `::if` `::each` `::rows` `::problem` `::guard` `::variants` |
| 内容与资源块（16） | `::code` `::mermaid` `::math` `::demo` `::image` `::video` `::audio` `::svg` `::css` `::js` `::html` `::disclose` `::footnotes` `::includeonly` `::noinclude` `::ignore-heading` |

</details>

## 🚀 快速上手

从 crates.io 安装：

```bash
cargo install orionml-cli
```

或从源码安装：

```bash
git clone https://github.com/UntilMarsAgain/orionml.git
cd orionml
cargo install --path orionml-cli
```

三条典型渲染：

```bash
orionml examples/demo.orionml                           # HTML 片段到标准输出
orionml --full examples/demo.orionml -o demo.html      # 内嵌样式脚本的完整文档
orionml -D version=1.0 examples/demo.orionml -o out.html   # 注入根全局变量
```

嵌入 Rust：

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

浏览器中使用（WebAssembly，由 `orionml-wasm` 构建）：

```js
import init, { OrionParser, defaultCss, defaultJs } from "orionml-wasm";
await init();

// 默认样式与浏览器脚本也可通过 `orionml-wasm/orionml.css`
// 和 `orionml-wasm/orionml.js` 引用。
console.log(defaultCss().length, defaultJs().length);

const parser = new OrionParser();
parser.setLinks({ Home: "/wiki/Home" }); // 或 setLinkResolver(fn)
parser.setTemplates({ card: "::element tag=div class=card:\n  {{body}}\n" }); // 或 setTemplateResolver(fn)
await parser.addTemplateFromUrl("https://example.com/templates/note.orionml");
parser.registerBlock("badge", ({ args, body }) => `**${args.tone}: ${body}**`);
console.log(parser.renderHtml("[[Home]] ::badge tone=info[]{hi}"));
```

## ⌨️ CLI 一览

| 选项 | 作用 |
| --- | --- |
| `-f`、`--full` | 输出完整 HTML 文档：内嵌默认样式与脚本，按需挂载 KaTeX / Mermaid / highlight.js |
| `-o`、`--output <FILE>` | 结果写入文件（`-` 为标准输出） |
| `-D`、`--define <NAME=VALUE>` | 定义根全局变量 `{{NAME}}` |
| `--link-prefix <PATH>` | 把 `[[target]]` 解析为 `PATH + target` |
| `--template-dir <DIR>` | 加载自定义模板页，可重复，叠加在内置标准库之上 |
| `--external-script <cdn\|none>` | 控制 `--full` 是否挂载外部 CDN 运行时脚本 |

未提供输入文件或文件为 `-` 时从标准输入读取；退出码 `0` 成功、`1` 运行错误、`2` 参数错误。

> [!TIP]
> `examples/` 下有现成样例：`demo.orionml` 覆盖全部内置组件，`template-demo.orionml` 演示自定义模板页。

---

## ✏️ 附录

- [mdpp](https://github.com/UntilMarsAgain/mdpp)是本项目的早期实验版本。
- 本项目暂无完善文档，最好的使用方式是阅读代码注释，并向AI寻求帮助。

<div align="center">

<img src="assets/icon.svg" alt="OrionML" width="28" height="28">

OrionML ・ 搭建属于你的星图

[更新日志](CHANGELOG.md) · [MIT 许可](LICENSE)

</div>