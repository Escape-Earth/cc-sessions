use std::fs;
use std::io::Read;
use std::path::PathBuf;
use std::process::Command;

use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine as _;
use serde::Serialize;

#[cfg(feature = "desktop")]
use tauri_plugin_clipboard_manager::ClipboardExt;

use crate::error::{AppError, AppResult};
use crate::paths;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PreviewImage {
    pub data_url: String,
    pub mime: String,
}

pub fn read_preview_image(path: String) -> AppResult<PreviewImage> {
    let raw = path.trim();
    reject_non_local_preview_path(raw)?;
    let cleaned = paths::strip_verbatim(raw);
    let path = PathBuf::from(&cleaned);
    if !path.is_absolute() {
        return Err(AppError::Path(format!(
            "预览图片必须使用绝对路径: {cleaned}"
        )));
    }

    let metadata = match fs::metadata(&path) {
        Ok(metadata) => metadata,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return Err(AppError::NotFound(cleaned));
        }
        Err(err) => return Err(AppError::Io(err)),
    };
    if !metadata.is_file() {
        return Err(AppError::Path(format!(
            "预览图片路径不是文件: {}",
            path.display()
        )));
    }

    const MAX_IMAGE_BYTES: u64 = 20 * 1024 * 1024;
    if metadata.len() > MAX_IMAGE_BYTES {
        return Err(AppError::Other("预览图片不能超过 20 MiB".into()));
    }
    let mut file = fs::File::open(&path)?;
    let mut bytes = Vec::new();
    file.by_ref().take(12).read_to_end(&mut bytes)?;
    let mime = preview_image_mime(&bytes).ok_or_else(|| {
        AppError::Other(format!(
            "不支持的图片格式: {}（仅支持 PNG、JPEG、GIF、WebP）",
            path.display()
        ))
    })?;
    file.take(MAX_IMAGE_BYTES + 1 - bytes.len() as u64)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_IMAGE_BYTES {
        return Err(AppError::Other("预览图片不能超过 20 MiB".into()));
    }
    let encoded = BASE64_STANDARD.encode(bytes);
    Ok(PreviewImage {
        data_url: format!("data:{mime};base64,{encoded}"),
        mime: mime.to_string(),
    })
}

fn reject_non_local_preview_path(path: &str) -> AppResult<()> {
    let lower = path.to_ascii_lowercase();
    if has_url_scheme(path) {
        return Err(AppError::Path(format!(
            "预览图片路径必须是本地文件，不能使用 URL 或 data URL: {path}"
        )));
    }
    if path.starts_with(r"\\")
        || path.starts_with("//")
        || lower.starts_with(r"\??\")
        || lower.starts_with(r"\device\")
    {
        return Err(AppError::Path(format!(
            "预览图片不支持 UNC 或设备路径: {path}"
        )));
    }
    Ok(())
}

fn has_url_scheme(path: &str) -> bool {
    let Some(colon) = path.find(':') else {
        return false;
    };
    if colon == 1 && path.as_bytes()[0].is_ascii_alphabetic() {
        return false;
    }
    colon > 0
        && path[..colon].bytes().enumerate().all(|(index, byte)| {
            byte.is_ascii_alphabetic()
                || (index > 0 && (byte.is_ascii_digit() || matches!(byte, b'+' | b'-' | b'.')))
        })
}

fn preview_image_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some("image/png");
    }
    if bytes.starts_with(b"\xff\xd8\xff") {
        return Some("image/jpeg");
    }
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        return Some("image/gif");
    }
    if bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP" {
        return Some("image/webp");
    }
    None
}

#[cfg_attr(feature = "desktop", tauri::command)]
pub fn reveal_cwd(cwd: String) -> AppResult<()> {
    let cleaned = paths::strip_verbatim(&cwd);
    let path = PathBuf::from(&cleaned);
    if !path.exists() {
        return Err(AppError::NotFound(cleaned));
    }
    #[cfg(target_os = "windows")]
    {
        Command::new("explorer")
            .arg(&path)
            .spawn()
            .map_err(AppError::Io)?;
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(&path)
            .spawn()
            .map_err(AppError::Io)?;
    }
    #[cfg(target_os = "linux")]
    {
        Command::new("xdg-open")
            .arg(&path)
            .spawn()
            .map_err(AppError::Io)?;
    }
    Ok(())
}

