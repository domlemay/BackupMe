<script lang="ts">
  import { api, failure } from "../api";
  import { errorText, t } from "../i18n";
  import { all, refresh } from "../overview.svelte";
  import Icon from "./Icon.svelte";

  let busy = $state(false);
  let error = $state("");
  const link = $derived(all.now?.service);

  async function install(): Promise<void> {
    busy = true;
    error = "";
    try {
      await api.changeService("install");
    } catch (e) {
      error = errorText(failure(e));
    }
    await refresh();
    busy = false;
  }
</script>

{#if link === "missing" || link === "outdated"}
  <section class="notice wrap">
    <Icon name="warn" size={26} />
    <div class="grow">
      <strong>{link === "missing" ? t.service.missing : t.service.outdated}</strong>
      <span>{link === "missing" ? t.service.missingHelp : t.service.outdatedHelp}</span>
      {#if error}<span class="bad" role="alert">{error}</span>{/if}
    </div>
    <button type="button" class="primary" disabled={busy} onclick={() => void install()}>
      {busy ? t.service.working : link === "missing" ? t.service.install : t.service.update}
    </button>
  </section>
{/if}
