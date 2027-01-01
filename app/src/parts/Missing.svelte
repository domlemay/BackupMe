<script lang="ts">
  import type { Problems } from "../api";
  import { t } from "../i18n";
  import Dialog from "./Dialog.svelte";

  let { problems }: { problems: Problems } = $props();
  let open = $state(false);
  const title = $derived((problems.names ? t.home.withProblem : t.home.missingFiles)(problems.count));
</script>

{#if problems.count}
  <p class="warn">
    {title}
    <button type="button" class="link" onclick={() => (open = true)}>{t.home.seeList}</button>
  </p>
{/if}
{#if open}
  <Dialog {title} onclose={() => (open = false)}>
    {#if problems.names}<p>{t.home.refusedNames}</p>{/if}
    <ul class="problems">
      {#each problems.first as line, i (i)}<li>{line}</li>{/each}
    </ul>
    <div class="actions">
      <button type="button" class="primary" onclick={() => (open = false)}>{t.ui.close}</button>
    </div>
  </Dialog>
{/if}
