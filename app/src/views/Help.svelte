<script lang="ts">
  import { helpView } from "../help";
</script>

<div {@attach (node) => node.append(helpView())}></div>
