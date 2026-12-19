# OrionML：Orion Markup Language

Orion Markup Language 是一门简单、高效、紧密集成的标记语言。

> **说明：本 README 由 AI 生成。**

[English](README.md) | 中文

OrionML 是一个 Rust 库与命令行渲染器，面向类 Markdown 的文档语言，并支持模板调用、词法作用域与晚绑定占位符。它把源文本解析为基于 arena 的语法树，广度优先展开模板，然后通过纯渲染器把展开后的树渲染为 HTML。

## 功能特性

### 文档处理流程

- 预处理：将 NUL 字符替换为 U+FFFD，并将 CRLF/CR 换行统一为 LF。
- 语法树：节点存储在 `indextree` arena 中，并各自携带源内容。
- 递归块解析：类 Markdown 块与 `::` 调用块在同一遍扫描中解析，支持引用块与列表项内部嵌套。
- 广度优先展开：展开器返回替换片段，所有树修改由引擎统一执行，并保留捕获的词法环境。
- 纯 HTML 渲染：渲染阶段只读取展开后的树，并支持宿主提供内部链接解析。
- 形态对齐：检查并处理行内与块级位置，错误节点可在两种位置中使用。

### 类 Markdown 块语法

- 段落及段落打断规则。
- ATX 标题（`#` 到 `######`），生成文档级唯一的标题 `id` slug。
- 围栏代码块，支持反引号与波浪线围栏、可选语言 class、原文内容以及开头缩进剥离。
- 引用块，支持嵌套与惰性续行。
- 有序与无序列表，支持嵌套、紧凑/松散渲染、无序标记混用以及有序列表 `start`。
- 分隔线（`---`、`***`、`___`）。
- GFM 管道表格，支持列对齐、转义管道、表头/表体分组以及单元格补齐与截断。

### 行内语法

- 行内代码、反斜杠转义与 HTML 实体。
- 强调（`*`）、加粗（`**`）、删除线（`~~`）、高亮（`==`）、下划线（`__`）、下标（`_`）与上标（`^`）。
- 行内公式与行间公式（`$...$`、`$$...$$`），以 TeX 原文保存并交由前端排版。
- 行内链接、图片、尖括号自动链接与裸 URL 自动链接。
- 站外链接标记（`mdpp-external`）与 URL 规整。
- 内部 wiki 链接（`[[target]]`、`[[target|display]]`），在渲染树时解析；无法解析时渲染为红链。
- 行内模板调用（`::name[args]{body}`）与占位符表达式（`{{name}}`、`{{?name}}`）。
- 原始 HTML 默认转义并按普通文本处理。

### 调用、作用域与展开

- 块调用：`::name args:`，正文通过缩进附加。
- 行内调用：`::name[args]{body}`，参数与正文均可选。
- 带引号与转义处理的调用参数、裸 flag 以及能识别占位符的参数值。
- 词法作用域：不可变的父链作用域帧，支持遮蔽及保留名 `body`、`template`、`type`。
- 晚绑定值：调用参数保留从定义作用域捕获的 `Value` 引用，而非提前替换为字符串。
- 统一占位符：`{{name}}`（必填）、`{{?name}}`（可选），以及表示字面 `{{` 的 `\{{`。
- 单趟展开：插入的值只解析一次，不会再次扫描其中的占位符。
- 通过 `Parser::define_variable` 定义根全局变量，用于文档级占位符。
- 通过 `Parser::register` 与 `ExpanderRegistry` 注册自定义 Rust 块展开器。
- 内置 `::error` 元块，并为未注册模板生成错误节点。
- 可配置的递归展开深度上限（默认 64）。

### HTML 渲染与命令行

