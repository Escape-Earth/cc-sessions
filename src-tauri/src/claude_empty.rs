//! 找出没有任何对话内容的 Claude 主会话。
//!
//! 「没有内容」指 jsonl 里没有可见的用户或助手消息，也没有工具调用。
//! 标题、模式、斜杠命令回显和本地命令包装都不算内容。读不懂的非空行会保留，
//! 避免把写到一半的会话当成空文件删掉。

use std::fs::{self, File};
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

use crate::claude_sessions::{extract_text, is_generated_user_prompt};
use crate::error::AppResult;
use crate::models::ClaudeEmptySession;
use crate::paths;

pub fn scan(claude_dir: &Path) -> AppResult<Vec<ClaudeEmptySession>> {
    let projects_root = paths::claude_projects_dir(claude_dir);
    let mut found = Vec::new();
    if !projects_root.is_dir() {
        return Ok(found);
    }
    for project in fs::read_dir(&projects_root)? {
        let project = project?;
        let project_path = project.path();
        if !project_path.is_dir() {
            continue;
        }
        let project_dir = project.file_name().to_string_lossy().into_owned();
        for entry in fs::read_dir(&project_path)? {
            let entry = entry?;
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(stem) = name.strip_suffix(".jsonl") else {
                continue;
            };
            if !is_session_uuid(stem) {
                continue;
            }
            if transcript_has_conversation(&path)? {
                continue;
            }
            let metadata = fs::metadata(&path)?;
            found.push(ClaudeEmptySession {
                session_id: stem.to_string(),
                path: path.to_string_lossy().into_owned(),
                project_dir: project_dir.clone(),
                cwd: read_cwd(&path).unwrap_or_default(),
                updated_at: metadata
                    .modified()
                    .ok()
                    .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                    .map(|duration| duration.as_secs() as i64)
                    .unwrap_or(0),
                file_size: metadata.len(),
            });
        }
    }
    found.sort_by_key(|session| std::cmp::Reverse(session.updated_at));
    Ok(found)
}

pub fn count_main_sessions(claude_dir: &Path) -> AppResult<u32> {
    let projects_root = paths::claude_projects_dir(claude_dir);
    if !projects_root.is_dir() {
        return Ok(0);
    }
    let mut count = 0u32;
    for project in fs::read_dir(&projects_root)? {
        let project = project?;
        if !project.path().is_dir() {
            continue;
        }
        for entry in fs::read_dir(project.path())? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(stem) = name.strip_suffix(".jsonl") else {
                continue;
            };
            if entry.path().is_file() && is_session_uuid(stem) {
                count += 1;
            }
        }
    }
    Ok(count)
}

fn transcript_has_conversation(path: &Path) -> AppResult<bool> {
    let file = File::open(path)?;
    let mut reader = BufReader::new(file);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        let mut byte = [0u8; 1];
        let mut saw_byte = false;
        loop {
            match reader.read(&mut byte)? {
                0 => break,
                _ => {
                    saw_byte = true;
                    if byte[0] == b'\n' {
                        break;
                    }
                    buf.push(byte[0]);
                }
            }
        }
        if !saw_byte {
            break;
        }
        if buf.last() == Some(&b'\r') {
            buf.pop();
        }
        if buf.is_empty() {
            continue;
        }
        let line = String::from_utf8_lossy(&buf);
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        match serde_json::from_str::<Value>(line) {
            Ok(value) => {
                if line_has_conversation(&value) {
                    return Ok(true);
                }
            }
            Err(_) => return Ok(true),
        }
    }
    Ok(false)
}

fn line_has_conversation(value: &Value) -> bool {
    if value.get("isMeta").and_then(Value::as_bool) == Some(true) {
        return false;
    }
    let kind = value.get("type").and_then(Value::as_str).unwrap_or("");
    if matches!(
        kind,
        "mode"
            | "permission-mode"
            | "last-prompt"
            | "custom-title"
            | "ai-title"
            | "summary"
            | "system"
            | "file-history-snapshot"
            | "file-history-delta"
            | "attachment"
            | "queue-operation"
            | "atis-latch"
            | "api-request-shape"
            | "api-request-blob"
            | "api-request"
            | "tools-used"
            | "cost-state"
            | "tag"
            | "pr-link"
            | "progress"
            | "rating"
            | "ended-by-model"
            | "continued-in"
    ) {
        return false;
    }
    let message = value.get("message");
    let content = message
        .and_then(|message| message.get("content"))
        .or_else(|| value.get("content"));
    let Some(content) = content else {
        return false;
    };
    let text = extract_text(content);
    let trimmed = text.trim();
    !trimmed.is_empty() && !is_generated_user_prompt(trimmed)
}

