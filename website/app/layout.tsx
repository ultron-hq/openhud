import type { Metadata, Viewport } from "next";
import { Doto, Funnel_Sans, Martian_Mono } from "next/font/google";

// Doto: a dot-matrix display face with square dots, the same points the hero mask is made of.
const display = Doto({ subsets: ["latin"], variable: "--font-display", axes: ["ROND"] });
const text = Funnel_Sans({ subsets: ["latin"], variable: "--font-text" });
const mono = Martian_Mono({ subsets: ["latin"], variable: "--font-mono", axes: ["wdth"] });
import "./globals.css";
import { HudFx } from "@/components/HudFx";
import { Analytics } from "@vercel/analytics/next";

export const metadata: Metadata = {
  metadataBase: new URL("https://openhud.ai"),
  title: "OpenHUD: let any AI agent use your PC like a human",
  description:
    "OpenHUD lets Claude Code, Codex and any MCP agent see your screen, click and type, or teach you any app while you click. Windows, macOS and Linux. Fair source, free to use at home and at work.",
  alternates: { canonical: "/" },
  icons: { icon: "/logo.svg", apple: "/logo.png" },
  openGraph: {
    type: "website",
    url: "https://openhud.ai",
    siteName: "OpenHUD",
    title: "OpenHUD: let any AI agent use your PC like a human",
    description: "Claude Code, Codex and any MCP agent can see your screen, click and type. 600/600 clicks on target across Windows, macOS and Linux.",
    images: [{ url: "/og.png", width: 1200, height: 630, alt: "OpenHUD: let any AI agent use your PC like a human" }],
  },
  twitter: {
    card: "summary_large_image",
    title: "OpenHUD: let any AI agent use your PC like a human",
    description: "Claude Code, Codex and any MCP agent can see your screen, click and type.",
    images: ["/og.png"],
  },
};

export const viewport: Viewport = { themeColor: "#0b0d14", colorScheme: "dark" };

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en" className={`${display.variable} ${text.variable} ${mono.variable}`}>
      <body>
        {children}
        <HudFx />
        <Analytics />
      </body>
    </html>
  );
}
