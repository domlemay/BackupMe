<script lang="ts">
  import { api, failure, type Account, type Cloud, type Copy, type Disk, type Row } from "../api";
  import { errorText, soon, t } from "../i18n";
  import { during, job } from "../job.svelte";
  import { refresh } from "../overview.svelte";
  import { join } from "../rules";
  import { mountOf, placeName } from "../places";
  import { working } from "../runs.svelte";
  import Choice from "./Choice.svelte";
  import Dialog from "./Dialog.svelte";
  import Icon from "./Icon.svelte";
  import PlacePicker from "./PlacePicker.svelte";
  import Reconnect from "./Reconnect.svelte";
  import Working from "./Working.svelte";

  let { row }: { row: Row } = $props();
  const c = t.copies;

  let form = $state<"add" | "quick" | null>(null);
  let removing = $state.raw<Copy | null>(null);
  let disks = $state.raw<Disk[]>([]);
  let clouds = $state.raw<Cloud[]>([]);
  let folder = $state("");
  let remote = $state(false);
  let account = $state.raw<Account | null>(null);
  let reconnecting = $state.raw<Copy | null>(null);
  let monthly = $state(false);
  let keep = $state(6);
  let verify = $state(true);
  let busy = $state(false);
  let error = $state("");
  let done = $state("");

  /** Une copie rapide occupe la fenêtre sous ce nom. */
  const quickId = $derived(`copy:${row.id}`);
  const copying = $derived(job.id === quickId);

  /** Un disque qui brise emporte la sauvegarde et la copie. Un cloud l'envoie ailleurs. */
  const sameDisk = $derived.by(() => {
    if (!folder || remote || row.server || clouds.some((x) => folder.startsWith(x.path))) return false;
    const mount = mountOf(folder, disks);
    return mount !== undefined && mount === mountOf(row.folder, disks);
  });

  /** Copies lisibles envoyées hors de la maison. */
  const exposed = $derived.by(() => {
    if (row.format !== "plain") return "";
    if (remote) return account?.server.host ?? "";
    return clouds.find((x) => folder.startsWith(x.path))?.name ?? "";
  });

  async function open(kind: "add" | "quick"): Promise<void> {
    error = done = "";
    remote = false;
    account = null;
    try {
      const p = await api.places();
      disks = p.disks;
      clouds = kind === "add" ? p.clouds : [];
      // Un autre disque que celui de la sauvegarde, sinon la copie ne sert à rien.
      const other = p.disks.filter((d) => d.mount !== "/" && (row.server || !row.folder.startsWith(d.mount)));
      const best = other.find((d) => d.removable) ?? other[0];
      folder = best ? join(best.mount, "BackupMe") : "";
      form = kind;
    } catch (e) {
      error = errorText(failure(e));
    }
  }

  async function add(): Promise<void> {
    busy = true;
    error = "";
    try {
      await api.addCopy(row.id, folder, account, monthly ? { every: "month", keep } : { every: "backup" });
      form = null;
      await refresh();
    } catch (e) {
      error = errorText(failure(e));
      account = null;
    }
    busy = false;
  }

  async function quick(): Promise<void> {
    error = done = "";
    try {
      done = c.quickDone(await during(quickId, () => api.quickCopy(row.id, folder, verify)));
      form = null;
    } catch (e) {
      const f = failure(e);
      if (f.code !== "cancelled") error = errorText(f);
    }
  }

  async function remove(copy: Copy): Promise<void> {
    removing = null;
    try {
      await api.removeCopy(row.id, copy.id);
      await refresh();
    } catch (e) {
      error = errorText(failure(e));
    }
  }
</script>

