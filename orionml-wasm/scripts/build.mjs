import { spawnSync } from "node:child_process";
import { copyFileSync, mkdirSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const packageDir = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const repoRoot = resolve(packageDir, "..");
const pkgDir = join(packageDir, "pkg");

function run(command, args) {
  const result = spawnSync(command, args, { cwd: packageDir, stdio: "inherit" });
  if (result.error) throw result.error;
  if (result.status !== 0) process.exit(result.status ?? 1);
}

run("cargo", ["build", "--release", "--target", "wasm32-unknown-unknown", "--locked"]);
run("wasm-bindgen", [
  "--target",
  "web",
  "--out-dir",
  pkgDir,
  join(repoRoot, "target/wasm32-unknown-unknown/release/orionml_wasm.wasm"),
]);

mkdirSync(pkgDir, { recursive: true });
copyFileSync(join(repoRoot, "orionml/assets/orionml.css"), join(pkgDir, "orionml.css"));
copyFileSync(join(repoRoot, "orionml/assets/orionml.js"), join(pkgDir, "orionml.js"));
