<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { Download, ExternalLink, RefreshCw } from "@lucide/svelte";
  import { t } from "./i18n";
  import {
    offer,
    checking,
    updateStatus,
    checkUpdate,
    dismissed,
    type Edition,
  } from "./updates";
  export let automatic: boolean;
  export let message: (key: string) => void;
  let version = "",
    edition: Edition | undefined;
  onMount(() => {
    invoke<[string, Edition]>("build_info")
      .then((info) => ([version, edition] = info))
      .catch(() => message("error"));
  });
  $: if ($offer?.download) $dismissed = $offer.version;
  function open(url: string) {
    invoke("external", { url }).catch(() => message("error"));
  }
</script>

<section class="updates">
  <h2>{$t("updates")}</h2>
  <div class="setting">
    <span
      >Lunaris Feed {#if version}v{version}{/if}
      {#if edition}<small>{$t(edition)}</small>{/if}
    </span>
    <button
      type="button"
      class="secondary"
      disabled={$checking}
      on:click={() => checkUpdate(true)}
    >
      <RefreshCw class={$checking ? "spin" : ""} />{$t(
        $checking ? "checking" : "checkUpdate",
      )}
    </button>
  </div>
  <div aria-live="polite">
    {#if !$checking && $offer}
      <div class="release">
        <strong>{$t("available")} · v{$offer.version}</strong>
        {#if $offer.download && edition}
          <p>{$t(edition + "Help")}</p>
        {/if}
        {#if $updateStatus}<p>{$t($updateStatus)}</p>{/if}
        <div class="inline">
          {#if $offer.download}
            <button
              class="primary"
              type="button"
              on:click={() => {
                if ($offer?.download) open($offer.download);
              }}><Download />{$t("getUpdate")}</button
            >
          {/if}
          <button
            type="button"
            on:click={() => {
              if ($offer) open($offer.notes);
            }}><ExternalLink />{$t("releaseNotes")}</button
          >
        </div>
      </div>
    {:else if !$checking && $updateStatus}
      <p class="muted">{$t($updateStatus)}</p>
    {/if}
  </div>
  <label class="setting"
    ><span>{$t("autoCheck")}<small>{$t("autoHint")}</small></span><input
      type="checkbox"
      bind:checked={automatic}
    /></label
  >
</section>

<style>
  .release {
    background: var(--secondary);
    padding: 16px;
    margin: 12px 0;
    border-radius: 6px;
  }
  .release strong {
    color: var(--em);
  }
  .release p {
    margin: 8px 0 12px;
  }
  .setting,
  .inline {
    flex-wrap: wrap;
  }
</style>
