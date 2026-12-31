<script lang="ts">
  import { api, failure, type Backup, type Failure, type Problems, type Run } from "../api";
  import { bytes, errorText, number, percent, t, when } from "../i18n";
  import { during, job } from "../job.svelte";
  import AskPassword from "../parts/AskPassword.svelte";
  import Bar from "../parts/Bar.svelte";
  import Dialog from "../parts/Dialog.svelte";
  import Icon from "../parts/Icon.svelte";

  let {
    startId,
    onstarted,
    onnew,
    onedit,
    onrecover,
  }: {
    startId: string | null;
    onstarted: () => void;
    onnew: () => void;
    onedit: (b: Backup) => void;
    onrecover: (id: string) => void;
  } = $props();

  let backups = $state.raw<Backup[] | null>(null);
  let loadError = $state("");
  let errors = $state<Record<string, Failure>>({});
  let asking = $state<{ id: string; kind: "run" | "forget" } | null>(null);
  let listed = $state.raw<Problems | null>(null);

  const asked = $derived(backups?.find((b) => b.id === asking?.id));

  async function load(): Promise<void> {
    try {
      backups = await api.list();
    } catch (e) {
      loadError = errorText(failure(e));
    }
  }

  async function run(id: string, password: string | null = null): Promise<void> {
    delete errors[id];
    try {
      await during(id, () => api.run(id, password));
    } catch (e) {
      const f = failure(e);
      // Le mot de passe se corrige dans la boîte qui le demande.
      if (password !== null && f.code === "wrong_password") throw e;
      if (f.code === "key_missing") asking = { id, kind: "run" };
      else if (f.code !== "cancelled") errors[id] = f;
    }
    await load();
  }

  function stop(): void {
    job.stopping = true;
    void api.cancel();
  }

  const tone = (r: Run | undefined) =>
    !r ? "" : r.outcome === "success" ? "good" : r.outcome === "failed" ? "bad" : "warn";

  void load().then(() => {
    if (!startId) return;
    const id = startId;
    onstarted();
    void run(id);
  });
</script>

<header class="page">
  <h1>{t.ui.backups}</h1>
  {#if backups?.length}
    <button type="button" class="primary" onclick={onnew}>
      <Icon name="plus" />{t.home.newBackup}
    </button>
  {/if}
</header>

{#if loadError}<p class="bad" role="alert">{loadError}</p>{/if}

{#if backups && !backups.length}
  <section class="empty">
    <Icon name="disk" size={40} />
    <h2>{t.home.empty}</h2>
    <p>{t.home.emptyHelp}</p>
    <button type="button" class="primary" onclick={onnew}>
      <Icon name="plus" />{t.home.newBackup}
    </button>
  </section>
{:else if backups}
  <section class="card list" aria-label={t.ui.backups}>
    {#each backups as b (b.id)}
      {const last = $derived(b.runs[0])}
      {const running = $derived(job.id === b.id)}
      <article>
        <div class="head">
          <span class="kind"><Icon name="disk" size={24} /></span>
          <div class="grow">
            <h2>{b.name}</h2>
            <p class="path">{b.folder}</p>
          </div>
          {#if b.runs.length}
            <div class="runs" role="img" aria-label={t.home.lastRuns}>
              {#each [...b.runs].reverse() as r (r.started)}
                <span class={tone(r)} title="{when(r.started)} : {t.home.outcomes[r.outcome]}"></span>
              {/each}
            </div>
          {/if}
        </div>

        {#if running}
          {const p = $derived(job.progress)}
          <div class="progress" aria-live="off">
            <strong>{p ? t.home.running(percent(p.percent_done)) : t.home.preparing}</strong>
            {#if p}<span>{t.home.done(bytes(p.bytes_done), bytes(p.total_bytes))}</span>{/if}
          </div>
          <Bar value={p?.percent_done ?? 0} label={b.name} />
        {:else}
          <p class="state" aria-live="polite">
            {#if last}
              <strong class={tone(last)}>{t.home.outcomes[last.outcome]}</strong>
              <span>{when(last.finished)}</span>
              {#if last.files}
                <span>{t.wizard.files(number(last.files), last.files === 1)}, {bytes(last.bytes)}</span>
                <span>{t.home.added(bytes(last.added))}</span>
              {/if}
            {:else}
              <strong>{t.home.never}</strong>
            {/if}
          </p>
          {#if last?.problems.count}
            <p class="warn">
              {t.home.missingFiles(last.problems.count)}
              <button type="button" class="link" onclick={() => (listed = last.problems)}>
                {t.home.seeList}
              </button>
            </p>
          {/if}
          {#if errors[b.id]}<p class="bad" role="alert">{errorText(errors[b.id]!)}</p>{/if}
        {/if}

        <div class="actions start">
          {#if running}
            <button type="button" class="secondary" onclick={stop} disabled={job.stopping}>
              {t.home.stop}
            </button>
          {:else}
            <button
              type="button"
              class="secondary"
              disabled={job.id !== null}
              onclick={() => void run(b.id)}>{t.home.run}</button
            >
            <button type="button" class="link" onclick={() => onrecover(b.id)}>
              {t.ui.restore}
            </button>
            <button type="button" class="link" onclick={() => onedit(b)}>{t.ui.edit}</button>
            <button
              type="button"
              class="link bad"
              onclick={() => (asking = { id: b.id, kind: "forget" })}>{t.ui.remove}</button
            >
          {/if}
        </div>
      </article>
    {/each}
  </section>
  <p>{t.home.manual}</p>
{/if}

{#if asking && asked}
  {const { id, kind } = $derived(asking)}
  <AskPassword
    title={kind === "forget" ? t.home.forgetTitle(asked.name) : asked.name}
    help={kind === "forget" ? t.home.forgetHelp(asked.folder) : t.ask.keyMissing}
    confirm={kind === "forget" ? t.ui.remove : t.home.run}
    danger={kind === "forget"}
    onclose={() => (asking = null)}
    onsubmit={async (password) => {
      if (kind === "forget") {
        await api.forget(id, password);
        await load();
      } else {
        await run(id, password);
      }
      asking = null;
    }}
  />
{/if}

{#if listed}
  <Dialog title={t.home.missingFiles(listed.count)} onclose={() => (listed = null)}>
    <ul class="problems">
      {#each listed.first as line, i (i)}<li>{line}</li>{/each}
    </ul>
    <div class="actions">
      <button type="button" class="primary" onclick={() => (listed = null)}>{t.ui.close}</button>
    </div>
  </Dialog>
{/if}
