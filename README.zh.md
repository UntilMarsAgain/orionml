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
- 纯 HTML 渲染：渲染阶段读取展开后的树，支持宿主提供内部链接解析，并把页面资源、大纲、特性与问题计数收集到 `Rendered` 产物中。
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
- 内置元模板：`element`、`style`、`text`、`inline`、`if`、`each`、`rows`、`problem`、`guard` 与 `variants`。
- 诊断框区分未知块（`mdpp-template--unknown`）与用法问题（`mdpp-template--problem`），并回显模板名与解析后的参数。
- 为未注册模板生成错误节点。
- 事务性 `guard` 块、结构化 `problem` 诊断，以及 choice/theme `variants` 分组。
- 可配置的递归展开深度上限（默认 64）。

### 内置标准模板

基于元模板实现的文档与百科组件：

- 以 OrionML 模板页形式写在 `orionml/stdlib/*.orionml` 中，并通过 `include_dir` 在编译期嵌入，运行时不访问文件系统。
- 提示框：`callout`、`note`、`tip`、`warning`、`danger`、`error`（支持静态与可折叠形态）。
- 排版布局：`aside`、`banner`、`hatnote`、`quote`、`title`、`small`、`signature`、`indent`、`fold`、`flatlist`。
- 集合与导航：`columns`、`fields`、`tabs`、`theme`、`navbox`。
- 每个模板页自带 `::css` 块；重复调用时由渲染收集器按内容去重，只登记一份样式。
- 标准浏览器资源：`orionml.css`（基础、显式深浅主题、内容/媒体、代码行号与公式样式）和 `orionml.js`（变体/标签页、变体延迟资源、导航框、主题跟随、代码行号/高亮，以及可选的 Mermaid/KaTeX/highlight.js 集成），`--full` 输出会自动内嵌。

### 内置内容与资源块

- `::code`：语言 class、行号提示、起始行、强调行范围、折叠与源码链接。
- `::mermaid` 与 `::math`：原始图表与行间公式块，交由前端渲染。
- `::demo`：渲染正文并把生成的 HTML 作为转义后的源码展示。
- `::image`、`::video`、`::audio`：受校验的媒体地址、尺寸上限、图注与行内图片。
- `::css` 与 `::js`：页级样式与脚本收集，支持占位符替换、内容净化、脚本闭合转义与去重。
- `::html`：白名单净化的受控 HTML，支持 `<markdown>` 插槽（嵌套上限 8 层）；显式 `js` 模式会把脚本抽取为页面资源。
- `::disclose`：标准模板共用的原生 `<details>`/静态披露原语。
- `::includeonly` / `::noinclude`：根据当前是否处于模板页展开语境，控制正文只在模板内或直接页面渲染时显示。
- `::ignore-heading`：包裹标题并让这些标题不进入文档大纲。
- 资源收集：`Rendered` 包含 `html`、`assets`、`styles`、`scripts`、`outline`、`features` 与 `problems`；样式、脚本和资源会去重，变体组可以输出延迟 CSS/JS 占位符。

### 模板页

- 提供 `TemplateSource` / `TemplatePage` / `TemplatePages` 接口，页名会归一化（`template:` 前缀、大小写不敏感）；支持显式 `::template:名称` 调用。
- 模板递归统一使用全局 `max_depth` 限制，超限时输出明确的块嵌套诊断框。
- `MemoryTemplates` 可用于宿主页面与测试；`Parser::set_templates` 替换模板来源，`Parser::layer_templates` / `Parser::with_templates` 可把宿主页面叠加在内置标准库之前。
- 原生块与元模板始终优先于模板页；`::css` / `::js` / `::html` 的 `src=` 可读取模板页源码。
- 所有模板占位符（`{{name}}`、`{{?name}}`、`{{@name}}`、`{{?@name}}`）统一通过词法作用域晚绑定；展开后执行块级/行内形态对齐与递归深度限制。
- `{{body}}` 作为携带调用处词法环境的源码文本晚绑定传入，正文内容不会被模板参数遮蔽。

