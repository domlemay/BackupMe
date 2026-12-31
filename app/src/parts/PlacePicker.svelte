<script lang="ts">
  import { api, failure, type Account, type Cloud, type Disk } from "../api";
  import { bytes, errorText, t } from "../i18n";
  import { diskName } from "../places";
  import { join } from "../rules";
  import ServerForm from "./ServerForm.svelte";

  let {
    folder = $bindable(),
    disks,
    clouds,
    remote = $bindable(false),
    account = $bindable(null),
    servers = false,
  }: {
    folder: string;
    disks: Disk[];
    clouds: Cloud[];
    /** Vrai quand la personne a choisi un serveur : `account` le décrit une fois accepté. */
    remote?: boolean;
    account?: Account | null;
    servers?: boolean;
  } = $props();
  const SERVER = "\0server";
  const w = t.wizard;
  let error = $state("");

  /** Endroit de la liste qui contient le dossier : le plus précis gagne. */
  const current = $derived(
    [...disks.map((d) => d.mount), ...clouds.map((c) => c.path)]
      .filter((p) => folder.startsWith(p))
      .sort((a, b) => b.length - a.length)[0],
  );
  function pick(value: string): void {
    account = null;
    remote = value === SERVER;
    if (!remote) folder = join(value, "BackupMe");
  }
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
    <select value={remote ? SERVER : current} onchange={(e) => pick(e.currentTarget.value)}>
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
      {#if servers}
        <optgroup label={t.server.group}><option value={SERVER}>{t.server.option}</option></optgroup>
      {/if}
    </select>
  </label>
  {#if !remote}
  <label class="field grow">
    {w.folder}
    <input type="text" bind:value={folder} spellcheck="false" />
  </label>
  <button type="button" class="secondary" onclick={() => void browse()}>{t.ui.browse}</button>
  {/if}
</div>
{#if remote}<ServerForm bind:account />
{:else if cloud}<p>{w.cloudHelp(cloud.name)}</p>{/if}
{#if !remote && folder.startsWith("\\\\")}<p>{w.networkHelp}</p>{/if}
{#if error}<p class="bad" role="alert">{error}</p>{/if}
