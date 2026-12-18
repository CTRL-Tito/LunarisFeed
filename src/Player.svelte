<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { tick } from "svelte";
  import {
    Play,
    Pause,
    RotateCcw,
    RotateCw,
    Volume2,
    VolumeX,
    X,
    AudioLines,
    LoaderCircle,
    RefreshCw,
  } from "@lucide/svelte";
  import { t } from "./i18n";
  import type { Article } from "./model";
  import Photo from "./Photo.svelte";

  export let playingId = 0;
  let current: Article | null = null;
  let audio: HTMLAudioElement;
  let position = 0,
    length = 0,
    speed = 1,
    volume = 1,
    muted = false;
  let waiting = false,
    failed = false;
  let generation = 0;
  let pending = Promise.resolve();
  const rates = [1, 1.25, 1.5, 1.75, 2, 0.75];
  function clock(value: number) {
    if (!Number.isFinite(value)) return "0:00";
    const total = Math.floor(value),
      h = Math.floor(total / 3600),
      m = Math.floor(total / 60) % 60;
    return (
      (h ? h + ":" + String(m).padStart(2, "0") : String(m)) +
      ":" +
      String(total % 60).padStart(2, "0")
    );
  }
  export function pause() {
    audio?.pause();
  }
  function resume() {
    const id = generation;
    void audio.play().catch((error) => {
      if (id !== generation || error?.name === "AbortError") return;
      failed = true;
      waiting = false;
      playingId = 0;
    });
  }
  function reset() {
    generation++;
    if (audio) {
      audio.pause();
      audio.removeAttribute("src");
      audio.load();
    }
    playingId = 0;
    position = 0;
    length = 0;
    waiting = false;
    failed = false;
  }
  function close() {
    reset();
    current = null;
    pending = pending.then(() => invoke<void>("stop_episode")).catch(() => {});
  }
  export function toggle(item: Article) {
    window.speechSynthesis?.cancel();
    if (current?.id === item.id && !failed) {
      if (!audio?.hasAttribute("src")) return;
      if (!audio.paused) audio.pause();
      else resume();
      return;
    }
    reset();
    current = item;
    waiting = true;
    const id = generation;
    pending = pending
      .then(async () => {
        await tick();
        if (id !== generation) return;
        const source = await invoke<string>("play_episode", { id: item.id });
        if (id !== generation) return;
        audio.src = source;
        audio.volume = volume;
        audio.muted = muted;
        audio.defaultPlaybackRate = speed;
        audio.playbackRate = speed;
        resume();
      })
      .catch(() => {
        if (id === generation) {
          failed = true;
          waiting = false;
        }
      });
  }
  function seek(seconds: number) {
    if (!length) return;
    audio.currentTime = Math.max(0, Math.min(length, seconds));
    position = audio.currentTime;
  }
  function rate() {
    speed = rates[(rates.indexOf(speed) + 1) % rates.length];
    audio.playbackRate = speed;
  }
</script>

