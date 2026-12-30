import { ActorLayout } from "@/components/actor-layout";
import { JournalStrip } from "@/components/journal-strip";
import { ApprovalQueue } from "@/components/planned-panels";
import { RegistryView } from "@/components/registry";

export const metadata = { title: "Operations coordinator" };

export default function CoordinatorPage() {
  return <ActorLayout role="coordinator" description="Review resource registrations and explore a sample approval request.">
    <div className="actor-body">
      <div className="role-pair"><JournalStrip /><ApprovalQueue /></div>
      <RegistryView />
    </div>
  </ActorLayout>;
}
