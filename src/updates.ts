import { invoke } from "@tauri-apps/api/core";
import { get, writable } from "svelte/store";

export type Edition = "portable" | "installed" | "appimage";
type Offer = { version: string; notes: string; download: string | null };
export const offer = writable<Offer | null>(null);
export const dismissed = writable("");
export const checking = writable(false);
export const updateStatus = writable("");

export async function checkUpdate(manual: boolean) {
  if (get(checking)) return;
  checking.set(true);
  updateStatus.set("");
  try {
    const next = await invoke<Offer | null>("check_update", { manual });
    offer.set(next);
    updateStatus.set(
      next ? (next.download ? "" : "packageMissing") : "upToDate",
    );
  } catch (error) {
    const key = String(error);
    updateStatus.set(
      ["noRelease", "releaseLimit", "badRelease"].includes(key)
        ? key
        : "updateFailed",
    );
    if (manual) offer.set(null);
  } finally {
    checking.set(false);
  }
}
