# orionml-wasm

Browser/WebAssembly bindings for [OrionML](https://github.com/UntilMarsAgain/orionml).

```js
import init, { OrionParser } from "orionml-wasm";
await init();

const parser = new OrionParser();
parser.setLinks({ Home: "/wiki/Home" }); // or setLinkResolver(fn)
parser.setTemplates({ card: "::element tag=div class=card:\n  {{body}}\n" }); // or setTemplateResolver(fn)
await parser.addTemplateFromUrl("https://example.com/templates/note.orionml");
parser.registerBlock("badge", ({ args, body }) => `**${args.tone}: ${body}**`);
console.log(parser.renderHtml("[[Home]] ::badge tone=info[]{hi}"));
```

- Links: `setLinks(map)` / `setLinkResolver(fn)` (values are URL strings or `{ url, attributes }`).
- Templates: `setTemplates(map)`, `layerTemplates(map)`, `setTemplateResolver(fn)`, `addTemplateUrl(name, url)`, `addTemplateFromUrl(url)` (values are full source strings or `{ source }` / `{ unreadable }`).
- Blocks: `registerBlock(name, fn)` / `registerBlocks(map)`; callbacks receive `{ name, args, body, inline }` and return OrionML source.
- Render: `render(source)`, `renderHtml(source)`, `renderWithAssets(source, prefix)`.
- Default assets: `defaultCss()` / `defaultJs()` return the embedded stylesheet and browser script; the same files are included as `orionml-wasm/orionml.css` and `orionml-wasm/orionml.js`.

Callbacks are synchronous. Build the npm package from this directory with `npm run build` (requires the `wasm32-unknown-unknown` target and `wasm-bindgen-cli`).
