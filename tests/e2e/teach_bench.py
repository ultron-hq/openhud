#!/usr/bin/env python3
"""Teach benchmark: can a model find the right button on a screenshot, and what does it cost?

    python3 tests/e2e/teach_bench.py [--models haiku,sonnet] [--n 50] [--out teach-out] [--dry-run]

Draws synthetic app screens (menu bar, toolbar, sidebar, buttons, a dialog), each with one
known target, and asks the model where to click, exactly as hosted Teach would: one
screenshot plus a goal in, one point and a caption out. A step is a hit when the point
lands inside the target.

For every step it records the tokens the API reports (input, output, cache read and cache
write) and the latency, then prices them. The report shows tokens and dollars per step and
per 15-step lesson, next to the hit rate, so model choice and pricing come from the same run.

--dry-run calls no API: it draws the screens and estimates tokens offline (an image is about
width x height / 750 tokens), so you can see the cost before spending anything.

Needs Pillow; a live run also needs `pip install anthropic` and ANTHROPIC_API_KEY.
Writes teach-bench.json, teach-bench.md and a few sample screens to --out.
"""
import argparse
import base64
import io
import json
import os
import random
import re
import statistics
import time

from PIL import Image, ImageDraw, ImageFont

# $ per million tokens (Claude API list prices). Cache writes cost 1.25x input, reads 0.1x.
MODELS = {
    "haiku": {"id": "claude-haiku-5-5", "in": 0.10, "out": 0.50},
    "sonnet": {"id": "claude-sonnet-5-5", "in": 2.00, "out": 10.00},
    "opus": {"id": "claude-opus-5-5", "in": 4.00, "out": 20.00},
}
LESSON_STEPS = 15
W, H = 1280, 800

SYSTEM = (
    "You are OpenHUD's Teach mode. You see the person's screen and point at the one control "
    "they should click next. The image is {w}x{h} pixels, origin at the top left. "
    'Reply with JSON only, no other text: {{"x": <int>, "y": <int>, "caption": "<under 50 chars>"}} '
    "where x,y is the centre of the control to click."
)

WORDS = ["File", "Edit", "View", "Insert", "Format", "Tools", "Window", "Help", "Export", "Share",
         "Indicators", "Layers", "Filters", "Settings", "Profile", "Billing", "Undo", "Redo", "Save",
         "Open", "Print", "Crop", "Rotate", "Brush", "Text", "Shapes", "Comments", "History",
         "Alerts", "Replay", "Compare", "Templates", "Publish", "Preview", "Invite", "Archive",
         "Duplicate", "Rename", "Delete", "Download", "Upload", "Sync", "Theme", "Fonts", "Grid"]


def font(size):
    for p in ("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", "/System/Library/Fonts/Helvetica.ttc",
              "C:/Windows/Fonts/segoeui.ttf"):
        if os.path.exists(p):
            return ImageFont.truetype(p, size)
    return ImageFont.load_default()


