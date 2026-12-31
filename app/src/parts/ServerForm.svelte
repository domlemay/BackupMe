<script lang="ts">
  import { untrack } from "svelte";
  import { api, failure, type Account, type Server } from "../api";
  import { errorText, t } from "../i18n";
  import Icon from "./Icon.svelte";

  let {
    account = $bindable(),
    known = null,
    folder: start = "BackupMe",
    fixedFolder = false,
    help = t.server.help,
  }: {
    /** Serveur accepté par la personne, avec ce qu’elle a tapé. */
    account: Account | null;
    /** Serveur déjà utilisé, pour rétablir la connexion. */
    known?: Server | null;
    folder?: string;
    fixedFolder?: boolean;
    help?: string;
  } = $props();
  const s = t.server;

  const first = untrack(() => ({
    server: account?.server ?? known,
    folder: account?.folder ?? start,
    password: account?.password ?? "",
  }));
  let host = $state(first.server?.host ?? "");
  let port = $state(first.server?.port ?? 22);
  let user = $state(first.server?.user ?? "");
  let password = $state(first.password);
  let folder = $state(first.folder);
  let found = $state("");
  let busy = $state(false);
  let error = $state("");
  /** Dernier serveur accepté ici : corriger le mot de passe ne redemande rien. */
  let trusted = $state.raw(first.server);

  const complete = $derived(
    !!host.trim() && port >= 1 && port <= 65535 && !!user.trim() && !!password && !!folder.trim(),
  );
  /** La clé acceptée la dernière fois n’est plus la même. */
  const changed = $derived(
    !!found && !!trusted && isTrusted() && found !== trusted.fingerprint,
  );

  function isTrusted(): boolean {
    return host.trim() === trusted?.host && port === trusted.port;
  }

  /** Rien n’est envoyé au serveur avant un nouveau clic. */
  function edited(): void {
    account = null;
    found = error = "";
  }

  async function check(): Promise<void> {
    busy = true;
    error = found = "";
    try {
      const f = await api.serverFingerprint(host.trim(), port);
      found = f;
      if (isTrusted() && f === trusted?.fingerprint) accept();
    } catch (e) {
      error = errorText(failure(e));
    }
    busy = false;
  }

  function accept(): void {
    const server = { host: host.trim(), port, user: user.trim(), fingerprint: found };
    trusted = server;
    account = { server, password, folder: folder.trim() };
    found = "";
  }
</script>

<div class="row">
  <label class="field grow">
    {s.host}
    <input type="text" bind:value={host} oninput={edited} placeholder="nas.local" spellcheck="false" autocomplete="off" disabled={busy} />
  </label>
  <label class="field port">
    {s.port}
    <input type="number" min="1" max="65535" bind:value={port} oninput={edited} disabled={busy} />
  </label>
</div>
<div class="row">
  <label class="field grow">
    {s.user}
    <input type="text" bind:value={user} oninput={edited} spellcheck="false" autocomplete="off" disabled={busy} />
  </label>
  <label class="field grow">
    {s.password}
    <input type="password" bind:value={password} oninput={edited} autocomplete="off" disabled={busy} />
  </label>
</div>
{#if !fixedFolder}
  <label class="field">
    {s.folder}
    <input type="text" bind:value={folder} oninput={edited} spellcheck="false" disabled={busy} />
    <span class="help">{s.folderHelp}</span>
  </label>
{/if}
<p>{help}</p>

{#if found}
  <div class="notice stack" role="alert" {@attach (node) => node.scrollIntoView({ block: "nearest" })}>
    <strong><Icon name="warn" />{changed ? s.changedTitle : s.checkTitle}</strong>
    <p>{changed ? s.changedHelp : s.checkHelp}</p>
    <output class="path">{found}</output>
    <div class="actions start">
      <button type="button" class={changed ? "danger" : "primary"} onclick={accept}>{s.accept}</button>
      <button type="button" class="secondary" onclick={edited}>{t.ui.cancel}</button>
    </div>
  </div>
{:else if !account}
  <div class="actions start">
    <button type="button" class="secondary" disabled={!complete || busy} onclick={() => void check()}>
      {busy ? s.connecting : s.connect}
    </button>
  </div>
{/if}
{#if error}<p class="bad" role="alert">{error}</p>{/if}
