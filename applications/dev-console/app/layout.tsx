import type { Metadata } from "next";
import Link from "next/link";
import { Cross, FlaskConical, Terminal } from "lucide-react";
import { ConsoleProvider } from "@/components/console-state";
import { LocationLabel, Navigation, ThemeButton } from "@/components/chrome";
import "./globals.css";

export const metadata: Metadata = {
  title: { default: "Overview | harmonyCare", template: "%s | harmonyCare" },
  description: "harmonyCare's local, read-only development operations console.",
  robots: { index: false, follow: false },
};

const loadTheme = `try{const t=localStorage.getItem("harmonyCare-theme");if(t==="light"||t==="dark")document.documentElement.dataset.theme=t}catch{}`;

export default function RootLayout({ children }: Readonly<{ children: React.ReactNode }>) {
  return (
    <html lang="en" suppressHydrationWarning>
      <head><script dangerouslySetInnerHTML={{ __html: loadTheme }} /></head>
      <body>
        <a className="skip-link" href="#content">Skip to content</a>
        <aside className="environment-banner" aria-label="Development environment">
          <FlaskConical size={17} aria-hidden="true" />
          <strong>Development: synthetic data only: not for clinical use</strong>
        </aside>
        <div className="console-frame">
          <aside className="sidebar">
            <Link className="brand" href="/" prefetch={false}>
              <span className="brand-mark"><Cross size={25} strokeWidth={2.35} aria-hidden="true" /></span>
              <span><strong>harmonyCare</strong><small>Development Console</small></span>
            </Link>
            <Navigation />
            <div className="workspace-label"><Terminal size={17} aria-hidden="true" /><span>Local workspace</span></div>
          </aside>
          <div className="workspace">
            <header className="topbar">
              <div className="breadcrumbs"><span>Operations</span><span className="divider" aria-hidden="true">/</span><LocationLabel /></div>
              <ThemeButton />
            </header>
            <main id="content" className="main" tabIndex={-1}>
              <ConsoleProvider>{children}</ConsoleProvider>
            </main>
          </div>
        </div>
      </body>
    </html>
  );
}
