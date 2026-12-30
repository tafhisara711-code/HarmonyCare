import type { Metadata } from "next";
import { SystemStatus } from "@/components/monitor";
import { PageHeading } from "@/components/page-heading";

export const metadata: Metadata = { title: "System status" };

export default function Page() {
  return <>
    <PageHeading title="System status" description="Check the local harmonyCare node, database reachability, and API responses." />
    <SystemStatus />
  </>;
}
