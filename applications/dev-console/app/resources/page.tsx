import type { Metadata } from "next";
import { RegistryView } from "@/components/registry";
import { PageHeading } from "@/components/page-heading";

export const metadata: Metadata = { title: "Resource registry" };

export default function Page() {
  return <>
    <PageHeading title="Resource registry" description="Browse registered operational resources and their lifecycle details." />
    <RegistryView />
  </>;
}
