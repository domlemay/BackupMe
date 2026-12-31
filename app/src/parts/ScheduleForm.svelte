<script lang="ts">
  import type { Options, Schedule } from "../api";
  import { t, weekday } from "../i18n";
  import Choice from "./Choice.svelte";

  let {
    options = $bindable(),
    remote = false,
  }: {
    options: Options;
    /** Un serveur ne laisse pas réserver de place. */
    remote?: boolean;
  } = $props();
  const s = t.schedule;
  const GB = 1_000_000_000;

  const order = ["hour", "day", "week", "month", "manual"] as const;
  const current = $derived(options.schedule);
  const two = (n: number) => String(n).padStart(2, "0");
  // Gardés d'une fréquence à l'autre, pour ne pas perdre l'heure choisie.
  // svelte-ignore state_referenced_locally
  const first = options.schedule;
  let time = $state("hour" in first ? `${two(first.hour)}:${two(first.minute)}` : "20:00");
  let minute = $state(first.every === "hour" ? first.minute : 0);
  let day = $state(first.every === "week" ? first.weekday : 1);
  let monthday = $state(first.every === "month" ? first.day : 1);

  function set(every: Schedule["every"]): void {
    const [hour = 20, min = 0] = time.split(":").map(Number);
    const at = { hour, minute: min };
    const schedule: Schedule =
      every === "manual"
        ? { every }
        : every === "hour"
          ? { every, minute }
          : every === "day"
            ? { every, ...at }
            : every === "week"
              ? { every, weekday: day, ...at }
              : { every, day: monthday, ...at };
    options = { ...options, schedule };
  }
  const again = () => set(current.every);

  // « Tout garder » reste offert seulement à qui l'a déjà.
  // svelte-ignore state_referenced_locally
  const keeps = options.keep === "all" ? (["history", "last", "all"] as const) : (["history", "last"] as const);
</script>

<section class="panel">
  <fieldset>
    <legend>{s.frequency}</legend>
    <div class="pills">
      {#each order as every (every)}
        <button type="button" aria-pressed={current.every === every} onclick={() => set(every)}>
          {s.every[every]}
        </button>
      {/each}
    </div>
  </fieldset>
  {#if current.every !== "manual"}
    <div class="row">
      {#if current.every === "hour"}
        <label class="field">
          {s.minute}
          <select bind:value={minute} onchange={again}>
            {#each Array.from({ length: 12 }, (_, i) => i * 5) as m (m)}
              <option value={m}>{two(m)}</option>
            {/each}
            {#if minute % 5}<option value={minute}>{two(minute)}</option>{/if}
          </select>
        </label>
      {:else}
        {#if current.every === "week"}
          <label class="field">
            {s.weekday}
            <select bind:value={day} onchange={again}>
              {#each [1, 2, 3, 4, 5, 6, 7] as d (d)}<option value={d}>{weekday(d)}</option>{/each}
            </select>
          </label>
        {:else if current.every === "month"}
          <label class="field">
            {s.monthday}
            <select bind:value={monthday} onchange={again}>
              {#each Array.from({ length: 31 }, (_, i) => i + 1) as d (d)}
                <option value={d}>{d}</option>
              {/each}
            </select>
          </label>
        {/if}
        <label class="field">
          {s.time}
          <input type="time" bind:value={time} required onchange={() => time && again()} />
        </label>
      {/if}
    </div>
    {#if current.every === "month" && monthday > 28}<p class="small">{s.lastDay}</p>{/if}
  {/if}
</section>

<section class="panel columns">
  <fieldset class="half">
    <legend>{s.keepTitle}</legend>
    {#each keeps as k (k)}
      <Choice
        name="keep"
        title={s.keep[k]}
        help={s.keepHelp[k]}
        checked={options.keep === k}
        onpick={() => (options = { ...options, keep: k })}
      />
    {/each}
  </fieldset>
  <fieldset class="half">
    <legend>{s.fullTitle}</legend>
    {#each ["stop", "make_room"] as const as k (k)}
      <Choice
        name="full"
        title={s.full[k]}
        help={s.fullHelp[k]}
        checked={options.when_full === k}
        onpick={() => (options = { ...options, when_full: k })}
      />
    {/each}
    {#if !remote}
      <label class="check">
        <input
          type="checkbox"
          checked={options.reserve > 0}
          onchange={(e) => (options = { ...options, reserve: e.currentTarget.checked ? 10 * GB : 0 })}
        />
        <span><strong>{s.reserve}</strong><br />{s.reserveHelp}</span>
      </label>
      {#if options.reserve > 0}
        <label class="field narrow">
          {s.reserveSize}
          <input
            type="number"
            min="1"
            max="100000"
            value={Math.round(options.reserve / GB)}
            onchange={(e) => {
              const n = Math.max(1, Math.round(e.currentTarget.valueAsNumber || 1));
              options = { ...options, reserve: n * GB };
            }}
          />
        </label>
      {/if}
    {/if}
  </fieldset>
</section>