def screen(rng):
    """One synthetic app screen. Returns (image, controls); each control is (label, box)."""
    dark = rng.random() < 0.5
    bg, panel, ink, line = (("#16181d", "#1f2229", "#e6e6e6", "#30343c") if dark
                            else ("#f5f5f7", "#ffffff", "#1d1d1f", "#d2d2d7"))
    im = Image.new("RGB", (W, H), bg)
    d = ImageDraw.Draw(im)
    words = rng.sample(WORDS, len(WORDS))
    controls = []

    def button(x, y, label, size, pad=8, framed=True):
        f = font(size)
        tw = d.textlength(label, font=f)
        box = (x, y, int(x + tw + 2 * pad), y + size + 2 * pad)
        if framed:
            d.rounded_rectangle(box, 5, fill=panel, outline=line)
        d.text((x + pad, y + pad - 1), label, fill=ink, font=f)
        controls.append((label, box))
        return box[2]

    # menu bar: small, unframed words (the hard case)
    x = 12
    for w in words[:7]:
        x = button(x, 4, w, 12, pad=5, framed=False) + 6
    d.line((0, 30, W, 30), fill=line)
    # toolbar
    x = 12
    for w in words[7:16]:
        x = button(x, 40, w, 13) + 8
    d.line((0, 80, W, 80), fill=line)
    # sidebar list
    d.rectangle((0, 81, 210, H), fill=panel)
    for i, w in enumerate(words[16:26]):
        button(12, 96 + i * 34, w, 14, pad=6, framed=False)
    # content: a few big buttons scattered
    for w in words[26:31]:
        button(rng.randint(260, W - 220), rng.randint(120, H - 160), w, rng.choice([14, 16, 18]))
    # sometimes a dialog on top, with its own buttons
    if rng.random() < 0.4:
        dx, dy = rng.randint(360, 700), rng.randint(200, 420)
        d.rounded_rectangle((dx, dy, dx + 420, dy + 200), 10, fill=panel, outline=line, width=2)
        d.text((dx + 20, dy + 20), "Unsaved changes", fill=ink, font=font(18))
        bx = dx + 20
        for w in words[31:34]:
            bx = button(bx, dy + 140, w, 14) + 10
    return im, controls


def pick(rng, controls):
    labels = [c[0] for c in controls]
    unique = [c for c in controls if labels.count(c[0]) == 1]
    return rng.choice(unique)


def png_b64(im):
    buf = io.BytesIO()
    im.save(buf, "PNG", optimize=True)
    return base64.standard_b64encode(buf.getvalue()).decode()


def parse(text):
    m = re.search(r"\{.*\}", text or "", re.S)
    if not m:
        return None
    try:
        j = json.loads(m.group(0))
        return int(j["x"]), int(j["y"]), str(j.get("caption", ""))
    except (ValueError, KeyError, TypeError):
        return None


def cost(m, u):
    p = MODELS[m]
    return (u["input"] * p["in"] + u["cache_write"] * p["in"] * 1.25 + u["cache_read"] * p["in"] * 0.1
            + u["output"] * p["out"]) / 1e6


def run_step(client, model, im, goal):
    t = time.time()
    r = client.messages.create(
        model=MODELS[model]["id"],
        max_tokens=2048,
        output_config={"effort": "low"},
        system=SYSTEM.format(w=W, h=H),
        messages=[{"role": "user", "content": [
            {"type": "image", "source": {"type": "base64", "media_type": "image/png", "data": png_b64(im)}},
            {"type": "text", "text": goal},
        ]}],
    )
    ms = int((time.time() - t) * 1000)
    text = "".join(b.text for b in r.content if b.type == "text")
    u = r.usage
    usage = {"input": u.input_tokens, "output": u.output_tokens,
             "cache_read": u.cache_read_input_tokens or 0, "cache_write": u.cache_creation_input_tokens or 0}
    return parse(text) if r.stop_reason != "refusal" else None, usage, ms, text