fn read_cwd(path: &Path) -> Option<String> {
    let file = File::open(path).ok()?;
    let mut reader = BufReader::new(file);
    let mut buf = Vec::new();
    for _ in 0..32 {
        buf.clear();
        let mut byte = [0u8; 1];
        let mut saw_byte = false;
        loop {
            match reader.read(&mut byte) {
                Ok(0) => break,
                Ok(_) => {
                    saw_byte = true;
                    if byte[0] == b'\n' {
                        break;
                    }
                    buf.push(byte[0]);
                }
                Err(_) => return None,
            }
        }
        if !saw_byte {
            break;
        }
        let line = String::from_utf8_lossy(&buf);
        let Ok(value) = serde_json::from_str::<Value>(line.trim()) else {
            continue;
        };
        if let Some(cwd) = value.get("cwd").and_then(Value::as_str) {
            if !cwd.is_empty() {
                return Some(cwd.to_string());
            }
        }
    }
    None
}

fn is_session_uuid(name: &str) -> bool {
    let bytes = name.as_bytes();
    if bytes.len() != 36 {
        return false;
    }
    bytes.iter().enumerate().all(|(index, byte)| match index {
        8 | 13 | 18 | 23 => *byte == b'-',
        _ => byte.is_ascii_hexdigit(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_session(dir: &Path, name: &str, body: &str) -> PathBuf {
        let project = dir.join("projects").join("demo");
        fs::create_dir_all(&project).unwrap();
        let path = project.join(name);
        fs::write(&path, body).unwrap();
        path
    }

    #[test]
    fn metadata_only_session_is_empty_and_a_user_message_is_not() {
        let dir = std::env::temp_dir().join(format!(
            "cc-sessions-claude-empty-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let id = "11111111-1111-1111-1111-111111111111";
        write_session(
            &dir,
            &format!("{id}.jsonl"),
            "{\"type\":\"mode\",\"mode\":\"normal\"}\n{\"type\":\"custom-title\",\"customTitle\":\"空的\"}\n",
        );
        write_session(
            &dir,
            "22222222-2222-2222-2222-222222222222.jsonl",
            "{\"type\":\"user\",\"cwd\":\"C:/work\",\"message\":{\"role\":\"user\",\"content\":\"看看这个函数\"}}\n",
        );
        write_session(&dir, "agent-33333333-3333-3333-3333-333333333333.jsonl", "");
        let found = scan(&dir).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].session_id, id);
        assert_eq!(count_main_sessions(&dir).unwrap(), 2);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn prune_removes_only_the_empty_transcript() {
        let dir = std::env::temp_dir().join(format!(
            "cc-sessions-claude-empty-prune-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let empty_id = "55555555-5555-5555-5555-555555555555";
        let kept_id = "66666666-6666-6666-6666-666666666666";
        let empty_path = write_session(&dir, &format!("{empty_id}.jsonl"), "");
        let kept_path = write_session(
            &dir,
            &format!("{kept_id}.jsonl"),
            "{\"type\":\"user\",\"message\":{\"role\":\"user\",\"content\":\"留下\"}}\n",
        );
        let report = crate::repair::prune_claude_empty_sessions(
            dir.to_string_lossy().into_owned(),
            false,
            None,
        )
        .unwrap();
        assert_eq!(report.deleted, 1);
        assert_eq!(report.session_ids, vec![empty_id.to_string()]);
        assert!(!empty_path.exists());
        assert!(kept_path.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn unreadable_line_keeps_the_file() {
        let dir = std::env::temp_dir().join(format!(
            "cc-sessions-claude-empty-garbled-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let path = write_session(
            &dir,
            "44444444-4444-4444-4444-444444444444.jsonl",
            "not-json\n",
        );
        assert!(transcript_has_conversation(&path).unwrap());
        assert!(scan(&dir).unwrap().is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}
