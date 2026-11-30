import type { MetadataRoute } from "next";

export default function sitemap(): MetadataRoute.Sitemap {
  const now = new Date();
  return [
    { url: "https://openhud.ai", lastModified: now, changeFrequency: "weekly", priority: 1 },
    { url: "https://openhud.ai/app", lastModified: now, changeFrequency: "weekly", priority: 0.7 },
    { url: "https://openhud.ai/docs", lastModified: now, changeFrequency: "weekly", priority: 0.8 },
  ];
}
