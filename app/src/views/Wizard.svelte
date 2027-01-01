<script lang="ts">
  import { onDestroy } from "svelte";
  import {
    api,
    failure,
    type Account,
    type Backup,
    type Cloud,
    type Destination,
    type Disk,
    type FileEntry,
    type Format,
    type NewBackup,
    type Options,
    type Selection,
    type Size,
  } from "../api";
  import { bytes, errorText, number, scheduleText, t } from "../i18n";
  import Bar from "../parts/Bar.svelte";
  import Icon from "../parts/Icon.svelte";
  import PlacePicker from "../parts/PlacePicker.svelte";
  import ScheduleForm from "../parts/ScheduleForm.svelte";
  import Tree from "../parts/Tree.svelte";
  import { diskName, placeName } from "../places";
  import { baseName, join, sources, type Rules } from "../rules";
  import { Sizes } from "../sizes.svelte";

  let {
    edit,
    onclose,
    oncreated,
  }: {
    /** Sauvegarde dont on change les fichiers, sinon nouvelle sauvegarde. */
    edit: Backup | null;
    onclose: () => void;
    oncreated: (id: string) => void;
  } = $props();

  const w = t.wizard;
  const MIN_PASSWORD = 10;
  /** Le résumé. */
  const LAST = 4;
  const sizes = new Sizes();
  onDestroy(() => sizes.stop());

  // svelte-ignore state_referenced_locally
  const old = edit?.selection;
  let step = $state(0);
  let error = $state("");
  let busy = $state(false);

  let name = $state("");
  let rules = $state.raw<Rules>(old?.rules ?? {});
  let skipTemporary = $state(old?.skip_temporary ?? true);
  let skipNames = $state(old?.skip_names.join("\n") ?? "");
  let showHidden = $state(false);
  let roots = $state.raw<{ entry: FileEntry; home: boolean }[]>([]);
  let disks = $state.raw<Disk[]>([]);
  let clouds = $state.raw<Cloud[]>([]);
  let total = $state.raw<Size | null>(null);

  let folder = $state("");
  let remote = $state(false);
  let account = $state.raw<Account | null>(null);
  let place = $state.raw<Destination | null>(null);

  let format = $state<Format>("vault");
  const FORMATS: Format[] = ["vault", "plain"];
  let password = $state("");
  let confirm = $state("");
  let key = $state("");
  let keyStored = $state(false);
  let keyNote = $state("");

  let options = $state.raw<Options>({
    schedule: { every: "day", hour: 20, minute: 0 },
    keep: "history",
    when_full: "stop",
    reserve: 0,
    paused: false,
  });

  const chosen = $derived(sources(rules));
  const selection = $derived<Selection>({
    rules,
    skip_temporary: skipTemporary,
    skip_names: skipNames
      .split("\n")
      .map((l) => l.trim())
      .filter(Boolean),
  });
  const draft = $derived<NewBackup>({ name: name.trim(), selection, format, destination: account?.folder ?? folder, server: account?.server ?? null, options });
  const tooSmall = $derived(!!total && place?.free != null && total.bytes > place.free);
  const mismatch = $derived(confirm !== "" && confirm !== password);
  const ready = $derived(
    [
      chosen.length > 0 && (edit !== null || name.trim() !== ""),
      (remote ? account !== null : folder !== "") && place !== null && !place.in_use && !tooSmall,
      format === "plain" || ([...password].length >= MIN_PASSWORD && confirm === password && keyStored),
      true,
      true,
    ][step] && !busy,
  );
  const sheet = $derived(w.keySheet(name.trim(), key));

  async function start(): Promise<void> {
    const p = await api.places();
    disks = p.disks;
    clouds = p.clouds;
    const root = (path: string, label: string, home: boolean, size = 0) => ({
      home,
      entry: { name: label, path, folder: true, hidden: false, size },
    });
    roots = [
      root(p.home, w.homeFolder, true),
      ...p.disks
        .filter((d) => d.mount !== "/")
        .map((d) => root(d.mount, diskName(d), false, d.total - d.free)),
    ];
    // Un disque externe d'abord : c'est le meilleur choix.
    const inHome = (d: Disk) => p.home.startsWith(d.mount);
    const best = p.disks.find((d) => d.removable) ?? p.disks.find((d) => !inHome(d));
    folder = join(best ? best.mount : p.home, "BackupMe");
    key = await api.newRecoveryKey();
  }
  void start().catch(show);

  function show(e: unknown): void {
    error = errorText(failure(e));
  }

  // Le calcul attend une courte pause, puis remplace celui qui était en cours.
  $effect(() => {
    const s = selection;
    total = null;
    if (!sources(s.rules).length) return;
    const timer = setTimeout(() => {
      api
        .measure("total", s)
        .then((size) => {
          if (size && s === selection) total = size;
        })
        .catch(show);
    }, 250);
    return () => clearTimeout(timer);
  });

  $effect(() => {
    if (step !== 1) return;
    const d = draft;
    const word = account?.password ?? "";
    place = null;
    if (remote ? !account : !folder) return;
    error = "";
    const timer = setTimeout(() => {
      api
        .destination(d, word)
        .then((p) => {
          if (d === draft) place = p;
        })
        .catch((e: unknown) => {
          if (d !== draft) return;
          show(e);
          // Le formulaire revient, pour corriger sans insister auprès du serveur.
          account = null;
        });
    }, 200);
    return () => clearTimeout(timer);
  });

  /** Cloud ou serveur qui recevra les fichiers. */
  const online = $derived(account?.server.host ?? clouds.find((c) => folder.startsWith(c.path))?.name);
  const plainWarning = $derived(online ? w.plainWarningOnline(online) : w.plainWarning);

  const currentDisk = $derived(
    disks
      .filter((d) => folder.startsWith(d.mount))
      .sort((a, b) => b.mount.length - a.mount.length)[0]?.mount,
  );

  async function next(): Promise<void> {
    error = "";
    if (edit) {
      busy = true;
      try {
        await api.updateSelection(edit.id, selection);
        onclose();
      } catch (e) {
        show(e);
      }
      busy = false;
    } else if (step < LAST) {
      step++;
    } else {
      busy = true;
      try {
        const made = await api.create(draft, format === "plain" ? "" : password, key, account?.password ?? "");
        password = confirm = "";
        account = null;
        oncreated(made.id);
      } catch (e) {
        show(e);
      }
      busy = false;
    }
  }

  function goTo(n: number): void {
    error = "";
    step = n;
  }

  async function saveKey(): Promise<void> {
    try {
      if (await api.saveRecoveryKey(w.keyFile, sheet)) keyNote = w.saved;
    } catch (e) {
      show(e);
    }
  }
