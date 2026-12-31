<script lang="ts">
  import type { Snippet } from "svelte";

  let {
    title,
    onclose,
    children,
  }: { title: string; onclose: () => void; children: Snippet } = $props();
  let node: HTMLDialogElement;
  $effect(() => node.showModal());
</script>

<dialog
  bind:this={node}
  aria-labelledby="dialog-title"
  oncancel={(e) => {
    e.preventDefault();
    onclose();
  }}
>
  <h2 id="dialog-title">{title}</h2>
  {@render children()}
</dialog>
