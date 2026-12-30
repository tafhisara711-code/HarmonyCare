import { Slot } from "@radix-ui/react-slot";
import type { ComponentProps, ReactNode } from "react";

// shadcn/ui button pattern using Radix Slot and harmonyCare variants.
export function Button({ asChild, variant = "outline", className = "", ...props }:
  ComponentProps<"button"> & { asChild?: boolean; variant?: "primary" | "outline" | "ghost" }) {
  const Component = asChild ? Slot : "button";
  return <Component data-slot="button" className={`button button-${variant} ${className}`} {...props} />;
}

export function Badge({ tone = "neutral", children }:
  { tone?: "good" | "warn" | "bad" | "neutral"; children: ReactNode }) {
  return <span className={`badge badge-${tone}`}><span className="status-dot" aria-hidden="true" />{children}</span>;
}

export function Panel({ title, icon, action, children, className = "" }:
  { title: string; icon: ReactNode; action?: ReactNode; children: ReactNode; className?: string }) {
  return (
    <section className={`panel ${className}`}>
      <div className="panel-header">
        <div className="panel-title"><span className="icon-tile">{icon}</span><h2>{title}</h2></div>
        {action}
      </div>
      {children}
    </section>
  );
}