</script>

<nav class="side" aria-label={w.rail}>
  <div class="logo"><span class="mark" aria-hidden="true"></span>BackupMe</div>
  {#if !edit}
    <p class="caption">{w.title}</p>
    <ol>
      {#each w.steps as label, i (label)}
        <li>
          <button
            type="button"
            class="entry"
            aria-current={i === step ? "step" : undefined}
            disabled={i > step || busy}
            onclick={() => goTo(i)}
          >
            <span class={["dot", { done: i < step }]}>
              {#if i < step}<Icon name="check" size={15} />{:else}{i + 1}{/if}
            </span>{label}
          </button>
        </li>
      {/each}
    </ol>
  {/if}
  <button type="button" class="entry bottom" onclick={onclose} disabled={busy}>
    <Icon name="x" />{t.ui.cancel}
  </button>
</nav>

<main>
  {#if step === 0}
    <header>
      <h1>{edit ? w.editTitle(edit.name) : w.filesTitle}</h1>
      <p>{edit ? w.editIntro : w.filesIntro}</p>
    </header>
    <div class="columns">
      <div class="wide">
        {#if !edit}
          <label class="field">
            {w.name}
            <input type="text" bind:value={name} placeholder={w.namePlaceholder} maxlength="80" />
          </label>
        {/if}
        <section class="card tree" aria-label={w.choose}>
          <div class="tree-head">
            <label class="check">
              <input type="checkbox" bind:checked={showHidden} />{w.showHidden}
            </label>
            <span>{w.size}</span>
          </div>
          <ul>
            {#each roots as r (r.entry.path)}
              <Tree
                entry={r.entry}
                startOpen={r.home}
                measured={r.home}
                {showHidden}
                {sizes}
                bind:rules
              />
            {/each}
          </ul>
        </section>
      </div>
      <aside>
        <div class="total" aria-live="polite">
          <strong>{w.needed}</strong>
          {#if !chosen.length}
            <span class="big">{bytes(0)}</span><span>{w.nothing}</span>
          {:else if total}
            <span class="big">{bytes(total.bytes)}</span>
            <span>{w.files(number(total.files), total.files === 1)}</span>
            {#if total.unreadable}
              <span class="warn">{w.unreadableCount(total.unreadable)}</span>
            {/if}
            <span class="small">{w.neededMax}</span>
          {:else}
            <span class="big">…</span><span>{w.computing}</span>
          {/if}
        </div>
        <p>{w.newFiles}</p>
        <label class="check">
          <input type="checkbox" bind:checked={skipTemporary} />
          <span><strong>{w.skipTemporary}</strong><br />{w.skipTemporaryHelp}</span>
        </label>
        <label class="field">
          {w.skipNames}
          <textarea rows="3" bind:value={skipNames} spellcheck="false" placeholder="*.iso"
          ></textarea>
          <span class="help">{w.skipNamesHelp}</span>
        </label>
      </aside>
    </div>
  {:else if step === 1}
    <header>
      <h1>{w.destinationTitle}</h1>
      <p>{w.destinationIntro}</p>
    </header>
    <section class="panel">
      <PlacePicker bind:folder bind:remote bind:account servers {disks} {clouds} />
      {#if account && !place && !error}<p aria-live="polite">{t.server.connecting}</p>{/if}
      {#if place?.free != null && place.total}
        <div class="space">
          <strong>{w.freeOf(bytes(place.free), bytes(place.total))}</strong>
          <span>{total ? w.required(bytes(total.bytes)) : w.computing}</span>
        </div>
        <Bar value={1 - place.free / place.total} label={w.used} warn={tooSmall} />
      {/if}
      {#if place?.in_use}
        <p class="notice" role="alert"><Icon name="warn" />{w.inUse}</p>
      {:else if tooSmall}
        <p class="notice" role="alert"><Icon name="warn" />{w.tooSmall}</p>
      {:else if place}
        <p>{w.createdIn(placeName({ folder: place.folder, server: account?.server ?? null }))}</p>
      {/if}
      {#if place?.same_disk}
        <p class="notice"><Icon name="warn" />{w.sameDisk}</p>
      {/if}
    </section>
  {:else if step === 2}
    <header>
      <h1>{w.protectionTitle}</h1>
      <p>{w.protectionIntro}</p>
    </header>
    <div class="formats" role="radiogroup" aria-label={w.protectionTitle}>
      {#each FORMATS as f (f)}
        {const x = $derived(w.formats[f])}
        <label class={["card", "format", { on: format === f }]}>
          <input type="radio" name="format" value={f} bind:group={format} />
          <span class="grow">
            <strong>{x.title}</strong>
            <span>{x.help}</span>
            {#each x.good as line (line)}<span class="good point"><Icon name="check" size={16} />{line}</span>{/each}
            {#each x.bad as line (line)}<span class="point"><Icon name="x" size={16} />{line}</span>{/each}
          </span>
        </label>
      {/each}
    </div>
    {#if format === "plain"}
      <p class="notice" role="alert"><Icon name="warn" />{plainWarning}</p>
      <p>{w.plainOpenFiles}</p>
    {:else}
    <section class="panel columns">
      <div class="half">
        <h2>{w.password}</h2>
        <label class="field">
          {w.passwordField}
          <input type="password" bind:value={password} autocomplete="new-password" />
          <span class="help">{w.passwordHelp}</span>
        </label>
        <label class="field">
          {w.confirm}
          <input type="password" bind:value={confirm} autocomplete="new-password" />
        </label>
        {#if mismatch}<p class="bad" role="alert">{w.mismatch}</p>{/if}
      </div>
      <div class="half">
        <h2>{w.key}</h2>
        <p>{w.keyHelp}</p>
        <output class="key">{key}</output>
        <div class="actions start">
          <button type="button" class="secondary" onclick={() => void api.print().catch(show)}>
            {w.print}
          </button>
          <button type="button" class="secondary" onclick={() => void saveKey()}>
            {w.saveKey}
          </button>
          <button
            type="button"
            class="secondary"
            onclick={() =>
              void navigator.clipboard.writeText(key).then(() => (keyNote = w.copied), show)}
          >
            {w.copyKey}
          </button>
          <span class="good" aria-live="polite">{keyNote}</span>
        </div>
        <label class="check">
          <input type="checkbox" bind:checked={keyStored} />
          <span><strong>{w.keyStored}</strong><br />{w.keyWarning}</span>
        </label>
      </div>
    </section>
    {/if}
  {:else if step === 3}
    <header>
      <h1>{t.schedule.title}</h1>
      <p>{t.schedule.intro}</p>
    </header>
    <ScheduleForm bind:options remote={!!account} />
  {:else}
    <header>
      <h1>{w.summaryTitle}</h1>
      <p>{w.summaryIntro}</p>
    </header>
    <section class="card summary">
      {#each [{ label: w.summary.files, value: `${name.trim()}, ${total ? bytes(total.bytes) : w.computing}`, detail: `${w.chosen(chosen.length)} : ${chosen.map(baseName).slice(0, 6).join(", ")}${chosen.length > 6 ? "…" : ""}`, to: 0 }, { label: w.summary.destination, value: account?.server.host ?? clouds.find((c) => folder.startsWith(c.path))?.name ?? (disks.find((d) => d.mount === currentDisk) ? diskName(disks.find((d) => d.mount === currentDisk)!) : folder), detail: place?.folder ?? folder, to: 1 }, { label: w.summary.protection, value: w.formats[format].title, detail: format === "plain" ? w.plainDetail : w.protectionDetail, to: 2 }, { label: w.summary.schedule, value: scheduleText(options.schedule), detail: options.schedule.every === "manual" ? "" : t.schedule.catchUp, to: 3 }, { label: w.summary.keep, value: t.schedule.keepShort[options.keep], detail: `${t.schedule.fullTitle} : ${t.schedule.full[options.when_full]}`, to: 3 }] as line (line.label)}
        <div class="line">
          <span class="what">{line.label}</span>
          <div class="grow"><strong>{line.value}</strong><span>{line.detail}</span></div>
          <button
            type="button"
            class="link"
            aria-label="{t.ui.edit} : {line.label}"
            disabled={busy}
            onclick={() => goTo(line.to)}>{t.ui.edit}</button
          >
        </div>
      {/each}
    </section>
    {#if format === "plain"}<p class="notice"><Icon name="warn" />{plainWarning}</p>{/if}
    {#if place?.same_disk}
      <p class="notice"><Icon name="warn" />{w.sameDisk}</p>
    {:else if place?.free != null}
      <p class="good strong"><Icon name="check" />{w.enough}</p>
    {/if}
  {/if}

  {#if error}<p class="bad" role="alert">{error}</p>{/if}
  <footer>
    <span aria-live="polite">{busy && !edit ? w.creating : edit ? "" : w.step(step + 1, LAST + 1)}</span>
    <div class="actions">
      {#if step > 0}
        <button type="button" class="secondary" disabled={busy} onclick={() => goTo(step - 1)}>
          <Icon name="back" size={18} />{t.ui.back}
        </button>
      {/if}
      <button type="button" class="primary" disabled={!ready} onclick={() => void next()}>
        {edit ? w.save : step === LAST ? w.create : t.ui.next}
      </button>
    </div>
  </footer>
</main>
<!-- Seule partie visible à l'impression. -->
<pre class="sheet" aria-hidden="true">{sheet}</pre>
