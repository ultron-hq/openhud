// The precision benchmark (tests/e2e/bench.py), run on real CI desktops. Hands clicks
// 150 targets of 8 to 40 px through its own MCP server, the way an agent does, and types
// five scripts. Update these numbers from the e2e run's bench.md when they change.
export const BENCH = {
  date: "2026-11-28",
  run: "https://github.com/ultron-hq/openhud/actions/runs/46171266644",
  rows: [
    { os: "Windows 11", scale: "1.0x", hits: 150, median: 47, typing: "4/5" },
    { os: "macOS, Apple silicon", scale: "1.0x", hits: 150, median: 143, typing: "5/5" },
    { os: "macOS, Intel", scale: "1.5x", hits: 150, median: 163, typing: "5/5" },
    { os: "Linux (X11)", scale: "1.25x", hits: 150, median: 26, typing: "4/5" },
  ],
  targets: 150,
};
