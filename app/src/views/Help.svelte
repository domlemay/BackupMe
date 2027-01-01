<script lang="ts">
  import { api } from "../api";
  import { helpView } from "../help";
  import { t } from "../i18n";

  let failed = $state(false);

  async function support(): Promise<void> {
    failed = !(await api.openSupport().catch(() => false));
  }
</script>

<div {@attach (node) => node.append(helpView())}></div>
<p class="support">
  {t.support.text}
  <button type="button" class="link" onclick={() => void support()}>{t.support.open}</button>
  {#if failed}<span role="alert">{t.support.failed}</span>{/if}
</p>
