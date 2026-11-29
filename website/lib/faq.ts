// The homepage's questions, also published as FAQPage structured data. Each answer
// starts with a plain one-sentence reply, so a search engine or an AI answer can quote
// it on its own. Keep these true to the product; the schema must match the page.
export const FAQ: { q: string; a: string }[] = [
  {
    q: "What is OpenHUD?",
    a: "OpenHUD is a free desktop app and MCP server that lets AI agents such as Claude Code, Codex and Cursor see your screen, move the mouse, click and type on Windows, macOS and Linux. It can also teach you an app: it highlights each button on your screen while you do the clicking.",
  },
  {
    q: "How do I let Claude Code control my computer?",
    a: "Install OpenHUD and run its setup, which connects Claude Code for you; then ask Claude Code to do something on screen. OpenHUD adds computer-use tools (screenshot, click, type, scroll, highlight) to Claude Code through the Model Context Protocol (MCP), and it works the same way with Codex, Cursor, VS Code, Windsurf, Claude Desktop and Gemini CLI.",
  },
  {
    q: "Is OpenHUD free?",
    a: "Yes, OpenHUD is free to use at home and at work. It is fair source under the FSL-1.1-ALv2 license: you can use, change and share it for anything except selling a competing product, and each release becomes Apache-2.0 after two years.",
  },
  {
    q: "Which operating systems does OpenHUD support?",
    a: "OpenHUD runs on Windows 10 and 11, macOS 12 or later (Apple silicon and Intel), and Linux with an X11 session. Wayland support on Linux is planned.",
  },
  {
    q: "What is Teach mode?",
    a: "Teach mode shows you how to do something instead of doing it for you. Ask a question like \"how do I add RSI on TradingView?\" and OpenHUD draws a glowing box with a caption around each button in turn while you click, so you learn the app.",
  },
  {
    q: "Is it safe to let an AI agent use my mouse and keyboard?",
    a: "OpenHUD keeps you in control: `openhud stop` is a kill switch that halts an action even mid-typing, every action is logged on your computer, typed text is never stored, actions are rate limited, and an orange frame shows whenever an agent is acting. It has no shell tool, so an agent can only see, point, click and type.",
  },
  {
    q: "How accurate are OpenHUD's clicks?",
    a: "In OpenHUD's open benchmark, 600 of 600 clicks landed on target: targets of 8 to 40 pixels on real Windows, macOS and Linux desktops, including 1.25x and 1.5x display scaling. The benchmark runs in public CI on every release.",
  },
  {
    q: "How is OpenHUD different from Anthropic's computer use or OpenAI's Operator?",
    a: "OpenHUD is not a model: it gives the AI agent you already use hands on your own computer. It runs locally as an MCP server, works with several agents rather than one, uses your real desktop and apps instead of a remote browser or virtual machine, and adds Teach mode for learning.",
  },
  {
    q: "Do I need an API key?",
    a: "No separate key is needed: OpenHUD works through the AI app you already use, such as Claude Code or Codex, and that app's own subscription or key.",
  },
];
