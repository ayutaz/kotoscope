import { defineConfig } from "vitest/config";

// The settings app is served only from the bundled assets (no CDN, no remote fonts or images).
// The Tauri CSP is `default-src 'self'`, so nothing here may emit inline scripts or styles.
export default defineConfig({
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: "127.0.0.1",
  },
  envPrefix: ["VITE_"],
  build: {
    outDir: "dist",
    target: ["safari15", "chrome105"],
    // Keep the CSS as a separate file (style-src 'self'), never inlined into the HTML.
    cssCodeSplit: false,
    assetsInlineLimit: 0,
    modulePreload: { polyfill: false },
    sourcemap: false,
  },
  test: {
    include: ["src/**/*.test.ts"],
    environment: "node",
  },
});
