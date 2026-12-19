<script context="module" lang="ts">
  import type { Bookmark } from "@lucide/svelte";
  export type MenuAction = {
    label: string;
    icon: typeof Bookmark;
    run: () => void;
  };
</script>

<script lang="ts">
  import { onDestroy, tick } from "svelte";
  import { t } from "./i18n";

  let actions: MenuAction[] = [];
  let panel: HTMLDivElement;
  let previous: HTMLElement | null = null;
  let listeners: AbortController | undefined;

  export function dismiss(restore = false) {
    if (!actions.length) return false;
    listeners?.abort();
    actions = [];
    if (restore) previous?.focus({ preventScroll: true });
    previous = null;
    return true;
  }

  export async function show(event: MouseEvent, entries: MenuAction[]) {
    dismiss();
    if (!entries.length) return;
    const { clientX, clientY } = event;
    previous =
      document.activeElement instanceof HTMLElement
        ? document.activeElement
        : null;
    actions = entries;
    await tick();
    if (!panel || entries !== actions) return;
    panel.style.left =
      Math.max(6, Math.min(clientX, innerWidth - panel.offsetWidth - 6)) + "px";
    panel.style.top =
      Math.max(6, Math.min(clientY, innerHeight - panel.offsetHeight - 6)) +
      "px";
    panel.querySelector("button")?.focus({ preventScroll: true });
    listeners = new AbortController();
    const options = { capture: true, signal: listeners.signal };
    const outside = (e: Event) => {
      if (!(e.target instanceof Node && panel?.contains(e.target))) dismiss();
    };
    for (const name of ["pointerdown", "focusin", "scroll"]) {
      window.addEventListener(name, outside, options);
    }
    for (const name of ["blur", "resize"]) {
      window.addEventListener(name, () => dismiss(), {
        signal: listeners.signal,
      });
    }
  }

  export function handleKey(e: KeyboardEvent) {
    if (!actions.length) return false;
    if (e.key === "Escape" || e.key === "Tab") {
      dismiss(true);
    } else if (["Home", "End", "ArrowUp", "ArrowDown"].includes(e.key)) {
      const buttons = Array.from(panel.querySelectorAll("button"));
      const index = buttons.findIndex((b) => b === document.activeElement);
      const next =
        e.key === "Home"
          ? 0
          : e.key === "End"
            ? buttons.length - 1
            : (index + (e.key === "ArrowUp" ? -1 : 1) + buttons.length) %
              buttons.length;
      buttons[next]?.focus();
    } else {
      if (e.ctrlKey || e.altKey || e.metaKey) dismiss(true);
      return false;
    }
    e.preventDefault();
    return true;
  }
  onDestroy(() => listeners?.abort());
</script>

{#if actions.length}
  <div class="context" role="menu" aria-label={$t("actions")} bind:this={panel}>
    {#each actions as action}
      <button
        role="menuitem"
        tabindex="-1"
        on:click={() => {
          dismiss(true);
          action.run();
        }}
      >
        <svelte:component this={action.icon} />
        {$t(action.label)}
      </button>
    {/each}
  </div>
{/if}

<style>
  .context {
    position: fixed;
    z-index: 12;
    padding: 5px;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--surface);
    box-shadow: 0 4px 16px #0001;
    min-width: 190px;
    max-height: calc(100vh - 12px);
    overflow: auto;
  }
  button {
    display: flex;
    width: 100%;
    justify-content: flex-start;
    font-size: 13px;
    padding: 8px 12px;
    gap: 11px;
  }
  button :global(svg) {
    color: var(--faint);
  }
  button:hover,
  button:focus-visible {
    outline: none;
    background: var(--active);
    color: var(--em);
  }
</style>
