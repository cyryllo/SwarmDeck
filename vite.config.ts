import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

// Ustawienia pod Tauri: stały port (Tauri na niego czeka), bez czyszczenia ekranu (widać błędy Rusta),
// bez obserwowania src-tauri (to przebudowuje cargo).
export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: { port: 1420, strictPort: true, host: "127.0.0.1", watch: { ignored: ["**/src-tauri/**"] } },
  // program wczytuje pliki z dysku - jeden większy plik JS nie szkodzi
  build: { target: "es2022", outDir: "dist", chunkSizeWarningLimit: 2000 },
});
