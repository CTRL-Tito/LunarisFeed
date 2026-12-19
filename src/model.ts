import { invoke } from "@tauri-apps/api/core";
export type Category = { id: number; name: string; notify: boolean };
export type Feed = Category & {
  category: number | null;
  unread: number;
  failed: boolean;
  failures: number;
  failure: string;
  url: string;
  favorite: boolean;
  checked: number;
};
export type Article = {
  id: number;
  title: string;
  source: string;
  date: number;
  snippet: string;
  image: string;
  seen: boolean;
  saved: boolean;
  favorite: boolean;
  link: string;
  author: string;
  media: string;
  audio: boolean;
};
export async function shareArticle(
  article: Article,
  message: (s: string) => void,
) {
  if (!article.link) return;
  if (navigator.share) {
    try {
      await navigator.share({ title: article.title, url: article.link });
      return;
    } catch (e) {
      if (e instanceof DOMException && e.name === "AbortError") return;
    }
  }
  await copyLink(article.link, message);
}
export async function copyLink(link: string, message: (s: string) => void) {
  try {
    if (navigator.clipboard?.writeText) {
      try {
        await navigator.clipboard.writeText(link);
        message("copied");
        return;
      } catch {
        // Some embedded WebViews expose the API but deny writes.
      }
    }
    const field = document.createElement("textarea");
    field.style.position = "fixed";
    field.style.opacity = "0";
    field.value = link;
    document.body.appendChild(field);
    try {
      field.select();
      if (!document.execCommand("copy")) throw Error();
    } finally {
      field.remove();
    }
    message("copied");
  } catch {
    message("copyFailed");
  }
}
export type Block = { kind: string; value: string };
export type Prefs = {
  language: string;
  provider: string;
  dark: boolean;
  minutes: number;
  close: string;
  notify: boolean;
  auto_updates: boolean;
};
export type Library = {
  prefs: Prefs;
  feeds: Feed[];
  categories: Category[];
  today: number;
  sources: number;
  saved: number;
};
export const empty: Library = {
  prefs: {
    language: "pt",
    provider: "google",
    dark: false,
    minutes: 20,
    close: "ask",
    notify: false,
    auto_updates: true,
  },
  feeds: [],
  categories: [],
  today: 0,
  sources: 0,
  saved: 0,
};
export const change = (action: unknown) => invoke<void>("change", { action });
export const errorKey = (e: unknown) =>
  typeof e === "string" && /^[a-z]+$/.test(e) ? e : "error";
export function speak(
  text: string,
  lang: string,
  end: () => void,
  fail: () => void,
) {
  if (!window.speechSynthesis) {
    fail();
    return;
  }
  speechSynthesis.cancel();
  const segments =
    text.match(/[\s\S]{1,190}(?:[.!?]\s+|\s+|$)|[\s\S]{1,190}/g) ?? [];
  let index = 0;
  function next() {
    if (index === segments.length) {
      end();
      return;
    }
    const line = new SpeechSynthesisUtterance(segments[index++]);
    line.lang = lang;
    line.onend = next;
    line.onerror = (e) => {
      if (!["interrupted", "canceled"].includes(e.error)) fail();
    };
    speechSynthesis.speak(line);
  }
  next();
}
