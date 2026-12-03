// Guards for the CSP (`default-src 'self'`, no inline script/style, no remote origins):
// the page and the sources must not rely on anything the policy would block.
import { describe, expect, it } from "vitest";
import indexHtml from "../index.html?raw";

const sources = import.meta.glob<string>(["./**/*.ts", "!./**/*.test.ts"], {
  query: "?raw",
  import: "default",
  eager: true,
});
const css = import.meta.glob<string>("./**/*.css", { query: "?raw", import: "default", eager: true });

describe("index.html", () => {
  it("has no inline script", () => {
    const scripts = indexHtml.match(/<script\b[^>]*>/g) ?? [];
    expect(scripts.length).toBeGreaterThan(0);
    for (const tag of scripts) {
      expect(tag).toMatch(/\bsrc=/);
    }
  });

  it("has no inline styles or inline event handlers", () => {
    expect(indexHtml).not.toMatch(/<style\b/i);
    expect(indexHtml).not.toMatch(/\sstyle\s*=/i);
    expect(indexHtml).not.toMatch(/\son[a-z]+\s*=/i);
  });

  it("loads nothing from a remote origin", () => {
    expect(indexHtml).not.toMatch(/(src|href)\s*=\s*["']?(https?:)?\/\//i);
  });
});

describe("sources", () => {
  it("are found by the guard", () => {
    expect(Object.keys(sources).length).toBeGreaterThan(5);
    expect(Object.keys(css).length).toBeGreaterThan(0);
  });

  it("never build HTML from strings or set inline styles", () => {
    for (const [file, text] of Object.entries(sources)) {
      expect(text, file).not.toMatch(/\.(innerHTML|outerHTML)\s*=|insertAdjacentHTML|document\.write/);
      expect(text, file).not.toMatch(/\.style\.[a-zA-Z]+\s*=|\.style\s*=|setAttribute\(\s*["']style/);
      expect(text, file).not.toMatch(/\beval\(|new Function\(/);
    }
  });

  it("contain no remote URLs (no fetch, no CDN, no remote fonts)", () => {
    for (const [file, text] of Object.entries({ ...sources, ...css })) {
      expect(text, file).not.toMatch(/https?:\/\//);
      expect(text, file).not.toMatch(/\bfetch\(|XMLHttpRequest|WebSocket|EventSource|sendBeacon/);
    }
  });
});
