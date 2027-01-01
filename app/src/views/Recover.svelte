<script lang="ts">
  import { onDestroy } from "svelte";
  import {
    api,
    failure,
    type Account,
    type Backup,
    type Item,
    type Match,
    type Matches,
    type Place,
    type Restored,
    type Source,
    type Version,
  } from "../api";
  import { bytes, errorText, number, percent, t, today, when } from "../i18n";
  import { during, job } from "../job.svelte";
  import AskPassword from "../parts/AskPassword.svelte";
  import Bar from "../parts/Bar.svelte";
  import Box from "../parts/Box.svelte";
  import Dialog from "../parts/Dialog.svelte";
  import Icon from "../parts/Icon.svelte";
  import ServerForm from "../parts/ServerForm.svelte";
  import { placeName } from "../places";

  let { id }: { id: string | null } = $props();
  const r = t.recover;
  const OTHER = "other";
  const SERVER = "server";

  let backups = $state.raw<Backup[]>([]);
  let choice = $state("");
  let source = $state.raw<Source | null>(null);
  let versions = $state.raw<Version[] | null>(null);
  let version = $state.raw<Version | null>(null);
  let trail = $state.raw<{ name: string; path: string }[]>([]);
  let items = $state.raw<Item[] | null>(null);
  let picked = $state.raw<Set<string>>(new Set());
  let windows = $state(false);
  let text = $state("");
  /** Recherche affichée à la place des versions. `null` pendant qu'elle roule. */
  let search = $state.raw<{ text: string; matches: Matches | null } | null>(null);
  let where = $state<Place["kind"]>("beside");
  let error = $state("");
  let result = $state.raw<Restored | null>(null);
  let otherFolder = $state<string | null>(null);
  let asking = $state<
    | { kind: "unlock"; id: string }
    | { kind: "open"; folder: string; account: Account | null }
    | { kind: "restore"; items: string[]; place: Place }
    | null
  >(null);
  /** Formulaire du serveur ouvert, puis compte accepté. */
  let onServer = $state(false);
  let account = $state.raw<Account | null>(null);
  $effect(() => {
    if (account) void tryOpen(account.folder, account);
  });
  let confirming = $state.raw<string[] | null>(null);

  // Une recherche échouée laisse voir les versions.
  const looking = $derived(error ? null : search);
  const running = $derived(job.id === "restore");
  // Sur un autre ordinateur, l'emplacement d'origine n'existe pas.
  const local = $derived(source?.kind === "known");

  /** Copies lisibles : aucun mot de passe n'existe. */
  const plain = $derived(source?.kind === "known" && backups.find((b) => b.id === choice)?.format === "plain");

  const places = $derived<Place["kind"][]>(local ? ["beside", "folder", "replace"] : ["folder"]);

  onDestroy(() => void api.closeVault());

  /** Ignore la réponse d'une demande que la personne a déjà remplacée. */
  let turn = 0;
  async function ask<T>(work: Promise<T>, use: (value: T) => void): Promise<void> {
    const mine = ++turn;
    error = "";
    try {
      const value = await work;
      if (mine === turn) use(value);
    } catch (e) {
      if (mine !== turn) return;
      const f = failure(e);
      if (f.code === "key_missing" && source?.kind === "known") {
        asking = { kind: "unlock", id: source.id };
      } else error = errorText(f);
    }
  }

  function show(s: Source): void {
    source = s;
    versions = version = items = result = search = null;
    text = "";
    picked = new Set();
    trail = [];
    if (s.kind === "opened") where = "folder";
    void ask(api.versions(s), (list) => {
      versions = list;
      if (list[0]) choose(list[0]);
    });
  }

  function choose(v: Version): void {
    version = v;
    picked = new Set();
    result = null;
    enter([]);
  }

  function enter(to: { name: string; path: string }[]): void {
    if (!source || !version) return;
    trail = to;
    items = null;
    void ask(api.browse(source, version, to.at(-1)?.path ?? ""), (list) => (items = list));
  }

  function look(e: SubmitEvent): void {
    e.preventDefault();
    if (!source) return;
    const wanted = text.trim();
    // Les mêmes règles que le moteur, pour dire quoi corriger.
    if (wanted.replace(/[*?]/g, "").length < 2 || wanted.includes("/")) {
      turn++;
      search = null;
      error = r.tooShort;
      return;
    }
    search = { text: wanted, matches: null };
    result = null;
    void ask(api.search(source, wanted), (matches) => (search = { text: wanted, matches }));
  }

  function closeSearch(): void {
    search = null;
    enter(trail);
  }

  const folderOf = (path: string) => path.slice(0, path.lastIndexOf("/"));
  /** Comme la personne le connaît : `/C/Users` est écrit `C:\Users` sous Windows. */
  function shown(path: string): string {
    const drive = windows ? /^\/([a-z])(\/.*|)$/i.exec(path) : null;
    return drive ? `${drive[1]}:${(drive[2] || "/").replaceAll("/", "\\")}` : path || "/";
  }
  const dateOf = (m: Match) => when(versions?.find((v) => v.id === m.version)?.time ?? "");

  /** Ouvre la version au bon dossier, avec l'élément déjà coché. */
  function open(m: Match): void {
    const v = versions?.find((v) => v.id === m.version);
    if (!v) return;
    search = null;
    version = v;
    picked = new Set([m.path]);
    result = null;
    const path = folderOf(m.path);
    enter(path ? [{ name: path.slice(path.lastIndexOf("/") + 1), path }] : []);
  }

  async function select(value: string): Promise<void> {
    onServer = value === SERVER;
    account = null;
    if (onServer) return;
    if (value !== OTHER) {
      otherFolder = null;
      show({ kind: "known", id: value });
      return;
    }
    const folder = await api.pickFolder();
    if (folder) await tryOpen(folder, null);
    // Sans dossier choisi, la liste revient à ce qui est affiché.
    else choice = source?.kind === "known" ? source.id : otherFolder ? OTHER : "";
  }

  /** Des copies lisibles s'ouvrent sans rien demander. Un coffre, non. */
  async function tryOpen(folder: string, a: Account | null): Promise<void> {
    error = "";
    try {
      await opened("", folder, a);
    } catch (e) {
      const f = failure(e);
      if (f.code === "wrong_password") {
        asking = { kind: "open", folder, account: a };
        return;
      }
      error = errorText(f);
      account = null;
      if (!onServer) choice = source?.kind === "known" ? source.id : otherFolder ? OTHER : "";
    }
  }

  async function opened(password: string, folder: string, a: Account | null): Promise<void> {
    await api.openVault(password, null, folder, a);
    otherFolder = placeName({ folder, server: a?.server ?? null });
    onServer = false;
    account = null;
    choice = OTHER;
    show({ kind: "opened" });
  }

  function flip(path: string): void {
    const next = new Set(picked);
    if (!next.delete(path)) next.add(path);
    picked = next;
    result = null;
  }

  async function begin(list: string[], confirmed = false): Promise<void> {
    let place: Place;
    if (where === "folder") {
      const folder = await api.pickFolder();
      if (!folder) return;
      place = { kind: "folder", folder };
    } else place = { kind: where };
    if (where === "replace" && !confirmed) confirming = list;
    else if (source?.kind === "known" && !plain) asking = { kind: "restore", items: list, place };
    else await restore(list, place, "");
  }

  async function restore(list: string[], place: Place, password: string): Promise<void> {
    if (!source || !version) return;
    const request = { source, version, items: list, place, label: r.label(today()), password };
    result = null;
    error = "";
    try {
      result = await during("restore", () => api.restore(request));
      picked = new Set();
      if (trail.length || items) enter(trail);
    } catch (e) {
      error = errorText(failure(e));
    }
  }

  async function answer(password: string): Promise<void> {
    if (!asking) return;
    const a = asking;
    if (a.kind === "restore") {
      // Vérifié avant de fermer la boîte, pour laisser corriger le mot de passe.
      if (source?.kind === "known") await api.openVault(password, source.id, null);
      asking = null;
      void restore(a.items, a.place, password);
      return;
    } else if (a.kind === "unlock") {
      await api.openVault(password, a.id, null);
      show({ kind: "known", id: a.id });
    } else {
      await opened(password, a.folder, a.account);
    }
    asking = null;
  }

  function dismiss(): void {
    if (asking?.kind === "open") {
      account = null;
      if (!onServer) choice = source?.kind === "known" ? source.id : otherFolder ? OTHER : "";
    }
    asking = null;
  }

  api.overview().then(
    ({ backups: list, os }) => {
      backups = list;
      windows = os === "windows";
      const first = list.find((b) => b.id === id) ?? list.find((b) => b.runs.length) ?? list[0];
      if (first) {
        choice = first.id;
        show({ kind: "known", id: first.id });
      }
    },
    (e: unknown) => (error = errorText(failure(e))),
  );

  const askTitle = $derived(
    asking?.kind === "open" ? r.otherTitle : asking?.kind === "restore" ? t.ask.restore : t.ui.restore,
  );
