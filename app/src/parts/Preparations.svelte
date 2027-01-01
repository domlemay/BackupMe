<script lang="ts">
  import { api, failure, type Preparation, type Row } from "../api";
  import { errorText, t } from "../i18n";
  import { refresh } from "../overview.svelte";
  import Dialog from "./Dialog.svelte";
  import Icon from "./Icon.svelte";

  let { row, os }: { row: Row; os: string } = $props();
  const p = t.preparations;
  type Kind = Preparation["kind"];
  const only: Partial<Record<Kind, string>> = { sqlserver: "windows", hyperv: "windows", parallels: "macos", libvirt: "linux" };
  const groups: { name: string; kinds: Kind[] }[] = [
    { name: p.groups.databases, kinds: ["mysql", "postgres", "sqlserver", "mongodb", "sqlite", "redis", "firebird"] },
    { name: p.groups.machines, kinds: ["virtualbox", "vmware", "hyperv", "parallels", "libvirt"] },
    { name: p.groups.other, kinds: ["command"] },
  ];

  let open = $state(false);
  let removing = $state.raw<Preparation | null>(null);
  let kind = $state<Kind>("mysql");
  let database = $state("");
  let user = $state("");
  let host = $state("");
  let port = $state<number | null>(null);
  let machine = $state("");
  let file = $state("");
  let before = $state("");
  let after = $state("");
  let busy = $state(false);
  let error = $state("");

  /** Ce que la personne remplit. */
  const form = $derived(
    kind === "command"
      ? "command"
      : kind === "sqlite" || kind === "vmware"
        ? "file"
        : kind === "virtualbox" || kind === "parallels" || kind === "libvirt" || kind === "hyperv"
          ? "machine"
          : "database",
  );
  const filled = $derived(
    form === "file"
      ? file
      : form === "machine"
        ? machine.trim()
        : form === "command"
          ? (before + after).trim()
          : kind === "redis" || database.trim(),
  );

  const title = (x: Preparation) => p.kinds[x.kind];
  function detail(x: Preparation): string {
    if ("machine" in x) return x.machine;
    if ("file" in x) return x.file;
    if (x.kind === "command") return [x.before, x.after].filter((s) => s.trim()).join("\n");
    return x.host && x.database ? `${x.database} (${x.host})` : x.database || x.host;
  }

  function show(): void {
    database = user = host = machine = file = before = after = error = "";
    port = null;
    open = true;
  }

  async function add(): Promise<void> {
    busy = true;
    error = "";
    const value =
      form === "machine"
        ? { kind, machine: machine.trim() }
        : form === "file"
          ? { kind, file }
          : form === "command"
            ? { kind, before, after }
            : {
                kind,
                database: kind === "redis" ? "" : database.trim(),
                user: kind === "sqlserver" ? "" : user.trim(),
                host: host.trim(),
                port: port || null,
              };
    try {
      await api.addPreparation(row.id, value as Preparation);
      open = false;
      await refresh();
    } catch (e) {
      error = errorText(failure(e));
    }
    busy = false;
  }

  async function choose(): Promise<void> {
    file = (await api.pickFile(kind === "vmware" ? "vmx" : null)) ?? file;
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
      {#each groups as g (g.name)}
        <div class="pills" role="group" aria-label={g.name}>
          <span class="small">{g.name}</span>
          {#each g.kinds.filter((k) => !only[k] || only[k] === os) as k (k)}
            <button type="button" aria-pressed={kind === k} onclick={() => ((kind = k), (file = error = ""))}>{p.kinds[k]}</button>
          {/each}
        </div>
      {/each}
      <p>{p.help[kind]}</p>
      {#if form === "database"}
        {#if kind !== "redis"}
          <label class="field"
            >{kind === "firebird" ? p.path : p.database}<input bind:value={database} spellcheck="false" autocomplete="off" /></label
          >
        {/if}
        <details>
          <summary>{p.more}</summary>
          <div class="row">
            {#if kind !== "sqlserver"}
              <label class="field">{p.user}<input bind:value={user} spellcheck="false" autocomplete="off" /></label>
            {/if}
            <label class="field">{kind === "sqlserver" ? p.instance : p.host}<input bind:value={host} spellcheck="false" autocomplete="off" /></label>
            <label class="field">{p.port}<input type="number" min="1" max="65535" bind:value={port} /></label>
          </div>
        </details>
        {#if kind !== "sqlserver"}
          <p class="small">
            {kind === "mysql" ? p.mysqlPassword : kind === "postgres" ? p.postgresPassword : p.filePassword}
          </p>
        {/if}
      {:else if form === "file"}
        <div class="row">
          <label class="field grow">{p.file}<input readonly value={file} /></label>
          <button type="button" class="secondary" onclick={() => void choose()}>{p.choose}</button>
        </div>
      {:else if form === "machine"}
        <label class="field">{p.machine}<input bind:value={machine} spellcheck="false" autocomplete="off" /></label>
      {:else}
        <label class="field">{p.before}<textarea rows="3" bind:value={before} spellcheck="false"></textarea></label>
        <label class="field">{p.after}<textarea rows="3" bind:value={after} spellcheck="false"></textarea></label>
        <p class="small">{p.folder(os === "windows" ? "%BACKUPME_EXPORT%" : "$BACKUPME_EXPORT")}</p>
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