#[cfg_attr(feature = "desktop", tauri::command)]
pub fn open_latest_release_page() -> AppResult<()> {
    open_external("https://github.com/Escape-Earth/cc-sessions/releases/latest")
}

#[cfg_attr(feature = "desktop", tauri::command)]
pub fn open_repository_page() -> AppResult<()> {
    open_external("https://github.com/Escape-Earth/cc-sessions")
}

fn open_external(url: &str) -> AppResult<()> {
    #[cfg(target_os = "windows")]
    {
        Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", url])
            .spawn()
            .map_err(AppError::Io)?;
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(url)
            .spawn()
            .map_err(AppError::Io)?;
    }
    #[cfg(target_os = "linux")]
    {
        Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map_err(AppError::Io)?;
    }
    Ok(())
}

/// 续聊命令模板可用的会话字段。空模板会换成当前系统的内置默认命令。
#[derive(Debug, Clone, Default)]
pub struct ResumeFields {
    pub provider: String,
    pub session_id: String,
    pub session_key: String,
    pub cwd: String,
    pub title: String,
    pub model: String,
    pub git_branch: String,
    pub rollout_path: String,
    pub cwd_display: String,
    pub source: String,
    pub first_user_message: String,
    pub agent_nickname: String,
    pub agent_role: String,
}

pub fn default_resume_template(provider: &str) -> &'static str {
    match provider {
        "claude" => {
            #[cfg(target_os = "windows")]
            {
                "Set-Location -LiteralPath ${SESSION_PATH}; claude --resume ${SESSION_ID}"
            }
            #[cfg(not(target_os = "windows"))]
            {
                "cd -- ${SESSION_PATH} && claude --resume ${SESSION_ID}"
            }
        }
        "opencode" => "opencode --session ${SESSION_ID}",
        "cursor" | "cursor-agent" => "cursor-agent --resume ${SESSION_ID}",
        "antigravity" => "agy --conversation ${SESSION_ID}",
        _ => "codex resume ${SESSION_ID}",
    }
}

pub fn claude_resume_command(session_id: &str, cwd: Option<&str>) -> String {
    render_resume_command(
        "",
        &ResumeFields {
            provider: "claude".into(),
            session_id: session_id.into(),
            cwd: cwd.unwrap_or("").into(),
            ..ResumeFields::default()
        },
        Some(true),
    )
    .unwrap_or_default()
}

pub fn resume_command_text(
    provider: Option<String>,
    session_id: String,
    cwd: Option<String>,
) -> AppResult<String> {
    let provider = provider.unwrap_or_else(|| "codex".to_string());
    render_resume_command(
        "",
        &ResumeFields {
            provider,
            session_id,
            cwd: cwd.unwrap_or_default(),
            ..ResumeFields::default()
        },
        None,
    )
}

/// `available` 为 `Some(false)` 时不生成命令。Cursor IDE 会话没有命令行入口，调用方传 false。
pub fn render_resume_command(
    template: &str,
    fields: &ResumeFields,
    available: Option<bool>,
) -> AppResult<String> {
    let provider = fields.provider.as_str();
    if available == Some(false) || (available.is_none() && provider == "cursor") {
        return Ok(String::new());
    }
    validate_resume_arguments(
        &fields.session_id,
        Some(fields.cwd.as_str()).filter(|value| !value.is_empty()),
    )?;
    let template = template.trim();
    let template = if template.is_empty() {
        default_resume_template(provider)
    } else {
        template
    };
    if !matches!(
        provider,
        "codex" | "claude" | "opencode" | "cursor" | "cursor-agent" | "antigravity"
    ) {
        return Err(AppError::Other(format!("不支持的 provider: {provider}")));
    }
    let cwd = paths::strip_verbatim(&fields.cwd);
    let cwd = cwd.trim();
    if provider == "claude" && cwd.is_empty() && template == default_resume_template("claude") {
        return Ok(format!("claude --resume {}", fields.session_id));
    }
    Ok(substitute_resume_template(template, fields, cwd))
}

