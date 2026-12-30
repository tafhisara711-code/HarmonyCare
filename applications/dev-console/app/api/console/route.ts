import { getSnapshot } from "@/lib/backend";
import { actors, type Actor } from "@/lib/contract";

export const dynamic = "force-dynamic";
export const runtime = "nodejs";
const headers = { "Cache-Control": "no-store", "X-Content-Type-Options": "nosniff" };

export async function GET(request: Request) {
  const host = request.headers.get("host");
  const origin = request.headers.get("origin");
  const fetchSite = request.headers.get("sec-fetch-site");
  if (!host || !/^(?:localhost|127\.0\.0\.1)(?::\d{1,5})?$/.test(host) ||
      (origin && origin !== "http://" + host) || (fetchSite && !["same-origin", "none"].includes(fetchSite))) {
    return Response.json({ error: "Local console requests only." }, { status: 403, headers });
  }

  const params = new URL(request.url).searchParams;
  const actor = params.get("actor") ?? "viewer";
  const known = params.get("known");
  if (!Object.hasOwn(actors, actor) || (known !== null && !/^[0-9a-f]{64}$/.test(known)) ||
      [...params].some(([key]) => !["actor", "known"].includes(key) || params.getAll(key).length !== 1)) {
    return Response.json({ error: "Invalid console request." }, { status: 400, headers });
  }

  return Response.json(await getSnapshot(actor as Actor, known, request.signal), { headers });
}
