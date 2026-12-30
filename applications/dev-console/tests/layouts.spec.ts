import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";
import { fixtureDenied, fixtureOffline, fixtureSnapshot, hash } from "./fixtures.mjs";

const banner = "Development: synthetic data only: not for clinical use";
const roles = [
  { path: "coordinator", title: "Operations coordinator", planned: ["Approval queue"] },
  { path: "ward", title: "Ward viewer", planned: ["Capacity board"] },
  { path: "administrator", title: "Administrator", planned: ["Audit trail", "Journal event list"] },
];

for (const role of roles) {
  test(`${role.title} at tablet and wall sizes, with live reads and marked examples`, async ({ page }) => {
    await page.route("**/api/console?*", (route) => route.fulfill({ json: fixtureSnapshot() }));
    await page.goto(`/layouts/${role.path}`);
    await expect(page.getByRole("heading", { level: 1, name: role.title })).toBeVisible();
    await expect(page.getByLabel("Development identity")).toHaveValue("viewer");
    await expect(page.getByText(hash.slice(0, 12) + "…")).toBeVisible();
    await page.getByText(hash.slice(0, 12) + "…").click();
    await expect(page.getByText(hash, { exact: true })).toBeVisible();
    for (const name of role.planned) {
      const panel = page.locator("section").filter({ has: page.getByRole("heading", { name, exact: true }) });
      await expect(panel.getByText("Planned: not built", { exact: true })).toBeVisible();
    }
    await page.getByLabel("Lifecycle status").selectOption("retracted");
    await expect(page.getByRole("row")).toHaveCount(2);
    for (const [width, height, theme] of [[768, 1024, "light"], [2560, 1440, "dark"]] as const) {
      await page.setViewportSize({ width, height });
      await page.emulateMedia({ colorScheme: theme, reducedMotion: "reduce" });
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(width);
      await page.getByRole("table").scrollIntoViewIfNeeded();
      await expect(page.getByText(banner, { exact: true })).toBeInViewport();
      expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
    }
  });
}

test("planned queue is read-only and the example clock pauses and expires", async ({ page }) => {
  await page.clock.install();
  const methods = new Set<string>();
  page.on("request", (request) => methods.add(request.method()));
  await page.route("**/api/console?*", (route) => route.fulfill({ json: fixtureSnapshot() }));
  await page.goto("/layouts/coordinator");
  for (const name of ["Propose", "Approve", "Decline"]) {
    await expect(page.getByRole("button", { name, exact: true })).toBeDisabled();
  }
  const start = page.getByRole("button", { name: "Start countdown" });
  await start.focus();
  await page.keyboard.press("Enter");
  await page.clock.fastForward(2000);
  await page.getByRole("button", { name: "Pause countdown" }).click();
  const paused = await page.getByRole("timer").textContent();
  expect(paused).toMatch(/^04:/);
  await page.clock.fastForward(20000);
  await expect(page.getByRole("timer")).toHaveText(paused!);
  await page.getByRole("button", { name: "Resume countdown" }).click();
  await page.clock.fastForward(300000);
  await expect(page.getByRole("timer")).toHaveText("Expired");
  expect([...methods]).toEqual(["GET"]);
});

test("layouts retain the selected identity and distinguish authorization, storage and offline failures", async ({ page }) => {
  let mode = "denied";
  await page.route("**/api/console?*", (route) => {
    const actor = new URL(route.request().url()).searchParams.get("actor");
    const ordinary = fixtureSnapshot();
    const rejected = { ok: false, reason: "identity", http: 401, code: "auth.unknown_actor" };
    let snapshot: unknown = ordinary;
    if (actor === "unassigned") {
      if (mode === "offline") snapshot = fixtureOffline();
      else if (mode === "denied") snapshot = fixtureDenied();
      else if (mode === "identity") snapshot = { ...ordinary, journal: rejected, registry: rejected, headToken: null };
      else snapshot = { ...ordinary, health: { ...ordinary.health, http: 503,
        data: { ...ordinary.health.data, database: "unreachable", status: "degraded" } }, registry: null };
    }
    return route.fulfill({ json: snapshot });
  });
  await page.goto("/layouts/ward");
  await expect(page.getByRole("row")).toHaveCount(5);
  await page.getByLabel("Development identity").selectOption("unassigned");
  await page.getByRole("link", { name: "Administrator", exact: true }).click();
  await expect(page.getByLabel("Development identity")).toHaveValue("unassigned");
  await expect(page.getByText("HTTP 403", { exact: true })).toHaveCount(2);
  await expect(page.getByRole("row")).toHaveCount(1);
  for (const [next, label] of [["identity", "HTTP 401"], ["storage", "HTTP 503"], ["offline", "API offline"]]) {
    mode = next;
    await page.getByRole("button", { name: "Refresh data" }).click();
    await expect(page.getByText(label, { exact: true }).first()).toBeVisible();
  }
  await page.getByLabel("Development identity").selectOption("coordinator");
  await expect(page.getByRole("row")).toHaveCount(5);
});
