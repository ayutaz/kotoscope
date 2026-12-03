import { describe, expect, it } from "vitest";
import { layerLabel, layersInPriorityText, parseLayer } from "./layers";

describe("parseLayer", () => {
  it("splits kind and scope", () => {
    expect(parseLayer("project:demo")).toEqual({ kind: "project", scope: "demo" });
    expect(parseLayer("user")).toEqual({ kind: "user", scope: null });
    expect(parseLayer("app:com.example.editor")).toEqual({ kind: "app", scope: "com.example.editor" });
  });

  it("keeps everything after the first colon as the scope", () => {
    expect(parseLayer("document:a:b")).toEqual({ kind: "document", scope: "a:b" });
  });
});

describe("layerLabel", () => {
  it("translates layer kinds into Japanese", () => {
    expect(layerLabel("project:demo")).toBe("プロジェクト: demo");
    expect(layerLabel("user")).toBe("ユーザー辞書");
    expect(layerLabel("global")).toBe("共通辞書");
    expect(layerLabel("temporary")).toBe("一時辞書");
    expect(layerLabel("app:com.apple.TextEdit")).toBe("アプリ: com.apple.TextEdit");
  });

  it("translates role scopes", () => {
    expect(layerLabel("role:engineer")).toBe("職種: エンジニア");
    expect(layerLabel("role:marketing")).toBe("職種: マーケティング");
    expect(layerLabel("role:bizdev")).toBe("職種: ビジネス開発");
    expect(layerLabel("role:other")).toBe("職種: other");
  });

  it("shows an unknown kind as is", () => {
    expect(layerLabel("future:x")).toBe("future:x");
  });
});

describe("layersInPriorityText", () => {
  it("joins layers from highest to lowest priority", () => {
    expect(layersInPriorityText(["temporary", "user", "project:demo", "global"])).toBe(
      "一時辞書 > ユーザー辞書 > プロジェクト: demo > 共通辞書",
    );
  });

  it("says when there are no layers", () => {
    expect(layersInPriorityText([])).toBe("（なし）");
  });
});