<section class="stack">
  <h2>{c.title}</h2>
  <p>{row.format === "plain" ? c.introPlain : c.intro}</p>
  {#if row.copies.length}
    <ul class="card">
      {#each row.copies as x (x.id)}
        <li class="line">
          <div class="grow">
            <strong>{x.when.every === "month" ? c.monthly(x.when.keep) : c.each}</strong>
            <span class="path">{placeName(x)}</span>
            {#if x.error}<span class="bad">{errorText(x.error)}</span>{/if}
            <span>{x.done ? c.last(soon(x.done)) : c.waiting}</span>
          </div>
          {#if x.server}
            <button type="button" class="link" onclick={() => (reconnecting = x)}>{t.server.reconnect}</button>
          {/if}
          <button
            type="button"
            class="link"
            aria-label="{t.ui.remove} : {placeName(x)}"
            onclick={() => (removing = x)}>{t.ui.remove}</button
          >
        </li>
      {/each}
    </ul>
  {/if}

  {#if copying}
    <Working {row} work={job.progress
        ? { stage: "copy", share: job.progress.percent_done, done: job.progress.bytes_done, total: job.progress.total_bytes }
        : { stage: "prepare", share: 0, done: 0, total: 0 }} />
    <div class="actions start">
      <button type="button" class="secondary" disabled={job.stopping} onclick={() => { job.stopping = true; void api.cancel(); }}>
        {t.home.stop}
      </button>
    </div>
  {:else if form}
    <div class="panel">
      <h2>{form === "add" ? c.addTitle : c.quickTitle}</h2>
      <PlacePicker bind:folder bind:remote bind:account servers={form === "add"} {disks} {clouds} />
      {#if sameDisk}<p class="notice"><Icon name="warn" />{c.sameDisk}</p>{/if}
      {#if exposed}<p class="notice"><Icon name="warn" />{t.wizard.plainWarningOnline(exposed)}</p>{/if}
      {#if form === "add"}
        <fieldset>
          <Choice name="when" title={c.each} help={c.eachHelp} checked={!monthly} onpick={() => (monthly = false)} />
          <Choice name="when" title={c.month} help={c.monthHelp} checked={monthly} onpick={() => (monthly = true)} />
        </fieldset>
        {#if monthly}
          <label class="field narrow">
            {c.keep}
            <input type="number" min="1" max="24" bind:value={keep} />
          </label>
        {/if}
      {:else}
        <label class="check">
          <input type="checkbox" bind:checked={verify} />
          <span><strong>{c.verify}</strong><br />{c.verifyHelp}</span>
        </label>
      {/if}
      <div class="actions start">
        {#if form === "add"}
          <button type="button" class="primary" disabled={busy || (remote ? !account : !folder) || (monthly && !(keep >= 1 && keep <= 24))} onclick={() => void add()}>{busy && remote ? t.server.connecting : c.addConfirm}</button>
        {:else}
          <button type="button" class="primary" disabled={!folder || job.id !== null || !!working(row)} onclick={() => void quick()}>{c.quickConfirm}</button>
        {/if}
        <button type="button" class="secondary" onclick={() => (form = null)}>{t.ui.cancel}</button>
      </div>
    </div>
  {:else}
    <div class="actions start">
      <button type="button" class="secondary" onclick={() => void open("add")}><Icon name="plus" />{c.add}</button>
      <button type="button" class="secondary" onclick={() => void open("quick")}><Icon name="disk" />{c.quick}</button>
    </div>
  {/if}
  {#if done}<p class="good strong" role="status"><Icon name="check" />{done}</p>{/if}
  {#if error}<p class="bad" role="alert">{error}</p>{/if}
</section>

{#if removing}
  {const x = $derived(removing)}
  <Dialog title={c.removeTitle} onclose={() => (removing = null)}>
    <p>{c.removeHelp(placeName(x))}</p>
    <div class="actions">
      <button type="button" class="secondary" onclick={() => (removing = null)}>{t.ui.cancel}</button>
      <button type="button" class="danger" onclick={() => void remove(x)}>{t.ui.remove}</button>
    </div>
  </Dialog>
{/if}
{#if reconnecting?.server}
  <Reconnect
    id={row.id}
    copy={reconnecting.id}
    server={reconnecting.server}
    folder={reconnecting.folder}
    onclose={() => (reconnecting = null)}
  />
{/if}
