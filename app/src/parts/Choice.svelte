<script lang="ts">
  let {
    name,
    title,
    help,
    checked,
    onpick,
  }: { name: string; title: string; help: string; checked: boolean; onpick: () => void } = $props();
</script>

<label class="check">
  <input type="radio" {name} {checked} onchange={onpick} />
  <span><strong>{title}</strong><br />{help}</span>
</label>
