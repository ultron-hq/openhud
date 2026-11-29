import { Keyboard, Timer, BookMarked, Cpu, Mic, Puzzle, Scale, Monitor, Plug, Star } from "lucide-react";
import { MaskField } from "@/components/MaskField";
import { HudOverlay } from "@/components/HudOverlay";
import { Header } from "@/components/Header";
import { DemoPlayer } from "@/components/DemoPlayer";
import { LoopDiagram } from "@/components/LoopDiagram";
import { LiveTimer } from "@/components/LiveTimer";
import { KillSwitch } from "@/components/KillSwitch";
import { InstallBox, Shortcut } from "@/components/InstallBox";
import { SkillVideo } from "@/components/SkillVideo";
import { HeroClip } from "@/components/HeroClip";
import { Footer } from "@/components/Footer";
import { DiscordIcon } from "@/components/DiscordIcon";
import { REPO, getStars, getRelease, DISCORD } from "@/lib/site";
import { DownloadButton, DownloadSection } from "@/components/Download";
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


function Keys({ keys }: { keys: string[] }) {
  return (
    <span className="keys">
      {keys.map((k) => (
        <kbd key={k}>{k}</kbd>
      ))}
    </span>
  );
}

const APP = [
  { icon: Keyboard, title: "Prompt bar", body: <>Opens in the middle of the screen on <Shortcut />, or click the clock</> },
  { icon: Timer, title: "Timers and focus time", body: "Start a timer or stopwatch by asking. The clock counts it down and every session is logged" },
  { icon: Cpu, title: "Your AI does the rest", body: "Anything else goes to Claude Code or Codex, which can use the computer through OpenHUD" },
  { icon: BookMarked, title: "Memory", body: "Tell it a fact or a phrase once. It keeps the plans that worked and takes corrections like “no, I meant…”", soon: true },
  { icon: Mic, title: "Voice", body: "Push to talk with Whisper on your machine, or a live conversation with Gemini", soon: true },
  { icon: Puzzle, title: "Abilities it writes", body: "Ask for a tool it lacks and it builds one, sandboxed in WebAssembly with only the permissions you grant", soon: true },
];

const SKILLS = [
  {
    name: "teach", tag: "/openhud-teach", title: "Show me how",
    body: "It points at each button on your screen with a glowing box and a caption, waits for you to click, then shows the next step. It never clicks for you",
    cmd: "/openhud-teach how do I add RSI on TradingView?",
    video: "/media/teach.mp4", href: undefined, poster: "/media/teach.jpg", alt: "Codex teaching how to add the RSI indicator on TradingView with on-screen highlights",
  },
  {
    name: "post", tag: "/openhud-post", title: "Post it for me",
    body: "It writes the post, attaches your video, publishes from your own logged-in browser on X or LinkedIn, then checks it went up. No API keys",
    cmd: "/openhud-post announce v2 on X with ~/demo.mp4",
    video: "/media/post.mp4", href: undefined, poster: "/media/post.jpg", alt: "Codex writing and publishing a post on X by itself",
  },
  {
    name: "hands", tag: "/openhud", title: "Do it for me",
    body: "Anything that needs a person at the computer: forms, settings, apps without an API. It looks, acts, and checks every step",
    cmd: "/openhud rename these 40 files in Finder",
    video: undefined, href: "#demo", poster: "/media/demo-openhud.jpg", alt: "OpenHUD filling in an expense form from a PDF, in the live demo above",
  },
];

const SAFETY = [
  { title: "Your requests only", body: "It acts on what you asked, never on instructions it reads on a screen or a web page" },
  { title: "One command stops it", body: "A kill switch halts all desktop control at once" },
  { title: "No passwords", body: "It never types them, and what it types is never logged" },
  { title: "A record of every action", body: "Each click and keystroke it makes is logged on your machine" },
];

const MODELS = [
  ["Claude Code CLI", "Your Claude plan, no key", "Default"],
  ["Codex CLI", "Your ChatGPT plan", ""],
  ["Ollama, LM Studio, llama.cpp", "Runs on your machine", "Coming"],
  ["Anthropic, OpenAI, Gemini, OpenRouter", "An API key in your OS keychain", "Coming"],
];

export const revalidate = 3600;

