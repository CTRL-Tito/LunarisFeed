import test from "node:test";
import assert from "node:assert/strict";
import { shortcut } from "../src/shortcuts.ts";

const ctrl = { ctrlKey: true };
const shifted = { ...ctrl, shiftKey: true };

test("only exact app shortcuts trigger app actions", () => {
  for (const editing of [false, true]) {
    assert.equal(shortcut({ key: "k", ...ctrl }, editing, false), "search");
    assert.equal(shortcut({ key: "R", ...ctrl }, editing, false), "refresh");
    assert.equal(shortcut({ key: "Escape" }, editing, false), "escape");
    for (const key of ["k", "r", "i", "c", "j", "p", "s"]) {
      assert.equal(shortcut({ key, ...shifted }, editing, true), "block");
    }
  }
});

test("browser commands stay disabled even in a settings field", () => {
  for (const editing of [false, true]) {
    for (const key of ["p", "f", "o", "s", "w", "u", "l", "t", "n", "+", "-", "0"]) {
      assert.equal(shortcut({ key, ...ctrl }, editing, false), "block");
    }
    for (const key of ["F3", "F5", "F11", "F12", "BrowserBack", "BrowserForward"]) {
      assert.equal(shortcut({ key }, editing, false), "block");
    }
    assert.equal(shortcut({ key: "ArrowLeft", altKey: true }, editing, false), "block");
  }
});

test("typing, editing, copying selected text and focus navigation still work", () => {
  for (const key of ["a", "c", "x", "v", "y", "z", "ArrowLeft", "Backspace"]) {
    assert.equal(shortcut({ key, ...ctrl }, true, false), "pass");
  }
  assert.equal(shortcut({ key: "c", ...ctrl }, false, true), "pass");
  assert.equal(shortcut({ key: "v", ...ctrl }, false, false), "block");
  assert.equal(shortcut({ key: "Backspace" }, false, false), "block");
  for (const key of ["A", " ", "Tab", "Enter", "PageDown", "ArrowDown"]) {
    assert.equal(shortcut({ key }, false, false), "pass");
  }
});
