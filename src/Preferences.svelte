<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { Download, Upload, Trash2, Check } from "@lucide/svelte";
  import { change, errorKey, type Prefs } from "./model";
  import { t } from "./i18n";
  import Updates from "./Updates.svelte";
  export let prefs: Prefs;
  export let saved: () => Promise<void>;
  export let transfer: (load: boolean) => void;
  export let message: (s: string) => void;
  let draft = { ...prefs },
    key = "",
    stored = false,
    busy = false;
  let minutes = String(prefs.minutes);
  async function check(provider: string) {
    key = "";
    stored = false;
    try {
      const result = await invoke<boolean>("api_key", { provider, key: null });
      if (draft.provider === provider) stored = result;
    } catch (e) {
      message(errorKey(e));
    }
  }
  $: void check(draft.provider);
  async function save() {
    busy = true;
    try {
      if (key.trim())
        await invoke("api_key", { provider: draft.provider, key });
      await change({
        type: "settings",
        prefs: { ...draft, dark: prefs.dark, minutes: Number(minutes) },
      });
      await saved();
      message("done");
    } catch (e) {
      message(errorKey(e));
    } finally {
      busy = false;
    }
  }
  async function remove() {
    try {
      await invoke("api_key", { provider: draft.provider, key: "" });
      stored = false;
      key = "";
    } catch (e) {
      message(errorKey(e));
    }
  }
</script>

<form class="preferences" on:submit|preventDefault={save}>
  <h1>{$t("settings")}</h1>
  <Updates bind:automatic={draft.auto_updates} {message} />
  <h2>{$t("general")}</h2>
  <label class="setting"
    >{$t("language")}<select bind:value={draft.language}
      ><option value="pt">Português</option><option value="en">English</option
      ><option value="es">Español</option></select
    ></label
  >
  <label class="setting"
    >{$t("minutes")}<input
      inputmode="numeric"
      pattern="[0-9]+"
      required
      maxlength="5"
      value={minutes}
      on:input={(e) => {
        minutes = e.currentTarget.value = e.currentTarget.value.replace(
          /\D/g,
          "",
        );
      }}
    /></label
  >
  <label class="setting"
    >{$t("onClose")}<select bind:value={draft.close}
      >{#each ["ask", "quit", "hide"] as value}<option {value}
          >{$t(value)}</option
        >{/each}</select
    ></label
  >
  <label class="setting"
    ><span>{$t("all")}<small>{$t("alerts")}</small></span><input
      type="checkbox"
      bind:checked={draft.notify}
    /></label
  >
  <h2>{$t("translationTitle")}</h2>
  <label class="setting"
    >{$t("provider")}<select bind:value={draft.provider}
      ><option value="google">Google Cloud Translation</option><option
        value="deepl">DeepL</option
      ></select
    ></label
  >
  <div class="setting">
    <label for="api"
      >{$t("key")}{#if stored}<small>{$t("stored")}</small>{/if}</label
    >
    <div class="inline">
      <input
        id="api"
        type="password"
        autocomplete="off"
        bind:value={key}
        placeholder={stored ? "••••••••••" : $t("key")}
      />{#if stored}<button type="button" title={$t("delete")} on:click={remove}
          ><Trash2 /></button
        >{/if}
    </div>
  </div>
  <p class="muted">{$t("keyInfo")}</p>
  <div class="inline">
    <button
      type="submit"
      class="primary"
      disabled={busy || Number(minutes) < 1 || Number(minutes) > 10080}
      ><Check />{$t("save")}</button
    >
  </div>
  <h2>OPML</h2>
  <div class="inline">
    <button type="button" class="secondary" on:click={() => transfer(true)}
      ><Download />{$t("import")}</button
    ><button type="button" class="secondary" on:click={() => transfer(false)}
      ><Upload />{$t("export")}</button
    >
  </div>
</form>
