import assert from "node:assert/strict";
import test from "node:test";
import { createMemo, createRoot, createSignal, flush } from "solid-js";
import { insert, render as webRender, template } from "@solidjs/web";
import { cleanup, fireEvent, render, screen } from "@solidjs/testing-library";

test("solid-js v2 signals and memos update reactively", () => {
  let setCount!: (value: number) => void;
  let doubled!: () => number;
  const dispose = createRoot((d) => {
    const [count, set] = createSignal(2);
    setCount = set;
    doubled = createMemo(() => count() * 2);
    return d;
  });

  assert.equal(doubled(), 4);
  setCount(5);
  flush();
  assert.equal(doubled(), 10);
  dispose();
});

test("@solidjs/web renders reactive DOM elements", () => {
  const host = document.createElement("div");
  document.body.appendChild(host);
  const [label, setLabel] = createSignal("initial");
  const tmpl = template("<p>");

  const dispose = webRender(() => {
    const p = tmpl();
    insert(p, label);
    return p;
  }, host);

  assert.equal(host.textContent, "initial");
  setLabel("updated");
  flush();
  assert.equal(host.textContent, "updated");

  dispose();
  host.remove();
});

test("@solidjs/testing-library renders, queries, and handles events", () => {
  const [count, setCount] = createSignal(0);
  const tmpl = template("<button type=button>");

  render(() => {
    const button = tmpl() as HTMLButtonElement;
    button.addEventListener("click", () => setCount((n) => n + 1));
    insert(button, () => `Count: ${count()}`);
    return button;
  });

  const button = screen.getByRole("button", { name: "Count: 0" });
  fireEvent.click(button);
  flush();
  assert.equal(screen.getByRole("button").textContent, "Count: 1");
  cleanup();
});
