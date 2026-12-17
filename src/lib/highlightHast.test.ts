import assert from "node:assert/strict";
import test from "node:test";
import { highlightHast } from "./highlightHast.ts";

test("highlightHast wraps matching text without changing unmatched siblings", () => {
  const tree = {
    type: "root",
    children: [
      {
        type: "element",
        tagName: "p",
        children: [
          { type: "text", value: "Hello resume" },
          {
            type: "element",
            tagName: "code",
            children: [{ type: "text", value: "resume id" }],
          },
        ],
      },
    ],
  };

  highlightHast(tree, "Resume");

  assert.deepEqual(tree.children[0].children, [
    { type: "text", value: "Hello " },
    {
      type: "element",
      tagName: "mark",
      properties: {},
      children: [{ type: "text", value: "resume" }],
    },
    {
      type: "element",
      tagName: "code",
      children: [
        {
          type: "element",
          tagName: "mark",
          properties: {},
          children: [{ type: "text", value: "resume" }],
        },
        { type: "text", value: " id" },
      ],
    },
  ]);
});

test("highlightHast leaves the tree unchanged for a blank query", () => {
  const tree = {
    type: "root",
    children: [{ type: "text", value: "resume" }],
  };
  const before = structuredClone(tree);
  highlightHast(tree, "  ");
  assert.deepEqual(tree, before);
});
