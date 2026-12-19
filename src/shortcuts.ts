type Key = Pick<
  KeyboardEvent,
  "key" | "ctrlKey" | "altKey" | "metaKey" | "shiftKey"
>;

// Let the WebView handle ordinary typing, focus and navigation within text.
// Only exact app bindings may trigger a command, never Ctrl+Shift+R, etc.
export function shortcut(e: Key, editing: boolean, selected: boolean) {
  const key = e.key.toLowerCase();
  if (e.ctrlKey && !e.altKey && !e.metaKey) {
    if (!e.shiftKey && key === "k") return "search";
    if (!e.shiftKey && key === "r") return "refresh";
    if (!e.shiftKey && selected && ["c", "insert"].includes(key)) return "pass";
    if (editing) {
      if (
        [
          "arrowleft",
          "arrowright",
          "arrowup",
          "arrowdown",
          "home",
          "end",
          "backspace",
          "delete",
          "z",
          "v",
        ].includes(key)
      )
        return "pass";
      if (!e.shiftKey && ["a", "c", "x", "y", "insert"].includes(key))
        return "pass";
    }
    return "block";
  }
  if (e.ctrlKey || e.metaKey || e.altKey) return "block";
  if (key === "escape") return "escape";
  if (
    /^f([1-9]|1[0-9]|2[0-4])$/.test(key) ||
    key.startsWith("browser") ||
    (key === "backspace" && !editing)
  )
    return "block";
  return "pass";
}

export function desktopControls() {
  const cancel = (e: Event) => e.preventDefault();
  // The sidebar uses pointer capture, so it does not need HTML drag-and-drop.
  for (const name of [
    "contextmenu",
    "dragstart",
    "dragover",
    "drop",
    "auxclick",
  ]) {
    window.addEventListener(name, cancel, true);
  }
  window.addEventListener(
    "mousedown",
    (e) => {
      if ([1, 3, 4].includes(e.button)) e.preventDefault();
    },
    true,
  );
  window.addEventListener(
    "wheel",
    (e) => {
      if (e.ctrlKey || e.metaKey) e.preventDefault();
    },
    { passive: false, capture: true },
  );
}