- 文本与属性 HTML 转义，URL 百分号编码并保留已有的 `%XX` 序列。
- 根据节点在树中的位置决定行内或块级错误展示。
- 站外链接文字包裹与默认样式表中的 SVG mask 图标。
- wiki 链接解析接口及缺失链接回退形态。
- 默认样式表包含深浅色变量、基础排版、表格、列表、引用块、代码块、站外链接、wiki 链接、数学与诊断样式。
- 命令行选项：
  - `-f`、`--full`：输出包含内嵌默认样式表的完整 HTML 文档。
  - `-o`、`--output <FILE>`：写入文件（`-` 表示标准输出）。
  - `--link-prefix <PATH>`：把 `[[target]]` 解析为 `PATH + target`。
  - `-D`、`--define <NAME=VALUE>`：为 `{{NAME}}` 定义根全局变量。
  - `-h`、`--help`；`-V`、`--version`；`--` 结束选项解析。
- 支持标准输入或一个或多个文件；多个文件会在解析前拼接。
- 退出码：`0` 成功，`1` 运行/I/O/定义错误，`2` 命令行参数错误。

## 工作区结构

```text
orionml/       库 crate：解析器、语法树、展开与渲染器
orionml-cli/   二进制 crate：`orionml` 命令行前端与默认 CSS
examples/      示例 OrionML 文档
```

## 构建与安装

需要支持 edition 2021 的 Rust 工具链。

```bash
cargo build --release
cargo run -p orionml-cli -- --help
cargo install --path orionml-cli
```

发布构建产物位于 `target/release/orionml`。

## 命令行用法

```bash
# 把文件渲染为 HTML 片段
orionml document.orionml

# 从标准输入读取
printf 'hello **OrionML**\n' | orionml

# 输出包含内嵌样式表的完整 HTML 文档
orionml --full document.orionml -o document.html

# 为内部 wiki 链接添加前缀
orionml --link-prefix /notes/ document.orionml

# 定义根全局占位符
orionml -D version=1.2.3 document.orionml
```

支持的变量定义写法：

```text
-D NAME=VALUE
--define NAME=VALUE
--define=NAME=VALUE
-DNAME=VALUE
```

## 库用法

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

可以在解析器上注册自定义块展开器：

```rust
use orionml::expand::ExpandContext;
use orionml::syntax::ast::Node;
use orionml::{render::render_html, Parser};

fn main() {
    fn custom(_ctx: &ExpandContext) -> Vec<Node> {
        vec![Node::Text {
            content: "expanded".to_string(),
        }]
    }

    let mut parser = Parser::new();
    parser.register("custom", custom);

    let tree = parser.parse("::custom:\n");
    println!("{}", render_html(&tree));
}
```

内部链接解析通过 `RenderContext` 与 `LinkResolver` 传入：

```rust
use orionml::parse;
use orionml::render::{LinkResolver, RenderContext, ResolvedLink};

struct Resolver;

impl LinkResolver for Resolver {
    fn resolve(&self, target: &str) -> Option<ResolvedLink> {
        Some(ResolvedLink::link(format!("/wiki/{target}")))
    }
}

fn main() {
    let tree = parse("[[首页]]\n");
    let resolver = Resolver;
    let context = RenderContext::new().with_links(&resolver);
    let html = orionml::render::render_html_with(&tree, &context);
    println!("{html}");
}
```

## 语法概览

````orionml
# OrionML 示例

行内 **加粗**、*强调*、`代码`、~~删除线~~、==高亮==、
H_2_O、E=mc^2^、$E=mc^2$、[[首页|home]] 与 [链接](https://example.com)。

> 包含 **行内标记** 的引用块。
>
> - 嵌套列表项
> - 第二项

3. 从三开始的有序列表
4. 下一项

```rust
fn main() {
    println!("Hello, OrionML!");
}
```

| 语法 | 示例 | 说明 |
| :--- | :---: | ---: |
| 标题 | `# Title` | 生成锚点 slug |
| 表格 | `a \| b` | 单元格内转义管道 |

---

::error message="Something went wrong":
  正文会回显在诊断块中。
````

## 开发检查

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
```
