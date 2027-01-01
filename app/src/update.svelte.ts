import { listen } from "@tauri-apps/api/event";
import { api, failure, type Failure, type Update } from "./api";
import { all } from "./overview.svelte";

const DAY = 24 * 3600 * 1000;

export const update = $state<{
  found: Update | null;
  checking: boolean;
  installing: boolean;
  /** Part téléchargée, de 0 à 1. */
  share: number;
  error: Failure | null;
}>({ found: null, checking: false, installing: false, share: 0, error: null });

/** `quiet` : une recherche automatique sans Internet n'est pas un problème. */
export async function check(quiet = false): Promise<void> {
  if (update.checking || update.installing) return;
  update.checking = true;
  if (!quiet) update.error = null;
  try {
    update.found = await api.checkUpdate();
  } catch (e) {
    if (!quiet) update.error = failure(e);
  }
  update.checking = false;
}

export async function install(): Promise<void> {
  update.installing = true;
  update.share = 0;
  update.error = null;
  try {
    await api.installUpdate();
  } catch (e) {
    update.error = failure(e);
  }
  update.installing = false;
}

void listen<number>("update-progress", (e) => (update.share = e.payload / 100));

let last = 0;
/** Appelée souvent : ne cherche qu'une fois par jour, et si la personne le veut. */
export function daily(): void {
  if (!all.now?.preferences.check_updates || Date.now() - last < DAY) return;
  last = Date.now();
  void check(true);
}