### 内置元模板

- `::element`：白名单标签与受控属性包装器，支持 `tag`、`class`、`inline` 及表格/按钮属性。
- `::style`：统一的受控样式盒子，支持经过校验的颜色、尺寸、圆角、紧凑模式、自定义 CSS 变量及 `-bg`/`-fg` 自动对比色。
- `::text`：只做 HTML 转义的字面文本输出。
- `::inline`：单段行内 Markdown 解析，不产生 `<p>` 外壳。
- `::if`：`[then]` / `[else]` 条件分支，支持存在性、定义性、空值、相等、前缀、真值、yes/no、取反及局部作用域条件。
- `::each`：按 `[标签]` 分节重复模板，支持子作用域、项元数据、过滤、数量与内容校验以及类型模板。
- `::rows`：按竖线拆分单元格的重复模板，支持 `max`、行元数据和行模板。
- `::problem`：产生带 `name=` / `why=` 的诊断错误，不回显正文。
- `::guard`：事务容器；子树出现错误时丢弃全部内容并只留下一个错误节点。
- `::variants`：交互分组原语，支持 `choice` 标签页与 `theme` 主题面板的 DOM 协议。

### HTML 渲染与命令行

- 文本与属性 HTML 转义，URL 百分号编码并保留已有的 `%XX` 序列。
- 根据节点在树中的位置决定行内或块级错误展示。
- 站外链接文字包裹与默认样式表中的 SVG mask 图标。
- wiki 链接解析接口及缺失链接回退形态。
- 默认样式表包含深浅色变量、基础排版、表格、列表、引用块、代码块、站外链接、wiki 链接、数学、媒体、组件块与诊断样式。
- 白名单 HTML 净化，支持安全 URL 协议、逐标签属性白名单以及 `target="_blank"` 链接加固。
- 脚本与样式资源：内联或外链模式、按内容哈希命名资源、变体作用域延迟资源以及页面级资源拼装。
- 命令行选项：
  - `-f`、`--full`：输出包含内嵌默认样式表/脚本以及已收集页面样式与脚本的完整 HTML 文档。页面标题优先取第一个一级标题，并包含 `<noscript>` 降级样式。按需挂载外部 CDN 运行时资源：数学公式使用 KaTeX CSS/JS，图表使用 Mermaid JS，带语言标记的代码块使用 highlight.js JS 与深浅两套主题。
  - `-o`、`--output <FILE>`：写入文件（`-` 表示标准输出）。
  - `--link-prefix <PATH>`：把 `[[target]]` 解析为 `PATH + target`。
  - `--template-dir <DIR>`：从 `DIR` 加载自定义 `*.orionml` 模板页（可重复，叠加在内置标准库之上）。
  - `--external-script <cdn|none>`：控制 `--full` 输出是否挂载外部 CDN 运行时脚本（默认 `cdn`）。
  - `-D`、`--define <NAME=VALUE>`：为 `{{NAME}}` 定义根全局变量。
  - `-h`、`--help`；`-V`、`--version`；`--` 结束选项解析。
- 支持标准输入或一个或多个文件；多个文件会在解析前拼接。
- 退出码：`0` 成功，`1` 运行/I/O/定义错误，`2` 命令行参数错误。

## 工作区结构

```text
orionml/       库 crate：解析器、语法树、展开与渲染器
orionml/stdlib/ 编译期嵌入的标准模板页（`*.orionml`，通过 include_dir 引入）
orionml-cli/   二进制 crate：`orionml` 命令行前端与默认 CSS
examples/      示例 OrionML 文档与自定义模板页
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

# 加载自定义模板页并渲染模板页示例
orionml --full --template-dir examples/templates examples/template-demo.orionml -o examples/template-demo.html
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

::problem name=example why="Something went wrong":
````

## 开发检查

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
```
