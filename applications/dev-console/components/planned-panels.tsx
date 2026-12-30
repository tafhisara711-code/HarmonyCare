import { BedDouble, Boxes, ClipboardList, DoorOpen, History, Layers3, LayoutGrid } from "lucide-react";
import { ApprovalClock } from "./approval-clock";
import { Button, Panel } from "./ui";

function PlannedBadge() {
  return <span className="planned-badge">Planned: not built</span>;
}

export function ApprovalQueue() {
  return <Panel className="concept-panel" title="Approval queue" icon={<ClipboardList size={20} aria-hidden="true" />} action={<PlannedBadge />}>
    <div className="panel-body">
      <p className="concept-note">Sample proposal for coordinator review. Actions are disabled.</p>
      <div className="proposal">
        <div><span className="sample-label">Awaiting decision</span><h3>Reserve a room for a training session</h3>
          <p>Training room A · Synthetic scheduling team</p></div>
        <ApprovalClock />
      </div>
      <div className="example-actions">
        <Button type="button" disabled>Propose</Button>
        <Button type="button" disabled>Approve</Button>
        <Button type="button" disabled>Decline</Button>
      </div>
    </div>
  </Panel>;
}

const capacity = [
  { group: "Rooms", icon: DoorOpen, available: 2, total: 3 },
  { group: "Beds", icon: BedDouble, available: 3, total: 5 },
  { group: "Equipment", icon: Boxes, available: 4, total: 6 },
];

export function CapacityBoard() {
  return <Panel className="concept-panel" title="Capacity board" icon={<LayoutGrid size={20} aria-hidden="true" />} action={<PlannedBadge />}>
    <div className="panel-body">
      <p className="concept-note">Illustrative availability for a synthetic ward. All counts are fixed examples.</p>
      <ul className="capacity-grid">{capacity.map(({ group, icon: Icon, available, total }) => <li key={group}>
        <div className="capacity-label"><Icon size={19} aria-hidden="true" /><strong>{group}</strong></div>
        <p><b>{available}</b> of {total} available</p>
        <div className="capacity-meter" aria-hidden="true">{Array.from({ length: total }, (_, i) =>
          <span key={i} data-filled={i < available} />)}</div>
      </li>)}</ul>
    </div>
  </Panel>;
}

const audit = [
  { time: "09:20", title: "Registry read allowed", detail: "Example actor · ward viewer" },
  { time: "09:22", title: "Registry read denied", detail: "Example actor · unassigned" },
];
const events = [
  { time: "09:10", title: "Training bed registered", detail: "Sample event A · bed space" },
  { time: "09:18", title: "Duplicate registration retracted", detail: "Sample event B · bed space" },
];

export function HistoryPreview({ kind }: { kind: "audit" | "journal" }) {
  const isAudit = kind === "audit";
  const Icon = isAudit ? History : Layers3;
  return <Panel className="concept-panel" title={isAudit ? "Audit trail" : "Journal event list"}
    icon={<Icon size={20} aria-hidden="true" />} action={<PlannedBadge />}>
    <div className="panel-body">
      <p className="concept-note">{isAudit ? "Illustrative access decisions for two synthetic actors."
        : "Illustrative events on a sample timeline, separate from the live head."}</p>
      <ol className="sample-timeline">{(isAudit ? audit : events).map(({ time, title, detail }) => <li key={time}>
        <span className="sample-time">{time}</span><div><strong>{title}</strong><p>{detail}</p></div>
      </li>)}</ol>
    </div>
  </Panel>;
}
