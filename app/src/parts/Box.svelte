<script lang="ts">
  import type { Check } from "../rules";
  let { checked }: { checked: Check } = $props();
</script>

<!-- Case à cocher dessinée. Le bouton qui la contient porte le rôle et l'état. -->
<span class={["box", { filled: checked !== "off" }]} aria-hidden="true">
  {checked === "on" ? "✓" : checked === "mixed" ? "–" : ""}
</span>
