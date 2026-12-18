<script context="module" lang="ts">
  import { convertFileSrc, invoke } from "@tauri-apps/api/core";
  // Several visible episodes can share the same podcast artwork.
  const pending = new Map<string, Promise<string>>();
  function imagePath(url: string) {
    const active = pending.get(url);
    if (active) return active;
    const request = invoke<string>("image", { url }).finally(() => {
      pending.delete(url);
    });
    pending.set(url, request);
    return request;
  }
</script>

<script lang="ts">
  export let url: string;
  let src = "",
    failed = false,
    visible = false,
    ratio = "";
  function observe(node: HTMLElement, link: string) {
    let alive = true,
      requested = false;
    const observer = new IntersectionObserver(
      (entries) => {
        visible = entries[entries.length - 1].isIntersecting;
        if (visible && !requested) {
          requested = true;
          imagePath(link)
            .then((path) => {
              if (alive) src = convertFileSrc(path);
            })
            .catch(() => {
              if (alive) failed = true;
            });
        }
      },
      { rootMargin: "140px" },
    );
    observer.observe(node);
    return {
      destroy() {
        alive = false;
        observer.disconnect();
      },
    };
  }
</script>

{#if url && !failed}
  <div class="photo" use:observe={url} style:--ratio={ratio}>
    {#if visible && src}<img
        {src}
        alt=""
        decoding="async"
        on:load={({ currentTarget }) => {
          const image = currentTarget as HTMLImageElement;
          ratio = image.naturalWidth + " / " + image.naturalHeight;
        }}
        on:error={() => (failed = true)}
      />{/if}
  </div>
{/if}
