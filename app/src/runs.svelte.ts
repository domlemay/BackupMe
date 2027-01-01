import { api, failure, type Failure, type Row } from "./api";
import { during, job } from "./job.svelte";
import { refresh } from "./overview.svelte";

/** Sauvegarde lancée depuis la fenêtre : par le service, ou ici s'il manque. */
export const runs = $state<{ errors: Record<string, Failure>; asking: string | null }>({
  errors: {},
  asking: null,
});

export async function run(id: string, password: string | null = null): Promise<void> {
  delete runs.errors[id];
  try {
    await during(id, () => api.run(id, password));
  } catch (e) {
    const f = failure(e);
    // Le mot de passe se corrige dans la boîte qui le demande.
    if (password !== null && f.code === "wrong_password") throw e;
    if (f.code === "key_missing" || f.code === "wrong_password") runs.asking = id;
    else if (f.code !== "cancelled") runs.errors[id] = f;
  }
  await refresh();
}

/** Lance la sauvegarde, ou demande d'abord le mot de passe si la clé manque. */
export function start(b: Row): void {
  const last = b.runs[0]?.error?.code;
  if (last === "key_missing" || last === "wrong_password") runs.asking = b.id;
  else void run(b.id);
}

export type Work = { stage: "prepare" | "copy" | "closing" | "queued"; share: number; done: number; total: number };

/** Travail en cours pour cette sauvegarde, ici ou dans le service. */
export function working(b: Row): Work | null {
  const here = job.id === b.id;
  const s = b.state;
  if (!here && s?.kind === "queued") return { stage: "queued", share: 0, done: 0, total: 0 };
  if (!here && s?.kind !== "running") return null;
  const p = here ? job.progress : s?.kind === "running" ? s.progress : null;
  if (!p) return { stage: "prepare", share: 0, done: 0, total: 0 };
  if (p.closing) return { stage: "closing", share: 1, done: 0, total: 0 };
  if (!p.total_bytes) return { stage: "prepare", share: 0, done: 0, total: 0 };
  return { stage: "copy", share: p.percent_done, done: p.bytes_done, total: p.total_bytes };
}

export async function stop(b: Row): Promise<void> {
  job.stopping = true;
  try {
    await (job.id === b.id ? api.cancel() : api.cancelTask(b.id));
  } finally {
    if (job.id !== b.id) job.stopping = false;
    await refresh();
  }
}
