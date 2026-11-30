import type { Metadata } from "next";
import { Header } from "@/components/Header";
import { Footer } from "@/components/Footer";
import { REPO, getStars, getRelease } from "@/lib/site";
import { DownloadButton } from "@/components/Download";

export const metadata: Metadata = {
  title: "The OpenHUD desktop app: ask from anywhere on your screen",
  description:
    "The OpenHUD app puts the computer-use engine one shortcut away: a prompt bar at your pointer, a companion that shows what your AI is doing, push-to-talk voice transcribed on your computer, and a one-click stop.",
  alternates: { canonical: "/app" },
};

export const revalidate = 3600;

const AVAILABLE = [
  { title: "A prompt bar at your pointer", body: <>Press <kbd className="s-kbd">⌥ Space</kbd> on a Mac or <kbd className="s-kbd">Ctrl Space</kbd> elsewhere. The bar opens where your mouse is, and you type what you need.</> },
  { title: "Hold to talk", body: "Hold the same shortcut and speak, then let go. Whisper turns it into text on your computer, in English, French, Arabic and more; the audio never leaves it." },
  { title: "A companion by the pointer", body: "A small reticle rides beside your mouse. While your AI works it shows what it's doing (\"Looking at the screen\", \"Pointing: Indicators\"), and when the AI points at a button it flies there." },
  { title: "Live progress and answers", body: "Each step appears as it happens, and the answer pops up beside the pointer. Turn on \"Read answers aloud\" to hear it in your computer's voice." },
  { title: "A panel in the menu bar", body: "Choose which AI answers, switch the companion and voice, check macOS permissions, and stop every AI action with one button." },
  { title: "Timers", body: "\"Start a 25 minute timer\" is answered on the spot. A running timer shows in the menu bar on a Mac, or in a small clock on Windows and Linux." },
];

const PLANNED = [
  { title: "Memory", body: "Facts and phrasings you teach it, kept between sessions." },
  { title: "Local models and API keys", body: "Ollama, LM Studio, or an API key in your system keychain, besides Claude Code and Codex." },
  { title: "Abilities it writes", body: "Small tools it builds for itself, sandboxed in WebAssembly with only the permissions you grant." },
];

export default async function AppPage() {
  const [stars, release] = await Promise.all([getStars(), getRelease()]);
  return (
    <>
      <Header repo={REPO} stars={stars} />
      <main id="main">
        <section className="s-hero">
          <div className="s-wrap">
            <span className="s-eyebrow">THE DESKTOP APP</span>
            <h1 style={{ fontSize: "clamp(40px, 6vw, 72px)" }}>Ask from anywhere on your screen.</h1>
            <p className="s-lead">The OpenHUD app puts the computer-use engine one shortcut away, for people who&apos;d rather not open a terminal. It answers with Claude Code or Codex, the AI you already use.</p>
            <DownloadButton release={release} repo={REPO} />
          </div>
        </section>

        <section className="s-section">
          <div className="s-wrap">
            <div className="s-head"><span className="s-eyebrow">AVAILABLE NOW</span><h2 className="s-h2">What the app does today</h2></div>
            <div className="s-grid-2">
              {AVAILABLE.map((f) => (
                <article className="s-card" key={f.title}>
                  <div className="s-mode"><span className="s-tag live">AVAILABLE</span></div>
                  <h3>{f.title}</h3>
                  <p>{f.body}</p>
                </article>
              ))}
            </div>
          </div>
        </section>

        <section className="s-section">
          <div className="s-wrap">
            <div className="s-head">
              <span className="s-eyebrow">PLANNED</span>
              <h2 className="s-h2">Coming later</h2>
              <p className="s-lead">Not in the app yet. Progress is tracked in the <a href={`${REPO}/blob/main/ROADMAP.md`}>roadmap</a> and each release in the <a href={`${REPO}/blob/main/CHANGELOG.md`}>changelog</a>.</p>
            </div>
            <div className="s-grid-3">
              {PLANNED.map((f) => (
                <article className="s-card" key={f.title}>
                  <div className="s-mode"><span className="s-tag planned">PLANNED</span></div>
                  <h3>{f.title}</h3>
                  <p>{f.body}</p>
                </article>
              ))}
            </div>
          </div>
        </section>
      </main>
      <Footer />
    </>
  );
}
