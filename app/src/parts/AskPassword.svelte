<script lang="ts">
  import { failure } from "../api";
  import { errorText, t } from "../i18n";
  import Dialog from "./Dialog.svelte";

  let {
    title,
    help = "",
    confirm = t.ask.ok,
    danger = false,
    plain = false,
    onclose,
    onsubmit,
  }: {
    title: string;
    help?: string;
    confirm?: string;
    danger?: boolean;
    /** Copies lisibles : une confirmation suffit, sans mot de passe. */
    plain?: boolean;
    onclose: () => void;
    /** Échoue avec « wrong_password » pour laisser corriger. */
    onsubmit: (password: string) => Promise<void>;
  } = $props();

  let password = $state("");
  let shown = $state(false);
  let busy = $state(false);
  let error = $state("");

  async function submit(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    busy = true;
    error = "";
    try {
      await onsubmit(password);
    } catch (e) {
      error = errorText(failure(e));
    } finally {
      busy = false;
    }
  }
</script>

<Dialog {title} {onclose}>
  <form onsubmit={submit}>
    {#if help}<p>{help}</p>{/if}
    {#if !plain}
    <label class="field">
      {t.ask.password}
      <!-- svelte-ignore a11y_autofocus -->
      <input
        type={shown ? "text" : "password"}
        bind:value={password}
        autocomplete="off"
        autofocus
        disabled={busy}
      />
    </label>
    <label class="check"><input type="checkbox" bind:checked={shown} />{t.ask.show}</label>
    {/if}
    {#if error}<p class="bad" role="alert">{error}</p>{/if}
    <div class="actions">
      <button type="button" class="secondary" onclick={onclose} disabled={busy}>
        {t.ui.cancel}
      </button>
      <button type="submit" class={danger ? "danger" : "primary"} disabled={busy || (!plain && !password)}>
        {confirm}
      </button>
    </div>
  </form>
</Dialog>
