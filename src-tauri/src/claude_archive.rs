//! Claude 归档只记在 CC Sessions 自己的账本里。
//!
//! 不移动、不改写会话 jsonl。Claude Code 的 `claude --resume` 仍然列出这些会话，
//! 只有本应用的普通列表会把它们藏进「已归档」。

use std::collections::{BTreeMap, HashSet};
use std::io::Write;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::atomic_file;
use crate::error::{AppError, AppResult};
use crate::paths;

const VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Store {
    version: u32,
    #[serde(default)]
    sessions: BTreeMap<String, i64>,
}

impl Default for Store {
    fn default() -> Self {
        Self {
            version: VERSION,
            sessions: BTreeMap::new(),
        }
    }
}

pub fn archived_ids(claude_dir: &Path) -> AppResult<HashSet<String>> {
    Ok(load(claude_dir)?.sessions.into_keys().collect())
}

/// 调用方必须持有该 Claude 目录的 FamilyLock。
pub fn set_archived(claude_dir: &Path, session_id: &str, archived: bool) -> AppResult<()> {
    let session_id = session_id.trim();
    if session_id.is_empty() {
        return Err(AppError::Other("会话 ID 不能为空".into()));
    }
    let mut store = load(claude_dir)?;
    if archived {
        let now = chrono::Utc::now().timestamp();
        store.sessions.insert(session_id.to_string(), now);
    } else {
        store.sessions.remove(session_id);
    }
    save(claude_dir, &store)
}

/// 会话文件已经删除后去掉对应标记。账本不存在时什么都不做。
pub fn forget(claude_dir: &Path, ids: &HashSet<String>) -> AppResult<()> {
    if ids.is_empty() || !paths::claude_archive_path(claude_dir).exists() {
        return Ok(());
    }
    let mut store = load(claude_dir)?;
    let before = store.sessions.len();
    store.sessions.retain(|id, _| !ids.contains(id));
    if store.sessions.len() == before {
        return Ok(());
    }
    save(claude_dir, &store)
}

fn load(claude_dir: &Path) -> AppResult<Store> {
    let path = paths::claude_archive_path(claude_dir);
    let raw = match std::fs::read_to_string(&path) {
        Ok(raw) => raw,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Store::default()),
        Err(error) => return Err(error.into()),
    };
    if raw.trim().is_empty() {
        return Err(AppError::Other(format!(
            "Claude 归档账本是空文件，拒绝按未归档处理: {}",
            path.to_string_lossy()
        )));
    }
    let store: Store = serde_json::from_str(&raw).map_err(|error| {
        AppError::Other(format!(
            "解析 Claude 归档账本失败 {}: {error}",
            path.to_string_lossy()
        ))
    })?;
    if store.version != VERSION {
        return Err(AppError::Other(format!(
            "Claude 归档账本版本 {} 不受支持: {}",
            store.version,
            path.to_string_lossy()
        )));
    }
    Ok(store)
}

fn save(claude_dir: &Path, store: &Store) -> AppResult<()> {
    let path = paths::claude_archive_path(claude_dir);
    if store.sessions.is_empty() {
        match std::fs::remove_file(&path) {
            Ok(()) => return Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error.into()),
        }
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let data = serde_json::to_vec_pretty(store)?;
    atomic_file::overwrite_with_writer(&path, |file| {
        file.write_all(&data)?;
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!(
            "cc-sessions-claude-archive-{name}-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn set_and_clear_round_trips_without_touching_other_files() {
        let dir = temp_dir("roundtrip");
        assert!(archived_ids(&dir).unwrap().is_empty());
        set_archived(&dir, "abc", true).unwrap();
        assert!(archived_ids(&dir).unwrap().contains("abc"));
        set_archived(&dir, "abc", false).unwrap();
        assert!(!paths::claude_archive_path(&dir).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn listed_session_picks_up_the_app_archive_flag() {
        let dir = temp_dir("list");
        let id = "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa";
        let project = dir.join("projects").join("demo");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(
            project.join(format!("{id}.jsonl")),
            format!(
                "{{\"type\":\"user\",\"sessionId\":\"{id}\",\"cwd\":\"C:/work\",\"timestamp\":\"2026-01-01T00:00:00Z\",\"message\":{{\"role\":\"user\",\"content\":\"hello\"}}}}\n"
            ),
        )
        .unwrap();
        let dirs = crate::models::ProviderDirs {
            codex_dir: dir.join("unused-codex").to_string_lossy().into_owned(),
            claude_dir: Some(dir.to_string_lossy().into_owned()),
            ..crate::models::ProviderDirs::default()
        };
        let before =
            crate::sessions::list_sessions_with_dirs(Some("claude".into()), dirs.clone()).unwrap();
        assert_eq!(before.len(), 1);
        assert!(!before[0].archived);
        set_archived(&dir, id, true).unwrap();
        let after = crate::sessions::list_sessions_with_dirs(Some("claude".into()), dirs).unwrap();
        assert!(after[0].archived);
        assert!(after[0].rollout_path.ends_with(".jsonl"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn forget_removes_only_deleted_ids() {
        let dir = temp_dir("forget");
        set_archived(&dir, "keep", true).unwrap();
        set_archived(&dir, "drop", true).unwrap();
        let mut ids = HashSet::new();
        ids.insert("drop".to_string());
        forget(&dir, &ids).unwrap();
        let left = archived_ids(&dir).unwrap();
        assert!(left.contains("keep"));
        assert!(!left.contains("drop"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
