export type ResumeCommandTemplates = {
  codex: string;
  claude: string;
  opencode: string;
  cursor: string;
  antigravity: string;
};

export const emptyResumeCommandTemplates = (): ResumeCommandTemplates => ({
  codex: "",
  claude: "",
  opencode: "",
  cursor: "",
  antigravity: "",
});

export function isWindowsShell(): boolean {
  if (typeof navigator === "undefined") return false;
  return /Win/i.test(navigator.platform || navigator.userAgent || "");
}

/** 与后端内置模板保持一致。`${SESSION_PATH}` 展开时已带当前系统的引号。 */
export function defaultResumeTemplate(provider: string, windows = isWindowsShell()): string {
  switch (provider) {
    case "claude":
      return windows
        ? "Set-Location -LiteralPath ${SESSION_PATH}; claude --resume ${SESSION_ID}"
        : "cd -- ${SESSION_PATH} && claude --resume ${SESSION_ID}";
    case "opencode":
      return "opencode --session ${SESSION_ID}";
    case "cursor":
      return "cursor-agent --resume ${SESSION_ID}";
    case "antigravity":
      return "agy --conversation ${SESSION_ID}";
    default:
      return "codex resume ${SESSION_ID}";
  }
}

export function storedResumeTemplate(value: string, provider: string): string {
  return value.trim() === defaultResumeTemplate(provider).trim() ? "" : value;
}

type ResumeSource = {
  provider: string;
  id: string;
  cwd?: string;
  title?: string;
  model?: string | null;
  git_branch?: string | null;
  rollout_path?: string;
  cwd_display?: string;
  source?: string | null;
  first_user_message?: string;
  agent_nickname?: string | null;
  agent_role?: string | null;
  resume_command?: string;
};

/** Claude 子代理的续聊 id 是父会话，列表命令里已经写好了。 */
export function resumeSessionId(session: ResumeSource): string {
  if (session.provider === "claude" && session.source === "subagent") {
    const match = session.resume_command?.match(/--resume\s+([A-Za-z0-9_-]+)\s*$/);
    if (match) return match[1];
  }
  return session.id;
}

export function resumeCommandAvailable(session: ResumeSource): boolean {
  if (session.provider !== "cursor" && session.provider !== "antigravity") return true;
  if (session.resume_command == null) return session.provider !== "cursor";
  return session.resume_command.trim().length > 0;
}

export function resumeCommandArgs(session: ResumeSource) {
  return {
    provider: session.provider,
    sessionId: resumeSessionId(session),
    sessionKey: session.id,
    cwd: session.cwd,
    title: session.title,
    model: session.model ?? "",
    gitBranch: session.git_branch ?? "",
    rolloutPath: session.rollout_path,
    cwdDisplay: session.cwd_display,
    source: session.source ?? "",
    firstUserMessage: session.first_user_message,
    agentNickname: session.agent_nickname ?? "",
    agentRole: session.agent_role ?? "",
    available: resumeCommandAvailable(session),
  };
}
