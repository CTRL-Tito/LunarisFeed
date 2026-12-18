<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import {
    X,
    Trash2,
    ArrowUp,
    ArrowDown,
    LoaderCircle,
    Star,
    Bell,
  } from "@lucide/svelte";
  import { change, errorKey, type Library } from "./model";
  import { t } from "./i18n";
  export let lib: Library;
  export let mode: string;
  export let id: number;
  export let preset: string;
  export let close: () => void;
  export let done: (next?: number, deleted?: boolean) => Promise<void>;
  export let message: (s: string) => void;
  let dialog: HTMLDialogElement;
  const feed = lib.feeds.find((f) => f.id === id);
  const cat = lib.categories.find((c) => c.id === id);
  const isCat = mode === "category";
  const target = isCat ? cat : feed;
  let name = target?.name ?? "",
    notify = target?.notify ?? false,
    favorite = feed?.favorite ?? false,
    category = feed?.category ?? null;
  let url = feed?.url ?? preset,
    confirm = false,
    busy = false,
    remember = false,
    error = "";
  onMount(() => dialog.showModal());
  async function finish(hide: boolean) {
    try {
      if (remember) {
        lib.prefs.close = hide ? "hide" : "quit";
        await change({ type: "settings", prefs: lib.prefs });
      }
      await invoke("finish", { hide });
      close();
    } catch (e) {
      error = errorKey(e);
    }
  }
  async function save() {
    busy = true;
    error = "";
    try {
      if (confirm) {
        await change({ type: "delete", id, feed: !isCat });
        await done(undefined, true);
      } else if (isCat) {
        await change({ type: "category", id, name, notify });
        await done();
      } else if (!id || url.trim() !== feed?.url) {
        const sub = {
          name,
          notify,
          favorite,
          category,
          url: /^https?:\/\//i.test(url.trim())
            ? url.trim()
            : "https://" + url.trim(),
        };
        const next = await invoke<number>("subscribe", {
          sub,
          edit: id || null,
        });
        await done(next);
      } else {
        await change({ type: "feed", id, name, notify, favorite, category });
        await done();
      }
    } catch (e) {
      error = errorKey(e);
    } finally {
      busy = false;
    }
  }
  async function move(up: boolean) {
    try {
      await change({ type: "move", id, up });
      await done();
    } catch (e) {
      message(errorKey(e));
    }
  }
</script>

<dialog bind:this={dialog} on:cancel|preventDefault={() => !busy && close()}>
  <button class="dismiss" disabled={busy} title={$t("close")} on:click={close}
    ><X /></button
  >
  {#if mode === "close"}
    <h2>{$t("closeQuestion")}</h2>
    <p>{$t("closeMessage")}</p>
    <label class="inline"
      ><input type="checkbox" bind:checked={remember} />{$t("remember")}</label
    >
    <div class="actions">
      <button class="secondary" on:click={() => finish(false)}
        >{$t("quit")}</button
      ><button class="primary" on:click={() => finish(true)}
        >{$t("hide")}</button
      >
    </div>
  {:else}
    <h2>
      {$t(
        isCat ? (id ? "editCategory" : "newCategory") : id ? "editFeed" : "add",
      )}
    </h2>
    <form on:submit|preventDefault={save}>
      {#if confirm}<p>{$t(isCat ? "removeCategory" : "removeFeed")}</p>
      {:else}
        {#if !isCat}
          {#if feed?.failed}
            <div class="failure" role="status">
              <strong>{$t("failed")} · {feed.failures}×</strong>
              <p>{$t(feed.failure || "network")}</p>
              {#if feed.checked}<small
                  >{$t("lastSuccess")}
                  {new Date(feed.checked * 1000).toLocaleString(
                    lib.prefs.language,
                  )}</small
                >{/if}
            </div>
          {/if}
          <label class="field"
            >{$t("url")}<input
              required
              placeholder="site.com.br"
              maxlength="4096"
              bind:value={url}
            /><small>{$t("discoveryHint")}</small></label
          >{/if}
        <label class="field"
          >{$t("name")}<input
            required={isCat || !!id}
            maxlength="150"
            bind:value={name}
            placeholder={isCat || id ? "" : $t("optional")}
          /></label
        >
        {#if !isCat}
          <label class="field"
            >{$t("category")}<select bind:value={category}
              ><option value={null}>{$t("none")}</option
              >{#each lib.categories as c}<option value={c.id}>{c.name}</option
                >{/each}</select
            ></label
          >
          <label class="check"
            ><Star />{$t("favorite")}<input
              type="checkbox"
              bind:checked={favorite}
            /></label
          >
        {:else if id}
          <div class="inline">
            <button
              class="secondary"
              type="button"
              disabled={lib.categories[0]?.id === id}
              on:click={() => move(true)}><ArrowUp />{$t("up")}</button
            ><button
              class="secondary"
              type="button"
              disabled={lib.categories.at(-1)?.id === id}
              on:click={() => move(false)}><ArrowDown />{$t("down")}</button
            >
          </div>
        {/if}
        <label class="check"
          ><Bell />{$t("notify")}<input
            type="checkbox"
            bind:checked={notify}
          /></label
        >
      {/if}
      <div class="actions">
        {#if id && !confirm}<button
            class="danger left"
            type="button"
            title={$t("delete")}
            on:click={() => (confirm = true)}><Trash2 /></button
          >{/if}
        <button type="button" disabled={busy} on:click={close}
          >{$t("cancel")}</button
        >
        <button type="submit" class="primary" disabled={busy}
          >{#if busy}<LoaderCircle class="spin" />{/if}{$t(
            confirm ? "delete" : isCat || id ? "save" : "add",
          )}</button
        >
      </div>
    </form>
  {/if}
  {#if error}<p class="danger" role="alert">{$t(error)}</p>{/if}
</dialog>
