<script lang="ts">
  import { api, failure, type Account, type Server } from "../api";
  import { errorText, t } from "../i18n";
  import { refresh } from "../overview.svelte";
  import Dialog from "./Dialog.svelte";
  import ServerForm from "./ServerForm.svelte";

  let {
    id,
    copy = null,
    server,
    folder,
    onclose,
  }: { id: string; copy?: string | null; server: Server; folder: string; onclose: () => void } =
    $props();

  let account = $state.raw<Account | null>(null);
  let error = $state("");

  $effect(() => {
    const a = account;
    if (!a) return;
    error = "";
    api
      .reconnect(id, copy, a)
      .then(refresh)
      .then(onclose)
      .catch((e: unknown) => {
        error = errorText(failure(e));
        account = null;
      });
  });
</script>

<Dialog title={t.server.reconnectTitle} {onclose}>
  <p>{t.server.reconnectHelp}</p>
  <ServerForm bind:account known={server} {folder} fixedFolder />
  {#if account}<p aria-live="polite">{t.server.connecting}</p>{/if}
  {#if error}<p class="bad" role="alert">{error}</p>{/if}
  <div class="actions">
    <button type="button" class="secondary" onclick={onclose}>{t.ui.cancel}</button>
  </div>
</Dialog>
