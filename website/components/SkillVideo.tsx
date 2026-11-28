"use client";

import { useRef, useState } from "react";
import { Play } from "lucide-react";

/**
 * A skill's recording: the poster until you hover (then it plays, muted), a play button
 * instead of the browser's own controls, and the controls once you click it.
 * With no video, the poster links to `href` (e.g. the live demo above).
 */
export function SkillVideo({ src, poster, alt, href }: { src?: string; poster: string; alt: string; href?: string }) {
  const v = useRef<HTMLVideoElement>(null);
  const [controls, setControls] = useState(false);
  const [playing, setPlaying] = useState(false);

  if (!src) {
    return (
      <a className="skill-media" href={href} aria-label={alt}>
        <img src={poster} alt="" loading="lazy" />
        <span className="skill-play"><Play size={16} strokeWidth={2} fill="currentColor" />Watch it live above</span>
      </a>
    );
  }
  const reduced = () => typeof window !== "undefined" && matchMedia("(prefers-reduced-motion: reduce)").matches;
  return (
    <div
      className={`skill-media${playing ? " is-playing" : ""}`}
      onMouseEnter={() => { if (!controls && !reduced()) v.current?.play().catch(() => {}); }}
      onMouseLeave={() => { if (!controls) v.current?.pause(); }}
    >
      <video
        ref={v} src={src} poster={poster} muted playsInline loop preload="none" aria-label={alt}
        controls={controls} onPlay={() => setPlaying(true)} onPause={() => setPlaying(false)}
      />
      {!controls && (
        <button type="button" className="skill-play" onClick={() => { setControls(true); v.current?.play().catch(() => {}); }}>
          <Play size={16} strokeWidth={2} fill="currentColor" />Watch
        </button>
      )}
    </div>
  );
}
