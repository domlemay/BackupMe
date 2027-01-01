<script lang="ts">
  import { placeName } from "../places";
  import { api, type Alert, type Run } from "../api";
  import { bytes, errorText, number, soon, t, when } from "../i18n";
  import { job } from "../job.svelte";
  import { all, refresh } from "../overview.svelte";
  import Icon from "../parts/Icon.svelte";
  import Missing from "../parts/Missing.svelte";
  import ServiceNotice from "../parts/ServiceNotice.svelte";
  import UpdateNotice from "../parts/UpdateNotice.svelte";
  import Working from "../parts/Working.svelte";
  import { runs, start, stop, working } from "../runs.svelte";

  let {
    onnew,
    ondetail,
    onrecover,
  }: {
    onnew: () => void;
    ondetail: (id: string) => void;
    onrecover: (id: string) => void;
  } = $props();

  const backups = $derived(all.now?.backups ?? null);
  const good = $derived(backups?.filter((b) => !b.alerts.length).length ?? 0);
  const pausedUntil = $derived.by(() => {
    const p = all.now?.preferences.paused_until;
    return p && new Date(p) > new Date() ? p : null;
  });

  const tone = (r: Run | undefined) =>
    !r ? "" : r.outcome === "success" ? "good" : r.outcome === "failed" ? "bad" : "warn";

  function alertText(a: Alert): string {
    if (a.kind === "late") return t.alerts.late(a.days);
    if (a.kind === "low_space") return t.alerts.low_space(bytes(a.free));
    return t.alerts[a.kind];
  }
</script>

<header class="page">
  <div>
    <h1>{t.ui.backups}</h1>
    {#if backups?.length}<p>{t.alerts.protected(good, backups.length)}</p>{/if}
  </div>
  {#if backups?.length}
    <button type="button" class="primary" onclick={onnew}>
      <Icon name="plus" />{t.home.newBackup}
    </button>
  {/if}
</header>

{#if all.error}<p class="bad" role="alert">{errorText(all.error)}</p>{/if}
{#if backups?.length}<ServiceNotice />{/if}
<UpdateNotice />
{#if pausedUntil}
  <section class="notice wrap">
    <span class="grow">{t.home.pausedAll(soon(pausedUntil))}</span>
    <button type="button" class="secondary" onclick={() => void api.togglePause().then(refresh)}>
      {t.home.resume}
    </button>
  </section>
{/if}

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
      {const work = $derived(working(b))}
      <article>
        <div class="head">
          <span class="kind"><Icon name="disk" size={24} /></span>
          <div class="grow">
            <h2><button type="button" class="title" onclick={() => ondetail(b.id)}>{b.name}</button></h2>
            <p class="path">{placeName(b)}</p>
          </div>
          {#if b.runs.length}
            <div class="runs" role="img" aria-label={t.home.lastRuns}>
              {#each [...b.runs].reverse() as r (r.started)}
                <span class={tone(r)} title="{when(r.started)} : {t.home.outcomes[r.outcome]}"></span>
              {/each}
            </div>
          {/if}
        </div>

        {#each b.alerts as a (a)}
          <p class="notice">
            <Icon name="warn" /><span class="grow">{alertText(a)}</span>
            <button type="button" class="link" onclick={() => ondetail(b.id)}>{t.alerts.see}</button>
          </p>
        {/each}

        {#if work}
          <Working row={b} {work} />
        {:else}
          <p class="state" aria-live="polite">
            {#if last}
              <strong class={tone(last)}>{t.home.outcomes[last.outcome]}</strong>
              <span>{soon(last.finished)}</span>
              {#if last.files}
                <span>{t.wizard.files(number(last.files), last.files === 1)}, {bytes(last.bytes)}</span>
                <span>{t.home.added(bytes(last.added))}</span>
              {/if}
            {:else}
              <strong>{t.home.never}</strong>
            {/if}
            {#if b.options.paused}
              <span>{t.detail.paused}</span>
            {:else if b.next}
              <span>{b.state?.kind === "retrying" ? t.home.retry(soon(b.next)) : t.home.next(soon(b.next))}</span>
            {:else if b.options.schedule.every === "manual"}
              <span>{t.home.byHand}</span>
            {/if}
          </p>
          {#if last}<Missing problems={last.problems} />{/if}
          {#if runs.errors[b.id]}<p class="bad" role="alert">{errorText(runs.errors[b.id]!)}</p>{/if}
        {/if}

        <div class="actions start">
          {#if work}
            <button type="button" class="secondary" onclick={() => void stop(b)} disabled={job.stopping}>
              {t.home.stop}
            </button>
          {:else}
            <button type="button" class="secondary" disabled={job.id !== null} onclick={() => start(b)}>
              {t.home.run}
            </button>
          {/if}
          <button type="button" class="link" onclick={() => onrecover(b.id)}>{t.ui.restore}</button>
          <button type="button" class="link" onclick={() => ondetail(b.id)}>{t.home.details}</button>
        </div>
      </article>
    {/each}
  </section>
{/if}
