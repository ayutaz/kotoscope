// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";
import { clear, el } from "./dom";

describe("el", () => {
  it("puts untrusted strings in as text, never as HTML", () => {
    const node = el("td", {}, '<img src=x onerror="alert(1)">');
    expect(node.textContent).toBe('<img src=x onerror="alert(1)">');
    expect(node.querySelector("img")).toBeNull();
  });

  it("sets classes, attributes and children", () => {
    const node = el("button", { class: "danger small", type: "button", "data-id": "demo" }, "削除", el("span", {}, "!"));
    expect(node.className).toBe("danger small");
    expect(node.getAttribute("type")).toBe("button");
    expect(node.dataset["id"]).toBe("demo");
    expect(node.textContent).toBe("削除!");
  });

  it("skips null and false children", () => {
    const node = el("div", {}, null, false, "a");
    expect(node.childNodes.length).toBe(1);
  });

  it("refuses inline style and event handler attributes", () => {
    expect(() => el("div", { style: "color:red" })).toThrow();
    expect(() => el("div", { onclick: "x()" })).toThrow();
  });

  it("sets boolean attributes only when true", () => {
    expect(el("input", { disabled: true }).hasAttribute("disabled")).toBe(true);
    expect(el("input", { disabled: false }).hasAttribute("disabled")).toBe(false);
  });
});

describe("clear", () => {
  it("removes all children", () => {
    const node = el("ul", {}, el("li", {}, "a"), el("li", {}, "b"));
    clear(node);
    expect(node.childNodes.length).toBe(0);
  });
});
