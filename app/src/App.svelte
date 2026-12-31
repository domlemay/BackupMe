<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { api, type Backup } from "./api";
  import { t } from "./i18n";
  import Dialog from "./parts/Dialog.svelte";
  import Icon, { type IconName } from "./parts/Icon.svelte";
  import Help from "./views/Help.svelte";
  import Home from "./views/Home.svelte";
  import Recover from "./views/Recover.svelte";
  import Service from "./views/Service.svelte";
  import Wizard from "./views/Wizard.svelte";

  type View = "home" | "recover" | "service" | "help";
  const menu: { view: View; icon: IconName; label: string }[] = [
    { view: "home", icon: "home", label: t.ui.backups },
    { view: "recover", icon: "restore", label: t.ui.restore },
    { view: "service", icon: "gear", label: t.ui.status },
    { view: "help", icon: "help", label: t.help },
  ];

  let view = $state<View>("home");
  let wizard = $state<{ edit: Backup | null } | null>(null);
  let recoverId = $state<string | null>(null);
  /** Sauvegarde tout juste créée, à lancer dès l'arrivée sur l'accueil. */
  let startId = $state<string | null>(null);
  let closing = $state(false);

  void listen("close-asked", () => (closing = true));

  function go(to: View, id: string | null = null): void {
    recoverId = id;
    view = to;
  }
</script>

{#if wizard}
  <Wizard
    edit={wizard.edit}
    onclose={() => (wizard = null)}
    oncreated={(id) => {
      startId = id;
      wizard = null;
      view = "home";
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
  </nav>
  <main>
    {#if view === "home"}
      <Home
        {startId}
        onstarted={() => (startId = null)}
        onnew={() => (wizard = { edit: null })}
        onedit={(b) => (wizard = { edit: b })}
        onrecover={(id) => go("recover", id)}
      />
    {:else if view === "recover"}
      <Recover id={recoverId} />
    {:else if view === "help"}
      <Help />
    {:else}
      <Service />
    {/if}
  </main>
{/if}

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
