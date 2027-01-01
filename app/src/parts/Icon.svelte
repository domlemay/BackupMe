<script lang="ts" module>
  const paths = {
    home: "M4 7h16v4H4zM4 13h16v4H4zM7 9h.01M7 15h.01",
    restore: "M4 12a8 8 0 1 0 2.6-5.9M4 4v4h4M12 8v4l3 2",
    history: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 7v5l3.5 2",
    help: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM9.5 9.5a2.5 2.5 0 1 1 3.6 2.2c-.8.4-1.1.9-1.1 1.8M12 16.5h.01",
    gear: "M4 7h10M18 7h2M4 17h2M10 17h10M16 5a2 2 0 1 0 0 4 2 2 0 0 0 0-4zM8 15a2 2 0 1 0 0 4 2 2 0 0 0 0-4z",
    download: "M12 4v11M7 11l5 5 5-5M5 20h14",
    heart: "M12 20s-7.5-4.6-7.5-10.2A4.3 4.3 0 0 1 12 7.2a4.3 4.3 0 0 1 7.5 2.6C19.5 15.4 12 20 12 20z",
    plus: "M12 5v14M5 12h14",
    folder: "M3 6h6l2 2h10v11H3z",
    file: "M6 3h8l4 4v14H6zM14 3v4h4",
    disk: "M4 8h16v9H4zM16 13h1",
    warn: "M12 4 2.8 20h18.4zM12 10v4M12 17h.01",
    check: "m5 12 5 5 9-10",
    back: "m14 6-6 6 6 6",
    open: "m9 6 6 6-6 6",
    x: "m6 6 12 12M18 6 6 18",
  };
  export type IconName = keyof typeof paths;
</script>

<script lang="ts">
  let { name, size = 20 }: { name: IconName; size?: number } = $props();
</script>

<svg
  aria-hidden="true"
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width="1.8"
  stroke-linecap="round"
  stroke-linejoin="round"><path d={paths[name]} /></svg
>
