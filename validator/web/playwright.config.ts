import { defineConfig } from "@playwright/test";

// Cada teste sobe o próprio `validator` numa cópia da fixture (e2e/servidor.ts); não há webServer global.
export default defineConfig({
  testDir: "e2e",
  timeout: 20_000,
  fullyParallel: true,
  workers: 4,
  reporter: [["list"]],
  use: { viewport: { width: 1440, height: 900 }, trace: "retain-on-failure" },
});
