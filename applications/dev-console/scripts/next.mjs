// Disable Next.js telemetry before its CLI loads in every local workflow.
process.env.NEXT_TELEMETRY_DISABLED = "1";
await import("next/dist/bin/next");
