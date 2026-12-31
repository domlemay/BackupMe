import { api, failure, type Failure, type Overview } from "./api";

/** État de toutes les sauvegardes, relu souvent tant que la fenêtre est ouverte. */
export const all = $state<{ now: Overview | null; error: Failure | null }>({
  now: null,
  error: null,
});

let turn = 0;

export async function refresh(): Promise<void> {
  const mine = ++turn;
  try {
    const o = await api.overview();
    // Une réponse plus récente a pu arriver avant.
    if (mine !== turn) return;
    all.now = o;
    all.error = null;
  } catch (e) {
    if (mine === turn) all.error = failure(e);
  }
}

async function watch(): Promise<void> {
  await refresh();
  const active = all.now?.backups.some(
    (b) => b.state?.kind === "running" || b.state?.kind === "queued",
  );
  setTimeout(() => void watch(), active ? 1000 : 5000);
}
void watch();
