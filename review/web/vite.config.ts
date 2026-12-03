import { defineConfig } from "vitest/config";
import { svelte } from "@sveltejs/vite-plugin-svelte";

// `npm run dev` fala com um `review <pasta> --no-open --port $REVIEW_DEV_PORT` já rodando.
const alvo = `http://127.0.0.1:${process.env.REVIEW_DEV_PORT ?? "49400"}`;

export default defineConfig({
  plugins: [svelte()],
  build: { outDir: "dist", emptyOutDir: true, assetsDir: "assets", sourcemap: false },
  server: { proxy: { "/api": alvo, "/evidencias": alvo } },
  test: { include: ["src/**/*.test.ts"], environment: "jsdom" },
});
