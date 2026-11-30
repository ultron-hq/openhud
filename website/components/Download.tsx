"use client";

import { useEffect, useState } from "react";
import { Download as DownloadIcon, Monitor, Apple, Terminal } from "lucide-react";
import { DL, FILES, type Release } from "@/lib/site";
import { InstallBox } from "./InstallBox";
import { track } from "@vercel/analytics";

type Os = "mac-arm" | "mac-intel" | "win" | "linux" | "mobile";

const mb = (n?: number) => (n ? `${(n / 1048576).toFixed(n > 1e8 ? 0 : 1)} MB` : "");

/** Which build this visitor needs. Chrome and Edge tell us the CPU; Safari doesn't, so
 *  Macs default to Apple silicon (most Macs sold since 2020) with an Intel link beside it. */
function useOs(): Os {
  const [os, setOs] = useState<Os>("mac-arm");
  useEffect(() => {
    const ua = navigator.userAgent;
    if (/iPhone|iPad|Android/i.test(ua)) return setOs("mobile");
    if (/Windows/i.test(ua)) return setOs("win");
    if (/Linux|X11|CrOS/i.test(ua)) return setOs("linux");
    const uad = (navigator as Navigator & { userAgentData?: { getHighEntropyValues: (h: string[]) => Promise<{ architecture?: string }> } }).userAgentData;
    uad?.getHighEntropyValues(["architecture"]).then((v) => { if (v.architecture === "x86") setOs("mac-intel"); }).catch(() => {});
  }, []);
  return os;
}

const PICK: Record<Exclude<Os, "mobile">, { label: string; file: string; note: string }> = {
  "mac-arm": { label: "Download for Mac", file: FILES.macArm, note: "Apple silicon" },
  "mac-intel": { label: "Download for Mac", file: FILES.macIntel, note: "Intel" },
  win: { label: "Download for Windows", file: FILES.win, note: "Windows 10 and 11" },
  linux: { label: "Download for Linux", file: FILES.appimage, note: "AppImage" },
};

/** The hero's main button: the right installer for this computer, with the others below. */
export function DownloadButton({ release }: { release: Release | null }) {
  const os = useOs();
  if (os === "mobile") {
    return (
      <div className="dl-hero">
        <a className="btn btn-primary btn-lg" href="#download"><Monitor size={18} strokeWidth={1.8} />Get it for your Mac or PC</a>
        <p className="dl-sub">OpenHUD runs on macOS, Windows and Linux</p>
      </div>
    );
  }
  const p = PICK[os];
  return (
    <div className="dl-hero">
      <a className="btn btn-primary btn-lg" href={DL(p.file)} onClick={() => track("download", { file: p.file, from: "hero" })}>
        {os.startsWith("mac") ? <Apple size={18} strokeWidth={1.8} /> : <DownloadIcon size={18} strokeWidth={1.8} />}
        {p.label}
      </a>
      <p className="dl-sub">
        {release?.tag ?? "Latest"} · {p.note}{release?.sizes[p.file] ? ` · ${mb(release.sizes[p.file])}` : ""}
        {os === "mac-arm" && <> · <a href={DL(FILES.macIntel)}>Intel Mac?</a></>}
        {os === "mac-intel" && <> · <a href={DL(FILES.macArm)}>Apple silicon?</a></>}
        {" · "}<a href="#download">Other platforms</a>
      </p>
      {os.startsWith("mac") && <MacInstall compact />}
    </div>
  );
}

const MAC_LINE = "curl -fsSL https://openhud.ai/mac.sh | sh";

/** OpenHUD isn't signed by Apple yet, so a downloaded .dmg gets "Apple could not verify
 *  OpenHUD". Installing with this line in Terminal avoids that (curl doesn't flag the
 *  download); the steps cover the .dmg too. */
