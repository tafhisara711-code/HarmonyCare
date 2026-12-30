import Link from "next/link";
import { BedDouble, ClipboardList, SlidersHorizontal } from "lucide-react";
import { RefreshButton } from "./chrome";
import { DevelopmentIdentity } from "./monitor";

const layouts = {
  coordinator: { title: "Operations coordinator", icon: ClipboardList },
  ward: { title: "Ward viewer", icon: BedDouble },
  administrator: { title: "Administrator", icon: SlidersHorizontal },
};

export function ActorLayout({ role, description, children }: {
  role: keyof typeof layouts; description: string; children: React.ReactNode;
}) {
  return <div className="actor-layout">
    <nav aria-label="Actor layouts" className="layout-links">{Object.entries(layouts).map(([key, { title, icon: Icon }]) =>
      <Link key={key} href={`/layouts/${key}`} prefetch={false} aria-current={role === key ? "page" : undefined}>
        <Icon size={17} aria-hidden="true" />{title}
      </Link>)}</nav>
    <header className="actor-heading">
      <div><h1>{layouts[role].title}</h1><p>{description}</p></div>
      <DevelopmentIdentity />
    </header>
    <div className="live-heading"><span>Read-only workspace</span><RefreshButton /></div>
    {children}
  </div>;
}
