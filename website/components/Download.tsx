"use client";

import { useEffect, useState } from "react";
import { Download as DownloadIcon, Apple, Monitor, Terminal, Check, Copy } from "lucide-react";
import { DL, FILES, type Release } from "@/lib/site";
import { track } from "@vercel/analytics";

type Os = "mac" | "win" | "linux";
type MacChip = "arm" | "intel";

const mb = (n?: number) => (n ? `${(n / 1048576).toFixed(n > 1e8 ? 0 : 1)} MB` : "");

/** The visitor's OS (and Mac chip when the browser says), with Mac as the fallback. */
function useOs(): [Os, MacChip, boolean] {
  const [os, setOs] = useState<Os>("mac");
  const [chip, setChip] = useState<MacChip>("arm");
  const [mobile, setMobile] = useState(false);
  useEffect(() => {
    const ua = navigator.userAgent;
    if (/iPhone|iPad|Android/i.test(ua)) setMobile(true);
    if (/Windows/i.test(ua)) setOs("win");
    else if (/Linux|X11|CrOS/i.test(ua) && !/Android/i.test(ua)) setOs("linux");
    const uad = (navigator as Navigator & { userAgentData?: { getHighEntropyValues: (h: string[]) => Promise<{ architecture?: string }> } }).userAgentData;
    uad?.getHighEntropyValues(["architecture"]).then((v) => { if (v.architecture === "x86") setChip("intel"); }).catch(() => {});
  }, []);
  return [os, chip, mobile];
}

const LINES: Record<Os, string> = {
  mac: "curl -fsSL https://openhud.ai/mac.sh | sh",
  win: "irm https://openhud.ai/install.ps1 | iex",
  linux: "curl -fsSL https://openhud.ai/install.sh | sh",
};

function CopyLine({ line, from }: { line: string; from: string }) {
  const [done, setDone] = useState(false);
  const copy = () => {
    navigator.clipboard?.writeText(line).then(() => { setDone(true); setTimeout(() => setDone(false), 1600); }, () => {});
    track("download", { file: line.includes("mac.sh") ? "mac.sh" : line.includes("ps1") ? "install.ps1" : "install.sh", from });
  };
  return (
    <div className="s-code">
      <code>{line}</code>
      <button type="button" className="s-btn" onClick={copy} aria-label={`Copy: ${line}`}>
        {done ? <Check size={14} aria-hidden /> : <Copy size={14} aria-hidden />}{done ? "Copied" : "Copy"}
      </button>
    </div>
  );
}

/** The hero's buttons: the right installer for this computer, and GitHub. */
export function DownloadButton({ release, repo }: { release: Release | null; repo: string }) {
  const [os, chip, mobile] = useOs();
  const file = os === "win" ? FILES.win : os === "linux" ? FILES.appimage : chip === "intel" ? FILES.macIntel : FILES.macArm;
  const label = mobile ? "Download OpenHUD" : os === "win" ? "Download for Windows" : os === "linux" ? "Download for Linux" : "Download for Mac";
  return (
    <div className="s-ctas">
      <a className="s-btn primary" href={mobile ? "#download" : DL(file)} onClick={() => !mobile && track("download", { file, from: "hero" })}>
        {os === "mac" && !mobile ? <Apple size={17} aria-hidden /> : <DownloadIcon size={17} aria-hidden />}
        {label}
        {!mobile && release && <span className="s-mono" style={{ fontSize: 12, opacity: 0.6 }}>{release.tag}</span>}
      </a>
      <a className="s-btn" href={repo}>View on GitHub</a>
    </div>
  );
}

/** Every installer, chosen by platform (detected, and switchable), with requirements. */
export function DownloadSection({ release, repo }: { release: Release | null; repo: string }) {
  const [detected, chip] = useOs();
  const [os, setOs] = useState<Os | null>(null);
  const show = os ?? detected;
  const size = (f: string) => mb(release?.sizes[f]);
  const date = release?.date ? new Date(release.date).toLocaleDateString("en", { day: "numeric", month: "short", year: "numeric" }) : "";
  const file = (f: string, label: string, primary = false) => (
    <a key={f} className={primary ? "s-dl-file primary" : "s-dl-file"} href={DL(f)} onClick={() => track("download", { file: f, from: "section" })}>
      <b><DownloadIcon size={16} aria-hidden />{label}</b><span>{size(f)}</span>
    </a>
  );
  return (
    <>
      <div className="s-tabs" role="tablist" aria-label="Platform">
        {([["mac", "macOS", Apple], ["win", "Windows", Monitor], ["linux", "Linux", Terminal]] as const).map(([id, name, Icon]) => (
          <button key={id} role="tab" aria-selected={show === id} onClick={() => setOs(id)} style={{ display: "inline-flex", alignItems: "center", gap: 8 }}>
            <Icon size={15} aria-hidden />{name}{detected === id && os === null ? <span className="s-note">detected</span> : null}
          </button>
        ))}
      </div>
      <div className="s-dl">
        <div className="s-card">
          <h3>The OpenHUD app</h3>
          <p>The desktop app, with the computer-use engine inside. It connects your AI apps in setup.</p>
          <div className="s-dl-files">
            {show === "mac" && <>{file(FILES.macArm, "Apple silicon (.dmg)", chip === "arm")}{file(FILES.macIntel, "Intel (.dmg)", chip === "intel")}</>}
            {show === "win" && file(FILES.win, "Installer (.exe)", true)}
            {show === "linux" && <>{file(FILES.appimage, "AppImage", true)}{file(FILES.deb, "Debian / Ubuntu (.deb)")}</>}
          </div>
          <ul className="s-req">
            {show === "mac" && <><li>macOS 12 or later</li><li>Asks once for Screen Recording and Accessibility; every connected AI app works through it</li></>}
            {show === "win" && <><li>Windows 10 or 11, 64-bit</li><li>No extra permissions; OpenHUD starts in the tray</li></>}
            {show === "linux" && <><li>An X11 session. Wayland can&apos;t be controlled yet: pick an Xorg session at login</li><li>The AppImage runs on any distribution</li></>}
          </ul>
          {show === "mac" && (
            <div className="s-warn">
              <b>Not signed by Apple yet.</b> If macOS says “OpenHUD” Not Opened, click Done, then System Settings → Privacy &amp; Security → <b>Open Anyway</b>. Or install with the Terminal line on the right, which macOS doesn&apos;t block.
            </div>
          )}
        </div>
        <div className="s-card">
          <h3>{show === "mac" ? "Or install from Terminal" : "Engine only, from a terminal"}</h3>
          <p>
            {show === "mac"
              ? "Puts the app in Applications and opens it, with no security warning."
              : "Just the MCP engine, without the desktop app. Setup then connects Claude Code, Codex, Cursor and the rest."}
          </p>
          <div style={{ marginTop: 18 }}><CopyLine line={LINES[show]} from="section" /></div>
          <p className="s-note" style={{ marginTop: 16 }}>
            {release ? <>{release.tag}{date ? `, released ${date}` : ""} · </> : null}
            <a href={`${repo}/releases/latest`}>Release notes and SHA-256 checksums</a> · <a href={`${repo}/releases`}>All versions</a>
          </p>
          <p className="s-note">Builds are not yet signed by Apple or Microsoft; Windows may show SmartScreen the first time.</p>
        </div>
      </div>
    </>
  );
}
