import { Overview } from "@/components/monitor";
import { PageHeading } from "@/components/page-heading";

export default function Page() {
  return <>
    <PageHeading title="Operations overview" description="Institution, resource registry, and Journal at a glance." />
    <Overview />
  </>;
}
