import { listen } from "@tauri-apps/api/event";
import type { Progress } from "./api";

/** Le travail en cours : une sauvegarde de la liste, ou une restauration. */
export const job = $state<{ id: string | null; progress: Progress | null; stopping: boolean }>({
  id: null,
  progress: null,
  stopping: false,
});

export async function during<T>(id: string, work: () => Promise<T>): Promise<T> {
  job.id = id;
  job.progress = null;
  job.stopping = false;
  try {
    return await work();
  } finally {
    job.id = null;
    job.progress = null;
  }
}

void listen<Progress>("progress", (e) => {
  if (job.id) job.progress = e.payload;
});
