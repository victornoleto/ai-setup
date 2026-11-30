import { defineConfig } from "vitest/config";
import { svelte } from "@sveltejs/vite-plugin-svelte";

// `npm run dev` fala com um `validator <pasta> --no-open --port $VALIDATOR_DEV_PORT` já rodando.
const alvo = `http://127.0.0.1:${process.env.VALIDATOR_DEV_PORT ?? "49400"}`;

export default defineConfig({
  plugins: [svelte()],
  build: { outDir: "dist", emptyOutDir: true, assetsDir: "assets", sourcemap: false },
  server: { proxy: { "/api": alvo, "/evidencias": alvo } },
  test: { include: ["src/**/*.test.ts"], environment: "jsdom" },
});
