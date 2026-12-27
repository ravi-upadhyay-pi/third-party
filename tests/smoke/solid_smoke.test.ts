import assert from "node:assert/strict";
import test from "node:test";
import { createMemo, createRoot, createSignal } from "solid-js";

test("solid-js signals and memos update reactively", () => {
  createRoot((dispose) => {
    const [count, setCount] = createSignal(2);
    const doubled = createMemo(() => count() * 2);

    assert.equal(doubled(), 4);
    setCount(5);
    assert.equal(doubled(), 10);
    dispose();
  });
});
