<script lang="ts">
  import { api, failure, type Failure, type Options, type Row, type Version } from "../api";
  import { bytes, duration, errorText, number, scheduleText, soon, t, when } from "../i18n";
  import { during, job } from "../job.svelte";
  import { refresh } from "../overview.svelte";
  import AskPassword from "../parts/AskPassword.svelte";
  import Bar from "../parts/Bar.svelte";
  import Copies from "../parts/Copies.svelte";
  import Preparations from "../parts/Preparations.svelte";
  import Icon from "../parts/Icon.svelte";
  import Reconnect from "../parts/Reconnect.svelte";
  import Missing from "../parts/Missing.svelte";
  import ScheduleForm from "../parts/ScheduleForm.svelte";
  import Working from "../parts/Working.svelte";
  import { placeName } from "../places";
  import { runs, start, stop, working } from "../runs.svelte";

  let {
    row,
    os,
    onback,
    onedit,
    onrecover,
  }: { row: Row; os: string; onback: () => void; onedit: () => void; onrecover: () => void } = $props();
  const d = t.detail;

  let draft = $state.raw<Options | null>(null);
  let versions = $state.raw<Version[] | null>(null);
  let managing = $state(false);
  let reconnecting = $state(false);
  let asking = $state.raw<{ kind: "forget" } | { kind: "version"; version: Version } | null>(null);
  let error = $state("");
  let busy = $state(false);

  const work = $derived(working(row));
  const last = $derived(row.runs[0]);

  // Le nombre de versions change après chaque exécution.
  $effect(() => {
    void row.runs[0]?.started;
    void load();
  });
  async function load(): Promise<void> {
    try {
      versions = await api.versions({ kind: "known", id: row.id });
    } catch {
      versions = null;
    }
  }

  type Step = keyof typeof t.alerts.steps;
  const spaceCodes: string[] = ["not_enough_space", "disk_full"];
  function stepsFor(f: Failure | null): Step {
    if (!f) return "other";
    if (spaceCodes.includes(f.code)) return "space";
    if (f.code === "vault_missing" || f.code === "sources_missing") return f.code;
    if (f.code === "key_missing" || f.code === "wrong_password") return "key";
    if (f.code === "server_unreachable" || f.code === "server_changed") return f.code;
    if (f.code === "server_refused" || f.code === "server_no_keys") return "server_refused";
    if (f.code === "preparation_failed") return "preparation";
    return "other";
  }
  const problems = $derived(
    row.alerts.map((a) => {
      if (a.kind === "failed")
        return {
          title: t.alerts.failed,
          text: `${a.error ? `${errorText(a.error)} ` : ""}${t.alerts.safe}`,
          steps: t.alerts.steps[stepsFor(a.error)],
          server: !!row.server && !!a.error?.code.startsWith("server_"),
        };
      if (a.kind === "late")
        return { title: t.alerts.late(a.days), text: t.alerts.safe, steps: t.alerts.steps.late };
      if (a.kind === "copy_failed")
        return {
          title: t.alerts.copy_failed,
          text: `${a.folder} : ${errorText(a.error)}`,
          steps: a.error.code.startsWith("server_")
            ? [t.alerts.steps.copy[0]!, ...t.alerts.steps[stepsFor(a.error)]]
            : t.alerts.steps.copy,
        };
      if (a.kind === "after_failed")
        return { title: t.alerts.after_failed, text: errorText(a.error), steps: t.alerts.steps.after };
      if (a.kind === "low_space")
        return { title: t.alerts.low_space(bytes(a.free)), text: "", steps: t.alerts.steps.space };
      if (a.kind === "suspect")
        return {
          title: t.alerts.suspect,
          text: t.alerts.suspectText(when(a.since), number(a.lost), number(a.of)),
          steps: t.alerts.steps.suspect,
          normal: true,
        };
      return { title: t.alerts.damaged, text: "", steps: t.alerts.steps.damaged };
    }),
  );
  const full = $derived(
    row.alerts.some((a) => a.kind === "failed" && a.error && spaceCodes.includes(a.error.code)),
  );

  async function save(options: Options): Promise<void> {
    busy = true;
    error = "";
    try {
      await api.setOptions(row.id, options);
      await refresh();
      draft = null;
    } catch (e) {
      error = errorText(failure(e));
    }
    busy = false;
  }

  async function accept(): Promise<void> {
    busy = true;
    error = "";
    try {
      await api.acceptChanges(row.id);
      await refresh();
    } catch (e) {
      error = errorText(failure(e));
    }
    busy = false;
  }

  const length = (r: { started: string; finished: string }) =>
    duration(Math.max(1, Math.round((Date.parse(r.finished) - Date.parse(r.started)) / 1000)));
