<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount, onDestroy } from "svelte";
  import {
    ArrowLeft,
    Bookmark,
    Languages,
    ExternalLink,
    Headphones,
    Square,
    LoaderCircle,
    Play,
    Link2,
    Pause,
    Minus,
    Plus,
  } from "@lucide/svelte";
  import { type Article, type Block, errorKey, speak, copyLink } from "./model";
  import Photo from "./Photo.svelte";
  import { t, language } from "./i18n";
  export let item: Article;
  export let play: (a: Article) => void;
  export let pause: () => void;
  export let playingId: number;
  export let back: () => void;
  export let mark: (a: Article, s: string) => void;
  export let message: (s: string) => void;
  let original: Block[] = [],
    translated: Block[] = [],
    show = false,
    full = false,
    loading = true,
    translating = false,
    playing = false,
    size = 21;
  $: data = show ? translated.slice(1) : original;
  $: title = show ? translated[0].value : item.title;
  $: lead = item.image && !data.some((b) => b.kind === "img");
  $: if (playingId) playing = false;
  onMount(() => {
    invoke<[Block[], boolean]>("read", { id: item.id })
      .then((result) => ([original, full] = result))
      .catch((e) => message(errorKey(e)))
      .finally(() => (loading = false));
  });
  function stop() {
    window.speechSynthesis?.cancel();
    playing = false;
  }
  onDestroy(stop);
  async function translate() {
    stop();
    if (translated.length) {
      show = !show;
      return;
    }
    translating = true;
    try {
      translated = await invoke<Block[]>("translate", { id: item.id });
      show = true;
    } catch (e) {
      message(errorKey(e));
    } finally {
      translating = false;
    }
  }
  function listen() {
    pause();
    if (playing) {
      stop();
      return;
    }
    playing = true;
    speak(
      [title, ...data.filter((b) => b.kind !== "img").map((b) => b.value)].join(
        ". ",
      ),
      $language === "pt" ? "pt-BR" : $language,
      () => (playing = false),
      () => {
        playing = false;
        message("speech");
      },
    );
  }
  function external(url: string) {
    invoke("external", { url }).catch((e) => message(errorKey(e)));
  }
</script>

<div class="readerTools">
  <button class="left" on:click={back}><ArrowLeft />{$t("back")}</button>
  <button title="A−" disabled={size <= 16} on:click={() => size--}
    ><Minus /></button
  >
  <button title="A+" disabled={size >= 32} on:click={() => size++}
    ><Plus /></button
  >
  <button disabled={loading || translating} on:click={translate}
    >{#if translating}<LoaderCircle class="spin" />{:else}<Languages />{/if}{$t(
      show ? "original" : "translate",
    )}</button
  >
  <button disabled={loading} on:click={listen}
    >{#if playing}<Square />{:else}<Headphones />{/if}{$t(
      playing ? "stop" : "listen",
    )}</button
  >
  <button
    title={$t(item.saved ? "unsave" : "bookmark")}
    on:click={() => mark(item, "saved")}
    ><Bookmark fill={item.saved ? "currentColor" : "none"} /></button
  >
  {#if item.link}<button
      title={$t("copy")}
      on:click={() => copyLink(item.link, message)}><Link2 /></button
    ><button title={$t("external")} on:click={() => external(item.link)}
      ><ExternalLink /></button
    >{/if}
</div>
<article style:font-size={size + "px"}>
  <div class="kicker">{item.source}</div>
  <h1>{title}</h1>
  <div class="byline">
    {item.author ? item.author + " · " : ""}{new Date(
      item.date * 1000,
    ).toLocaleString($language, { dateStyle: "long", timeStyle: "short" })}
  </div>
  {#if item.audio}
    <button
      class="primary listenEpisode"
      on:click={() => {
        stop();
        play(item);
      }}
    >
      {#if playingId === item.id}<Pause />{$t("pause")}{:else}<Play />{$t(
          "play",
        )}{/if}
    </button>
  {:else if item.media}<button
      class="secondary"
      on:click={() => external(item.media)}><Play />{$t("media")}</button
    >{/if}
  {#if loading}<p class="muted">{$t("reading")}</p>
  {:else}
    {#if !full && !item.audio}<small>{$t("excerpt")}</small>{/if}
    {#if lead}<Photo url={item.image} />{/if}
    {#key show}
      {#each data as block}
        {#if block.kind === "img"}<Photo url={block.value} />
        {:else if block.kind === "h"}<h2>{block.value}</h2>
        {:else}<p class={block.kind}>
            {block.kind === "li" ? "• " : ""}{block.value}
          </p>{/if}
      {/each}
    {/key}
    {#if !data.length && !item.audio}<p>{$t("emptyArticle")}</p>{/if}
    {#if item.link}<button
        class="secondary"
        on:click={() => external(item.link)}
        ><ExternalLink />{$t("external")}</button
      >{/if}
  {/if}
</article>
