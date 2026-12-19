<script lang="ts">
  import { onMount, tick } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import {
    House,
    Bookmark,
    Inbox,
    Star,
    Plus,
    Rss,
    Settings,
    Sun,
    Moon,
    Minus,
    Square,
    X,
    Search,
    RefreshCw,
    PanelLeft,
    Folder,
    ChevronRight,
    Ellipsis,
    Bell,
    CheckCheck,
    Check,
    Mail,
    TriangleAlert,
    Clock3,
    Download,
    Orbit,
    Globe2,
    Code,
    Newspaper,
    ArrowUp,
    LoaderCircle,
    Play,
    Pause,
    Link2,
    AudioLines,
    ArrowLeft,
    Share2,
    Pencil,
    ExternalLink,
  } from "@lucide/svelte";
  import {
    type Library,
    type Article,
    type Feed,
    change,
    empty,
    errorKey,
    copyLink,
    shareArticle,
  } from "./model";
  import Player from "./Player.svelte";
  import ContextMenu, { type MenuAction } from "./ContextMenu.svelte";
  import { shortcut } from "./shortcuts";
  let menu: ContextMenu;
  import { sidebarDrag, type SidebarMove } from "./sidebarDrag";
  let player: Player;
  let playingId = 0;
  function play(a: Article) {
    player.toggle(a);
    if (!a.seen) void mark(a, "item");
  }
  import { t, language } from "./i18n";
  import Preferences from "./Preferences.svelte";
  import Editor from "./Editor.svelte";
  import Photo from "./Photo.svelte";
  import Reader from "./Reader.svelte";
  import { checkUpdate, offer, dismissed } from "./updates";
  const win = getCurrentWindow();
  let lib: Library = empty,
    view = "home",
    id = 0,
    query = "",
    input: HTMLInputElement,
    scroll: HTMLElement;
  let modal = "",
    editId = 0,
    preset = "",
    notice = "",
    busy = false,
    loading = true,
    ready = false,
    compact = false,
    closed: number[] = [];
  let now = new Date(),
    articles: Article[] = [],
    item: Article | null = null,
    more = false,
    offset = 0,
    seq = 0,
    scrollY = 0;
  let timer: ReturnType<typeof setTimeout>,
    debounce: ReturnType<typeof setTimeout>;
  const suggestions = [
    ["NASA", "science", "https://www.nasa.gov/feed/", Orbit],
    ["Tecnoblog", "tech", "https://tecnoblog.net/feed/", Code],
    [
      "BBC News Brasil",
      "news",
      "https://feeds.bbci.co.uk/portuguese/rss.xml",
      Globe2,
    ],
    [
      "Smashing Magazine",
      "design",
      "https://www.smashingmagazine.com/feed/",
      Newspaper,
    ],
  ] as const;
  $: prefs = lib.prefs;
  $: dark = prefs.dark;
  $: autoCheck = ready && prefs.auto_updates;
  let updateTimer: ReturnType<typeof setTimeout>;
  function scheduleUpdates(enabled: boolean) {
    clearTimeout(updateTimer);
    if (!enabled) return;
    function run() {
      void checkUpdate(false);
      updateTimer = setTimeout(run, 86400000);
    }
    updateTimer = setTimeout(run, 1500);
  }
  $: scheduleUpdates(autoCheck);
  $: total = lib.feeds.reduce((n, f) => n + f.unread, 0);
  $: title = query.trim()
    ? $t("results")
    : view === "category"
      ? lib.categories.find((c) => c.id === id)?.name
      : view === "feed"
        ? lib.feeds.find((f) => f.id === id)?.name
        : $t(view === "home" ? "today" : view);
  $: home = view === "home" && !query.trim();
  $: featured =
    home && offset === 0
      ? (articles.find((a) => a.favorite && isToday(a, now)) ??
        articles.find((a) => a.image && isToday(a, now)) ??
        articles[0])
      : null;
  $: groups = [
    ...lib.categories,
    { id: 0, name: $t("none"), notify: false },
  ].map((c) => ({
    ...c,
    feeds: lib.feeds.filter((f) => (f.category ?? 0) === c.id),
  }));
  $: tabs = [
    { name: "home", icon: House, count: 0 },
    { name: "unread", icon: Inbox, count: total },
    { name: "saved", icon: Bookmark, count: lib.saved },
    { name: "interest", icon: Star, count: 0 },
  ];
  function isToday(a: Article, date: Date) {
    return new Date(a.date * 1000).toDateString() === date.toDateString();
  }
  function message(s: string) {
    clearTimeout(timer);
    notice = s;
    timer = setTimeout(() => (notice = ""), 4400);
  }
  const fail = (e: unknown) => message(errorKey(e));
  async function info() {
    lib = await invoke<Library>("overview");
    $language = lib.prefs.language;
    document.documentElement.lang = $language;
    ready = true;
  }
  async function load(start = 0, append = false) {
    const token = ++seq;
    loading = true;
    try {
      const rows = await invoke<Article[]>("list", {
        filter: { view, id, search: query.trim(), offset: start },
      });
      if (token !== seq) return;
      more = rows.length === 30;
      if (!append) {
        articles = rows;
        offset = start;
        scroll.scrollTop = 0;
      } else {
        articles = [
          ...articles,
          ...rows.filter((a) => !articles.some((b) => b.id === a.id)),
        ];
        if (articles.length > 90) {
          const anchor = scroll.querySelectorAll<HTMLElement>(".story")[30];
          const y = anchor?.getBoundingClientRect().top;
          articles = articles.slice(30);
          offset += 30;
          await tick();
          if (anchor && anchor.isConnected)
            scroll.scrollTop += anchor.getBoundingClientRect().top - y;
        }
      }
    } catch (e) {
      fail(e);
    } finally {
      if (token === seq) loading = false;
    }
  }
  async function reload() {
    await info();
    if (!item && view !== "settings") await load();
  }
  let categoryChanged = false;
  async function moveInSidebar(move: SidebarMove) {
    const previous =
      move.type === "move_feed"
        ? lib.feeds.find((f) => f.id === move.id)?.category
        : null;
    try {
      await change(move);
      if (move.type === "move_feed") {
        const destination = move.category ?? 0;
        closed = closed.filter((n) => n !== destination);
        if (view === "category" && (id === previous || id === destination)) {
          if (item) categoryChanged = true;
          else await load();
        }
      }
      await info();
    } catch (e) {
      fail(e);
    }
  }
  function go(next: string, n = 0) {
    categoryChanged = false;
    clearTimeout(debounce);
    item = null;
    view = next;
    id = n;
    query = "";
    scroll.scrollTop = 0;
    if (view !== "settings") void load();
  }
  function search() {
    clearTimeout(debounce);
    item = null;
    view = "home";
    id = 0;
    debounce = setTimeout(() => load(), 230);
  }
  function onScroll() {
    if (
      !item &&
      view !== "settings" &&
      more &&
      !loading &&
      scroll.scrollHeight - scroll.scrollTop - scroll.clientHeight < 320
    )
      void load(offset + articles.length, true);
  }
  async function sync() {
    try {
      busy = true;
      const errors = await invoke<number>("sync");
      message(errors ? "failed" : "synced");
    } catch (e) {
      fail(e);
    } finally {
      busy = false;
    }
  }
  async function theme() {
    try {
      await change({ type: "settings", prefs: { ...prefs, dark: !dark } });
      lib.prefs.dark = !dark;
    } catch (e) {
      fail(e);
    }
  }
  function edit(mode: string, n = 0, url = "") {
    menu.dismiss();
    modal = mode;
    editId = n;
    preset = url;
  }
  async function done(next?: number, deleted = false) {
    modal = "";
    await info();
    if (next) go("feed", next);
    else if (deleted) go("home");
    else if (view !== "settings" && !item) await load();
  }
  async function mark(a: Article, scope: string) {
    const value = scope === "saved" ? !a.saved : !a.seen;
    try {
      await change({ type: "mark", id: a.id, scope, value });
      if (scope === "saved") a.saved = value;
      else a.seen = value;
      if (item?.id === a.id) item = { ...a };
      articles = articles.map((b) => (b.id === a.id ? { ...a } : b));
      await info();
      if (!item && (view === "saved" || view === "unread")) await load();
    } catch (e) {
      fail(e);
    }
  }
  async function markAll() {
    try {
      await change({
        type: "mark",
        scope: ["feed", "category"].includes(view) ? view : "all",
        id,
        value: true,
      });
      await reload();
    } catch (e) {
      fail(e);
    }
  }
  function open(a: Article) {
    scrollY = scroll.scrollTop;
    item = a;
    scroll.scrollTop = 0;
    if (!a.seen) void mark(a, "item");
  }
  async function back() {
    item = null;
    if (categoryChanged && view === "category") {
      categoryChanged = false;
      await load();
      return;
    }
    if (view === "unread" || view === "saved") await load(offset);
    await tick();
    scroll.scrollTop = scrollY;
  }
  async function transfer(load: boolean) {
    try {
      const count = await invoke<number | null>("opml", { load });
      if (count === null) return;
      if (load) {
        await info();
        go("home");
        message("imported");
        if (count) await sync();
      } else message("exported");
    } catch (e) {
      fail(e);
    }
  }
  function closeApp() {
    if (lib.prefs.close === "ask") edit("close");
    else
      void invoke("finish", { hide: lib.prefs.close === "hide" }).catch(fail);
  }
  async function favoriteFeed(feed: Feed) {
    try {
      const { id, name, category, notify, favorite } = feed;
      await change({
        type: "feed",
        id,
        name,
        category,
        notify,
        favorite: !favorite,
      });
      await info();
      if (!item && view !== "settings") await load();
    } catch (error) {
      fail(error);
    }
  }
  function context(e: MouseEvent) {
    menu.dismiss();
    if (
      modal ||
      !(e.target instanceof Element) ||
      e.target.closest("input,textarea,select,[role=menu]")
    )
      return;
    const entries: MenuAction[] = [];
    const row = e.target.closest<HTMLElement>("[data-article]");
    const a = row
      ? articles.find((a) => a.id === Number(row.dataset.article))
      : e.target.closest("main")
        ? item
        : null;
    const tree = e.target.closest<HTMLElement>(".tree");
    if (a) {
      if (item) entries.push({ label: "back", icon: ArrowLeft, run: back });
      entries.push({
        label: a.saved ? "unsave" : "bookmark",
        icon: Bookmark,
        run: () => mark(a, "saved"),
      });
      entries.push({
        label: a.seen ? "unreadOne" : "read",
        icon: a.seen ? Mail : Check,
        run: () => mark(a, "item"),
      });
      if (a.link) {
        entries.push({
          label: typeof navigator.share === "function" ? "share" : "shareCopy",
          icon: Share2,
          run: () => shareArticle(a, message),
        });
        entries.push({
          label: "external",
          icon: ExternalLink,
          run: () => invoke("external", { url: a.link }).catch(fail),
        });
      }
    } else if (tree) {
      const feedId = Number(
        tree.querySelector<HTMLElement>("[data-feed]")?.dataset.feed,
      );
      const feed = lib.feeds.find((f) => f.id === feedId);
      const group = Number(
        tree.closest<HTMLElement>("[data-group]")?.dataset.group,
      );
      if (feed) {
        entries.push({
          label: feed.favorite ? "removeInterest" : "favorite",
          icon: Star,
          run: () => favoriteFeed(feed),
        });
        entries.push({
          label: "editFeed",
          icon: Pencil,
          run: () => edit("feed", feed.id),
        });
      } else if (group) {
        entries.push({
          label: "editCategory",
          icon: Pencil,
          run: () => edit("category", group),
        });
      }
    }
    if (entries.length) void menu.show(e, entries);
  }
  function keys(e: KeyboardEvent) {
    if (e.defaultPrevented || e.isComposing || e.getModifierState("AltGraph"))
      return;
    if (menu.handleKey(e)) return;
    const editing =
      e.target instanceof HTMLElement &&
      (e.target.matches("input,textarea,select") || e.target.isContentEditable);
    const selected = e.ctrlKey && window.getSelection()?.isCollapsed === false;
    const action = shortcut(e, editing, selected);
    if (action === "pass" || (action === "escape" && modal)) return;
    e.preventDefault();
    if (modal || e.repeat) return;
    if (action === "search") {
      input.focus();
      input.select();
    }
    if (action === "refresh" && !busy) void sync();
    if (action === "escape") {
      if (item) void back();
      else if (query || view === "settings") go("home");
    }
  }
  onMount(() => {
    const events = [
      listen("closing", closeApp),
      listen("articles-added", () => {
        if (!item && view !== "settings" && scroll.scrollTop < 100) void load();
      }),
      listen<boolean>("refreshing", (e) => {
        busy = e.payload;
        if (!busy) void info().catch(fail);
      }),
    ];
    void reload().catch(fail);
    const clock = setInterval(() => {
      const last = now;
      now = new Date();
      if (last.getDate() !== now.getDate()) void info();
    }, 30000);
    return () => {
      clearInterval(clock);
      clearTimeout(updateTimer);
      events.forEach((p) => p.then((f) => f()));
    };
  });
