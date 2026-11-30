"use client";

import { useEffect, useRef, useState } from "react";

/**
 * The product demonstration: real, unedited screen recordings of OpenHUD driven by Codex,
 * with the agent's steps beside them. The step times were read off the recordings, and the
 * current step lights up as the video plays. The Integrate tab shows the real setup.
 */
type Step = { t: number; text: string; tool?: string };
type Tab = { id: "execute" | "guide" | "integrate"; label: string };

const TABS: Tab[] = [
  { id: "execute", label: "Execute" },
  { id: "guide", label: "Guide" },
  { id: "integrate", label: "Integrate" },
];

const RUNS = {
  execute: {
    title: "Codex · /openhud-post · x.com",
    video: "/media/post.mp4",
    poster: "/media/post.jpg",
    prompt: "/openhud-post announce the launch on X",
    caption: "Real recording: Codex writes and publishes a post from the person's own logged-in browser, then checks it went up.",
    steps: [
      { t: 0, text: "Reads the request and loads the posting skill" },
      { t: 30, tool: "screenshot", text: "Looks at the screen: X is open" },
      { t: 40, tool: "open_url", text: "Opens the composer" },
      { t: 55, tool: "type_text", text: "Types the post, slowly enough for X's editor" },
      { t: 68, tool: "screenshot", text: "Reads the post back and waits for the link card" },
      { t: 80, tool: "key", text: "Posts it" },
      { t: 90, tool: "open_url", text: "Opens the profile to check" },
      { t: 100, tool: "screenshot", text: "Verifies the post is live" },
    ] as Step[],
  },
  guide: {
    title: "Codex · /openhud-teach · tradingview.com",
    video: "/media/teach.mp4",
    poster: "/media/teach.jpg",
    prompt: "/openhud-teach how do I add RSI on TradingView?",
    caption: "Real recording: Codex never clicks. It highlights each control on screen and waits until the person has done the step.",
    steps: [
      { t: 0, text: "Reads the question and loads the teaching skill" },
      { t: 22, tool: "screenshot", text: "Finds the chart on screen" },
      { t: 28, tool: "highlight", text: "Highlights \"Indicators\" for the person to click" },
      { t: 45, tool: "highlight", text: "Highlights the search field" },
      { t: 60, tool: "wait", text: "Waits while the person types RSI" },
      { t: 78, tool: "highlight", text: "Highlights \"Relative Strength Index\"" },
      { t: 95, tool: "highlight", text: "Points at the close button" },
      { t: 108, tool: "screenshot", text: "Checks RSI is on the chart" },
    ] as Step[],
  },
};

const mmss = (t: number) => `${Math.floor(t / 60)}:${String(Math.floor(t % 60)).padStart(2, "0")}`;

export function ProductDemo() {
  const [tab, setTab] = useState<Tab["id"]>("guide");
  return (
    <div>
      <div className="s-tabs" role="tablist" aria-label="Product modes">
        {TABS.map((t) => (
          <button key={t.id} role="tab" id={`tab-${t.id}`} aria-selected={tab === t.id} aria-controls={`panel-${t.id}`} onClick={() => setTab(t.id)}>
            {t.label}
          </button>
        ))}
      </div>
      <div role="tabpanel" id={`panel-${tab}`} aria-labelledby={`tab-${tab}`}>
        {tab === "integrate" ? <Integrate /> : <Recording key={tab} run={RUNS[tab]} />}
      </div>
    </div>
  );
}

function Recording({ run }: { run: (typeof RUNS)["guide"] }) {
  const video = useRef<HTMLVideoElement>(null);
  const [now, setNow] = useState(0);
  const [reduce, setReduce] = useState(false);
  useEffect(() => {
    const r = window.matchMedia("(prefers-reduced-motion: reduce)");
    setReduce(r.matches);
    const v = video.current;
    if (!v) return;
    // play only while on screen, and never on its own when reduced motion is asked for
    const io = new IntersectionObserver(([e]) => {
      if (r.matches) return;
      if (e.isIntersecting) v.play().catch(() => {});
      else v.pause();
    }, { threshold: 0.4 });
    io.observe(v);
    return () => io.disconnect();
  }, []);
  const at = run.steps.reduce((i, s, k) => (now >= s.t ? k : i), 0);
  const seek = (t: number) => { if (video.current) { video.current.currentTime = t; video.current.play().catch(() => {}); } };
  return (
    <div className="s-demo">
      <figure className="s-window" style={{ margin: 0 }}>
        <div className="s-window-bar"><span className="s-dots" aria-hidden><i /><i /><i /></span><span className="s-window-title">{run.title}</span><span className="s-tag live">REAL RECORDING</span></div>
        <video ref={video} src={run.video} poster={run.poster} muted loop playsInline preload="metadata" controls={reduce}
          onTimeUpdate={(e) => setNow(e.currentTarget.currentTime)} aria-label={run.caption} />
        <figcaption className="s-caption"><code>{run.prompt}</code><span>{run.caption}</span></figcaption>
      </figure>
      <div className="s-log" aria-label="What the agent did">
        <div className="s-log-head"><span>AGENT STEPS</span><span>{mmss(now)}</span></div>
        <ol>
          {run.steps.map((s, i) => (
            <li key={s.t} className={i === at ? "on" : i < at ? "done" : ""}>
              <time>
                <button type="button" onClick={() => seek(s.t)} style={{ all: "unset", cursor: "pointer" }} aria-label={`Jump to ${mmss(s.t)}`}>{mmss(s.t)}</button>
              </time>
              <span>{s.tool && <b>{s.tool} </b>}{s.text}</span>
            </li>
          ))}
        </ol>
      </div>
    </div>
  );
}

function Integrate() {
  return (
    <div className="s-demo">
      <div className="s-window">
        <div className="s-window-bar"><span className="s-dots" aria-hidden><i /><i /><i /></span><span className="s-window-title">Terminal</span></div>
        <pre className="s-pre" style={{ border: 0, borderRadius: 0, minHeight: 320 }}>
          <i>$</i> <b>curl -fsSL https://openhud.ai/install.sh | sh</b>{"\n"}
          {"  "}installs the openhud binary, then runs setup{"\n\n"}
          <i>$</i> <b>openhud setup</b>{"\n"}
          {"  "}finds Claude Code, Codex, Cursor, VS Code, Windsurf,{"\n"}
          {"  "}Claude Desktop and Gemini CLI, and asks before adding{"\n"}
          {"  "}OpenHUD to each one&apos;s MCP settings{"\n\n"}
          <i>$</i> <b>claude</b>{"\n"}
          {"  "}&gt; open Settings and turn on Night Shift{"\n"}
          {"  "}openhud.screenshot → openhud.click → openhud.screenshot ✓
        </pre>
      </div>
      <div className="s-log">
        <div className="s-log-head"><span>ANY MCP CLIENT</span><span>stdio</span></div>
        <pre className="s-pre" style={{ border: 0, borderRadius: 0 }}>{`{
  "mcpServers": {
    "openhud": {
      "command": "openhud"
    }
  }
}`}</pre>
        <p className="s-note" style={{ padding: "0 14px 14px", margin: 0 }}>
          18 tools: screenshot, click, type_text, key, scroll, drag, highlight, open_app, open_url, wait and more. <a href="/docs#tools">Full list</a>
        </p>
      </div>
    </div>
  );
}
