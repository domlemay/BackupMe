<script lang="ts">
  import type { Problems } from "../api";
  import { t } from "../i18n";
  import Dialog from "./Dialog.svelte";

  let { problems }: { problems: Problems } = $props();
  let open = $state(false);
</script>

{#if problems.count}
  <p class="warn">
    {t.home.missingFiles(problems.count)}
    <button type="button" class="link" onclick={() => (open = true)}>{t.home.seeList}</button>
  </p>
{/if}
{#if open}
  <Dialog title={t.home.missingFiles(problems.count)} onclose={() => (open = false)}>
    <ul class="problems">
      {#each problems.first as line, i (i)}<li>{line}</li>{/each}
    </ul>
    <div class="actions">
      <button type="button" class="primary" onclick={() => (open = false)}>{t.ui.close}</button>
    </div>
  </Dialog>
{/if}
