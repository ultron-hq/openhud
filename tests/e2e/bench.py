#!/usr/bin/env python3
"""OpenHUD's precision benchmark: how exactly Hands clicks and types, per OS.

    python3 tests/e2e/bench.py [path/to/openhud] [out-dir] [targets]

A test window shows targets one at a time (8 to 40 px, random places). Hands clicks
each one through the MCP server, exactly as an agent would, using the coordinates of
its own screenshots. The window records where each click really landed. Then Hands
types strings in several scripts into a field, and the window records what arrived.

No AI involved: this measures the hands, not a model. Writes bench.json and bench.md
(a table) to out-dir. Standard library only (tkinter); Linux X11, macOS, Windows.
"""
import json
import os
import re
import statistics
import subprocess
import sys
import tempfile
import time

BIN = sys.argv[1] if len(sys.argv) > 1 else "openhud"
OUT = sys.argv[2] if len(sys.argv) > 2 else "bench-out"
N = int(sys.argv[3]) if len(sys.argv) > 3 else 200
SIZES = [8, 12, 16, 24, 40]
TEXTS = {
    "ascii": "The quick brown fox jumps over 13 lazy dogs.",
    "accents": "Café déjà vu, naïve façade, Ñandú, Größe",
    "arabic": "مرحبا بالعالم",
    "cjk": "你好，世界 こんにちは",
    "emoji": "ship it 🚀✨",
}
W, H = 900, 560
os.makedirs(OUT, exist_ok=True)

# The test window, run as a child process: python -c WINDOW --window <dir> n sizes w h
WINDOW = r'''
import json, os, random, sys, tkinter as tk
d, n, sizes = sys.argv[2], int(sys.argv[3]), json.loads(sys.argv[4])
W, H = int(sys.argv[5]), int(sys.argv[6])
rnd = random.Random(42)
targets = []
for i in range(n):
    s = sizes[i % len(sizes)]
    targets.append((rnd.randint(30, W - 30 - s), rnd.randint(30, H - 30 - s), s))
root = tk.Tk(); root.title("openhud-bench"); root.geometry(f"{W}x{H + 60}+40+60")
root.attributes("-topmost", True)
c = tk.Canvas(root, width=W, height=H, bg="#111", highlightthickness=0); c.pack()
entry = tk.Entry(root, font=("TkDefaultFont", 16)); entry.pack(fill="x", padx=10, pady=10)
state = {"i": 0}
log = open(os.path.join(d, "clicks.jsonl"), "a", encoding="utf-8")
typed = open(os.path.join(d, "typed.jsonl"), "a", encoding="utf-8")
def show():
    c.delete("all")
    if state["i"] < len(targets):
        x, y, s = targets[state["i"]]
        c.create_rectangle(x, y, x + s, y + s, fill="#ff7a2f", outline="")
def click(e):
    if state["i"] >= len(targets): return
    x, y, s = targets[state["i"]]
    log.write(json.dumps({"i": state["i"], "size": s, "hit": x <= e.x < x + s and y <= e.y < y + s,
                          "dx": e.x - (x + s / 2), "dy": e.y - (y + s / 2)}) + "\n"); log.flush()
    state["i"] += 1; show()
def enter(e):
    typed.write(json.dumps({"text": entry.get()}, ensure_ascii=False) + "\n"); typed.flush(); entry.delete(0, "end")
c.bind("<Button-1>", click); entry.bind("<Return>", enter)
def ready():
    root.update_idletasks()
    with open(os.path.join(d, "geom.json"), "w") as f:
        json.dump({"canvas": [c.winfo_rootx(), c.winfo_rooty()],
                   "entry": [entry.winfo_rootx() + 40, entry.winfo_rooty() + entry.winfo_height() // 2],
                   "targets": targets}, f)
show(); root.after(800, ready); root.mainloop()
'''