function MacInstall({ compact = false }: { compact?: boolean }) {
  const [copied, setCopied] = useState(false);
  const copy = () => {
    navigator.clipboard?.writeText(MAC_LINE).then(() => { setCopied(true); setTimeout(() => setCopied(false), 1600); }, () => {});
    track("download", { file: "mac.sh", from: compact ? "hero" : "section" });
  };
  return (
    <div className={compact ? "mac-install compact" : "mac-install"}>
      <p className="mac-install-lead">{compact ? "No security warning: paste this in Terminal instead" : "Easiest on a Mac: paste this in Terminal. It installs OpenHUD into Applications with no security warning"}</p>
      <div className="mac-install-line">
        <code>{MAC_LINE}</code>
        <button type="button" onClick={copy}>{copied ? "Copied" : "Copy"}</button>
      </div>
      {!compact && (
        <p className="mac-install-help">
          Used the .dmg and macOS says <b>“OpenHUD” Not Opened</b>? Click <b>Done</b>, open <b>System Settings → Privacy &amp; Security</b>, scroll down to “OpenHUD was blocked” and click <b>Open Anyway</b>. You only do this once.
        </p>
      )}
    </div>
  );
}

/** The Download section: every installer, what you need, and the one-line installs. */
export function DownloadSection({ release, repo }: { release: Release | null; repo: string }) {
  const size = (f: string) => mb(release?.sizes[f]);
  const date = release?.date ? new Date(release.date).toLocaleDateString("en", { day: "numeric", month: "short", year: "numeric" }) : "";
  const card = (title: string, icon: React.ReactNode, req: string, files: { label: string; file: string; primary?: boolean }[]) => (
    <div className="dl-card">
      <div className="dl-card-head">{icon}<h3>{title}</h3></div>
      <p className="dl-req">{req}</p>
      <div className="dl-files">
        {files.map((f) => (
          <a key={f.file} className={`btn ${f.primary ? "btn-primary" : "btn-quiet"}`} href={DL(f.file)} onClick={() => track("download", { file: f.file, from: "section" })}>
            <DownloadIcon size={15} strokeWidth={1.8} />{f.label}<span className="dl-size">{size(f.file)}</span>
          </a>
        ))}
      </div>
    </div>
  );
  return (
    <>
      <div className="dl-grid">
        <div className="dl-mac">
          {card("macOS", <Apple size={20} strokeWidth={1.6} />, "macOS 12 or later. Drag OpenHUD to Applications, open it, and allow it once.", [
            { label: "Apple silicon", file: FILES.macArm, primary: true },
            { label: "Intel", file: FILES.macIntel },
          ])}
          <MacInstall />
        </div>
        {card("Windows", <Monitor size={20} strokeWidth={1.6} />, "Windows 10 or 11, 64-bit. Run the installer; OpenHUD starts in the tray.", [
          { label: "Installer (.exe)", file: FILES.win, primary: true },
        ])}
        {card("Linux", <Terminal size={20} strokeWidth={1.6} />, "An X11 session (Wayland support is coming). AppImage runs anywhere; .deb for Debian and Ubuntu.", [
          { label: "AppImage", file: FILES.appimage, primary: true },
          { label: ".deb", file: FILES.deb },
        ])}
      </div>
      <p className="note dl-meta">
        {release ? <>{release.tag}{date ? `, released ${date}` : ""} · </> : null}
        <a href={`${repo}/releases/latest`}>Release notes and checksums</a> · <a href={`${repo}/releases`}>All versions</a> · Not signed by Apple or Microsoft yet: the first launch asks you to confirm
      </p>
      <div className="dl-cli">
        <h3>Only want your AI agent to use the computer?</h3>
        <p>Install just the hands, no app, with one line in a terminal. Setup connects Claude Code, Codex, Cursor and the rest. On a Mac, get the app above instead: macOS only lets apps, not command-line tools, appear in its permission lists.</p>
        <InstallBox />
      </div>
    </>
  );
}
