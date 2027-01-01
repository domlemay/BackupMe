<script lang="ts">
  import { getVersion } from "@tauri-apps/api/app";
  import { listen } from "@tauri-apps/api/event";
  import { api, type Backup } from "./api";
  import { all, refresh } from "./overview.svelte";
  import { run, runs } from "./runs.svelte";
  import { daily, update } from "./update.svelte";
  import AskPassword from "./parts/AskPassword.svelte";
  import { percent, t } from "./i18n";
  import Dialog from "./parts/Dialog.svelte";
  import Icon, { type IconName } from "./parts/Icon.svelte";
  import Support from "./parts/Support.svelte";
  import UpdateNotice from "./parts/UpdateNotice.svelte";
  import Help from "./views/Help.svelte";
  import History from "./views/History.svelte";
  import Home from "./views/Home.svelte";
  import Recover from "./views/Recover.svelte";
  import Detail from "./views/Detail.svelte";
  import Settings from "./views/Settings.svelte";
  import Wizard from "./views/Wizard.svelte";

  type View = "home" | "recover" | "history" | "settings" | "help";
  const menu: { view: View; icon: IconName; label: string }[] = [
    { view: "home", icon: "home", label: t.ui.backups },
    { view: "recover", icon: "restore", label: t.ui.restore },
    { view: "history", icon: "history", label: t.history.title },
    { view: "settings", icon: "gear", label: t.ui.settings },
    { view: "help", icon: "help", label: t.help },
  ];

  let view = $state<View>("home");
  let wizard = $state<{ edit: Backup | null } | null>(null);
  let recoverId = $state<string | null>(null);
  let detailId = $state<string | null>(null);
  const detail = $derived(all.now?.backups.find((b) => b.id === detailId));
  const asked = $derived(all.now?.backups.find((b) => b.id === runs.asking));
  let closing = $state(false);
  let updating = $state(false);
  let supporting = $state(false);
  let version = $state("");
  void getVersion().then((v) => (version = v));

  // `all.now` est relu souvent.
  $effect(() => {
    if (all.now) daily();
  });

  void listen("close-asked", () => (closing = true));

  function go(to: View, id: string | null = null): void {
    recoverId = id;
    detailId = null;
    view = to;
  }

  // Écran demandé par l'icône près de l'horloge.
  function show(asked: string | null): void {
    if (wizard) return;
    if (asked === "home" || asked === "recover" || asked === "settings") go(asked);
  }
  void listen<string>("view", (e) => show(e.payload));
  void api.askedView().then(show);
</script>

{#if wizard}
  <Wizard
    edit={wizard.edit}
    onclose={() => {
      wizard = null;
      void refresh();
    }}
    oncreated={(id) => {
      wizard = null;
      go("home");
      void refresh().then(() => run(id));
    }}
  />
{:else}
  <nav class="side" aria-label={t.ui.menu}>
    <div class="logo"><span class="mark" aria-hidden="true"></span>BackupMe</div>
    {#each menu as m (m.view)}
      <button
        type="button"
        class="entry"
        aria-current={view === m.view ? "page" : undefined}
        onclick={() => go(m.view)}><Icon name={m.icon} />{m.label}</button
      >
    {/each}
    {#if update.found?.version}
      <button type="button" class="entry update" onclick={() => (updating = true)}>
        <Icon name="download" />{update.installing ? t.update.working(percent(update.share)) : t.update.menu}
      </button>
    {/if}
    <div class="bottom">
      <button type="button" class="entry" onclick={() => (supporting = true)}>
        <Icon name="heart" />{t.support.menu}
      </button>
      {#if version}<p class="version-number">{t.ui.version(version)}</p>{/if}
    </div>
  </nav>
  <main>
    {#if view === "home" && detail}
      <Detail
        row={detail}
        os={all.now?.os ?? ""}
        onback={() => (detailId = null)}
        onedit={() => (wizard = { edit: detail })}
        onrecover={() => go("recover", detail.id)}
      />
    {:else if view === "home"}
      <Home
        onnew={() => (wizard = { edit: null })}
        ondetail={(id) => (detailId = id)}
        onrecover={(id) => go("recover", id)}
      />
    {:else if view === "recover"}
      <Recover id={recoverId} />
    {:else if view === "history"}
      <History />
    {:else if view === "help"}
      <Help />
    {:else}
      <Settings />
    {/if}
  </main>
{/if}

{#if asked}
  <AskPassword
    title={asked.name}
    help={t.ask.keyMissing}
    confirm={t.home.run}
    onclose={() => (runs.asking = null)}
    onsubmit={async (password) => {
      await run(asked.id, password);
      runs.asking = null;
    }}
  />
{/if}

{#if updating && update.found?.version}
  <Dialog title={t.update.menu} onclose={() => (updating = false)}>
    <UpdateNotice />
    <div class="actions">
      <button type="button" class="secondary" onclick={() => (updating = false)}>
        {update.installing ? t.update.hide : t.update.later}
      </button>
    </div>
  </Dialog>
{/if}

{#if supporting}<Support onclose={() => (supporting = false)} />{/if}

{#if closing}
  <Dialog title={t.home.closeTitle} onclose={() => (closing = false)}>
    <p>{t.home.closeHelp}</p>
    <div class="actions">
      <button type="button" class="danger" onclick={() => void api.quit()}>
        {t.home.closeConfirm}
      </button>
      <!-- svelte-ignore a11y_autofocus -->
      <button type="button" class="primary" autofocus onclick={() => (closing = false)}>
        {t.home.closeStay}
      </button>
    </div>
  </Dialog>
{/if}
