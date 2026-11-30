import { DISCORD, REPO } from "@/lib/site";

export function Footer() {
  return (
    <footer className="foot">
      <div className="foot-row">
        <span className="brand brand-sm"><img src="/logo.svg" alt="" width={18} height={18} />OpenHUD, fair source</span>
        <nav aria-label="Footer">
          <a href="/docs">Docs</a>
          <a href="/#faq">FAQ</a>
          <a href={REPO}>GitHub</a>
          <a href={DISCORD}>Discord</a>
          <a href={`${REPO}/releases`}>Releases</a>
          <a href={`${REPO}/discussions`}>Discussions</a>
          <a href={`${REPO}/blob/main/SECURITY.md`}>Security</a>
          <a href="/llms.txt">llms.txt</a>
        </nav>
      </div>
      <p className="wordmark" aria-hidden="true">OpenHUD</p>
    </footer>
  );
}
