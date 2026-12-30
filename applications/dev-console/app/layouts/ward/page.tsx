import { ActorLayout } from "@/components/actor-layout";
import { JournalStrip } from "@/components/journal-strip";
import { CapacityBoard } from "@/components/planned-panels";
import { RegistryView } from "@/components/registry";

export const metadata = { title: "Ward viewer" };

export default function WardPage() {
  return <ActorLayout role="ward" description="Find a registered resource and inspect its lifecycle.">
    <div className="actor-body">
      <RegistryView />
      <div className="role-pair"><CapacityBoard /><JournalStrip /></div>
    </div>
  </ActorLayout>;
}