fn substitute_resume_template(template: &str, fields: &ResumeFields, cwd: &str) -> String {
    let session_key = if fields.session_key.is_empty() {
        fields.session_id.as_str()
    } else {
        fields.session_key.as_str()
    };
    let file = paths::strip_verbatim(&fields.rollout_path);
    let values = [
        ("SESSION_ID", plain(&fields.session_id)),
        ("SESSION_KEY", plain(session_key)),
        ("SESSION_PATH", quote_native(cwd)),
        ("SESSION_PATH_RAW", plain(cwd)),
        ("SESSION_PATH_PS", quote_powershell(cwd)),
        ("SESSION_PATH_SH", quote_posix(cwd)),
        ("SESSION_TITLE", plain(&fields.title)),
        ("SESSION_TITLE_PS", quote_powershell(&fields.title)),
        ("SESSION_TITLE_SH", quote_posix(&fields.title)),
        ("SESSION_FILE", quote_native(&file)),
        ("SESSION_FILE_RAW", plain(&file)),
        ("SESSION_FILE_PS", quote_powershell(&file)),
        ("SESSION_FILE_SH", quote_posix(&file)),
        ("CWD_NAME", plain(&fields.cwd_display)),
        ("PROVIDER", plain(&fields.provider)),
        ("MODEL", plain(&fields.model)),
        ("GIT_BRANCH", plain(&fields.git_branch)),
        ("SOURCE", plain(&fields.source)),
        ("FIRST_PROMPT", plain(&fields.first_user_message)),
        (
            "FIRST_PROMPT_PS",
            quote_powershell(&fields.first_user_message),
        ),
        ("FIRST_PROMPT_SH", quote_posix(&fields.first_user_message)),
        ("AGENT_NAME", plain(&fields.agent_nickname)),
        ("AGENT_ROLE", plain(&fields.agent_role)),
    ];

    let mut out = String::with_capacity(template.len());
    let chars: Vec<char> = template.chars().collect();
    let mut index = 0;
    while index < chars.len() {
        if chars[index] == '$' && chars.get(index + 1) == Some(&'$') {
            out.push('$');
            index += 2;
            continue;
        }
        if chars[index] == '$' && chars.get(index + 1) == Some(&'{') {
            let start = index + 2;
            if let Some(end) = chars[start..].iter().position(|ch| *ch == '}') {
                let name: String = chars[start..start + end].iter().collect();
                if let Some((_, value)) = values.iter().find(|(key, _)| *key == name) {
                    out.push_str(value);
                    index = start + end + 1;
                    continue;
                }
            }
        }
        out.push(chars[index]);
        index += 1;
    }
    out
}

fn plain(value: &str) -> String {
    value
        .chars()
        .map(|ch| if ch.is_control() { ' ' } else { ch })
        .collect()
}

fn quote_powershell(value: &str) -> String {
    format!("'{}'", plain(value).replace('\'', "''"))
}

fn quote_posix(value: &str) -> String {
    format!("'{}'", plain(value).replace('\'', "'\"'\"'"))
}

fn quote_native(value: &str) -> String {
    #[cfg(target_os = "windows")]
    {
        quote_powershell(value)
    }
    #[cfg(not(target_os = "windows"))]
    {
        quote_posix(value)
    }
}

fn validate_resume_arguments(session_id: &str, cwd: Option<&str>) -> AppResult<()> {
    if !session_id
        .as_bytes()
        .first()
        .is_some_and(u8::is_ascii_alphanumeric)
        || !session_id
            .bytes()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, b'-' | b'_'))
        || cwd.is_some_and(|value| value.chars().any(char::is_control))
    {
        return Err(AppError::Other(
            "续聊参数无效：会话 ID 只能包含字母、数字、短横线和下划线，目录不能包含控制字符".into(),
        ));
    }
    Ok(())
}

pub(crate) fn session_resume_command(provider: &str, session_id: &str) -> String {
    if provider == "cursor-agent" {
        return if validate_resume_arguments(session_id, None).is_ok() {
            format!("cursor-agent --resume {session_id}")
        } else {
            String::new()
        };
    }
    resume_command_text(Some(provider.into()), session_id.into(), None).unwrap_or_default()
}

