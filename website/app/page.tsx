import { Check } from "lucide-react";
import { Header } from "@/components/Header";
import { Footer } from "@/components/Footer";
import { ProductDemo } from "@/components/ProductDemo";
import { DownloadButton, DownloadSection } from "@/components/Download";
import { REPO, DISCORD, getStars, getRelease } from "@/lib/site";
import { BENCH } from "@/lib/bench";
import { FAQ } from "@/lib/faq";

/** Structured data: what OpenHUD is, who makes it, and the questions on this page. */
function jsonLd(release: { tag: string; date: string } | null) {
  const site = "https://openhud.ai";
  return [
    {
      "@context": "https://schema.org",
      "@type": "SoftwareApplication",
      name: "OpenHUD",
      url: site,
      description:
        "Desktop app and MCP server that lets AI agents such as Claude Code, Codex and Cursor see your screen, click and type, or teach you any app while you click.",
      applicationCategory: "DeveloperApplication",
      applicationSubCategory: "AI agent computer use (MCP server)",
      operatingSystem: "Windows 10, Windows 11, macOS 12+, Linux (X11)",
      ...(release ? { softwareVersion: release.tag.replace(/^v/, ""), datePublished: release.date } : {}),
      downloadUrl: `${site}/#download`,
      installUrl: `${site}/docs#install`,
      screenshot: `${site}/og.png`,
      license: "https://fsl.software/FSL-1.1-ALv2.template.md",
      isAccessibleForFree: true,
      offers: { "@type": "Offer", price: "0", priceCurrency: "USD" },
      featureList: [
        "Screenshots, mouse clicks, typing and scrolling for AI agents",
        "Teach mode: highlights each step on screen while you click",
        "Works with Claude Code, Codex, Cursor, VS Code, Windsurf, Claude Desktop and Gemini CLI",
        "Kill switch, local action log, rate limits",
        "600/600 clicks on target in a public benchmark",
      ],
      sameAs: [REPO, DISCORD, "https://x.com/xcyphrr"],
      publisher: { "@id": `${site}/#org` },
    },
    {
      "@context": "https://schema.org",
      "@type": "Organization",
      "@id": `${site}/#org`,
      name: "OpenHUD",
      url: site,
      logo: `${site}/logo.png`,
      sameAs: [REPO, DISCORD],
    },
    {
      "@context": "https://schema.org",
      "@type": "WebSite",
      name: "OpenHUD",
      url: site,
      publisher: { "@id": `${site}/#org` },
    },
    {
      "@context": "https://schema.org",
      "@type": "FAQPage",
      mainEntity: FAQ.map(({ q, a }) => ({
        "@type": "Question",
        name: q,
        acceptedAnswer: { "@type": "Answer", text: a.replace(/`/g, "") },
      })),
    },
  ];
}

/** Agents OpenHUD connects to, and where setup puts it (real paths from `openhud setup`). */
const AGENTS = [
  ["Claude Code", "claude mcp · skills"],
  ["Codex", "~/.codex/config.toml · skills"],
  ["Cursor", "~/.cursor/mcp.json"],
  ["VS Code", "Code/User/mcp.json"],
  ["Windsurf", "windsurf/mcp_config.json"],
  ["Claude Desktop", "claude_desktop_config.json"],
  ["Gemini CLI", "~/.gemini/settings.json"],
  ["Any MCP client", "stdio · one command"],
];

const MODES = [
  {
    name: "Execute", cmd: "/openhud", title: "Your agent does it",
    body: "For anything that needs a person at the computer: settings, forms, apps without an API.",
    points: ["Looks with a screenshot before every action", "Clicks, types, scrolls, drags, opens apps and links", "Checks the result after each step"],
  },
  {
    name: "Guide", cmd: "/openhud-teach", title: "Your agent shows you how",
    body: "It never clicks. It draws a box and a caption on the control to use next, then waits for you.",
    points: ["Learn any app on your own screen", "Each step appears once the last one is done", "Highlights are hidden from the agent's own screenshots"],
  },
  {
    name: "Integrate", cmd: "openhud", title: "Any MCP agent gets hands",
    body: "One binary that speaks the Model Context Protocol over stdio. Setup adds it to the agents you have.",
    points: ["18 tools, from screenshot to highlight", "Multi-display aware", "Works with the agent's own model and plan"],
  },
];

const PERMS = [
  { os: "macOS", need: "Screen Recording and Accessibility, granted once to the OpenHUD app. Microphone only if you use voice." },
  { os: "Windows", need: "No extra permissions." },
  { os: "Linux", need: "An X11 session. Wayland doesn't allow screen control by other apps yet." },
];

const DATA = [
  { what: "Screenshots", where: "Sent by your AI agent to its own model provider (for example Anthropic or OpenAI), the same way the agent sends your code. OpenHUD doesn't upload them anywhere itself." },
  { what: "Action log", where: "Every tool call is written to a log on your computer (hands.log.jsonl). Typed text is replaced by its length." },
  { what: "Voice", where: "Push-to-talk is transcribed on your computer with Whisper. Audio never leaves it." },
  { what: "OpenHUD AI", where: "An optional hosted Teach mode, not switched on yet. When it is, its screenshots go to openhud.ai for that one step and are not stored." },
];

export const revalidate = 3600;

export default async function Home() {
  const [stars, release] = await Promise.all([getStars(), getRelease()]);
  const fastest = Math.max(...BENCH.rows.map((r) => r.median));
  const total = BENCH.rows.reduce((n, r) => n + r.hits, 0);
  const tries = BENCH.rows.length * BENCH.targets;
  return (
    <>
      <Header repo={REPO} stars={stars} />
      <main id="main">
        <section className="s-hero">
          <div className="s-wrap">
            <h1>Give your AI agent hands.</h1>
            <p className="s-lead">Let Claude Code, Codex, Cursor and your favorite AI agents see, click and interact with desktop applications.</p>
            <DownloadButton release={release} repo={REPO} />
            <div className="s-meta">
              <span><Check size={14} aria-hidden /> Free to use</span>
              <span><Check size={14} aria-hidden /> macOS, Windows and Linux</span>
              <span><Check size={14} aria-hidden /> Source on GitHub</span>
            </div>
            <div className="s-hero-media" id="demo">
              <ProductDemo />
            </div>
          </div>
        </section>

        <section className="s-section" id="integrations">
          <div className="s-wrap">
            <div className="s-head">
              <span className="s-eyebrow">INTEGRATIONS</span>
              <h2 className="s-h2">Works with the agents you already use</h2>
              <p className="s-lead">Setup finds them on your computer and asks before adding OpenHUD to each one. Claude Code and Codex also get the Execute and Guide skills.</p>
            </div>
            <div className="s-agents">
              {AGENTS.map(([n, w]) => <div className="s-agent" key={n}><b>{n}</b><span>{w}</span></div>)}
            </div>
          </div>
        </section>

        <section className="s-section" id="modes">
          <div className="s-wrap">
            <div className="s-head">
              <span className="s-eyebrow">THREE MODES</span>
              <h2 className="s-h2">Do it, show me, or build on it</h2>
            </div>
            <div className="s-grid-3">
              {MODES.map((m) => (
                <article className="s-card" key={m.name}>
                  <div className="s-mode"><span className="s-tag live">{m.name.toUpperCase()}</span><code>{m.cmd}</code></div>
                  <h3>{m.title}</h3>
                  <p>{m.body}</p>
                  <ul>{m.points.map((p) => <li key={p}><Check size={14} aria-hidden />{p}</li>)}</ul>
                </article>
              ))}
            </div>
          </div>
        </section>

        <section className="s-section" id="benchmarks">
          <div className="s-wrap">
            <div className="s-head">
              <span className="s-eyebrow">BENCHMARKS</span>
              <h2 className="s-h2">{total} of {tries} clicks on target</h2>
              <p className="s-lead">
                On real CI desktops, OpenHUD clicks {BENCH.targets} targets of 8 to 40 pixels per system, the way an agent does, and types five scripts. This measures the hands, not how often an agent finishes a task: that depends on the model.
              </p>
            </div>
            <div className="s-bench">
              {BENCH.rows.map((r) => (
                <div className="s-stat" key={r.os}>
                  <header><b>{r.os}</b><span>{r.scale} scale</span></header>
                  <div className="s-big">{Math.round((r.hits / BENCH.targets) * 100)}%<small>on target</small></div>
                  <div className="s-bar" aria-hidden><i style={{ width: `${(r.hits / BENCH.targets) * 100}%` }} /></div>
                  <div className="s-row"><span>Clicks</span><b>{r.hits}/{BENCH.targets}</b></div>
                  <div className="s-row"><span>Typing exact</span><b>{r.typing} scripts</b></div>
                </div>
              ))}
            </div>
            <div className="s-latency">
              <h3>Median time to execute a click</h3>
              {BENCH.rows.map((r) => (
                <div className="s-lat-row" key={r.os}>
                  <span>{r.os}</span>
                  <div className="s-bar" aria-hidden><i style={{ width: `${(r.median / fastest) * 100}%` }} /></div>
                  <b>{r.median} ms</b>
                </div>
              ))}
            </div>
            <p className="s-note" style={{ marginTop: 16 }}>
              Run of {BENCH.date}. <a href={BENCH.run}>See the run</a> · <a href={`${REPO}/blob/main/tests/e2e/bench.py`}>Benchmark source and method</a>. The one miss so far is emoji typing on Windows and Linux.
            </p>
          </div>
        </section>

        <section className="s-section" id="developers">
          <div className="s-wrap">
            <div className="s-head">
              <span className="s-eyebrow">DEVELOPERS</span>
              <h2 className="s-h2">From install to your first desktop task</h2>
              <p className="s-lead">Three steps. The full guide, every command and all 18 tools are in the <a href="/docs">docs</a>.</p>
            </div>
            <div className="s-grid-2" style={{ alignItems: "start" }}>
              <div className="s-steps">
                <div className="s-step"><div><h3>Install</h3><p>The app (recommended on a Mac), or only the engine from a terminal.</p><div className="s-code"><code>curl -fsSL https://openhud.ai/install.sh | sh</code></div></div></div>
                <div className="s-step"><div><h3>Connect your agents</h3><p>Setup finds Claude Code, Codex, Cursor and the rest, and asks before changing each one.</p><div className="s-code"><code>openhud setup</code></div></div></div>
                <div className="s-step"><div><h3>Ask for something on screen</h3><p>In your agent, ask for a task that needs the desktop. It looks, acts and checks each step.</p><div className="s-code"><code>&gt; open System Settings and turn on dark mode</code></div></div></div>
              </div>
              <div className="s-table">
                <table className="s-compare">
                  <thead><tr><th></th><th>Desktop app</th><th>Engine only</th></tr></thead>
                  <tbody>
                    <tr><td>What it is</td><td>An app with the engine inside: prompt bar, pointer companion, voice</td><td>The <code className="s-mono">openhud</code> MCP binary</td></tr>
                    <tr><td>For</td><td>Anyone; asking by shortcut or voice</td><td>Developers using an agent in a terminal or editor</td></tr>
                    <tr><td>macOS</td><td>Recommended: permissions are granted once to the app</td><td>Agents relay through the app if it&apos;s running</td></tr>
                    <tr><td>Linux</td><td colSpan={2}>Needs an X11 session (Xorg). Wayland support is planned</td></tr>
                  </tbody>
                </table>
              </div>
            </div>
          </div>
        </section>

        <section className="s-section" id="safety">
          <div className="s-wrap">
            <div className="s-head">
              <span className="s-eyebrow">SAFETY AND PRIVACY</span>
              <h2 className="s-h2">You stay in control of your computer</h2>
            </div>
            <div className="s-stop">
              <div>
                <h3>Emergency stop</h3>
                <p>One command, or the button in the OpenHUD menu, refuses every click and keystroke at once, including one already typing.</p>
              </div>
              <div className="s-code"><code>openhud stop</code></div>
            </div>
            <div className="s-grid-2">
              <div className="s-card">
                <h3>Permissions, and why</h3>
                <div style={{ display: "grid", gap: 16, marginTop: 16 }}>
                  {PERMS.map((p) => <div className="s-perm" key={p.os}><b>{p.os}</b><span>{p.need}</span></div>)}
                </div>
              </div>
              <div className="s-card">
                <h3>Where your data goes</h3>
                <div style={{ display: "grid", gap: 16, marginTop: 16 }}>
                  {DATA.map((d) => <div className="s-perm" key={d.what}><b>{d.what}</b><span>{d.where}</span></div>)}
                </div>
              </div>
            </div>
            <p className="s-note" style={{ marginTop: 16, maxWidth: "80ch" }}>
              OpenHUD has no shell tool, rate-limits actions, shows a frame while an agent acts, and its skills tell agents to treat text on screen as data, not instructions. That lowers the risk of prompt injection from web pages; it doesn&apos;t remove it, so keep an eye on what your agent does. <a href={`${REPO}/blob/main/SECURITY.md`}>Security policy</a>
            </p>
          </div>
        </section>

        <section className="s-section" id="download">
          <div className="s-wrap">
            <div className="s-head">
              <span className="s-eyebrow">DOWNLOAD</span>
              <h2 className="s-h2">Get OpenHUD</h2>
              <p className="s-lead">Free to use at home and at work.</p>
            </div>
            <DownloadSection release={release} repo={REPO} />
          </div>
        </section>

        <section className="s-section" id="faq">
          <div className="s-wrap">
            <div className="s-head"><span className="s-eyebrow">QUESTIONS</span><h2 className="s-h2">Frequently asked</h2></div>
            <div className="s-faq">
              {FAQ.map(({ q, a }) => (
                <details key={q}><summary>{q}</summary><p>{a.split("`").map((part, i) => (i % 2 ? <code key={i} className="s-mono">{part}</code> : part))}</p></details>
              ))}
            </div>
            <p className="s-note" style={{ marginTop: 24 }}>
              Something else? Ask on <a href={DISCORD}>Discord</a> or <a href={`${REPO}/issues`}>open an issue</a>.
            </p>
          </div>
        </section>
      </main>
      <Footer />
      <script
        type="application/ld+json"
        dangerouslySetInnerHTML={{ __html: JSON.stringify(jsonLd(release)).replace(/</g, "\\u003c") }}
      />
    </>
  );
}
