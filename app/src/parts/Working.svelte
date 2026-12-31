<script lang="ts">
  import type { Row } from "../api";
  import { bytes, percent, t } from "../i18n";
  import type { Work } from "../runs.svelte";
  import Bar from "./Bar.svelte";

  let { row, work }: { row: Row; work: Work } = $props();
</script>

<div class="progress" aria-live="off">
  <strong>
    {work.stage === "copy"
      ? t.home.running(percent(work.share))
      : work.stage === "queued"
        ? t.home.queued
        : t.home.preparing}
  </strong>
  {#if work.stage === "copy"}<span>{t.home.done(bytes(work.done), bytes(work.total))}</span>{/if}
</div>
<Bar value={work.share} label={row.name} />