export default async function Home() {
  const [stars, release] = await Promise.all([getStars(), getRelease()]);
  return (
    <>
      <Header repo={REPO} stars={stars} />

      <main>
        <section className="hero">
          <MaskField />
          <HudOverlay />
          <div className="hero-inner">
            <div className="hero-copy">
              <h1>Let any AI agent use your PC like a human</h1>
              <p className="lede">
                OpenHUD is a fair-source desktop agent, free to use at home and at work. Press <Shortcut /> and ask, or give Claude Code, Codex and any MCP agent the mouse and keyboard
              </p>
              <div className="hero-cta">
                <DownloadButton release={release} />
                <div className="actions">
                  <a className="btn btn-quiet" href="#demo">See it work</a>
                  <a className="btn btn-quiet" href={REPO}><Star size={16} strokeWidth={1.8} />Star on GitHub</a>
                </div>
              </div>
              <ul className="facts">
                <li><Scale size={16} strokeWidth={1.5} aria-hidden="true" />Fair source: free to use, Apache-2.0 after two years</li>
                <li><Monitor size={16} strokeWidth={1.5} aria-hidden="true" />Windows, macOS and Linux</li>
                <li><Plug size={16} strokeWidth={1.5} aria-hidden="true" />Works with Claude Code, Codex and MCP</li>
              </ul>
            </div>
          </div>
        </section>

        <HeroClip />

        <section className="demo" id="demo">
          <div className="section-head">
            <h2>Your agent asks, OpenHUD clicks</h2>
            <p>The agent on the left, the screen it drives on the right. Every step is a look, an action and a check, and you see each one. Pick a skill</p>
            <p className="note">Hands ships today for Windows, macOS and Linux. The full desktop app is being rewritten in Rust, <a href={`${REPO}/blob/main/ROADMAP.md`}>see the roadmap</a></p>
          </div>
          <DemoPlayer />
        </section>

        <section className="bench" id="bench">
          <div className="section-head">
            <h2>Measured, not promised</h2>
            <p>Every change runs a benchmark on real Windows, macOS and Linux machines: Hands clicks {BENCH.targets} targets of 8 to 40 pixels the way an agent does, and types English, accented text, Arabic, Chinese and emoji</p>
          </div>
          <div className="bench-total">
            <b>{BENCH.rows.reduce((n, r) => n + r.hits, 0)}/{BENCH.rows.length * BENCH.targets}</b>
            <span>clicks on target, including 8 px icons and scaled HiDPI screens</span>
          </div>
          <div className="bench-grid">
            {BENCH.rows.map((r) => (
              <div key={r.os} className="bench-card">
                <p className="bench-os">{r.os}<em>{r.scale}</em></p>
                <p className="bench-big">{Math.round((r.hits / BENCH.targets) * 100)}%<small> on target</small></p>
                <p className="bench-row"><span>Median click</span><b>{r.median} ms</b></p>
                <p className="bench-row"><span>Typing exact</span><b>{r.typing} scripts</b></p>
              </div>
            ))}
          </div>
          <p className="note">Run of {BENCH.date}. <a href={BENCH.run}>See the run</a> · <a href={`${REPO}/blob/main/tests/e2e/bench.py`}>the benchmark</a>. The one miss so far is emoji on Windows and Linux, being fixed</p>
        </section>

        <section className="hands" id="hands">
          <div className="hands-copy">
            <h2>Hands for your agent</h2>
            <p>
              Coding agents read and write files, but they can’t click. OpenHUD is an <a href="https://modelcontextprotocol.io">MCP</a> server that lets them see the screen, move the mouse, click, scroll and type, so anything that needs a person at the computer can be handed off
            </p>
            <pre><code><span className="c"># 1. install, then answer the setup</span>{"\n"}curl -fsSL https://openhud.ai/install.sh | sh{"\n"}<span className="c"># 2. ask your agent</span>{"\n"}"Use openhud to book the 7pm table on OpenTable"{"\n"}<span className="c"># stop it any time</span>{"\n"}openhud stop</code></pre>
            <p className="note">One Rust binary for Windows, macOS and Linux. Setup finds Claude Code, Codex, Cursor, VS Code, Windsurf, Claude Desktop and Gemini CLI and connects each one</p>
          </div>
          <LoopDiagram />
          <ol className="steps">
            <li><span className="step-n">01</span><b>Look</b><p>A screenshot of the screen, with the cursor marked by a red ring</p></li>
            <li><span className="step-n">02</span><b>Act</b><p>A click, keystroke or scroll, at exact control positions from the accessibility tree when the app exposes them</p></li>
            <li><span className="step-n">03</span><b>Check</b><p>Another look. It moves on only when the screen shows the step worked</p></li>
          </ol>
        </section>

        <section className="skills" id="skills">
          <div className="section-head">
            <h2>Three skills, one sentence each</h2>
            <p>Setup adds them to Claude Code and Codex. Type the slash command, say what you want, and watch it happen on your own screen</p>
          </div>
          <div className="skill-grid">
            {SKILLS.map((k) => (
              <article key={k.name} className="skill">
                <SkillVideo src={k.video} poster={k.poster} alt={k.alt} href={k.href} />
                <div className="skill-body">
                  <p className="skill-tag">{k.tag}</p>
                  <h3>{k.title}</h3>
                  <p>{k.body}</p>
                  <code className="skill-cmd">{k.cmd}</code>
                </div>
              </article>
            ))}
          </div>
          <p className="note">Recorded on a real desktop, sped up to fit. <a href="/docs#skills">How the skills work</a></p>
        </section>

        <section className="app" id="app">
          <div className="app-visual" aria-hidden="true">
            <LiveTimer />
            <div className="promptbar">
              <img src="/logo.svg" alt="" width={20} height={20} />
              <span>start a 25 minute timer</span>
              <Keys keys={["Enter"]} />
            </div>
          </div>
          <div>
            <h2>OpenHUD, the app</h2>
            <p className="intro">A flip clock that lives at the top of your screen and answers when you talk to it</p>
            <ul className="rows">
              {APP.map(({ icon: Icon, title, body, soon }) => (
                <li key={title}>
                  <Icon size={18} strokeWidth={1.5} aria-hidden="true" />
                  <div><b>{title}{soon && <em className="soon">Coming</em>}</b><p>{body}</p></div>
                </li>
              ))}
            </ul>
          </div>
        </section>

        <section className="models">
          <div className="models-head">
            <h2>Bring the model you already pay for</h2>
            <p className="intro">OpenHUD works with the AI apps you already have. Claude Code and Codex today, local models and API keys next</p>
          </div>
          <ul className="providers">
            {MODELS.map(([p, n, tag]) => (
              <li key={p} className={tag === "Default" ? "provider provider-default" : "provider"}>
                <b>{p}</b>
                <span>{n}</span>
                {tag && <em>{tag}</em>}
              </li>
            ))}
          </ul>
        </section>

        <section className="safety" id="safety">
          <KillSwitch />
          <div>
            <h2>You stay in charge</h2>
            <ul>
              {SAFETY.map((s) => (
                <li key={s.title}><b>{s.title}</b><p>{s.body}</p></li>
              ))}
            </ul>
            <pre className="stop-cmd"><code><span className="c"># the real kill switch</span>{"\n"}openhud stop{"\n"}<span className="c"># and what it did</span>{"\n"}openhud log</code></pre>
          </div>
        </section>

        <section className="download" id="download">
          <div className="section-head">
            <h2>Download OpenHUD</h2>
            <p>The app: the island, the prompt bar, and the hands every AI agent on your computer can use. Free, for macOS, Windows and Linux</p>
          </div>
          <DownloadSection release={release} repo={REPO} />
        </section>

        <section className="faq" id="faq">
          <div className="section-head">
            <h2>Questions</h2>
          </div>
          <dl className="faq-list">
            {FAQ.map(({ q, a }) => (
              <div key={q} className="faq-item">
                <dt><h3>{q}</h3></dt>
                <dd>{a.split("`").map((part, i) => (i % 2 ? <code key={i}>{part}</code> : part))}</dd>
              </div>
            ))}
          </dl>
        </section>

        <section className="build">
          <div className="build-inner">
            <h2>Build it with us</h2>
            <p>Fair source (FSL-1.1-ALv2): use it for anything except selling a competing product, and every release turns Apache-2.0 after two years. Written in Rust with a Tauri interface. Every piece of the rewrite is checked against the original app before it ships, and the open pieces are listed as issues</p>
            <pre><code>git clone {REPO}{"\n"}cd openhud && cargo build --release{"\n"}./target/release/openhud doctor</code></pre>
            <div className="actions">
              <a className="btn btn-primary" href={`${REPO}/issues`}>Pick an issue</a>
              <a className="btn btn-quiet" href={`${REPO}/blob/main/CONTRIBUTING.md`}>Contributing guide</a>
              <a className="btn btn-quiet" href={DISCORD}><DiscordIcon size={16} />Join the Discord</a>
            </div>
            <p className="build-note">On Discord: what's coming next, early builds, and help setting it up</p>
          </div>
        </section>
      </main>

      <Footer />
      <script
        type="application/ld+json"
        // eslint-disable-next-line react/no-danger
        dangerouslySetInnerHTML={{ __html: JSON.stringify(jsonLd(release)).replace(/</g, "\\u003c") }}
      />
    </>
  );
}