def estimate(goal):
    """Offline guess when --dry-run: image ~ w*h/750 tokens, text ~ chars/4, reply ~60 tokens."""
    return {"input": W * H // 750 + (len(SYSTEM) + len(goal)) // 4 + 10, "output": 60, "cache_read": 0, "cache_write": 0}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--models", default="haiku,sonnet")
    ap.add_argument("--n", type=int, default=50)
    ap.add_argument("--out", default="teach-out")
    ap.add_argument("--seed", type=int, default=7)
    ap.add_argument("--dry-run", action="store_true")
    a = ap.parse_args()
    models = [m.strip() for m in a.models.split(",")]
    os.makedirs(a.out, exist_ok=True)

    rng = random.Random(a.seed)
    cases = []
    for i in range(a.n):
        im, controls = screen(rng)
        label, box = pick(rng, controls)
        goal = rng.choice(["Where do I click to open {}?", "Show me the {} button.", "How do I get to {}?"]).format(label)
        cases.append((im, label, box, goal))
        if i < 3:
            im.save(os.path.join(a.out, f"screen-{i}.png"))

    client = None
    if not a.dry_run:
        import anthropic
        client = anthropic.Anthropic()

    results = {}
    for m in models:
        rows = []
        for i, (im, label, box, goal) in enumerate(cases):
            if a.dry_run:
                pt, usage, ms, raw = None, estimate(goal), 0, ""
            else:
                try:
                    pt, usage, ms, raw = run_step(client, m, im, goal)
                except Exception as e:  # keep going; one failed call shouldn't sink the run
                    print(f"  {m} #{i}: {type(e).__name__}: {e}")
                    continue
            hit = bool(pt and box[0] <= pt[0] <= box[2] and box[1] <= pt[1] <= box[3])
            rows.append({"i": i, "label": label, "box": box, "h": box[3] - box[1], "point": pt[:2] if pt else None,
                         "caption": pt[2] if pt else None, "hit": hit, "ms": ms, "tokens": usage,
                         "usd": cost(m, usage)})
            if not a.dry_run:
                print(f"  {m} #{i:>3} {'hit ' if hit else 'MISS'} {label:<11} in={usage['input']} out={usage['output']} {ms}ms")
        results[m] = rows

    summary = {}
    for m, rows in results.items():
        if not rows:
            continue
        n = len(rows)
        tin = statistics.mean(r["tokens"]["input"] + r["tokens"]["cache_read"] + r["tokens"]["cache_write"] for r in rows)
        tout = statistics.mean(r["tokens"]["output"] for r in rows)
        usd = statistics.mean(r["usd"] for r in rows)
        small = [r for r in rows if r["h"] <= 26]
        summary[m] = {
            "model": MODELS[m]["id"], "steps": n,
            "hit_rate": None if a.dry_run else sum(r["hit"] for r in rows) / n,
            "hit_rate_small": None if a.dry_run or not small else sum(r["hit"] for r in small) / len(small),
            "tokens_in_per_step": round(tin), "tokens_out_per_step": round(tout),
            "tokens_per_lesson": round((tin + tout) * LESSON_STEPS),
            "usd_per_step": usd, "usd_per_lesson": usd * LESSON_STEPS,
            "total_tokens": sum(sum(r["tokens"].values()) for r in rows), "total_usd": sum(r["usd"] for r in rows),
            "latency_p50_ms": None if a.dry_run else int(statistics.median(r["ms"] for r in rows)),
        }

    with open(os.path.join(a.out, "teach-bench.json"), "w") as f:
        json.dump({"dry_run": a.dry_run, "screen": [W, H], "lesson_steps": LESSON_STEPS,
                   "summary": summary, "steps": results}, f, indent=1)

    pct = lambda v: "n/a" if v is None else f"{v:.0%}"
    md = [f"# Teach benchmark{' (dry run: tokens estimated, no API calls)' if a.dry_run else ''}", "",
          f"{a.n} synthetic {W}x{H} screens, one known target each. A lesson = {LESSON_STEPS} steps.", "",
          "| Model | Hit rate | Small targets | Tokens in / step | Tokens out / step | Tokens / lesson | $ / step | $ / lesson | p50 latency |",
          "|---|---|---|---|---|---|---|---|---|"]
    for m, s in summary.items():
        md.append(f"| {s['model']} | {pct(s['hit_rate'])} | {pct(s['hit_rate_small'])} | {s['tokens_in_per_step']:,} | "
                  f"{s['tokens_out_per_step']:,} | {s['tokens_per_lesson']:,} | ${s['usd_per_step']:.5f} | "
                  f"${s['usd_per_lesson']:.4f} | {'n/a' if s['latency_p50_ms'] is None else str(s['latency_p50_ms']) + ' ms'} |")
    md += ["", "Run cost: " + ", ".join(f"{s['model']} {s['total_tokens']:,} tokens = ${s['total_usd']:.4f}" for s in summary.values())]
    open(os.path.join(a.out, "teach-bench.md"), "w").write("\n".join(md) + "\n")
    print("\n".join(md))


if __name__ == "__main__":
    main()
