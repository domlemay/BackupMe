import { defineConfig } from "vite";
import { help } from "./vite-help";

export default defineConfig({
  plugins: [help()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
});
