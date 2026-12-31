import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vite";
import { help } from "./vite-help.ts";

export default defineConfig({
  plugins: [svelte(), help()],
  clearScreen: false,
  // La politique de sécurité de la fenêtre refuse les fichiers intégrés en « data: ».
  build: { assetsInlineLimit: 0 },
  // L'aide montre des images de docs/, à côté de ce dossier.
  server: { port: 1420, strictPort: true, fs: { allow: [".."] } },
});
