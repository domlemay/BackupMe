<script lang="ts">
  import { api, failure, type Imported } from "../api";
  import { errorText, t } from "../i18n";
  import { refresh } from "../overview.svelte";

  const r = t.transfer;
  let busy = $state(false);
  let saved = $state(false);
  let done = $state.raw<Imported | null>(null);
  let error = $state("");

  async function attempt(work: () => Promise<void>): Promise<void> {
    busy = true;
    saved = false;
    done = null;
    error = "";
    try {
      await work();
    } catch (e) {
      error = errorText(failure(e));
    }
    busy = false;
  }
  const save = () => attempt(async () => void (saved = await api.exportSettings(r.file)));
  const load = () =>
    attempt(async () => {
      done = await api.importSettings();
      await refresh();
    });
</script>

<section class="card pad">
  <h2>{r.title}</h2>
  <p>{r.help}</p>
  <div class="actions start">
    <button type="button" class="secondary" disabled={busy} onclick={() => void save()}>{r.export}</button>
    <button type="button" class="secondary" disabled={busy} onclick={() => void load()}>{r.import}</button>
  </div>
  <div aria-live="polite">
    {#if saved}<p class="good">{r.saved}</p>{/if}
    {#if done}
      {#if done.added.length}
        <p><strong>{r.added(done.added.length, done.added.join(", "))}</strong></p>
        <p>{r.next}</p>
      {/if}
      {#if done.known.length}<p>{r.known(done.known.join(", "))}</p>{/if}
      {#if done.refused.length}<p class="bad">{r.refused(done.refused.join(", "))}</p>{/if}
      {#if done.commands}<p>{r.commands(done.commands)}</p>{/if}
      {#if !done.added.length && !done.known.length && !done.refused.length}<p>{r.nothing}</p>{/if}
    {/if}
    {#if error}<p class="bad" role="alert">{error}</p>{/if}
  </div>
</section>