{#if current}
  <section class="player" aria-label={$t("podcast")}>
    <audio
      bind:this={audio}
      preload="none"
      on:play={() => {
        playingId = current?.id ?? 0;
      }}
      on:playing={() => (waiting = false)}
      on:waiting={() => (waiting = true)}
      on:pause={() => {
        playingId = 0;
        waiting = false;
      }}
      on:ended={() => {
        playingId = 0;
        waiting = false;
      }}
      on:canplay={() => (waiting = false)}
      on:error={() => {
        if (audio?.hasAttribute("src")) {
          failed = true;
          waiting = false;
          playingId = 0;
        }
      }}
      on:durationchange={() =>
        (length = Number.isFinite(audio.duration) ? audio.duration : 0)}
      on:timeupdate={() => (position = audio.currentTime)}
    ></audio>
    <div class="track">
      <div class="cover">
        <AudioLines />{#if current.image}{#key current.image}<Photo
              url={current.image}
            />{/key}{/if}
      </div>
      <div class="label">
        <strong title={current.title}>{current.title}</strong><small
          >{current.source}</small
        >
      </div>
    </div>
    <div class="transport">
      <button
        disabled={!length}
        title={$t("rewind")}
        aria-label={$t("rewind")}
        on:click={() => seek(position - 15)}
        ><RotateCcw /><span>15</span></button
      >
      <button
        class="play"
        aria-label={$t(failed ? "retry" : playingId ? "pause" : "play")}
        title={$t(failed ? "retry" : playingId ? "pause" : "play")}
        on:click={() => current && toggle(current)}
      >
        {#if failed}<RefreshCw />{:else if waiting}<LoaderCircle
            class="spin"
          />{:else if playingId}<Pause fill="currentColor" />{:else}<Play
            fill="currentColor"
          />{/if}
      </button>
      <button
        disabled={!length}
        title={$t("forward")}
        aria-label={$t("forward")}
        on:click={() => seek(position + 15)}><RotateCw /><span>15</span></button
      >
    </div>
    {#if failed}
      <span class="error" role="alert">{$t("audioError")}</span>
    {:else}
      <div class="timeline">
        <span>{clock(position)}</span>
        <input
          aria-label={$t("position")}
          type="range"
          min="0"
          step="1"
          max={length || 1}
          disabled={!length}
          value={position}
          on:input={(e) => seek(e.currentTarget.valueAsNumber)}
          style:--progress={(length ? (position / length) * 100 : 0) + "%"}
        />
        <span>{length ? clock(length) : "–:––"}</span>
      </div>
    {/if}
    <div class="extras">
      <button title={$t("speed")} on:click={rate}>{speed}×</button>
      <button
        title={$t("mute")}
        aria-label={$t("mute")}
        aria-pressed={muted}
        on:click={() => (audio.muted = muted = !muted)}
        >{#if muted || !volume}<VolumeX />{:else}<Volume2 />{/if}</button
      >
      <input
        class="volume"
        aria-label="Volume"
        type="range"
        min="0"
        max="1"
        step="0.01"
        value={volume}
        style:--progress={(muted ? 0 : volume * 100) + "%"}
        on:input={(e) => {
          audio.muted = muted = false;
          audio.volume = volume = e.currentTarget.valueAsNumber;
        }}
      />
      <button title={$t("close")} aria-label={$t("close")} on:click={close}
        ><X /></button
      >
    </div>
  </section>
{/if}

<style>
  .player {
    grid-column: 1/-1;
    display: grid;
    grid-template-columns: minmax(170px, 26%) auto minmax(120px, 1fr) auto;
    align-items: center;
    gap: clamp(10px, 1.8vw, 32px);
    padding: 13px 22px;
    background: var(--surface);
    border-top: 1px solid var(--border);
  }
  .track,
  .transport,
  .extras,
  .timeline {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }
  .cover {
    position: relative;
    width: 46px;
    height: 46px;
    flex: none;
    display: grid;
    place-items: center;
    color: var(--em);
    background: var(--active);
    border-radius: 5px;
  }
  .cover :global(.photo) {
    position: absolute;
    inset: 0;
  }
  .label {
    min-width: 0;
  }
  strong,
  small {
    display: block;
    white-space: nowrap;
    text-overflow: ellipsis;
    overflow: hidden;
  }
  strong {
    font: 550 17px/1.4 var(--serif);
    letter-spacing: -0.02em;
  }
  .transport {
    gap: 4px;
  }
  .transport button {
    position: relative;
    width: 36px;
    height: 36px;
  }
  .transport button:not(.play) :global(svg) {
    width: 24px;
    height: 24px;
    stroke-width: 1.3;
  }
  .transport span {
    position: absolute;
    font:
      600 9px "DM Sans Variable",
      sans-serif;
    top: 13px;
  }
  .transport .play {
    background: var(--accent);
    color: var(--on);
    border-radius: 6px;
    width: 39px;
    height: 39px;
  }
  .timeline {
    font-size: 12px;
    color: var(--faint);
    font-variant-numeric: tabular-nums;
  }
  .extras {
    gap: 2px;
    font-size: 13px;
  }
  input[type="range"] {
    appearance: none;
    margin: 0;
    padding: 0;
    width: 100%;
    min-width: 0;
    height: 22px;
    background: linear-gradient(
        to right,
        var(--accent) var(--progress),
        var(--border) var(--progress)
      )
      center / 100% 4px no-repeat;
    border: 0;
    cursor: pointer;
  }
  input[type="range"]::-webkit-slider-thumb {
    appearance: none;
    width: 11px;
    height: 11px;
    border-radius: 50%;
    background: var(--accent);
  }
  input[type="range"].volume {
    width: 70px;
    margin-right: 10px;
  }
  .error {
    font-size: 13px;
    color: var(--em);
  }
  @media (max-width: 960px) {
    .player {
      padding: 11px 14px;
      gap: 8px;
    }
    .extras .volume {
      display: none;
    }
    .cover {
      width: 37px;
      height: 37px;
    }
    .timeline {
      gap: 5px;
    }
  }
</style>
