import type { Metadata } from "next";
import { JournalMonitor } from "@/components/monitor";
import { PageHeading } from "@/components/page-heading";

export const metadata: Metadata = { title: "Journal monitor" };

export default function Page() {
  return <>
    <PageHeading title="Journal monitor" description="Inspect the current head of the institution’s Journal." />
    <JournalMonitor />
  </>;
}
