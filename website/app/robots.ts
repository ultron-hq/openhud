import type { MetadataRoute } from "next";

// Every crawler is welcome, AI search and assistants included (they're how people ask
// "how do I let Claude Code use my computer?" now). Only the API is off limits.
const AI = ["GPTBot", "OAI-SearchBot", "ChatGPT-User", "ClaudeBot", "Claude-User", "Claude-SearchBot", "PerplexityBot", "Perplexity-User", "Google-Extended", "Applebot-Extended", "Bingbot", "DuckAssistBot", "meta-externalagent", "MistralAI-User"];

export default function robots(): MetadataRoute.Robots {
  return {
    rules: [
      { userAgent: "*", allow: "/", disallow: "/api/" },
      { userAgent: AI, allow: "/", disallow: "/api/" },
    ],
    sitemap: "https://openhud.ai/sitemap.xml",
    host: "https://openhud.ai",
  };
}
