<script lang="ts">
  import { api, failure, type Action, type Entry } from "../api";
  import { bytes, duration, errorText, number, percent, soon, t, when } from "../i18n";
  import { all } from "../overview.svelte";
  import { working } from "../runs.svelte";

  const h = t.history;
  type Filter = keyof typeof h.filters;
  const filters = Object.keys(h.filters) as Filter[];
  // Le ménage et le contrôle font partie de la vie d'une sauvegarde.
  const work: Action[] = ["backup", "clean", "check", "trial", "copy", "quick_copy"];
  // Pour ces actions, « Réussie » ne dirait rien de plus que leur nom.
  const long: Action[] = [...work, "restore"];

  let entries = $state.raw<Entry[] | null>(null);
  let error = $state("");
  let filter = $state<Filter>("all");
  let backup = $state("");
  let count = $state(100);

  function fits(e: Entry): boolean {
    if (backup && e.backup !== backup) return false;
    if (filter === "backups") return work.includes(e.action);
    if (filter === "restores") return e.action === "restore";
    if (filter === "changes") return !long.includes(e.action);
    if (filter === "problems") return ["failed", "incomplete", "interrupted"].includes(e.state);
    return true;
  }
  const shown = $derived((entries ?? []).filter(fits));
  // Le nom le plus récent, même pour une sauvegarde retirée depuis.
  const names = $derived.by(() => {
    const out: Record<string, string> = {};
    for (const e of entries ?? []) if (e.backup && e.name) out[e.backup] ??= e.name;
    return Object.entries(out).sort((a, b) => a[1].localeCompare(b[1]));
  });

  $effect(() => {
    let timer = 0;
    let gone = false;
    async function load(): Promise<void> {
      try {
        entries = await api.history();
        error = "";
      } catch (e) {
        error = errorText(failure(e));
      }
      const busy = entries?.some((e) => e.state === "running");
      if (!gone) timer = window.setTimeout(() => void load(), busy ? 1500 : 5000);
    }
    void load();
    return () => {
      gone = true;
      clearTimeout(timer);
    };
  });

  function progress(e: Entry): string {
    const row = e.action === "backup" ? all.now?.backups.find((b) => b.id === e.backup) : null;
    const w = row ? working(row) : null;
    return w?.stage === "copy" ? `, ${percent(w.share)}` : "";
  }
  function color(e: Entry): string {
    if (e.state === "failed") return "bad";
    if (e.state === "success") return "good";
    return e.state === "running" ? "" : "warn";
  }
  function details(e: Entry): string[] {
    const out: string[] = [];
    if (e.error) out.push(errorText(e.error));
    if (e.state === "interrupted") out.push(h.interrupted);
    if (e.times > 1) out.push(h.times(e.times));
    if (!e.files && e.added) out.push(h.copied(bytes(e.added)));
    if (e.files && e.action === "trial") out.push(h.files(number(e.files), e.files === 1));
    else if (e.files) {
      out.push(`${h.files(number(e.files), e.files === 1)}, ${t.home.added(bytes(e.added))}`);
    }
    if (e.missing) out.push(t.home.missingFiles(e.missing));
    if (e.removed) out.push(h.removed(e.removed));
    if (e.version) out.push(h.version(when(e.version)));
    if (e.place) out.push(h.place(e.place));
    return out;
  }
  const length = (e: Entry) =>
    e.finished && long.includes(e.action)
      ? duration(Math.max(1, Math.round((Date.parse(e.finished) - Date.parse(e.started)) / 1000)))
      : "";
</script>

<header>
  <h1>{h.title}</h1>
  <p>{h.intro}</p>
</header>

<div class="row">
  <div class="pills" role="group" aria-label={h.show}>
    {#each filters as f (f)}
      <button type="button" aria-pressed={filter === f} onclick={() => (filter = f)}>
        {h.filters[f]}
      </button>
    {/each}
  </div>
  {#if names.length > 1}
    <label class="field">
      {h.which}
      <select bind:value={backup}>
        <option value="">{h.every}</option>
        {#each names as [id, name] (id)}<option value={id}>{name}</option>{/each}
      </select>
    </label>
  {/if}
</div>

{#if error}<p class="bad" role="alert">{error}</p>{/if}
{#if !entries}
  {#if !error}<p>{t.ui.loading}</p>{/if}
{:else if !shown.length}
  <p>{h.empty}</p>
{:else}
  <div class="card scroll">
    <table>
      <thead>
        <tr><th>{h.date}</th><th>{h.action}</th><th>{h.result}</th><th>{h.length}</th></tr>
      </thead>
      <tbody>
        {#each shown.slice(0, count) as e (e.id)}
          <tr>
            <td>{soon(e.started)}</td>
            <td>
              <strong>{h.actions[e.action]}</strong>
              {#if e.name}<br />{e.name}{/if}
              {#if e.action === "backup"}
                <br /><span class="small">{e.scheduled ? h.automatic : h.byHand}</span>
              {/if}
            </td>
            <td class="path">
              <span class={color(e)}>
                {e.state === "success" && !long.includes(e.action) ? h.done : h.states[e.state]}{progress(e)}
              </span>
              {#each details(e) as line (line)}<br /><span class="small">{line}</span>{/each}
            </td>
            <td>{length(e)}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
  {#if shown.length > count}
    <div class="actions start">
      <button type="button" class="secondary" onclick={() => (count += 200)}>{h.more}</button>
    </div>
  {/if}
{/if}
