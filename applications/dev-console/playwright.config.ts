import { defineConfig } from "@playwright/test";

export default defineConfig({
  testDir: "./tests",
  testMatch: ["console.spec.ts", "layouts.spec.ts"],
  workers: 1,
  use: {
    baseURL: "http://127.0.0.1:3000",
    channel: process.env.HARMONYCARE_BROWSER_CHANNEL ?? (process.platform === "win32" ? "msedge" : undefined),
    colorScheme: "light",
    reducedMotion: "reduce",
  },
});
