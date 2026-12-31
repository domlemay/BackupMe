<script lang="ts">
  import { callService, type Access, type SelfTest, type Status } from "../api";
  import { duration, t } from "../i18n";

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

  void refresh();
</script>

<header>
  <h1>{t.title}</h1>
  <p>{t.intro}</p>
</header>

<section class="card pad" aria-live="polite">
  {#if unreachable}
    <h2 class="bad">{t.unreachable}</h2>
    <p>{t.unreachableHelp}</p>
    <button type="button" class="secondary" onclick={() => void refresh()}>{t.retry}</button>
  {:else if status}
    <h2 class="good">{t.running}</h2>
    <dl>
      <dt>{t.version}</dt>
      <dd>{status.service_version}</dd>
      <dt>{t.restic}</dt>
      <dd class={{ bad: !status.restic_version }}>{status.restic_version ?? t.resticMissing}</dd>
      <dt>{t.uptime}</dt>
      <dd>{duration(status.uptime_seconds)}</dd>
    </dl>
  {:else}
    <h2>{t.checking}</h2>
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
  </section>
{/if}
