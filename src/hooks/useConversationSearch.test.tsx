import assert from "node:assert/strict";
import test, { type TestContext } from "node:test";
import { JSDOM } from "jsdom";
import React, { act } from "react";
import { createRoot } from "react-dom/client";

import { api, type ContentSearchStatus, type SessionSummary } from "@/lib/api";
import { sessionIdentity } from "@/lib/sessionIdentity";
import { useConversationSearch } from "./useConversationSearch";

const session = (id: string): SessionSummary => ({
  provider: "codex",
  id,
  rollout_path: `${id}.jsonl`,
  cwd: "/fixture",
  cwd_display: "fixture",
  title: id,
  first_user_message: "first",
  model: null,
  reasoning_effort: null,
  source: null,
  agent_nickname: null,
  agent_role: null,
  conversion_origin: null,
  tokens_used: 0,
  created_at: 0,
  updated_at: 0,
  archived: false,
  git_branch: null,
  rollout_bytes: 10,
  logs_count: 0,
  has_backup: false,
  resume_command: "",
});

function status(state: ContentSearchStatus["state"], id?: string): ContentSearchStatus {
  return {
    job_id: 7,
    state,
    query: "needle",
    scanned_files: 1,
    total_files: 1,
    skipped_files: 0,
    unreadable_files: 0,
    scanned_bytes: 10,
    total_bytes: 10,
    results: id
      ? [{ session: session(id), matches: [] }]
      : [],
    truncated: false,
    error: null,
  };
}

async function mount(t: TestContext, enabled: boolean, query: string) {
  const dom = new JSDOM("<div id='root'></div>", { url: "http://localhost" });
  const previous = { window: globalThis.window, document: globalThis.document };
  Object.assign(globalThis, { window: dom.window, document: dom.window.document, IS_REACT_ACT_ENVIRONMENT: true });
  let timerId = 0;
  const timers = new Map<number, () => void>();
  t.mock.method(dom.window, "setTimeout", (callback: () => void) => {
    timers.set(++timerId, callback);
    return timerId;
  });
  t.mock.method(dom.window, "clearTimeout", (id: number) => {
    timers.delete(id);
  });
  const starts: string[] = [];
  const cancels: number[] = [];
  let resolveStatus: (status: ContentSearchStatus) => void = () => {};
  t.mock.method(api, "startContentSearch", async (request: { query: string }) => {
    starts.push(request.query);
    return { job_id: 7 };
  });
  t.mock.method(api, "contentSearchStatus", () => new Promise<ContentSearchStatus>((resolve) => {
    resolveStatus = resolve;
  }));
  t.mock.method(api, "cancelContentSearch", async (jobId: number) => {
    cancels.push(jobId);
  });
  let current!: ReturnType<typeof useConversationSearch>;
  function View() {
    current = useConversationSearch({
      enabled,
      query,
      provider: "codex",
      codexDir: "codex",
      claudeDir: "claude",
      opencodeDir: "opencode",
      cursorDir: "cursor",
      antigravityDir: "antigravity",
      rolloutPaths: ["session.jsonl"],
    });
    return <output>{[...current.matchingIds].join(",")}</output>;
  }
  const root = createRoot(document.getElementById("root")!);
  let unmounted = false;
  const unmount = async () => {
    if (unmounted) return;
    unmounted = true;
    await act(async () => root.unmount());
  };
  t.after(async () => {
    await unmount();
    dom.window.close();
    Object.assign(globalThis, previous);
  });
  await act(async () => {
    root.render(<View />);
  });
  return {
    starts,
    cancels,
    current: () => current,
    unmount,
    flush: async () => {
      const pending = [...timers.values()];
      timers.clear();
      await act(async () => {
        pending.forEach((callback) => callback());
        await Promise.resolve();
        await Promise.resolve();
      });
    },
    finish: async (id: string) => {
      await act(async () => {
        resolveStatus(status("completed", id));
        await Promise.resolve();
        await Promise.resolve();
      });
    },
  };
}

test("a short query does not scan conversation files", async (t) => {
  const view = await mount(t, true, "a");
  await view.flush();
  assert.equal(view.starts.length, 0);
  assert.equal(view.current().searching, false);
});

test("searching all messages keeps sessions matched beyond the first prompt", async (t) => {
  const view = await mount(t, true, "needle");
  assert.equal(view.current().searching, true);
  await view.flush();
  assert.deepEqual(view.starts, ["needle"]);
  await view.finish("later");
  assert.equal(document.querySelector("output")!.textContent, sessionIdentity(session("later")));
  assert.equal(view.current().searching, false);
});

test("leaving the search cancels the active scan", async (t) => {
  const view = await mount(t, true, "needle");
  await view.flush();
  assert.equal(view.starts.length, 1);
  await view.unmount();
  assert.deepEqual(view.cancels, [7]);
});
