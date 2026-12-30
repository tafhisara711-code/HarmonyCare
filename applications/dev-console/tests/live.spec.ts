import { expect, test } from "@playwright/test";

const rust = "http://127.0.0.1:8080";
const identity = { Authorization: "Bearer dev-actor:synthetic-ward-viewer" };

test("coordinator workspace reads the real Journal and registry through the selected identity", async ({ page }) => {
  const headers = { Authorization: "Bearer dev-actor:synthetic-ops-coordinator" };
  const rawHead = await page.request.get(rust + "/v0/journal/head", { headers });
  const rawRegistry = await page.request.get(rust + "/v0/profiles/hospital/ops/resources", { headers });
  expect(rawHead.status()).toBe(200);
  expect(rawRegistry.status()).toBe(200);
  const head = await rawHead.json();
  const registry = await rawRegistry.json();
  await page.goto("/layouts/coordinator");
  const selected = page.waitForResponse((response) =>
    new URL(response.url()).searchParams.get("actor") === "coordinator");
  await page.getByLabel("Development identity").selectOption("coordinator");
  const snapshot = await (await selected).json();
  expect(snapshot.journal.data).toEqual(head);
  expect(snapshot.registry.data).toEqual(registry);
  await expect(page.getByText(head.hash.slice(0, 12) + "…", { exact: true })).toBeVisible();
  await expect(page.getByText(`As of sequence ${registry.as_of_sequence.toLocaleString("en-US")}`)).toBeVisible();
  expect((await page.request.get("/api/console?actor=administrator")).status()).toBe(400);
});

test("console exposes exactly the current live PostgreSQL-backed reads", async ({ request }) => {
  const [response, health, head, resources] = await Promise.all([
    request.get("/api/console?actor=viewer"),
    request.get(rust + "/healthz"),
    request.get(rust + "/v0/journal/head", { headers: identity }),
    request.get(rust + "/v0/profiles/hospital/ops/resources", { headers: identity }),
  ]);
  for (const read of [response, health, head, resources]) expect(read.status()).toBe(200);
  expect(response.headers()["cache-control"]).toBe("no-store");
  const snapshot = await response.json();
  expect(snapshot.health.data).toEqual(await health.json());
  expect(snapshot.journal.data).toEqual(await head.json());
  expect(snapshot.registry.data).toEqual(await resources.json());
  expect(snapshot.headToken).toMatch(/^[a-f0-9]{64}$/);
  expect(await response.text()).not.toContain("dev-actor:");

  const repeat = await request.get("/api/console?actor=viewer&known=" + snapshot.headToken);
  expect((await repeat.json()).registry).toBeNull();
});

test("browser renders live resource rows and switches to real denied responses", async ({ page }) => {
  const destinations = new Set<string>();
  const requestsWithAuthorization: string[] = [];
  page.on("request", (read) => {
    destinations.add(new URL(read.url()).origin);
    if (read.headers().authorization) requestsWithAuthorization.push(read.url());
  });
  await page.goto("/");
  await expect(page.getByText("API connected")).toBeVisible();
  const live = await (await page.request.get("/api/console")).json();
  await expect(page.getByText(live.health.data.institution_id, { exact: true })).toBeVisible();
  await page.getByRole("link", { name: "Resource registry" }).click();
  if (live.registry.data.resources.length) {
    await expect(page.getByRole("button", { name: live.registry.data.resources[0].display_name })).toBeVisible();
  } else {
    await expect(page.getByText("No registered resources")).toBeVisible();
  }
  await page.getByRole("link", { name: "Journal monitor" }).click();
  await expect(page.getByText(live.journal.data.hash, { exact: true })).toBeVisible();
  await page.getByRole("link", { name: "System status", exact: true }).click();
  await page.getByLabel("Development identity").selectOption("unassigned");
  await expect(page.getByText("HTTP 403", { exact: true })).toHaveCount(2);
  expect([...destinations]).toEqual(["http://127.0.0.1:3000"]);
  expect(requestsWithAuthorization).toEqual([]);
});

test("integration has a fixed route, validated actor and same-origin reads", async ({ request }) => {
  expect((await request.post("/api/console")).status()).toBe(405);
  expect((await request.get("/api/console?path=/v0/commands")).status()).toBe(400);
  expect((await request.get("/api/console?actor=synthetic-ops-coordinator")).status()).toBe(400);
  expect((await request.get("/api/console?actor=viewer&actor=unassigned")).status()).toBe(400);
  expect((await request.get("/api/console?known=arbitrary")).status()).toBe(400);
  expect((await request.get("/api/console", { headers: { Origin: "https://example.test" } })).status()).toBe(403);
  expect((await request.get("/api/console", { headers: { "Sec-Fetch-Site": "cross-site" } })).status()).toBe(403);
});
