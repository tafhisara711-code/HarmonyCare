import { ActorLayout } from "@/components/actor-layout";
import { JournalStrip } from "@/components/journal-strip";
import { SystemStatus } from "@/components/monitor";
import { HistoryPreview } from "@/components/planned-panels";
import { RegistryView } from "@/components/registry";

export const metadata = { title: "Administrator" };

export default function AdministratorPage() {
  return <ActorLayout role="administrator" description="Inspect backend responses using the selected development identity. The API has no administrator identity.">
    <div className="actor-body">
      <div className="role-pair">
        <SystemStatus showIdentity={false} />
        <div className="stack"><JournalStrip />
          <details className="response-guide"><summary>API error guide</summary>
            <dl>
              <div><dt>401 · Identity rejected</dt><dd>Select a documented development identity and retry.</dd></div>
              <div><dt>403 · Read denied</dt><dd>The actor lacks the required role. Use a viewer or coordinator for reads.</dd></div>
              <div><dt>503 · Database unavailable</dt><dd>Restore the local PostgreSQL connection and refresh.</dd></div>
              <div><dt>API down · No response</dt><dd>Start the loopback Rust node and refresh.</dd></div>
            </dl>
          </details>
        </div>
      </div>
      <div className="role-pair"><HistoryPreview kind="audit" /><HistoryPreview kind="journal" /></div>
      <RegistryView />
    </div>
  </ActorLayout>;
}
