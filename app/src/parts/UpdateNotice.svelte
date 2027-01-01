<script lang="ts">
  import { errorText, percent, t } from "../i18n";
  import { install, update } from "../update.svelte";
  import Icon from "./Icon.svelte";

  const u = t.update;
</script>

{#if update.found?.version}
  <section class="notice wrap">
    <Icon name="download" size={26} />
    <div class="grow">
      <strong>{u.found(update.found.version)}</strong>
      <span>{u.help}</span>
      {#if update.error}<span class="bad" role="alert">{errorText(update.error)}</span>{/if}
    </div>
    <button type="button" class="primary" disabled={update.installing} onclick={() => void install()}>
      {!update.installing ? u.install : update.share < 1 ? u.working(percent(update.share)) : u.installing}
    </button>
  </section>
{/if}
