"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";
import { Activity, BookOpen, Boxes, LayoutGrid, Moon, PanelsTopLeft, RefreshCw, Sun } from "lucide-react";
import { useConsole } from "./console-state";
import { Button } from "./ui";

const routes = [
  { href: "/", label: "Overview", icon: LayoutGrid },
  { href: "/resources", label: "Resource registry", icon: Boxes },
  { href: "/journal", label: "Journal monitor", icon: BookOpen },
  { href: "/system", label: "System status", icon: Activity },
  { href: "/layouts/coordinator", label: "Actor layouts", icon: PanelsTopLeft },
];

function currentRoute(pathname: string) {
  return routes.find(({ href }) => href === pathname || (href.startsWith("/layouts/") && pathname.startsWith("/layouts/")));
}

export function Navigation() {
  const pathname = usePathname();
  return (
    <nav className="navigation" aria-label="Console">
      {routes.map(({ href, label, icon: Icon }) => (
        <Link key={href} href={href} prefetch={false} aria-current={currentRoute(pathname)?.href === href ? (pathname === href ? "page" : "location") : undefined}>
          <Icon size={19} aria-hidden="true" /><span>{label}</span>
        </Link>
      ))}
    </nav>
  );
}

export function LocationLabel() {
  const pathname = usePathname();
  return <span>{currentRoute(pathname)?.label ?? "Console"}</span>;
}

export function ThemeButton() {
  function toggle() {
    const root = document.documentElement;
    const current = root.dataset.theme ??
      (window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light");
    const next = current === "dark" ? "light" : "dark";
    root.dataset.theme = next;
    try { localStorage.setItem("harmonyCare-theme", next); } catch { /* use this theme for the current page */ }
  }

  return <Button className="theme-button" variant="ghost" type="button" aria-label="Toggle color theme" onClick={toggle}>
    <Moon size={18} className="moon-icon" aria-hidden="true" />
    <Sun size={18} className="sun-icon" aria-hidden="true" />
  </Button>;
}

export function RefreshButton() {
  const { refreshing, refresh } = useConsole();
  return <Button variant="primary" type="button" aria-disabled={refreshing} onClick={() => {
    if (!refreshing) refresh();
  }}>
    <RefreshCw size={17} className={refreshing ? "spin" : undefined} aria-hidden="true" />
    <span>{refreshing ? "Refreshing…" : "Refresh data"}</span>
  </Button>;
}
