"use client";

import { useEffect, useState } from "react";
import { usePathname } from "next/navigation";
import { Menu, Star } from "lucide-react";

/** Minimal navigation: the product, proof, docs, the app, GitHub, and one download button. */
const LINKS = [
  { href: "/#demo", label: "Product" },
  { href: "/#benchmarks", label: "Benchmarks" },
  { href: "/#developers", label: "Developers" },
  { href: "/docs", label: "Docs" },
  { href: "/app", label: "Desktop app" },
];

export function Header({ repo, stars }: { repo: string; stars: number | null }) {
  const [scrolled, setScrolled] = useState(false);
  const path = usePathname();
  useEffect(() => {
    const on = () => setScrolled(window.scrollY > 8);
    on();
    window.addEventListener("scroll", on, { passive: true });
    return () => window.removeEventListener("scroll", on);
  }, []);
  const current = (href: string) => (href === path ? "page" : undefined);
  return (
    <header className={scrolled ? "s-nav scrolled" : "s-nav"}>
      <nav className="s-wrap s-nav-inner" aria-label="Main">
        <a className="s-logo" href="/" aria-label="OpenHUD home">
          <img src="/logo.svg" alt="" width={24} height={24} />
          OpenHUD
        </a>
        <div className="s-links">
          {LINKS.map((l) => (
            <a key={l.href} href={l.href} aria-current={current(l.href)}>{l.label}</a>
          ))}
        </div>
        <div className="s-nav-end">
          <a className="s-gh" href={repo} aria-label={stars != null ? `OpenHUD on GitHub, ${stars} stars` : "OpenHUD on GitHub"}>
            GitHub{stars != null && <><Star size={13} strokeWidth={1.8} aria-hidden /><span>{stars}</span></>}
          </a>
          <a className="s-btn primary sm" href="/#download">Download</a>
          <details className="s-menu">
            <summary aria-label="Menu"><Menu size={18} strokeWidth={1.8} /></summary>
            <div className="s-menu-panel">
              {LINKS.map((l) => <a key={l.href} href={l.href}>{l.label}</a>)}
              <a href={repo}>GitHub{stars != null ? ` · ${stars} stars` : ""}</a>
            </div>
          </details>
        </div>
      </nav>
    </header>
  );
}
