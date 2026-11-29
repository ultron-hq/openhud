/**
 * Daily counters for hosted Teach: per computer, per IP address, and one for the whole
 * service so a bug or an abuser can't run up the bill.
 *
 * Uses Upstash Redis over its REST API when it's connected (Vercel → Storage → Upstash
 * sets KV_REST_API_URL and KV_REST_API_TOKEN). Without it the counters live in this
 * server instance's memory, which is fine for development but resets on every cold start.
 */

const URL = process.env.KV_REST_API_URL ?? process.env.UPSTASH_REDIS_REST_URL;
const TOKEN = process.env.KV_REST_API_TOKEN ?? process.env.UPSTASH_REDIS_REST_TOKEN;
const memory = new Map<string, number>();

export const hasStore = Boolean(URL && TOKEN);

const day = () => new Date().toISOString().slice(0, 10);

/** Add one to each key for today and return the new values, in order. */
export async function bump(keys: string[]): Promise<number[]> {
  const today = keys.map((k) => `teach:${day()}:${k}`);
  if (!hasStore) {
    return today.map((k) => {
      const n = (memory.get(k) ?? 0) + 1;
      memory.set(k, n);
      return n;
    });
  }
  const commands = today.flatMap((k) => [["INCR", k], ["EXPIRE", k, "172800"]]);
  const res = await fetch(`${URL}/pipeline`, {
    method: "POST",
    headers: { Authorization: `Bearer ${TOKEN}`, "Content-Type": "application/json" },
    body: JSON.stringify(commands),
    cache: "no-store",
  });
  if (!res.ok) throw new Error(`limit store answered ${res.status}`);
  const out = (await res.json()) as { result: number }[];
  return today.map((_, i) => Number(out[i * 2]?.result ?? 0));
}
