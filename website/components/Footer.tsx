import { REPO, DISCORD } from "@/lib/site";

/** Product, developer and project links, plus the license and signing disclosures. */
export function Footer() {
  return (
    <footer className="s-foot">
      <div className="s-wrap">
        <div className="s-foot-grid">
          <div>
            <a className="s-logo" href="/"><img src="/logo.svg" alt="" width={22} height={22} />OpenHUD</a>
            <p style={{ marginTop: 12, maxWidth: "32ch" }}>The desktop interaction layer for AI agents.</p>
          </div>
          <div>
            <h4>PRODUCT</h4>
            <ul>
              <li><a href="/#demo">How it works</a></li>
              <li><a href="/app">Desktop app</a></li>
              <li><a href="/#download">Download</a></li>
              <li><a href={`${REPO}/blob/main/ROADMAP.md`}>Roadmap</a></li>
              <li><a href={`${REPO}/blob/main/CHANGELOG.md`}>Changelog</a></li>
            </ul>
          </div>
          <div>
            <h4>DEVELOPERS</h4>
            <ul>
              <li><a href="/docs">Docs</a></li>
              <li><a href="/docs#install">Install</a></li>
              <li><a href="/docs#tools">MCP tools</a></li>
              <li><a href={`${REPO}/releases`}>Releases and checksums</a></li>
              <li><a href="/llms.txt">llms.txt</a></li>
            </ul>
          </div>
          <div>
            <h4>PROJECT</h4>
            <ul>
              <li><a href={REPO}>GitHub</a></li>
              <li><a href={DISCORD}>Discord</a></li>
              <li><a href={`${REPO}/blob/main/SECURITY.md`}>Security</a></li>
              <li><a href={`${REPO}/blob/main/LICENSE.md`}>License</a></li>
            </ul>
          </div>
        </div>
        <div className="s-foot-legal">
          <span>Fair source under FSL-1.1-ALv2: free to use, each release becomes Apache-2.0 after two years.</span>
          <span>Builds are not yet signed by Apple or Microsoft.</span>
        </div>
      </div>
    </footer>
  );
}
