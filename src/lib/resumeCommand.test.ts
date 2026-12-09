import assert from "node:assert/strict";
import test from "node:test";

import {
  defaultResumeTemplate,
  resumeCommandAvailable,
  resumeSessionId,
  storedResumeTemplate,
} from "./resumeCommand.ts";

test("claude subagent resume uses the parent id from the built-in command", () => {
  assert.equal(
    resumeSessionId({
      provider: "claude",
      id: "agent-aabbccddeeff0011",
      source: "subagent",
      resume_command: "claude --resume parent-session",
    }),
    "parent-session",
  );
  assert.equal(resumeSessionId({ provider: "claude", id: "session-1", source: null }), "session-1");
});

test("cursor IDE sessions stay without a resume command", () => {
  assert.equal(resumeCommandAvailable({ provider: "cursor", id: "composer", resume_command: "" }), false);
  assert.equal(resumeCommandAvailable({ provider: "cursor", id: "agent", resume_command: "cursor-agent --resume agent" }), true);
  assert.equal(resumeCommandAvailable({ provider: "claude", id: "session-1" }), true);
  assert.equal(resumeCommandAvailable({ provider: "antigravity", id: "app", resume_command: "" }), false);
  assert.equal(resumeCommandAvailable({ provider: "antigravity", id: "cli" }), true);
});

test("an unchanged default template is stored as empty", () => {
  const claude = defaultResumeTemplate("claude");
  assert.equal(storedResumeTemplate(claude, "claude"), "");
  assert.equal(storedResumeTemplate("echo ${SESSION_ID}", "codex"), "echo ${SESSION_ID}");
});
