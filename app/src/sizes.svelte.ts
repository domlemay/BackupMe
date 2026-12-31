import { SvelteMap } from "svelte/reactivity";
import { api } from "./api";

/** Tailles des dossiers visibles, deux calculs à la fois pour ménager le disque. */
export class Sizes {
  #known = new SvelteMap<string, number>();
  #asked = new Set<string>();
  #waiting: string[] = [];
  #running = 0;
  #stopped = false;

  get(path: string): number | undefined {
    return this.#known.get(path);
  }

  ask(path: string): void {
    if (this.#asked.has(path)) return;
    this.#asked.add(path);
    this.#waiting.push(path);
    this.#next();
  }

  stop(): void {
    this.#stopped = true;
    void api.stopMeasures();
  }

  #next(): void {
    if (this.#stopped || this.#running >= 2) return;
    const path = this.#waiting.shift();
    if (path === undefined) return;
    this.#running++;
    void api
      .measure(path, { rules: { [path]: true }, skip_temporary: false, skip_names: [] })
      .then((s) => s && this.#known.set(path, s.bytes))
      .catch(() => {})
      .finally(() => {
        this.#running--;
        this.#next();
      });
  }
}