</script>

<button type="button" class="link back" onclick={draft ? () => (draft = null) : onback}>
  <Icon name="back" size={18} />{draft ? row.name : d.back}
</button>

{#if draft}
  <header>
    <h1>{t.schedule.title}</h1>
    <p>{t.schedule.intro}</p>
  </header>
  <ScheduleForm bind:options={draft} remote={!!row.server} />
  {#if error}<p class="bad" role="alert">{error}</p>{/if}
  <footer>
    <span></span>
    <div class="actions">
      <button type="button" class="secondary" onclick={() => (draft = null)}>{t.ui.cancel}</button>
      <button type="button" class="primary" disabled={busy} onclick={() => draft && void save(draft)}>
        {t.ui.save}
      </button>
    </div>
  </footer>
{:else}
  <header class="page">
    <div>
      <h1>{row.name}</h1>
      <p>
        {#if last?.files}{t.wizard.files(number(last.files), last.files === 1)}, {bytes(last.bytes)},{" "}{/if}{row.options.paused ? d.paused : scheduleText(row.options.schedule)}
      </p>
    </div>
    <div class="actions">
      <button type="button" class="secondary" onclick={onrecover}>
        <Icon name="restore" />{t.ui.restore}
      </button>
      {#if work}
        <button type="button" class="secondary" disabled={job.stopping} onclick={() => void stop(row)}>
          {t.home.stop}
        </button>
      {:else}
        <button type="button" class="primary" disabled={job.id !== null} onclick={() => start(row)}>
          {full ? d.freed : row.alerts.some((a) => a.kind !== "suspect") ? d.retry : t.home.run}
        </button>
      {/if}
    </div>
  </header>

  {#if work}<div class="stack"><Working {row} {work} /></div>{/if}
  {#if runs.errors[row.id]}<p class="bad" role="alert">{errorText(runs.errors[row.id]!)}</p>{/if}

  {#each problems as p (p)}
    <section class="problem">
      <Icon name="warn" size={26} />
      <div class="grow">
        <h2>{p.title}</h2>
        {#if p.text}<p>{p.text}</p>{/if}
        <strong>{d.whatToDo}</strong>
        <ul>
          {#each p.steps as s (s)}<li>{s}</li>{/each}
        </ul>
        {#if "server" in p && p.server}
          <div class="actions start">
            <button type="button" class="secondary" onclick={() => (reconnecting = true)}>{t.server.reconnect}</button>
          </div>
        {/if}
        {#if "normal" in p}
          <div class="actions start">
            <button type="button" class="secondary" disabled={busy} onclick={() => void accept()}>{t.alerts.normal}</button>
          </div>
          {#if error}<p class="bad" role="alert">{error}</p>{/if}
        {/if}
      </div>
    </section>
  {/each}

  <div class="columns">
    <section class="wide">
      <h2>{d.recent}</h2>
      {#if row.runs.length}
        <div class="card scroll">
          <table>
            <thead>
              <tr><th>{d.date}</th><th>{d.result}</th><th>{d.changes}</th><th>{d.length}</th></tr>
            </thead>
            <tbody>
              {#each row.runs as r (r.started)}
                <tr>
                  <td>{soon(r.started)}{#if !r.scheduled}<br /><span class="small">{d.caught}</span>{/if}</td>
                  <td class={r.outcome === "success" ? "good" : r.outcome === "failed" ? "bad" : "warn"}>
                    {t.home.outcomes[r.outcome]}
                    {#if r.error}<br /><span class="small">{errorText(r.error)}</span>{/if}
                    {#if r.upkeep}<br /><span class="small">{errorText(r.upkeep)}</span>{/if}
                    {#if r.after}<br /><span class="small">{errorText(r.after)}</span>{/if}
                  </td>
                  <td>{r.files ? bytes(r.added) : ""}</td>
                  <td>{length(r)}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      {:else}<p>{t.home.never}</p>{/if}
      {#if last}<Missing problems={last.problems} />{/if}
      <Copies {row} />
      <Preparations {row} {os} />
    </section>

    <aside>
      <section class="panel">
        <h2>{d.protection}</h2>
        <dl class="tall">
          <dt>{d.schedule}</dt>
          <dd>
            {scheduleText(row.options.schedule)}
            {#if row.options.paused}<br /><span class="warn">{d.paused}</span>
            {:else if row.next}<br /><span class="small">{t.home.next(soon(row.next))}</span>{/if}
          </dd>
          <dt>{d.keep}</dt>
          <dd>{t.schedule.keepShort[row.options.keep]}</dd>
          <dt>{d.format}</dt>
          <dd>
            {t.wizard.formats[row.format].title}
            {#if row.format === "plain"}<br /><span class="small">{d.plainWhere}</span>{/if}
          </dd>
          <dt>{d.versions}</dt>
          <dd>{versions ? number(versions.length) : t.ui.unknown}</dd>
          <dt>{d.lastCheck}</dt>
          <dd>{row.checked ? soon(row.checked) : d.notChecked}</dd>
          <dt>{d.lastTrial}</dt>
          <dd>{row.tried ? soon(row.tried) : d.notChecked}</dd>
          <dt>{d.destination}</dt>
          <dd class="path">
            {placeName(row)}
            {#if row.server}<br /><button type="button" class="link" onclick={() => (reconnecting = true)}>{t.server.reconnect}</button>{/if}
          </dd>
        </dl>
        {#if row.space}
          <Bar value={1 - row.space.free / row.space.total} label={t.wizard.used} />
          <p class="small">{t.wizard.freeOf(bytes(row.space.free), bytes(row.space.total))}</p>
        {:else if !row.server}<p class="warn">{d.disconnected}</p>{/if}
        <p class="small">{d.checkHelp}</p>
      </section>
      <div class="actions start">
        <button type="button" class="secondary" onclick={() => (draft = row.options)}>{d.editSchedule}</button>
        <button type="button" class="secondary" onclick={onedit}>{d.editFiles}</button>
        {#if row.options.schedule.every !== "manual"}
          <button
            type="button"
            class="secondary"
            disabled={busy}
            onclick={() => void save({ ...row.options, paused: !row.options.paused })}
          >
            {row.options.paused ? d.resume : d.pause}
          </button>
        {/if}
        {#if versions?.length}
          <button type="button" class="secondary" aria-expanded={managing} onclick={() => (managing = !managing)}>
            {d.seeVersions}
          </button>
        {/if}
        <button type="button" class="danger" onclick={() => (asking = { kind: "forget" })}>{d.remove}</button>
      </div>
    </aside>
  </div>

  {#if error}<p class="bad" role="alert">{error}</p>{/if}
  {#if managing && versions}
    <section class="card pad">
      <h2>{d.versions}</h2>
      <ul class="full">
        {#each versions as v (v.id)}
          <li class="line">
            <span class="grow">{when(v.time)}</span>
            <button
              type="button"
              class="link bad"
              aria-label="{d.deleteVersion} : {when(v.time)}"
              disabled={!!work || job.id !== null}
              onclick={() => (asking = { kind: "version", version: v })}>{d.deleteVersion}</button
            >
          </li>
        {/each}
      </ul>
    </section>
  {/if}
{/if}

{#if asking}
  {const a = $derived(asking)}
  <AskPassword
    title={a.kind === "forget" ? t.home.forgetTitle(row.name) : d.deleteTitle(when(a.version.time))}
    help={a.kind === "forget" ? t.home.forgetHelp(placeName(row)) : d.deleteHelp}
    confirm={a.kind === "forget" ? d.remove : d.deleteConfirm}
    danger
    plain={row.format === "plain"}
    onclose={() => (asking = null)}
    onsubmit={async (password) => {
      if (a.kind === "forget") {
        await api.forget(row.id, password);
        onback();
      } else {
        await during("version", () => api.deleteVersion(row.id, a.version.id, password));
        await load();
        asking = null;
      }
      await refresh();
    }}
  />
{/if}
{#if reconnecting && row.server}
  <Reconnect
    id={row.id}
    server={row.server}
    folder={row.folder}
    onclose={() => (reconnecting = false)}
  />
{/if}