#[cfg(feature = "desktop")]
#[tauri::command]
pub fn copy_resume_command(
    app: tauri::AppHandle,
    provider: Option<String>,
    session_id: String,
    cwd: Option<String>,
    session_key: Option<String>,
    title: Option<String>,
    model: Option<String>,
    git_branch: Option<String>,
    rollout_path: Option<String>,
    cwd_display: Option<String>,
    source: Option<String>,
    first_user_message: Option<String>,
    agent_nickname: Option<String>,
    agent_role: Option<String>,
    available: Option<bool>,
) -> AppResult<String> {
    let provider = provider.unwrap_or_else(|| "codex".to_string());
    let template = crate::settings::get_settings(app.clone())?
        .resume_commands
        .for_provider(&provider)
        .to_string();
    let text = render_resume_command(
        &template,
        &ResumeFields {
            provider,
            session_id,
            session_key: session_key.unwrap_or_default(),
            cwd: cwd.unwrap_or_default(),
            title: title.unwrap_or_default(),
            model: model.unwrap_or_default(),
            git_branch: git_branch.unwrap_or_default(),
            rollout_path: rollout_path.unwrap_or_default(),
            cwd_display: cwd_display.unwrap_or_default(),
            source: source.unwrap_or_default(),
            first_user_message: first_user_message.unwrap_or_default(),
            agent_nickname: agent_nickname.unwrap_or_default(),
            agent_role: agent_role.unwrap_or_default(),
        },
        available,
    )?;
    app.clipboard()
        .write_text(text.clone())
        .map_err(|e| AppError::Other(e.to_string()))?;
    Ok(text)
}

#[cfg(test)]
mod tests {
    #[test]
    fn review_preview_image_rejects_oversized_file() {
        let root = TestDir::new();
        let path = root.path().join("oversized.png");
        fs::File::create(&path)
            .unwrap()
            .set_len(20 * 1024 * 1024 + 1)
            .unwrap();
        assert!(read_preview_image(path.to_string_lossy().into_owned())
            .unwrap_err()
            .to_string()
            .contains("20 MiB"));
    }
    #[test]
    fn review_resume_rejects_shell_syntax_and_controls() {
        for provider in ["codex", "claude", "opencode", "antigravity"] {
            for id in [
                "",
                "--help",
                "id; echo injected",
                "$(whoami)",
                "id\nnext",
                "a'b",
                "a\"b",
            ] {
                assert!(
                    resume_command_text(Some(provider.into()), id.into(), None).is_err(),
                    "{provider}: {id:?}"
                );
            }
        }
        assert!(resume_command_text(
            Some("claude".into()),
            "valid-id".into(),
            Some("project\nnext".into())
        )
        .is_err());
    }

    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::{
        claude_resume_command, read_preview_image, render_resume_command, resume_command_text,
        ResumeFields,
    };

    struct TestDir(PathBuf);

    impl TestDir {
        fn new() -> Self {
            let suffix = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("system clock is after Unix epoch")
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "cc-sessions-preview-image-{}-{suffix}",
                std::process::id()
            ));
            fs::create_dir_all(&path).expect("create test directory");
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn reads_supported_images_by_magic_bytes() {
        let dir = TestDir::new();
        let cases: [(&str, &[u8], &str, &str); 4] = [
            (
                "image.txt",
                b"\x89PNG\r\n\x1a\ncontent",
                "image/png",
                "iVBORw0KGgpjb250ZW50",
            ),
            (
                "image.bin",
                b"\xff\xd8\xff\xe0content",
                "image/jpeg",
                "/9j/4GNvbnRlbnQ=",
            ),
            (
                "image.data",
                b"GIF89acontent",
                "image/gif",
                "R0lGODlhY29udGVudA==",
            ),
            (
                "image.unknown",
                b"RIFF\x07\x00\x00\x00WEBPcontent",
                "image/webp",
                "UklGRgcAAABXRUJQY29udGVudA==",
            ),
        ];

        for (name, bytes, mime, encoded) in cases {
            let path = dir.path().join(name);
            fs::write(&path, bytes).expect("write fixture");

            let image = read_preview_image(path.to_string_lossy().into_owned())
                .expect("supported image should load");

            assert_eq!(image.mime, mime);
            assert_eq!(image.data_url, format!("data:{mime};base64,{encoded}"));
        }
    }

