<script lang="ts">
  import { api, type SupportPage } from "../api";
  import { t } from "../i18n";
  import Dialog from "./Dialog.svelte";

  let { onclose }: { onclose: () => void } = $props();
  const s = t.support;
  let opening = $state(false);
  let problem = $state("");

  async function pay(): Promise<void> {
    opening = true;
    problem = (await api.openPayment(s.window).catch(() => false)) ? "" : s.unreachable;
    opening = false;
    if (!problem) onclose();
  }

  async function browse(page: SupportPage): Promise<void> {
    problem = (await api.openSupport(page).catch(() => false)) ? "" : s.failed;
    if (!problem) onclose();
  }
</script>

<Dialog title={s.title} {onclose}>
  <p>{s.text}</p>
  <p>{s.use}</p>
  <p>{s.how}</p>
  {#if problem}<p class="bad" role="alert">{problem}</p>{/if}
  <div class="actions">
    <button type="button" class="link" onclick={() => void browse("other")}>{s.other}</button>
    <button type="button" class="secondary" onclick={onclose}>{s.close}</button>
    {#if problem}
      <button type="button" class="primary" onclick={() => void browse("payment")}>{s.browser}</button>
    {:else}
      <!-- svelte-ignore a11y_autofocus -->
      <button type="button" class="primary" autofocus disabled={opening} onclick={() => void pay()}>
        {opening ? s.opening : s.open}
      </button>
    {/if}
  </div>
</Dialog>
