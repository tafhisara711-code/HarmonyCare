import { mkdir, readFile, writeFile } from "node:fs/promises";
import os from "node:os";
import { performance } from "node:perf_hooks";
import { fileURLToPath } from "node:url";
import { chromium } from "@playwright/test";
import { fixtureSnapshot } from "./fixtures.mjs";

const baseURL = "http://127.0.0.1:3000";
const viewport = { width: 1440, height: 900 };
const samples = 3;
const layoutsOnly = process.argv.includes("--layouts");
const assets = new URL("../artifacts/", import.meta.url);
const webVitals = await readFile(new URL("../node_modules/web-vitals/dist/web-vitals.iife.js", import.meta.url), "utf8");
const browser = await chromium.launch({
  channel: process.env.HARMONYCARE_BROWSER_CHANNEL ?? (process.platform === "win32" ? "msedge" : undefined),
});

function registryReady(page) {
  return page.locator("tbody tr").first().or(page.getByText("No registered resources", { exact: true }));
}

async function measure({ path, count }) {
  const context = await browser.newContext({ baseURL, viewport, colorScheme: "light", reducedMotion: "reduce" });
  try {
    const page = await context.newPage();
    if (count !== null) {
      const fixture = fixtureSnapshot(count);
      await page.route(/\/api\/console\?/, (route) => route.fulfill({ json: fixture }));
    }
    await page.addInitScript({
      content: webVitals + `
        window.harmonyCareVitals = {};
        const save = (metric) => { window.harmonyCareVitals[metric.name] = metric.value; };
        for (const observe of [webVitals.onLCP, webVitals.onCLS, webVitals.onINP]) {
          observe(save, { reportAllChanges: true });
        }
      `,
    });

    await page.goto(path, { waitUntil: "load" });
    const ready = path === "/" ? page.getByText("API connected", { exact: true })
      : registryReady(page);
    await ready.waitFor();
    const readyMs = await page.evaluate(() => performance.now());
    const interactions = [];

    async function timed(label, action, result) {
      const start = performance.now();
      await action();
      await result.waitFor();
      interactions.push({ label, wallMs: performance.now() - start });
    }

    if (path === "/" || await page.getByText("No registered resources", { exact: true }).isVisible()) {
      await timed("manual refresh", () => page.getByRole("button", { name: "Refresh data" }).click(),
        page.getByRole("button", { name: "Refresh data" }));
    } else {
      const firstRow = page.locator("tbody tr").first();
      const id = await firstRow.locator(".resource-id").innerText();
      const search = page.getByRole("searchbox", { name: "Search resources" });
      const sequence = page.getByRole("button", { name: "Sequence", exact: true });
      await timed("sort", () => sequence.click(), page.locator("th[aria-sort=descending]"));
      await timed("filter", () => search.fill(id), firstRow.getByText(id, { exact: true }));
      await timed("open details", () => firstRow.getByRole("button").click(), page.getByRole("dialog"));
      await page.keyboard.press("Escape");
    }
    await page.evaluate(() => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))));

    const load = await page.evaluate(() => {
      const nav = performance.getEntriesByType("navigation")[0];
      const js = performance.getEntriesByType("resource").filter((entry) =>
        new URL(entry.name).pathname.match(/\/_next\/static\/.*\.js$/),
      );
      const paints = performance.getEntriesByType("paint");
      return {
        ttfbMs: nav.responseStart,
        loadMs: nav.loadEventEnd,
        fcpMs: paints.find(({ name }) => name === "first-contentful-paint")?.startTime ?? null,
        jsTransferBytes: js.reduce((total, entry) => total + entry.transferSize, 0),
        jsEncodedBodyBytes: js.reduce((total, entry) => total + entry.encodedBodySize, 0),
        jsFiles: js.length,
        lcpMs: window.harmonyCareVitals.LCP ?? null,
        cls: window.harmonyCareVitals.CLS ?? null,
        inpMs: window.harmonyCareVitals.INP ?? null,
      };
    });
    return { ...load, readyMs, interactions };
  } finally {
    await context.close();
  }
}

try {
  await mkdir(assets, { recursive: true });
  const host = {
    os: os.version(), cpu: os.cpus()[0]?.model, parallelism: os.availableParallelism(),
    memoryGiB: Math.round(os.totalmem() / 1024 ** 3), node: process.version,
    browser: browser.version(), viewport, loopback: true, throttle: "none",
  };
  const results = { host, cases: [] };
  const cases = layoutsOnly ? [
    { path: "/layouts/coordinator", count: null }, { path: "/layouts/ward", count: null },
    { path: "/layouts/administrator", count: null }, { path: "/layouts/ward", count: 100 },
    { path: "/layouts/ward", count: 5000 },
  ] : [
    { path: "/", count: null }, { path: "/resources", count: null },
    { path: "/resources", count: 100 }, { path: "/resources", count: 5000 },
  ];
  for (const config of cases) {
    const runs = [];
    for (let sample = 0; sample < samples; sample++) runs.push(await measure(config));
    results.cases.push({ ...config, runs });
    console.log(JSON.stringify({ ...config, runs }));
  }
  await writeFile(new URL(layoutsOnly ? "layouts-performance.json" : "performance.json", assets), JSON.stringify(results, null, 2) + "\n");
  const context = await browser.newContext({ baseURL, viewport, colorScheme: "light", reducedMotion: "reduce" });
  const page = await context.newPage();
  if (layoutsOnly) {
    for (const [role, width, height, theme] of [
      ["coordinator", 1440, 900, "light"], ["ward", 768, 1024, "light"], ["administrator", 2560, 1440, "dark"],
    ]) {
      await page.setViewportSize({ width, height });
      await page.emulateMedia({ colorScheme: theme });
      await page.goto("/layouts/" + role);
      await registryReady(page).waitFor();
      await page.screenshot({ path: fileURLToPath(new URL(role + ".png", assets)), fullPage: true });
    }
  } else {
    await page.goto("/");
    await page.getByText("API connected", { exact: true }).waitFor();
    await page.screenshot({ path: fileURLToPath(new URL("overview.png", assets)), fullPage: true });
    await page.getByRole("button", { name: "Toggle color theme" }).click();
    await page.setViewportSize({ width: 768, height: 1024 });
    await page.getByRole("link", { name: "Resource registry" }).click();
    await registryReady(page).waitFor();
    await page.screenshot({ path: fileURLToPath(new URL("registry-tablet.png", assets)), fullPage: true });
  }
  await context.close();
} finally {
  await browser.close();
}
