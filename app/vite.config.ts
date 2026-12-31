import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vite";
import { help } from "./vite-help.ts";

export default defineConfig({
  plugins: [svelte(), help()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
});
