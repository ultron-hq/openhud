export const REPO = "https://github.com/ultron-hq/openhud";

/** The real star count from GitHub, refreshed hourly; null if GitHub doesn't answer. */
export async function getStars(): Promise<number | null> {
  try {
    const res = await fetch("https://api.github.com/repos/ultron-hq/openhud", {
      headers: { accept: "application/vnd.github+json" },
      next: { revalidate: 3600 },
    });
    if (!res.ok) return null;
    const j = (await res.json()) as { stargazers_count?: number };
    return typeof j.stargazers_count === "number" ? j.stargazers_count : null;
  } catch {
    return null;
  }
}
export const DISCORD = "https://discord.gg/32uFQ8PUQB";

export type Release = { tag: string; date: string; sizes: Record<string, number> };

/** The latest release (tag, date, file sizes), refreshed hourly. The download links
 *  themselves use /releases/latest/download/<file>, so they never go stale. */
export async function getRelease(): Promise<Release | null> {
  try {
    const res = await fetch("https://api.github.com/repos/ultron-hq/openhud/releases/latest", {
      headers: { accept: "application/vnd.github+json" },
      next: { revalidate: 3600 },
    });
    if (!res.ok) return null;
    const j = (await res.json()) as { tag_name: string; published_at: string; assets: { name: string; size: number }[] };
    return { tag: j.tag_name, date: j.published_at, sizes: Object.fromEntries(j.assets.map((a) => [a.name, a.size])) };
  } catch {
    return null;
  }
}

export const DL = (file: string) => `https://github.com/ultron-hq/openhud/releases/latest/download/${file}`;
export const FILES = {
  macArm: "OpenHUD-mac-apple-silicon.dmg",
  macIntel: "OpenHUD-mac-intel.dmg",
  win: "OpenHUD-windows-setup.exe",
  appimage: "OpenHUD-linux.AppImage",
  deb: "OpenHUD-linux.deb",
} as const;
