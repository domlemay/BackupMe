<script lang="ts">
  import { api, failure, type Preparation, type Row } from "../api";
  import { errorText, t } from "../i18n";
  import { refresh } from "../overview.svelte";
  import Dialog from "./Dialog.svelte";
  import Icon from "./Icon.svelte";

  let { row, windows }: { row: Row; windows: boolean } = $props();
  const p = t.preparations;
  const kinds = ["mysql", "postgres", "virtualbox", "command"] as const;

  let open = $state(false);
  let removing = $state.raw<Preparation | null>(null);
  let kind = $state<Preparation["kind"]>("mysql");
  let database = $state("");
  let user = $state("");
  let host = $state("");
  let port = $state<number | null>(null);
  let machine = $state("");
  let before = $state("");
  let after = $state("");
  let busy = $state(false);
  let error = $state("");

  const isDatabase = $derived(kind === "mysql" || kind === "postgres");
  const filled = $derived(
    isDatabase ? database.trim() : kind === "virtualbox" ? machine.trim() : (before + after).trim(),
  );

  const title = (x: Preparation) => p.kinds[x.kind];
  function detail(x: Preparation): string {
    if (x.kind === "virtualbox") return x.machine;
    if (x.kind === "command") return [x.before, x.after].filter((s) => s.trim()).join("\n");
    return x.host ? `${x.database} (${x.host})` : x.database;
  }

  function show(): void {
    database = user = host = machine = before = after = error = "";
    port = null;
    open = true;
  }

  async function add(): Promise<void> {
    busy = true;
    error = "";
    const value: Preparation =
      kind === "virtualbox"
        ? { kind, machine: machine.trim() }
        : kind === "command"
          ? { kind, before, after }
          : { kind, database: database.trim(), user: user.trim(), host: host.trim(), port: port || null };
    try {
      await api.addPreparation(row.id, value);
      open = false;
      await refresh();
    } catch (e) {
      error = errorText(failure(e));
    }
    busy = false;
  }

  async function remove(x: Preparation): Promise<void> {
    removing = null;
    error = "";
    try {
      await api.removePreparation(row.id, x);
      await refresh();
    } catch (e) {
      error = errorText(failure(e));
    }
  }
</script>

<section class="stack preparations">
  <h2>{p.title}</h2>
  <p>{p.intro}</p>
  {#if row.preparations.length}
    <ul class="card">
      {#each row.preparations as x, i (i)}
        <li class="line">
          <div class="grow">
            <strong>{title(x)}</strong>
            <span class="lines">{detail(x)}</span>
          </div>
          <button
            type="button"
            class="link"
            aria-label="{t.ui.remove} : {title(x)}, {detail(x)}"
            onclick={() => (removing = x)}>{t.ui.remove}</button
          >
        </li>
      {/each}
    </ul>
  {/if}

  {#if open}
    <form
      class="panel"
      onsubmit={(e) => {
        e.preventDefault();
        void add();
      }}
    >
      <h2>{p.addTitle}</h2>
      <div class="pills">
        {#each kinds as k (k)}
          <button type="button" aria-pressed={kind === k} onclick={() => ((kind = k), (error = ""))}>{p.kinds[k]}</button>
        {/each}
      </div>
      <p>{p.help[kind]}</p>
      {#if isDatabase}
        <label class="field">{p.database}<input bind:value={database} spellcheck="false" autocomplete="off" /></label>
        <details>
          <summary>{p.more}</summary>
          <div class="row">
            <label class="field">{p.user}<input bind:value={user} spellcheck="false" autocomplete="off" /></label>
            <label class="field">{p.host}<input bind:value={host} spellcheck="false" autocomplete="off" /></label>
            <label class="field">{p.port}<input type="number" min="1" max="65535" bind:value={port} /></label>
          </div>
        </details>
        <p class="small">{kind === "mysql" ? p.mysqlPassword : p.postgresPassword}</p>
      {:else if kind === "virtualbox"}
        <label class="field">{p.machine}<input bind:value={machine} spellcheck="false" autocomplete="off" /></label>
      {:else}
        <label class="field">{p.before}<textarea rows="3" bind:value={before} spellcheck="false"></textarea></label>
        <label class="field">{p.after}<textarea rows="3" bind:value={after} spellcheck="false"></textarea></label>
        <p class="small">{p.folder(windows ? "%BACKUPME_EXPORT%" : "$BACKUPME_EXPORT")}</p>
      {/if}
      {#if row.format === "plain"}<p class="notice"><Icon name="warn" />{p.plain}</p>{/if}
      {#if error}<p class="bad" role="alert">{error}</p>{/if}
      <div class="actions start">
        <button type="submit" class="primary" disabled={busy || !filled}>{busy ? p.checking : p.confirm}</button>
        <button type="button" class="secondary" onclick={() => (open = false)}>{t.ui.cancel}</button>
      </div>
    </form>
  {:else}
    <div class="actions start">
      <button type="button" class="secondary" onclick={show}><Icon name="plus" />{p.add}</button>
    </div>
    {#if error}<p class="bad" role="alert">{error}</p>{/if}
  {/if}
</section>

{#if removing}
  {const x = $derived(removing)}
  <Dialog title={p.removeTitle} onclose={() => (removing = null)}>
    <p>{p.removeHelp}</p>
    <div class="actions">
      <button type="button" class="secondary" onclick={() => (removing = null)}>{t.ui.cancel}</button>
      <button type="button" class="danger" onclick={() => void remove(x)}>{t.ui.remove}</button>
    </div>
  </Dialog>
{/if}
