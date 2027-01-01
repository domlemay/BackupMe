<script lang="ts">
  import { api, failure, type Preferences, type ServiceAction } from "../api";
  import { errorText, percent, t } from "../i18n";
  import { all, refresh } from "../overview.svelte";
  import Dialog from "../parts/Dialog.svelte";
  import ServiceNotice from "../parts/ServiceNotice.svelte";
  import Transfer from "../parts/Transfer.svelte";
  import UpdateNotice from "../parts/UpdateNotice.svelte";
  import { check, update } from "../update.svelte";
  import Service from "./Service.svelte";

  const s = t.settings;
  let error = $state("");
  let busy = $state(false);
  let removing = $state(false);
  const p = $derived(all.now?.preferences);

  async function attempt(work: () => Promise<void>): Promise<void> {
    error = "";
    busy = true;
    try {
      await work();
    } catch (e) {
      error = errorText(failure(e));
    }
    await refresh();
    busy = false;
  }
  function set(change: Partial<Preferences>): void {
    if (p) void attempt(() => api.setPreferences({ ...p, ...change }));
  }
  const service = (action: ServiceAction) => attempt(() => api.changeService(action));
</script>

{#snippet toggle(title: string, help: string, on: boolean, change: (on: boolean) => void)}
  <label class="check">
    <input type="checkbox" checked={on} disabled={busy} onchange={(e) => change(e.currentTarget.checked)} />
    <span><strong>{title}</strong>{#if help}<br />{help}{/if}</span>
  </label>
{/snippet}

<header>
  <h1>{s.title}</h1>
  <p>{s.intro}</p>
</header>
<ServiceNotice />
<UpdateNotice />
{#if error}<p class="bad" role="alert">{error}</p>{/if}

{#if p}
  <section class="card pad">
    <h2>{s.background}</h2>
    {@render toggle(s.stay, s.stayHelp, p.stay_active, (on) => set({ stay_active: on }))}
  </section>

  <section class="card pad">
    <h2>{s.start}</h2>
    {@render toggle(s.startWith, s.startWithHelp, p.start_with_session, (on) => set({ start_with_session: on }))}
  </section>

  <section class="card pad">
    <h2>{s.speed}</h2>
    <div class="pills">
      {#each ["quiet", "normal", "max"] as const as k (k)}
        <button type="button" aria-pressed={p.speed === k} disabled={busy} onclick={() => set({ speed: k })}>
          {s.speeds[k]}
        </button>
      {/each}
    </div>
    <p>{s.speedHelp[p.speed]}</p>
    <label class="field">
      {s.limit}
      <input
        type="number"
        min="0"
        max="10000"
        value={p.limit}
        onchange={(e) => set({ limit: Math.min(10000, Math.max(0, Math.round(e.currentTarget.valueAsNumber || 0))) })}
      />
      <span class="help">{s.limitHelp}</span>
    </label>
    {@render toggle(s.battery, "", p.wait_on_battery, (on) => set({ wait_on_battery: on }))}
  </section>

  <section class="card pad">
    <h2>{s.alerts}</h2>
    <label class="field">
      {s.late}
      <select value={p.late_days} onchange={(e) => set({ late_days: Number(e.currentTarget.value) })}>
        {#each [1, 3, 7] as n (n)}<option value={n}>{s.days(n)}</option>{/each}
      </select>
    </label>
    <label class="field">
      {s.low}
      <select value={p.low_space} onchange={(e) => set({ low_space: Number(e.currentTarget.value) })}>
        {#each [5, 10, 20] as n (n)}<option value={n}>{s.free(percent(n / 100))}</option>{/each}
      </select>
    </label>
    {@render toggle(s.success, "", p.notify_success, (on) => set({ notify_success: on }))}
  </section>

  <section class="card pad">
    <h2>{t.update.title}</h2>
    {#if update.found}<p>{t.update.current(update.found.current)}</p>{/if}
    {#if update.found && !update.found.possible}
      <p>{t.update.impossible}</p>
    {:else}
      {@render toggle(t.update.auto, t.update.autoHelp, p.check_updates, (on) => set({ check_updates: on }))}
      <div class="actions start">
        <button type="button" class="secondary" disabled={update.checking || update.installing} onclick={() => void check()}>
          {update.checking ? t.update.checking : t.update.check}
        </button>
      </div>
      <div aria-live="polite">
        {#if update.error}
          <p class="bad">{errorText(update.error)}</p>
        {:else if update.found && !update.found.version}
          <p>{t.update.none}</p>
        {/if}
      </div>
    {/if}
  </section>
  <Transfer />

  {#if all.now?.os === "windows" && all.now.service === "ready"}
    <section class="card pad">
      <h2>{s.open}</h2>
      {@render toggle(s.openFiles, s.openHelp, all.now.open_files, (on) =>
        void service(on ? "allow_open_files" : "deny_open_files"),
      )}
    </section>
  {/if}
{/if}

<Service />
{#if all.now && all.now.service !== "missing"}
  <div class="actions start">
    <button type="button" class="danger" disabled={busy} onclick={() => (removing = true)}>
      {t.service.uninstall}
    </button>
  </div>
{/if}

{#if removing}
  <Dialog title={t.service.uninstallTitle} onclose={() => (removing = false)}>
    <p>{t.service.uninstallHelp}</p>
    <div class="actions">
      <button type="button" class="secondary" onclick={() => (removing = false)}>{t.ui.cancel}</button>
      <button
        type="button"
        class="danger"
        onclick={() => {
          removing = false;
          void service("uninstall");
        }}>{t.service.uninstall}</button
      >
    </div>
  </Dialog>
{/if}
