<script lang="ts">
  import { api, type SupportPage } from "../api";
  import { t } from "../i18n";
  import Dialog from "./Dialog.svelte";

  let { onclose }: { onclose: () => void } = $props();
  const s = t.support;
  let failed = $state(false);

  async function open(page: SupportPage): Promise<void> {
    failed = !(await api.openSupport(page).catch(() => false));
    if (!failed) onclose();
  }
</script>

<Dialog title={s.title} {onclose}>
  <p>{s.text}</p>
  <p>{s.use}</p>
  <p>{s.how}</p>
  {#if failed}<p class="bad" role="alert">{s.failed}</p>{/if}
  <div class="actions">
    <button type="button" class="link" onclick={() => void open("other")}>{s.other}</button>
    <button type="button" class="secondary" onclick={onclose}>{s.close}</button>
    <!-- svelte-ignore a11y_autofocus -->
    <button type="button" class="primary" autofocus onclick={() => void open("donate")}>{s.open}</button>
  </div>
</Dialog>
