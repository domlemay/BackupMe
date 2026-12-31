<script lang="ts">
  let { value, label, warn = false }: { value: number; label: string; warn?: boolean } = $props();
  const width = $derived(Math.min(100, Math.max(0, value * 100)));
</script>

<div
  class={["bar", { warn }]}
  role="progressbar"
  aria-label={label}
  aria-valuemin="0"
  aria-valuemax="100"
  aria-valuenow={Math.round(width)}
>
  <div style="width: {width}%"></div>
</div>
