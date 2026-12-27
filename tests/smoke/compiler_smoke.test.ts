import assert from "node:assert/strict";
import test from "node:test";

test("@solidjs/compiler-wasm32-wasi transforms Solid v2 TSX", async () => {
  // rolldown_test emits ESM (.mjs), while NAPI-RS's compiler.wasi.cjs locates
  // compiler.wasm32-wasi.wasm via CommonJS __dirname.
  (globalThis as { __dirname?: string }).__dirname = import.meta.dirname;
  const { transform } = await import("@solidjs/compiler-wasm32-wasi");

  const result = transform(
    "export function Greeting(props: { name: string }) { return <h1>Hello {props.name}</h1>; }",
    { filename: "Greeting.tsx", generate: "dom" },
  );
  assert.match(result.code, /from "@solidjs\/web"/);
  assert.match(result.code, /_\$template\(`<h1>Hello `\)/);
});
