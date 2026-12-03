// Tiny DOM builder. Every child string becomes a text node, so data from the CLI (terms,
// readings, paths, error messages) can never be interpreted as HTML. Inline styles and
// inline event handlers are refused: the CSP forbids them, and classes are used instead.

export type Child = Node | string | number | null | undefined | false;
export type Attrs = Record<string, string | boolean | undefined>;

export function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  attrs: Attrs = {},
  ...children: Child[]
): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  for (const [name, value] of Object.entries(attrs)) {
    const lower = name.toLowerCase();
    if (lower === "style" || lower.startsWith("on")) {
      throw new Error(`attribute ${name} is not allowed`);
    }
    if (value === undefined || value === false) {
      continue;
    }
    node.setAttribute(name, value === true ? "" : value);
  }
  append(node, ...children);
  return node;
}

export function append(parent: Node, ...children: Child[]): void {
  for (const c of children) {
    if (c === null || c === undefined || c === false) {
      continue;
    }
    parent.appendChild(typeof c === "string" || typeof c === "number" ? document.createTextNode(String(c)) : c);
  }
}

export function clear(node: Node): void {
  while (node.firstChild) {
    node.removeChild(node.firstChild);
  }
}

/** Replace the children of `node`. */
export function replace(node: Node, ...children: Child[]): void {
  clear(node);
  append(node, ...children);
}
