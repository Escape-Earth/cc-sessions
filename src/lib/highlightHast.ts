import { highlight } from "./format.ts";

type HastParent = {
  type: string;
  children?: HastChild[];
};

type HastChild = HastParent & {
  value?: string;
  tagName?: string;
  properties?: Record<string, unknown>;
};

/** Wrap case-insensitive matches in `<mark>` text nodes. Blank queries leave the tree untouched. */
export function highlightHast(node: HastParent, query: string): void {
  const needle = query.trim();
  if (!needle || !node.children) return;
  const next: HastChild[] = [];
  for (const child of node.children) {
    if (child.type === "text" && typeof child.value === "string") {
      const parts = highlight(child.value, needle);
      if (parts.every((part) => !part.hit)) {
        next.push(child);
        continue;
      }
      for (const part of parts) {
        if (!part.t) continue;
        next.push(
          part.hit
            ? {
                type: "element",
                tagName: "mark",
                properties: {},
                children: [{ type: "text", value: part.t }],
              }
            : { type: "text", value: part.t },
        );
      }
      continue;
    }
    highlightHast(child, needle);
    next.push(child);
  }
  node.children = next;
}

export function rehypeSearchHighlight(query: string) {
  return () => (tree: HastParent) => {
    highlightHast(tree, query);
  };
}
