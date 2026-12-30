import { expect, test } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";
import { fixtureDenied, fixtureOffline, fixtureSnapshot, hash } from "./fixtures.mjs";

const consoleApi = /\/api\/console\?/;

test("overview displays data, manual refresh, and a full Journal hash", async ({ page }) => {
  let requests = 0;
  await page.route(consoleApi, (route) => {
    requests++;
    return route.fulfill({ json: fixtureSnapshot() });
  });
  await page.goto("/");
  await expect(page.getByText("API connected")).toBeVisible();
  await expect(page.getByRole("region", { name: "Institution and backend connection" })).toContainText("fixture.example.test");
  await expect(page.locator(".stat").filter({ hasText: "Registered resources" })).toContainText("4");
  await expect(page.getByText("Last successful data refresh")).toBeVisible();
  await expect(page.getByText(hash.slice(0, 12) + "…")).toBeVisible();
  await page.getByRole("button", { name: "Refresh data" }).click();
  await expect.poll(() => requests).toBeGreaterThanOrEqual(2);
  await page.getByRole("link", { name: "Journal monitor" }).click();
  await expect(page.getByText(hash, { exact: true })).toBeVisible();
  await expect(page.getByText("Node startup verification inferred")).toBeVisible();
});

test("loading, zero resources, and a distinct filtered-empty state", async ({ page }) => {
  let count = 0;
  let resolveFetch!: () => void;
  const gate = new Promise<void>((resolve) => { resolveFetch = resolve; });
  await page.route(consoleApi, async (route) => {
    await gate;
    await route.fulfill({ json: fixtureSnapshot(count) });
  });
  await page.goto("/resources");
  await expect(page.getByText("Loading resource registry…")).toBeVisible();
  resolveFetch();
  await expect(page.getByText("No registered resources")).toBeVisible();
  count = 4;
  await page.getByRole("button", { name: "Refresh data" }).click();
  await expect(page.getByRole("row")).toHaveCount(5);
  await page.getByRole("searchbox", { name: "Search resources" }).fill("not a fixture id");
  await expect(page.getByText("No resources match your filters")).toBeVisible();
  await page.getByRole("button", { name: "Clear filters" }).click();
  await expect(page.getByRole("row")).toHaveCount(5);
});

test("sort, filters, pagination and keyboard-driven retraction details", async ({ page }) => {
  await page.route(consoleApi, (route) => route.fulfill({ json: fixtureSnapshot(100) }));
  await page.goto("/resources");
  await expect(page.getByRole("row")).toHaveCount(26);
  await page.getByRole("button", { name: "Next", exact: true }).click();
  await expect(page.getByText("26–50 of 100 resources")).toBeVisible();
  await page.getByRole("button", { name: "Sequence", exact: true }).click();
  await expect(page.getByRole("columnheader", { name: "Sequence" })).toHaveAttribute("aria-sort", "descending");
  await expect(page.getByRole("row").nth(1)).toContainText("Synthetic resource 00100");
  await page.getByLabel("Resource type").selectOption("bed_space");
  await page.getByLabel("Lifecycle status").selectOption("retracted");
  const row = page.getByRole("button", { name: "Synthetic resource 00002" });
  await expect(page.getByRole("row")).toHaveCount(2);
  await row.focus();
  await page.keyboard.press("Enter");
  const dialog = page.getByRole("dialog", { name: "Synthetic resource 00002" });
  await expect(dialog.getByText("Entered in error")).toBeVisible();
  await expect(dialog.getByText("Retraction sequence")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
  await expect(row).toBeFocused();
});

test("stale values survive outage, recover, and are discarded on actor switch", async ({ page }) => {
  let offline = false;
  await page.route(consoleApi, (route) => {
    const actor = new URL(route.request().url()).searchParams.get("actor");
    return route.fulfill({ json: offline ? fixtureOffline() : actor === "unassigned" ? fixtureDenied() : fixtureSnapshot() });
  });
  await page.goto("/");
  await expect(page.getByText("API connected")).toBeVisible();
  offline = true;
  const refresh = () => page.getByRole("button", { name: "Refresh data" }).click();
  await refresh();
  await expect(page.getByText("Stale registry count")).toBeVisible();
  await expect(page.getByText("API offline", { exact: true })).toBeVisible();
  offline = false;
  await refresh();
  await expect(page.getByText("API connected", { exact: true })).toBeVisible();
  await expect(page.getByText("Stale registry count")).toBeHidden();
  await page.getByRole("link", { name: "System status", exact: true }).click();
  await page.getByLabel("Development identity").selectOption("unassigned");
  await expect(page.getByText("HTTP 403", { exact: true })).toHaveCount(2);
  await page.getByRole("link", { name: "Resource registry" }).click();
  await expect(page.getByRole("heading", { name: "Resource registry", exact: true })).toBeVisible();
  await expect(page.getByText("This development actor may not view this data.", { exact: true })).toBeVisible();
  await expect(page.getByText("Registry unavailable")).toBeVisible();
  await expect(page.getByRole("row")).toHaveCount(1);
});

test("unreachable database and timeout are distinct", async ({ page }) => {
  let timeout = false;
  await page.route(consoleApi, (route) => {
    const fixture = fixtureSnapshot();
    return route.fulfill({ json: timeout ? fixtureOffline("timeout") : {
      ...fixture, health: { ok: true, data: {
        ...fixture.health.data, status: "degraded", database: "unreachable",
      }, http: 503, at: fixture.readAt }, registry: null,
    } });
  });
  await page.goto("/system");
  await expect(page.getByText("Database unavailable")).toBeVisible();
  await expect(page.getByText("HTTP 503", { exact: true })).toBeVisible();
  timeout = true;
  await page.getByRole("button", { name: "Refresh data" }).click();
  await expect(page.getByText("API timed out")).toBeVisible();
});

test("a Next.js route failure leaves Rust availability unknown", async ({ page }) => {
  await page.route(consoleApi, (route) => route.fulfill({ status: 500 }));
  await page.goto("/system");
  await expect(page.getByText("Backend check unavailable", { exact: true })).toBeVisible();
  await expect(page.getByText("HTTP 500", { exact: true })).toBeHidden();
  await expect(page.getByText(/Console HTTP 500/)).toHaveCount(2);
});

test("desktop, tablet, narrow layout, dark theme and automated accessibility", async ({ page }) => {
  await page.route(consoleApi, (route) => route.fulfill({ json: fixtureSnapshot() }));
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/");
  await expect(page.getByText("API connected")).toBeVisible();
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
  await page.getByRole("button", { name: "Toggle color theme" }).click();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);

  for (const width of [768, 390]) {
    await page.setViewportSize({ width, height: 900 });
    await page.getByRole("link", { name: "Resource registry" }).click();
    await expect(page.getByRole("heading", { name: "Resource registry" })).toBeVisible();
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(width);
  }
  await page.getByRole("button", { name: "Synthetic resource 00001" }).click();
  await expect(page.getByRole("dialog")).toBeVisible();
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
});