</script>

<svelte:window on:keydown={keys} on:contextmenu={context} />
<div class="shell" class:dark class:compact>
  <ContextMenu bind:this={menu} />
  <header>
    <div class="brand" data-tauri-drag-region>
      <i aria-hidden="true"></i>Lunaris<span>Feed</span>
    </div>
    <button title={$t("sidebar")} on:click={() => (compact = !compact)}
      ><PanelLeft /></button
    >
    <div class="drag" data-tauri-drag-region></div>
    <div class="search">
      <Search /><input
        bind:this={input}
        bind:value={query}
        placeholder={$t("search")}
        on:input={search}
      />{#if query}<button title={$t("close")} on:click={() => go("home")}
          ><X /></button
        >{:else}<kbd>Ctrl K</kbd>{/if}
    </div>
    <div class="drag" data-tauri-drag-region></div>
    <button title={$t("refresh")} disabled={busy} on:click={sync}
      ><RefreshCw class={busy ? "spin" : ""} /></button
    >
    <button title={$t("theme")} on:click={theme}
      >{#if dark}<Sun />{:else}<Moon />{/if}</button
    >
    <div class="windows">
      <button title={$t("minimize")} on:click={() => win.minimize()}
        ><Minus /></button
      ><button title={$t("maximize")} on:click={() => win.toggleMaximize()}
        ><Square size={13} /></button
      ><button title={$t("close")} on:click={closeApp}><X /></button>
    </div>
  </header>
  <aside use:sidebarDrag={moveInSidebar}>
    <nav>
      {#each tabs as tab}
        <button
          class:active={view === tab.name && !query}
          on:click={() => go(tab.name)}
          ><svelte:component this={tab.icon} />{$t(
            tab.name,
          )}{#if tab.count}<span class="count">{tab.count}</span>{/if}</button
        >
      {/each}
    </nav>
    <div class="sectionLabel">
      {$t("categories")}<button
        title={$t("newCategory")}
        on:click={() => edit("category")}><Plus /></button
      >
    </div>
    <div class="folders">
      {#if !lib.feeds.length && !lib.categories.length}<button
          class="create"
          on:click={() => edit("category")}
          ><Folder />{$t("newCategory")}</button
        >{/if}
      {#each groups as group (group.id)}
        {#if group.id || group.feeds.length}
          <div class="categoryGroup" data-group={group.id}>
            <div
              class="tree"
              class:active={view === "category" && id === group.id}
            >
              <button
                title={group.name}
                on:click={() =>
                  (closed = closed.includes(group.id)
                    ? closed.filter((n) => n !== group.id)
                    : [...closed, group.id])}
                ><ChevronRight
                  class={closed.includes(group.id) ? "" : "expanded"}
                /></button
              >
              <button
                class="name"
                data-move={group.id ? "category" : undefined}
                title={group.id
                  ? group.name + " · " + $t("dragCategory")
                  : group.name}
                on:click={() =>
                  group.id
                    ? go("category", group.id)
                    : (closed = closed.includes(0)
                        ? closed.filter((n) => n !== 0)
                        : [...closed, 0])}
                ><Folder /><span>{group.name}</span>{#if group.notify}<Bell
                  />{/if}</button
              >
              {#if group.id}<button
                  title={$t("editCategory")}
                  on:click={() => edit("category", group.id)}
                  ><Ellipsis /></button
                >{/if}
            </div>
            {#if !closed.includes(group.id)}
              {#each group.feeds as feed (feed.id)}
                <div
                  class="tree child"
                  class:active={view === "feed" && id === feed.id}
                >
                  <button
                    class="name"
                    data-move="feed"
                    data-feed={feed.id}
                    title={feed.failed
                      ? feed.name + " · " + $t(feed.failure || "failed")
                      : feed.name + " · " + $t("dragFeed")}
                    on:click={() => go("feed", feed.id)}
                    >{#if feed.favorite}<Star />{:else}<Rss />{/if}<span
                      >{feed.name}</span
                    >{#if feed.unread}<span class="count">{feed.unread}</span
                      >{/if}</button
                  >
                  <button
                    class:broken={feed.failed}
                    title={feed.failed
                      ? $t(feed.failure || "failed") + " · " + $t("repair")
                      : $t("editFeed")}
                    on:click={() => edit("feed", feed.id)}
                    >{#if feed.failed}<TriangleAlert />{:else}<Ellipsis
                      />{/if}</button
                  >
                </div>
              {/each}
            {/if}
          </div>
        {/if}
      {/each}
    </div>
    <div class="foot">
      <div class="unassign" data-group="0"><Folder />{$t("unassign")}</div>
      <button class="add" on:click={() => edit("feed")}
        ><Plus />{$t("add")}</button
      >
      <button class:active={view === "settings"} on:click={() => go("settings")}
        ><Settings />{$t("settings")}</button
      >
    </div>
  </aside>
  <main bind:this={scroll} on:scroll={onScroll}>
    {#if item}
      <Reader
        {item}
        {mark}
        {back}
        {message}
        {play}
        {playingId}
        pause={() => player.pause()}
      />
    {:else if view === "settings"}
      <Preferences
        {prefs}
        {message}
        {transfer}
        saved={async () => {
          await info();
          go("home");
        }}
      />
    {:else}
      <div class="content">
        <div class="dateline">
          <span
            >{now.toLocaleDateString($language, {
              weekday: "long",
              day: "numeric",
              month: "long",
              year: "numeric",
            })}</span
          ><Clock3 />{now.toLocaleTimeString($language, {
            hour: "2-digit",
            minute: "2-digit",
            hour12: false,
          })}
        </div>
        <div class="heading">
          <h1>{title}</h1>
          {#if home}<div class="stats">
              {lib.today}
              {$t(lib.today === 1 ? "article" : "articles")} <i></i>
              {lib.sources}
              {$t(lib.sources === 1 ? "source" : "sources")}
            </div>{/if}
          {#if articles.length && !query && ["unread", "category", "feed"].includes(view)}<button
              title={$t("mark")}
              on:click={markAll}><CheckCheck />{$t("mark")}</button
            >{/if}
        </div>
        {#if ready && !lib.feeds.length && home}
          <div class="welcome">
            <div class="copy">
              <h2>{$t("welcome")}</h2>
              <p>{$t("intro")}</p>
              <div class="inline">
                <button class="primary" on:click={() => edit("feed")}
                  ><Plus />{$t("add")}</button
                ><button on:click={() => transfer(true)}
                  ><Download />{$t("import")}</button
                >
              </div>
            </div>
            <div class="scene" aria-hidden="true">
              <svg viewBox="0 0 380 254" preserveAspectRatio="xMidYMax slice">
                <defs
                  ><pattern
                    id="lines"
                    width="4"
                    height="4"
                    patternTransform="rotate(32)"
                    patternUnits="userSpaceOnUse"
                    ><path
                      d="M0 0v4"
                      stroke="currentColor"
                      opacity=".34"
                    /></pattern
                  ></defs
                >
                <circle
                  cx="237"
                  cy="105"
                  r="62"
                  fill="var(--accent)"
                  opacity=".86"
                />
                <path
                  d="M0 183 40 154 69 150 133 114 176 135 208 143 238 164 280 141 314 133 361 94 380 91V254H0"
                  fill="var(--hill1)"
                />
                <path
                  d="M0 200 53 181 75 176 132 150 170 158 226 190 265 179 311 160 380 140V254H0"
                  fill="var(--hill2)"
                />
                <path
                  d="M0 222Q90 198 127 212T211 211Q264 189 326 194L380 175V254H0"
                  fill="var(--hill3)"
                />
                <path
                  d="M0 183 40 154 69 150 133 114 176 135 208 143 238 164 280 141 314 133 361 94 380 91V254H0"
                  fill="url(#lines)"
                />
                <path
                  d="M98 80q9-1 14 6 4-10 14-10m-1-19q8 0 12 5 4-8 12-8m-7 31q6 0 10 4 3-6 9-6"
                  fill="none"
                  stroke="currentColor"
                  stroke-width="1.5"
                />
                <g fill="var(--hill3)"
                  >{#each [0, 1, 2, 3, 4, 5, 6, 7, 8, 9] as n}<path
                      transform={"translate(" +
                        (278 + n * 12) +
                        " " +
                        (200 - n * 2) +
                        ") scale(" +
                        (0.45 + ((n * 7) % 5) / 6) +
                        ")"}
                      d="M0 0H-15L-6-19H-12L-4-36H-9L0-64 9-36H4L12-19H6L15 0Z"
                    />{/each}</g
                >
              </svg>
            </div>
          </div>
          <h3>{$t("discover")}</h3>
          {#each suggestions as s}
            <div class="suggestion">
              <div class="symbol"><svelte:component this={s[3]} /></div>
              <div><strong>{s[0]}</strong><small>{$t(s[1])}</small></div>
              <button on:click={() => edit("feed", 0, s[2])}
                ><Plus />{$t("suggest")}</button
              >
            </div>
          {/each}
        {:else if loading && !articles.length}<div class="empty">
            <LoaderCircle class="spin" />
          </div>
        {:else if !articles.length}<div class="empty">
            <Rss />
            <h2>{$t(query ? "noResults" : "nothing")}</h2>
            {#if view === "interest"}<p>{$t("interestHint")}</p>{/if}
          </div>
        {:else}
          {#if offset}<button on:click={() => load(Math.max(0, offset - 30))}
              ><ArrowUp />{$t("previous")}</button
            >{/if}
          {#each featured ? [featured, ...articles.filter((a) => a.id !== featured?.id)] : articles as a, i (a.id)}
            {#if home && featured && i === 1}<h3>{$t("latest")}</h3>{/if}
            <div
              class="story"
              data-article={a.id}
              class:feature={a.id === featured?.id}
              class:seen={a.seen}
            >
              <button class="storyMain" on:click={() => open(a)}>
                {#if a.image}<Photo url={a.image} />{/if}
                <span class="text">
                  <span class="meta"
                    >{#if !a.seen}<i></i>{/if}{a.source}<span>·</span>{new Date(
                      a.date * 1000,
                    ).toLocaleString(
                      $language,
                      isToday(a, now)
                        ? { timeStyle: "short" }
                        : { month: "short", day: "numeric" },
                    )}{#if a.favorite}<Star />{/if}{#if a.audio}<AudioLines />
                      {$t("podcast")}{/if}</span
                  >
                  <span class="headline">{a.title}</span>
                  {#if a.snippet}<span class="desc">{a.snippet}</span>{/if}
                </span>
              </button>
              <div class="tools">
                {#if a.audio}
                  <button
                    class="episodeButton"
                    on:click={() => play(a)}
                    title={$t(playingId === a.id ? "pause" : "play")}
                  >
                    {#if playingId === a.id}<Pause
                        fill="currentColor"
                      />{:else}<Play fill="currentColor" />{/if}
                  </button>
                {/if}
                <button
                  title={$t(a.saved ? "unsave" : "bookmark")}
                  class:accent={a.saved}
                  on:click={() => mark(a, "saved")}
                  ><Bookmark fill={a.saved ? "currentColor" : "none"} /></button
                ><button
                  title={$t(a.seen ? "unreadOne" : "read")}
                  on:click={() => mark(a, "item")}
                  >{#if a.seen}<Mail />{:else}<Check />{/if}</button
                >
                {#if a.link}<button
                    title={$t("copy")}
                    on:click={() => copyLink(a.link, message)}><Link2 /></button
                  >{/if}
              </div>
            </div>
          {/each}
          {#if more}<button
              class="more"
              disabled={loading}
              on:click={() => load(offset + articles.length, true)}
              >{$t("more")}</button
            >{/if}
        {/if}
      </div>
    {/if}
  </main>
  <Player bind:this={player} bind:playingId />
  {#if $offer?.download && $dismissed !== $offer.version && view !== "settings" && !modal}
    <div class="updatePrompt inline" role="status">
      <button on:click={() => go("settings")}
        ><Download />{$t("available")} · v{$offer.version}</button
      >
      <button
        title={$t("close")}
        aria-label={$t("close")}
        on:click={() => ($dismissed = $offer?.version ?? "")}><X /></button
      >
    </div>
  {/if}
  {#if modal}<Editor
      {lib}
      mode={modal}
      id={editId}
      {preset}
      close={() => (modal = "")}
      {done}
      {message}
    />{/if}
  {#if notice}<div class="notice" role="status">{$t(notice)}</div>{/if}
</div>