class Server:
    def __init__(self):
        self.p = subprocess.Popen([BIN, "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True,
                                  bufsize=1, encoding="utf-8")
        self.n = 0

    def rpc(self, method, params=None, notify=False):
        msg = {"jsonrpc": "2.0", "method": method}
        if params is not None:
            msg["params"] = params
        if not notify:
            self.n += 1
            msg["id"] = self.n
        self.p.stdin.write(json.dumps(msg) + "\n")
        self.p.stdin.flush()
        if notify:
            return None
        while True:
            r = json.loads(self.p.stdout.readline())
            if r.get("id") == self.n:
                return r

    def call(self, tool, **args):
        r = self.rpc("tools/call", {"name": tool, "arguments": args})["result"]
        return r.get("isError", False), " ".join(c.get("text", "") for c in r["content"] if c["type"] == "text")


def main():
    d = tempfile.mkdtemp()
    win = subprocess.Popen([sys.executable, "-c", WINDOW, "--window", d, str(N), json.dumps(SIZES), str(W), str(H)])
    s = Server()
    s.rpc("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "bench", "version": "1"}})
    s.rpc("notifications/initialized", notify=True)
    subprocess.run([BIN, "resume"], capture_output=True)
    geom = os.path.join(d, "geom.json")
    for _ in range(60):
        if os.path.exists(geom):
            break
        time.sleep(0.5)
    g = json.load(open(geom))
    # Screenshot pixels to screen pixels: the same mapping an agent works with.
    _, text = s.call("screenshot")
    scale = float(re.search(r"scale ([\d.]+)", text).group(1)) if "scale" in text else 1.0
    cx, cy = g["canvas"]

    times = []
    for i, (x, y, size) in enumerate(g["targets"]):
        sx, sy = (cx + x + size / 2) / scale, (cy + y + size / 2) / scale
        t0 = time.perf_counter()
        err, msg = s.call("click", x=round(sx, 1), y=round(sy, 1), look=False)
        times.append((time.perf_counter() - t0) * 1000)
        if err:
            print(f"click {i} failed: {msg[:120]}", flush=True)
        # Hands allows 120 actions a minute; stay under it
        time.sleep(max(0.0, 0.52 - (time.perf_counter() - t0)))
    time.sleep(0.5)

    ex, ey = g["entry"]
    s.call("click", x=round(ex / scale, 1), y=round(ey / scale, 1), look=False)
    typing = {}
    for name, value in TEXTS.items():
        t0 = time.perf_counter()
        err, msg = s.call("type_text", text=value, look=False)
        ms = (time.perf_counter() - t0) * 1000
        s.call("key", keys="enter", look=False)
        time.sleep(0.4)
        typing[name] = {"sent": value, "error": msg[:120] if err else None, "ms": round(ms)}
    s.p.stdin.close()
    time.sleep(0.5)
    win.terminate()

    cpath, tpath = os.path.join(d, "clicks.jsonl"), os.path.join(d, "typed.jsonl")
    clicks = [json.loads(l) for l in open(cpath, encoding="utf-8")] if os.path.exists(cpath) else []
    got = [json.loads(l)["text"] for l in open(tpath, encoding="utf-8")] if os.path.exists(tpath) else []
    for k, (name, t) in enumerate(typing.items()):
        t["received"] = got[k] if k < len(got) else None
        t["exact"] = t["received"] == t["sent"]

    by_size = {}
    for size in SIZES:
        cs = [c for c in clicks if c["size"] == size]
        sent = sum(1 for (_, _, sz) in g["targets"] if sz == size)
        by_size[size] = {"sent": sent, "hits": sum(c["hit"] for c in cs),
                         "mean_offset_px": round(statistics.mean([(c["dx"] ** 2 + c["dy"] ** 2) ** 0.5 for c in cs]), 2) if cs else None}
    hits = sum(v["hits"] for v in by_size.values())
    result = {
        "platform": sys.platform, "scale": scale, "targets": N, "hits": hits, "accuracy": round(hits / N, 4),
        "by_size": by_size,
        "click_ms": {"median": round(statistics.median(times)), "p95": round(sorted(times)[int(len(times) * 0.95) - 1])},
        "typing": typing,
    }
    json.dump(result, open(os.path.join(OUT, "bench.json"), "w", encoding="utf-8"), indent=2, ensure_ascii=False)
    md = [f"### {sys.platform} (screen scale {scale})", "",
          f"**Click accuracy: {hits}/{N} ({result['accuracy'] * 100:.1f}%)**, median {result['click_ms']['median']} ms per click, p95 {result['click_ms']['p95']} ms",
          "", "| Target size | Hits | Mean offset |", "| --- | --- | --- |"]
    for size, v in by_size.items():
        md.append(f"| {size}px | {v['hits']}/{v['sent']} | {v['mean_offset_px']} px |")
    md += ["", "| Text | Exact | Time |", "| --- | --- | --- |"]
    for name, t in typing.items():
        md.append(f"| {name} | {'yes' if t['exact'] else 'no, got ' + repr(t['received'])} | {t['ms']} ms |")
    open(os.path.join(OUT, "bench.md"), "w", encoding="utf-8").write("\n".join(md) + "\n")
    print("\n".join(md), flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