    #[test]
    fn rejects_relative_missing_directory_and_unsupported_paths() {
        let relative = read_preview_image("relative.png".to_string())
            .expect_err("relative paths must be rejected");
        assert!(relative.to_string().contains("绝对路径"));

        for unsafe_path in [
            "https://example.com/image.png",
            "ftp://example.com/image.png",
            "file:///C:/Temp/image.png",
            "data:image/png;base64,AAAA",
            r"\\server\share\image.png",
            r"\\?\C:\Temp\image.png",
            r"\\.\PhysicalDrive0",
        ] {
            let error = read_preview_image(unsafe_path.to_string())
                .expect_err("URLs, UNC paths, and device paths must be rejected");
            assert!(
                error.to_string().contains("不能使用 URL")
                    || error.to_string().contains("UNC 或设备路径")
            );
        }

        let dir = TestDir::new();
        let missing = read_preview_image(
            dir.path()
                .join("missing.png")
                .to_string_lossy()
                .into_owned(),
        )
        .expect_err("missing paths must be rejected");
        assert!(missing.to_string().contains("not found"));

        let directory = read_preview_image(dir.path().to_string_lossy().into_owned())
            .expect_err("directories must be rejected");
        assert!(directory.to_string().contains("不是文件"));

        let svg_path = dir.path().join("unsafe.svg");
        fs::write(
            &svg_path,
            b"<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>",
        )
        .expect("write SVG fixture");
        let unsupported = read_preview_image(svg_path.to_string_lossy().into_owned())
            .expect_err("SVG must be rejected");
        assert!(unsupported.to_string().contains("不支持的图片格式"));
    }

    #[test]
    fn claude_resume_command_changes_to_the_session_project() {
        let command = claude_resume_command(
            "019f8e89-c687-7ce5-9e82-5434fcc9f133",
            Some("F:\\demo\\it's-project"),
        );

        #[cfg(target_os = "windows")]
        assert_eq!(
            command,
            "Set-Location -LiteralPath 'F:\\demo\\it''s-project'; claude --resume 019f8e89-c687-7ce5-9e82-5434fcc9f133"
        );
        #[cfg(not(target_os = "windows"))]
        assert_eq!(
            command,
            "cd -- 'F:\\demo\\it'\"'\"'s-project' && claude --resume 019f8e89-c687-7ce5-9e82-5434fcc9f133"
        );
    }

    #[test]
    fn custom_resume_template_replaces_known_variables_and_keeps_the_default() {
        let fields = ResumeFields {
            provider: "claude".into(),
            session_id: "019f8e89-c687-7ce5-9e82-5434fcc9f133".into(),
            cwd: r"F:\demo\it's-project".into(),
            title: "标题\n下一行".into(),
            model: "claude-sonnet".into(),
            cwd_display: "it's-project".into(),
            ..ResumeFields::default()
        };
        let rendered = render_resume_command("", &fields, Some(true)).expect("default template");
        assert_eq!(
            rendered,
            claude_resume_command(&fields.session_id, Some(&fields.cwd))
        );

        let custom = render_resume_command(
            "claude --resume ${SESSION_ID} --model ${MODEL} --dir ${SESSION_PATH_RAW} --title ${SESSION_TITLE} $${SESSION_ID} ${UNKNOWN}",
            &fields,
            Some(true),
        )
        .expect("custom template");
        assert_eq!(
            custom,
            "claude --resume 019f8e89-c687-7ce5-9e82-5434fcc9f133 --model claude-sonnet --dir F:\\demo\\it's-project --title 标题 下一行 ${SESSION_ID} ${UNKNOWN}"
        );
        assert!(render_resume_command(
            "cursor-agent --resume ${SESSION_ID}",
            &ResumeFields {
                provider: "cursor".into(),
                session_id: "agent-1".into(),
                ..ResumeFields::default()
            },
            Some(false)
        )
        .unwrap()
        .is_empty());
    }

    #[test]
    fn opencode_resume_command_uses_session_flag() {
        assert_eq!(
            resume_command_text(Some("opencode".into()), "ses_test".into(), None)
                .expect("OpenCode resume command"),
            "opencode --session ses_test"
        );
    }
}
