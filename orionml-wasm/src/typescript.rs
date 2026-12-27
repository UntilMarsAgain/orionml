//! TypeScript declarations appended to the generated `.d.ts` file.

use wasm_bindgen::prelude::*;

#[wasm_bindgen(typescript_custom_section)]
const TS_TYPES: &'static str = r#"
export interface LinkInfo {
  url: string;
  attributes?: Record<string, string>;
}
export type LinkCallback = (target: string) => string | LinkInfo | null | undefined;
export type TemplatePageValue =
  | string
  | { source: string }
  | { unreadable?: string; error?: string; reason?: string }
  | null;
export type TemplateResolver = (name: string) => TemplatePageValue;
export interface HostBlockCall {
  name: string;
  args: Record<string, string>;
  body: string;
  inline: boolean;
}
export type HostBlockCallback = (call: HostBlockCall) => string | { source: string } | null | undefined;
export interface RenderAsset {
  kind: "css" | "js";
  hash: string;
  content: string;
  fileName: string;
}
export interface RenderOutlineEntry {
  level: number;
  text: string;
  id: string | null;
}
export interface RenderFeatures {
  highlight: boolean;
  math: boolean;
  mermaid: boolean;
  icons: boolean;
}
export interface RenderProblems {
  unknown: number;
  misused: number;
}
export interface RenderResult {
  html: string;
  htmlWithStyles: string;
  styles: string[];
  scripts: string[];
  assets: RenderAsset[];
  outline: RenderOutlineEntry[];
  features: RenderFeatures;
  problems: RenderProblems;
}
"#;
