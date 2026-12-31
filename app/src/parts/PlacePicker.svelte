<script lang="ts">
  import { api, failure, type Cloud, type Disk } from "../api";
  import { bytes, errorText, t } from "../i18n";
  import { diskName } from "../places";
  import { join } from "../rules";

  let {
    folder = $bindable(),
    disks,
    clouds,
  }: { folder: string; disks: Disk[]; clouds: Cloud[] } = $props();
  const w = t.wizard;
  let error = $state("");

  /** Endroit de la liste qui contient le dossier : le plus précis gagne. */
  const current = $derived(
    [...disks.map((d) => d.mount), ...clouds.map((c) => c.path)]
      .filter((p) => folder.startsWith(p))
      .sort((a, b) => b.length - a.length)[0],
  );
  const cloud = $derived(clouds.find((c) => c.path === current));

  async function browse(): Promise<void> {
    try {
      folder = (await api.pickFolder()) ?? folder;
    } catch (e) {
      error = errorText(failure(e));
    }
  }
</script>

<div class="row">
  <label class="field grow">
    {w.disk}
    <select value={current} onchange={(e) => (folder = join(e.currentTarget.value, "BackupMe"))}>
      <optgroup label={w.disks}>
        {#each disks as d (d.mount)}
          <option value={d.mount}>{diskName(d)}, {w.freeOf(bytes(d.free), bytes(d.total))}</option>
        {/each}
      </optgroup>
      {#if clouds.length}
        <optgroup label={w.clouds}>
          {#each clouds as c (c.path)}<option value={c.path}>{c.name}</option>{/each}
        </optgroup>
      {/if}
    </select>
  </label>
  <label class="field grow">
    {w.folder}
    <input type="text" bind:value={folder} spellcheck="false" />
  </label>
  <button type="button" class="secondary" onclick={() => void browse()}>{t.ui.browse}</button>
</div>
{#if cloud}<p>{w.cloudHelp(cloud.name)}</p>{/if}
{#if folder.startsWith("\\\\")}<p>{w.networkHelp}</p>{/if}
{#if error}<p class="bad" role="alert">{error}</p>{/if}
