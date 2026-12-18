export type SidebarMove =
  | { type: "reorder"; id: number; target: number }
  | { type: "move_feed"; id: number; category: number | null };

// Pointer capture keeps local moves independent of Tauri's OS file drop handler.
export function sidebarDrag(
  sidebar: HTMLElement,
  commit: (move: SidebarMove) => void,
) {
  const list = sidebar.querySelector<HTMLElement>(".folders")!;
  let cancel: (() => void) | undefined;
  let suppressClick = false;

  function click(event: MouseEvent) {
    if (suppressClick && event.detail) {
      event.preventDefault();
      event.stopPropagation();
    }
    suppressClick = false;
  }

  function start(event: PointerEvent) {
    if (event.button !== 0 || !event.isPrimary || event.pointerType === "touch")
      return;
    suppressClick = false;
    const button = (event.target as Element).closest<HTMLElement>(
      "[data-move]",
    );
    if (!button || !list.contains(button)) return;
    const source = button;
    const origin = source.closest<HTMLElement>("[data-group]")!;
    const group = Number(origin.dataset.group);
    const feed = source.dataset.move === "feed";
    const id = feed ? Number(source.dataset.feed) : group;
    if (!id) return;

    const pointer = event.pointerId;
    source.setPointerCapture(pointer);
    const listeners = new AbortController();
    const options = { signal: listeners.signal };
    let x = event.clientX,
      y = event.clientY;
    let preview: HTMLElement | undefined;
    let target: HTMLElement | null = null;
    let frame = 0;

    function locate() {
      const hit = document.elementFromPoint(x, y);
      let next = hit?.closest<HTMLElement>("[data-group]") ?? null;
      if (!feed && (hit === list || next?.dataset.group === "0")) {
        // The blank space below the last category is a valid final slot.
        const categories = list.querySelectorAll<HTMLElement>(
          "[data-group]:not([data-group='0'])",
        );
        next = categories[categories.length - 1];
      }
      if (
        !next ||
        !sidebar.contains(next) ||
        Number(next.dataset.group) === group
      )
        next = null;
      if (target === next) return;
      target?.classList.remove("drop-into", "drop-after", "drop-before");
      target = next;
      if (target) {
        const after =
          origin.compareDocumentPosition(target) &
          Node.DOCUMENT_POSITION_FOLLOWING;
        target.classList.add(
          feed ? "drop-into" : after ? "drop-after" : "drop-before",
        );
      }
    }

    function scrollEdge() {
      frame = 0;
      const bounds = list.getBoundingClientRect();
      if (
        x < bounds.left ||
        x > bounds.right ||
        y < bounds.top ||
        y > bounds.bottom
      )
        return;
      const delta =
        Math.max(0, y - bounds.bottom + 28) - Math.max(0, bounds.top + 28 - y);
      if (!delta) return;
      const old = list.scrollTop;
      list.scrollTop += Math.sign(delta) * Math.ceil(Math.abs(delta) / 4);
      if (list.scrollTop !== old) {
        locate();
        frame = requestAnimationFrame(scrollEdge);
      }
    }

    function move(e: PointerEvent) {
      if (e.pointerId !== pointer) return;
      x = e.clientX;
      y = e.clientY;
      if (!preview) {
        if (Math.hypot(x - event.clientX, y - event.clientY) < 5) return;
        suppressClick = true;
        sidebar.classList.add("moving");
        if (feed && group) sidebar.classList.add("can-unassign");
        (feed ? source : origin).classList.add("drag-source");
        preview = document.createElement("div");
        preview.className = "drag-label";
        preview.textContent = source.querySelector("span")?.textContent ?? "";
        sidebar.append(preview);
      }
      preview.style.transform = `translate(${x + 14}px,${y + 10}px)`;
      locate();
      if (!frame) frame = requestAnimationFrame(scrollEdge);
    }

    function stop() {
      listeners.abort();
      cancel = undefined;
      if (source.hasPointerCapture(pointer))
        source.releasePointerCapture(pointer);
      if (!preview) return;
      cancelAnimationFrame(frame);
      preview.remove();
      sidebar.classList.remove("moving", "can-unassign");
      (feed ? source : origin).classList.remove("drag-source");
      target?.classList.remove("drop-into", "drop-after", "drop-before");
    }

    source.addEventListener("pointermove", move, options);
    source.addEventListener(
      "pointerup",
      (e) => {
        if (e.pointerId !== pointer) return;
        if (preview) move(e);
        stop();
        if (!target) return;
        const destination = Number(target.dataset.group);
        commit(
          feed
            ? { type: "move_feed", id, category: destination || null }
            : { type: "reorder", id, target: destination },
        );
      },
      options,
    );
    source.addEventListener("lostpointercapture", stop, options);
    window.addEventListener("blur", stop, options);
    window.addEventListener(
      "keydown",
      (e) => {
        if (e.key === "Escape") {
          e.stopPropagation();
          stop();
        }
      },
      { ...options, capture: true },
    );
    cancel = stop;
  }

  sidebar.addEventListener("pointerdown", start);
  sidebar.addEventListener("click", click, true);
  return {
    destroy() {
      cancel?.();
      sidebar.removeEventListener("pointerdown", start);
      sidebar.removeEventListener("click", click, true);
    },
  };
}
