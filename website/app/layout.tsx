import type { Metadata, Viewport } from "next";
import { Geist, Geist_Mono } from "next/font/google";

const text = Geist({ subsets: ["latin"], variable: "--font-text", display: "swap" });
const mono = Geist_Mono({ subsets: ["latin"], variable: "--font-mono", display: "swap" });
import "./globals.css";
import "./site.css";
import { Analytics } from "@vercel/analytics/next";

export const metadata: Metadata = {
  metadataBase: new URL("https://openhud.ai"),
  title: "OpenHUD: give your AI agent hands",
  description:
    "OpenHUD is the desktop interaction layer for AI agents. Claude Code, Codex, Cursor and other MCP agents can see the screen, click, type, scroll and check their work on macOS, Windows and Linux. Free to use.",
  alternates: { canonical: "/" },
  icons: { icon: "/logo.svg", apple: "/logo.png" },
  openGraph: {
    type: "website",
    url: "https://openhud.ai",
    siteName: "OpenHUD",
    title: "OpenHUD: give your AI agent hands",
    description: "Let Claude Code, Codex, Cursor and other MCP agents see, click and interact with desktop apps on macOS, Windows and Linux.",
    images: [{ url: "/og.png", width: 1200, height: 630, alt: "OpenHUD: give your AI agent hands" }],
  },
  twitter: {
    card: "summary_large_image",
    title: "OpenHUD: give your AI agent hands",
    description: "Let Claude Code, Codex, Cursor and other MCP agents see, click and interact with desktop apps.",
    images: ["/og.png"],
  },
};

export const viewport: Viewport = { themeColor: "#09090b", colorScheme: "dark" };

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en" className={`${text.variable} ${mono.variable}`}>
      <body className="s-body">
        <a className="s-skip" href="#main">Skip to content</a>
        {children}
        <Analytics />
      </body>
    </html>
  );
}
