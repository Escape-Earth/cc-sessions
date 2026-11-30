import { useEffect, useState } from "react";

import {
  api,
  type ContentSearchStatus,
  type SessionProvider,
} from "@/lib/api";
import { sessionIdentity } from "@/lib/sessionIdentity";

const SEARCH_DEBOUNCE_MS = 400;
const STATUS_POLL_MS = 300;

type Options = {
  enabled: boolean;
  query: string;
  provider: SessionProvider;
  codexDir: string;
  claudeDir: string;
  opencodeDir: string;
  cursorDir: string;
  antigravityDir: string;
  rolloutPaths: readonly string[];
};

export type ConversationSearchState = {
  matchingIds: ReadonlySet<string>;
  searching: boolean;
  error: string | null;
  truncated: boolean;
};

export function useConversationSearch({
  enabled,
  query,
  provider,
  codexDir,
  claudeDir,
  opencodeDir,
  cursorDir,
  antigravityDir,
  rolloutPaths,
}: Options): ConversationSearchState {
  const [matchingIds, setMatchingIds] = useState<ReadonlySet<string>>(() => new Set());
  const [searching, setSearching] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [truncated, setTruncated] = useState(false);
  const scope = JSON.stringify([
    provider,
    codexDir,
    claudeDir,
    opencodeDir,
    cursorDir,
    antigravityDir,
    rolloutPaths,
  ]);

  useEffect(() => {
    const normalized = query.trim();
    setMatchingIds(new Set());
    setTruncated(false);
    setError(null);
    if (!enabled || normalized.length < 2 || rolloutPaths.length === 0) {
      setSearching(false);
      return;
    }

    let cancelled = false;
    let jobId: number | null = null;
    setSearching(true);
    const timer = window.setTimeout(() => {
      void run();
    }, SEARCH_DEBOUNCE_MS);

    async function run() {
      try {
        const started = await api.startContentSearch({
          provider,
          codexDir,
          claudeDir,
          opencodeDir,
          cursorDir,
          antigravityDir,
          query: normalized,
          rolloutPaths,
        });
        if (cancelled) {
          await api.cancelContentSearch(started.job_id).catch(() => undefined);
          return;
        }
        jobId = started.job_id;
        while (!cancelled) {
          const status = await api.contentSearchStatus(jobId);
          if (cancelled) return;
          setMatchingIds(matchingSessionIds(status));
          setTruncated(status.truncated);
          if (status.state !== "running") {
            if (status.state === "failed") setError(status.error ?? "搜索全部对话失败");
            return;
          }
          await wait(STATUS_POLL_MS);
        }
      } catch (searchError) {
        if (!cancelled) setError(String((searchError as Error)?.message ?? searchError));
      } finally {
        if (!cancelled) setSearching(false);
      }
    }

    return () => {
      cancelled = true;
      window.clearTimeout(timer);
      setSearching(false);
      const activeJobId = jobId;
      jobId = null;
      if (activeJobId !== null) void api.cancelContentSearch(activeJobId).catch(() => undefined);
    };
  }, [
    antigravityDir,
    claudeDir,
    codexDir,
    cursorDir,
    enabled,
    opencodeDir,
    provider,
    query,
    scope,
  ]);

  return { matchingIds, searching, error, truncated };
}

function matchingSessionIds(status: ContentSearchStatus): ReadonlySet<string> {
  return new Set(status.results.map((result) => sessionIdentity(result.session)));
}

function wait(ms: number) {
  return new Promise<void>((resolve) => {
    window.setTimeout(resolve, ms);
  });
}