</script>

<header>
  <h1>{r.title}</h1>
  <p>{r.intro}</p>
</header>

{#if backups.length}
  <label class="field narrow">
    {r.backup}
    <select
      bind:value={choice}
      disabled={running}
      onchange={(e) => void select(e.currentTarget.value)}
    >
      {#each backups as b (b.id)}<option value={b.id}>{b.name}</option>{/each}
      <option value={OTHER}>{otherFolder ?? r.openOther}</option>
      <option value={SERVER}>{r.openServer}</option>
    </select>
  </label>
{:else}
  <p>{otherFolder ?? r.none}</p>
{/if}
{#if !backups.length || otherFolder}
  <div>
    <button
      type="button"
      class="secondary"
      disabled={running}
      onclick={() => void select(OTHER)}>{r.openOther}</button
    >
    <button
      type="button"
      class="secondary"
      disabled={running}
      onclick={() => void select(SERVER)}>{r.openServer}</button
    >
  </div>
{/if}
{#if onServer}
  <section class="panel">
    <ServerForm bind:account help={t.server.openHelp} />
  </section>
{/if}

{#if !onServer && source && !versions && !error && !asking}<p aria-live="polite">{t.ui.loading}</p>{/if}
{#if !onServer && versions && !versions.length}<p>{r.noVersion}</p>{/if}

{#if !onServer && versions?.length}
  <form class="row" role="search" onsubmit={look}>
    <label class="field grow">
      {r.search}
      <input type="search" bind:value={text} placeholder={r.searchHint} maxlength="200" disabled={running} />
    </label>
    <button type="submit" class="secondary" disabled={running || !text.trim()}>{r.find}</button>
  </form>
{/if}

{#if !onServer && looking}
  <section aria-label={r.results(looking.text)}>
    <h2>{r.results(looking.text)}</h2>
    <p><button type="button" class="link" onclick={closeSearch}>{r.closeSearch}</button></p>
    {#if looking.matches}
      <ul class="items card">
        {#each looking.matches.found as m (`${m.path} ${m.size} ${m.modified}`)}
          <li>
            <button type="button" class="pick found" onclick={() => open(m)}>
              <span class="kind"><Icon name={m.folder ? "folder" : "file"} /></span>
              <span class="name">
                {m.name}
                <span class="small path">{shown(folderOf(m.path))}</span>
                <span class="small">
                  {m.folder ? "" : `${r.modified(when(m.modified))}. `}{r.inVersions(m.count, dateOf(m))}
                </span>
              </span>
              <span class={["tag", { warn: m.state !== "same" }]}>{r.states[m.state]}</span>
              <span class="size">{m.folder ? "" : bytes(m.size)}</span>
              <Icon name="open" size={18} />
            </button>
          </li>
        {:else}
          <li class="note">{r.nothing}</li>
        {/each}
      </ul>
      {#if looking.matches.more}<p class="warn">{r.more}</p>{/if}
    {:else}<p aria-live="polite">{r.searching}</p>{/if}
  </section>
{/if}

{#if !onServer && versions?.length && version && !looking}
  <div class="columns">
    <section class="versions" aria-label={r.versions}>
      <h2>{r.versions}</h2>
      {#each versions as v (v.id)}
        <button
          type="button"
          class="version"
          aria-pressed={v === version}
          disabled={running}
          onclick={() => choose(v)}
        >
          <strong>{when(v.time)}</strong>
          <span>
            {t.wizard.files(
              number(v.summary.total_files_processed),
              v.summary.total_files_processed === 1,
            )}, {bytes(v.summary.total_bytes_processed)}
          </span>
        </button>
      {/each}
    </section>
    <section class="wide" aria-label={r.files}>
      <h2>{r.versionOf(when(version.time))}</h2>
      {#if !local}<p>{r.fromComputer(version.hostname)}</p>{/if}
      <div class="card">
        <div class="trail">
          <button type="button" class="link" onclick={() => enter([])}>{r.root}</button>
          {#each trail as step, i (step.path)}
            <span aria-hidden="true">›</span>
            <button type="button" class="link" onclick={() => enter(trail.slice(0, i + 1))}>
              {step.name}
            </button>
          {/each}
        </div>
        {#if items}
          <ul class="items">
            {#each items as item (item.path)}
              {const inherited = $derived(trail.some((s) => picked.has(s.path)))}
              {const on = $derived(inherited || picked.has(item.path))}
              <li>
                <button
                  type="button"
                  class="pick"
                  role="checkbox"
                  aria-checked={on}
                  disabled={inherited || running}
                  onclick={() => flip(item.path)}
                >
                  <Box checked={on ? "on" : "off"} />
                  <span class="kind"><Icon name={item.folder ? "folder" : "file"} /></span>
                  <span class="name">{item.name}</span>
                  <span class={["tag", { warn: item.state !== "same" }]}>{r.states[item.state]}</span>
                  <span class="size">{item.folder ? "" : bytes(item.size)}</span>
                </button>
                {#if item.folder}
                  <button
                    type="button"
                    class="fold"
                    aria-label={t.wizard.open(item.name)}
                    onclick={() => enter([...trail, { name: item.name, path: item.path }])}
                    ><Icon name="open" size={18} /></button
                  >
                {:else}<span class="fold"></span>{/if}
              </li>
            {:else}
              <li class="note">{t.wizard.emptyFolder}</li>
            {/each}
          </ul>
        {:else if !error}
          <p class="note">{t.ui.loading}</p>
        {/if}
      </div>
    </section>
  </div>

  <fieldset disabled={running}>
    <legend>{r.where}</legend>
    <div class="row">
      {#each places as kind (kind)}
        <label class="check">
          <input type="radio" name="where" value={kind} bind:group={where} />
          <span><strong>{r[kind]}</strong><br />{r[`${kind}Help`]}</span>
        </label>
      {/each}
    </div>
  </fieldset>
{/if}

{#if error}<p class="bad" role="alert">{error}</p>{/if}
{#if result}
  <div class="panel" role="status" {@attach (node) => node.scrollIntoView({ block: "nearest" })}>
    <strong class={result.problems.count ? "warn" : "good"}>
      {result.problems.count ? r.doneProblems(result.problems.count) : r.done}
    </strong>
    <ul class="problems">
      {#each result.paths.slice(0, 10) as p (p)}<li>{p}</li>{/each}
      {#if result.paths.length > 10}<li>…</li>{/if}
      {#each result.problems.first as p, i (i)}<li class="warn">{p}</li>{/each}
    </ul>
  </div>
{/if}

{#if !onServer && versions?.length && !looking}
  <footer>
    {#if running}
      <div class="grow">
        <strong>{r.running} {job.progress ? percent(job.progress.percent_done) : ""}</strong>
        <Bar value={job.progress?.percent_done ?? 0} label={r.running} />
      </div>
      <button type="button" class="secondary" onclick={() => void api.cancel()}>
        {t.home.stop}
      </button>
    {:else}
      <span>{local && !plain ? r.passwordAsked : ""}</span>
      <div class="actions">
        <button
          type="button"
          class="secondary"
          disabled={job.id !== null}
          onclick={() => void begin([])}>{r.all}</button
        >
        <button
          type="button"
          class="primary"
          disabled={!picked.size || job.id !== null}
          onclick={() => void begin([...picked])}>{r.some(picked.size)}</button
        >
      </div>
    {/if}
  </footer>
{/if}

{#if confirming}
  {const list = $derived(confirming)}
  <Dialog title={r.replaceTitle} onclose={() => (confirming = null)}>
    <p>{r.replaceWarning}</p>
    <div class="actions">
      <button type="button" class="secondary" onclick={() => (confirming = null)}>
        {t.ui.cancel}
      </button>
      <button
        type="button"
        class="danger"
        onclick={() => {
          confirming = null;
          void begin(list, true);
        }}>{r.replaceConfirm}</button
      >
    </div>
  </Dialog>
{/if}

{#if asking}
  <AskPassword
    title={askTitle}
    help={asking.kind === "open" ? placeName({ folder: asking.folder, server: asking.account?.server ?? null }) : asking.kind === "unlock" ? t.ask.keyMissing : ""}
    onclose={dismiss}
    onsubmit={answer}
  />
{/if}
