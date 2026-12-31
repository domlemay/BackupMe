<script lang="ts">
  import { api, callService, type Access, type SelfTest, type Status } from "../api";
  import { duration, t } from "../i18n";
  import { all } from "../overview.svelte";

  let status = $state.raw<Status | null>(null);
  let access = $state.raw<Access | null>(null);
  let test = $state.raw<SelfTest | null>(null);
  let unreachable = $state(false);
  let testing = $state(false);
  let testError = $state("");

  async function refresh(): Promise<void> {
    status = access = null;
    unreachable = false;
    try {
      status = await callService("status");
      access = await callService("check_access");
    } catch (e) {
      console.error(e);
      unreachable = true;
    }
  }

  async function runTest(): Promise<void> {
    testing = true;
    test = null;
    testError = "";
    try {
      test = await callService("self_test");
    } catch (e) {
      testError = `${t.testFailed} : ${String(e)}`;
    } finally {
      testing = false;
    }
  }

  // Ce que restic peut lire décide de la sauvegarde.
  const folders = $derived(
    (access?.engine ?? access?.folders ?? []).map(({ folder, readable, denied }) => {
      const label = t.folders[folder] ?? folder;
      if (readable && denied) return { label, value: t.partial, tone: "warn" };
      if (denied) return { label, value: t.denied, tone: "bad" };
      return readable
        ? { label, value: t.allowed, tone: "good" }
        : { label, value: t.absent, tone: "" };
    }),
  );

  // Relu quand le service vient d'être installé, mis à jour ou retiré.
  $effect(() => {
    void all.now?.service;
    void refresh();
  });
</script>


<section class="card pad" aria-live="polite">
  <h2>{t.title}</h2>
  <p>{t.intro}</p>
  {#if unreachable}
    <strong class="bad">{t.unreachable}</strong>
    <p>{t.unreachableHelp}</p>
    <button type="button" class="secondary" onclick={() => void refresh()}>{t.retry}</button>
  {:else if status}
    <strong class="good">{t.running}</strong>
    <dl>
      <dt>{t.version}</dt>
      <dd>{status.service_version}</dd>
      <dt>{t.restic}</dt>
      <dd class={{ bad: !status.restic_version }}>{status.restic_version ?? t.resticMissing}</dd>
      <dt>{t.uptime}</dt>
      <dd>{duration(status.uptime_seconds)}</dd>
    </dl>
  {:else}
    <strong>{t.checking}</strong>
  {/if}
</section>

{#if status && !unreachable}
  <section class="card pad">
    <h2>{t.test}</h2>
    <p>{t.testIntro}</p>
    <button type="button" class="primary" disabled={testing} onclick={() => void runTest()}>
      {testing ? t.testing : t.runTest}
    </button>
    <div aria-live="polite">
      {#if testError}<p class="bad">{testError}</p>{/if}
      {#if test}
        <p class={test.ok ? "good" : "bad"}>{test.ok ? t.testOk : t.testFailed}</p>
        <ol class="steps">
          {#each test.steps as s (s.step)}
            <li class={s.ok ? "good" : "bad"}>
              <span>{t.steps[s.step]}{s.detail ? ` : ${s.detail}` : ""}</span>
              <span class="time">{s.millis} ms</span>
            </li>
          {/each}
        </ol>
      {/if}
    </div>
  </section>
{/if}
{#if access}
  <section class="card pad">
    <h2>{t.access}</h2>
    <p>{t.accessIntro}</p>
    <dl>
      {#each folders as f (f.label)}
        <dt>{f.label}</dt>
        <dd class={f.tone}>{f.value}</dd>
      {/each}
    </dl>
    {#if status?.os === "macos" && folders.some((f) => f.tone === "bad" || f.tone === "warn")}
      <p class="warn">{t.service.diskAccess}</p>
      <p>{t.service.diskAccessHelp}</p>
      <div class="actions start">
        <button type="button" class="primary" onclick={() => void api.openDiskAccess()}>
          {t.service.diskAccessOpen}
        </button>
        <button type="button" class="secondary" onclick={() => void refresh()}>{t.retry}</button>
      </div>
    {/if}
  </section>
{/if}
