<script lang="ts">
  import { api, type FileEntry } from "../api";
  import { bytes, t } from "../i18n";
  import { check, toggle, type Rules } from "../rules";
  import type { Sizes } from "../sizes.svelte";
  import Box from "./Box.svelte";
  import Icon from "./Icon.svelte";
  import Tree from "./Tree.svelte";

  let {
    entry,
    depth = 0,
    startOpen = false,
    measured = true,
    showHidden,
    sizes,
    rules = $bindable(),
  }: {
    entry: FileEntry;
    depth?: number;
    startOpen?: boolean;
    measured?: boolean;
    showHidden: boolean;
    sizes: Sizes;
    rules: Rules;
  } = $props();

  const PAGE = 300;
  let open = $state(false);
  let children = $state.raw<FileEntry[] | null>(null);
  let failed = $state(false);
  let limit = $state(PAGE);

  const checked = $derived(check(rules, entry.path));
  const visible = $derived((children ?? []).filter((c) => showHidden || !c.hidden));

  async function flip(): Promise<void> {
    open = !open;
    if (!open || children) return;
    try {
      children = await api.listFolder(entry.path);
    } catch {
      failed = true;
      children = [];
    }
  }

  // svelte-ignore state_referenced_locally
  if (startOpen) void flip();
  $effect(() => {
    if (entry.folder && measured) sizes.ask(entry.path);
  });

  const size = $derived(entry.folder && measured ? sizes.get(entry.path) : entry.size);
</script>

<li role="none">
  <div class="tree-row" style="padding-left: {8 + depth * 24}px">
    {#if entry.folder}
      <button
        type="button"
        class={["fold", { open }]}
        aria-expanded={open}
        aria-label={open ? t.wizard.fold(entry.name) : t.wizard.open(entry.name)}
        onclick={() => void flip()}><Icon name="open" size={16} /></button
      >
    {:else}
      <span class="fold"></span>
    {/if}
    <button
      type="button"
      class="pick"
      role="checkbox"
      aria-checked={checked === "mixed" ? "mixed" : checked === "on"}
      onclick={() => (rules = toggle(rules, entry.path))}
    >
      <Box {checked} />
      <span class="kind"><Icon name={entry.folder ? "folder" : "file"} /></span>
      <span class={["name", { top: depth === 0 }]}>{entry.name}</span>
      <span class="size">{size === undefined ? "…" : bytes(size)}</span>
    </button>
  </div>
  {#if open}
    <ul role="group">
      {#each visible.slice(0, limit) as child (child.path)}
        <Tree entry={child} depth={depth + 1} {showHidden} {sizes} bind:rules />
      {/each}
      {#if visible.length > limit}
        <li class="note" style="padding-left: {40 + depth * 24}px">
          <button type="button" class="link" onclick={() => (limit += PAGE)}>
            {t.wizard.more(Math.min(PAGE, visible.length - limit))}
          </button>
        </li>
      {:else if !visible.length}
        <li class="note" style="padding-left: {40 + depth * 24}px">
          {failed ? t.wizard.unreadable : children ? t.wizard.emptyFolder : t.ui.loading}
        </li>
      {/if}
    </ul>
  {/if}
</li>
