//! `.env` 凭据文件发现与加载。
//!
//! 查找顺序：`--env-file` > 环境变量 `ZENTAO_CLI_ENV_FILE` > 当前目录及其父目录中最近的 `.env`。
//! 已存在的环境变量保持不变，因此命令行/环境变量优先于 `.env`。
//! 只加载 `ZENTAO_` 前缀的变量，项目 `.env` 中其他变量（可能使用非 dotenv 语法）不会影响 CLI。

use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Context, Result};

/// 指定 `.env` 文件路径的环境变量。
pub const ENV_FILE_VAR: &str = "ZENTAO_CLI_ENV_FILE";

/// 加载 `.env` 文件到进程环境，返回实际使用的文件路径；未找到时返回 `None`。
///
/// 显式指定的文件不存在、不可读或解析失败时返回错误；自动查找未找到 `.env` 不算错误。
/// 环境中已存在的变量不会被 `.env` 覆盖。
///
/// # Errors
///
/// 当前目录无法读取、显式指定的文件不存在或不是文件，或 `.env` 解析失败时返回错误。
pub fn load(explicit: Option<&Path>) -> Result<Option<PathBuf>> {
    let path = match explicit {
        Some(path) => {
            if path.as_os_str().is_empty() {
                bail!("--env-file 不能为空");
            }
            Some(path.to_path_buf())
        }
        None => match std::env::var(ENV_FILE_VAR) {
            Ok(value) if !value.trim().is_empty() => Some(PathBuf::from(value.trim())),
            _ => find_dotenv()?,
        },
    };
    let Some(path) = path else {
        return Ok(None);
    };
    if !path.is_file() {
        bail!("指定的 .env 文件不存在或不是文件: {}", path.display());
    }
    let content = std::fs::read_to_string(&path)
        .with_context(|| format!("读取 .env 失败: {}", path.display()))?;
    let filtered = filter_zentao_lines(&content);
    if let Err(error) = dotenvy::from_read(filtered.as_bytes()) {
        // dotenv 的解析错误会带回原行内容；密码等凭据可能在其中，因此只报告位置。
        let detail = match error {
            dotenvy::Error::LineParse(_, index) => format!("ZENTAO_* 赋值语法错误（位置 {index}）"),
            other => other.to_string(),
        };
        return Err(anyhow!(
            "解析 .env 失败: {}: {detail}（为避免泄露凭据，不回显原行）",
            path.display()
        ));
    }
    Ok(Some(path))
}

/// 从当前目录向上查找最近的 `.env` 文件。
fn find_dotenv() -> Result<Option<PathBuf>> {
    let cwd = std::env::current_dir().context("获取当前工作目录失败")?;
    Ok(find_dotenv_from(&cwd))
}

/// 从给定目录向上查找最近的 `.env` 文件。
fn find_dotenv_from(start: &Path) -> Option<PathBuf> {
    start
        .ancestors()
        .map(|dir| dir.join(".env"))
        .find(|candidate| candidate.is_file())
}

/// 只保留 `ZENTAO_` 前缀变量的赋值行。
///
/// 项目 `.env` 可能同时保存其他工具的凭据或含空格/分号的原始值；这些行不属于
/// zentao-cli，若交给 dotenv 解析器会因语法不兼容而失败，因此先过滤再解析。
fn filter_zentao_lines(content: &str) -> String {
    content
        .lines()
        .filter(|line| is_zentao_assignment(line))
        .collect::<Vec<_>>()
        .join("\n")
}

fn is_zentao_assignment(line: &str) -> bool {
    let trimmed = line.trim_start();
    let rest = trimmed.strip_prefix("export ").unwrap_or(trimmed);
    let Some((key, _)) = rest.split_once('=') else {
        return false;
    };
    let key = key.trim();
    key.starts_with("ZENTAO_")
        && key
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '.')
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn finds_nearest_dotenv_from_child_directory() {
        let root = TempDir::new().unwrap();
        let nested = root.path().join("a/b");
        fs::create_dir_all(&nested).unwrap();
        fs::write(root.path().join(".env"), "X=1\n").unwrap();

        assert_eq!(find_dotenv_from(&nested), Some(root.path().join(".env")));
    }

    #[test]
    fn nearest_dotenv_wins() {
        let root = TempDir::new().unwrap();
        let nested = root.path().join("a");
        fs::create_dir_all(&nested).unwrap();
        fs::write(root.path().join(".env"), "X=1\n").unwrap();
        fs::write(nested.join(".env"), "X=2\n").unwrap();

        assert_eq!(find_dotenv_from(&nested), Some(nested.join(".env")));
    }

    #[test]
    fn missing_explicit_file_is_an_error() {
        let dir = TempDir::new().unwrap();
        let missing = dir.path().join("missing.env");

        let error = load(Some(&missing)).unwrap_err();

        assert!(error.to_string().contains("不存在"));
    }

    #[test]
    fn explicit_file_loads_without_overriding_existing_env() {
        const KEY: &str = "ZENTAO_CLI_TEST_ENV_LOAD";
        let dir = TempDir::new().unwrap();
        let path = dir.path().join(".env");
        fs::write(
            &path,
            "LANHU_TOKEN=unquoted values; with spaces; and = signs\nZENTAO_CLI_TEST_ENV_LOAD=from-file\nZENTAO_CLI_TEST_ENV_LOAD=second\n",
        )
        .unwrap();
        // 该变量名仅用于本测试，避免与其他测试并行时相互影响。
        std::env::remove_var(KEY);

        let loaded = load(Some(&path)).unwrap();

        assert_eq!(loaded, Some(path));
        assert_eq!(std::env::var(KEY).as_deref(), Ok("from-file"));
        std::env::remove_var(KEY);
    }

    #[test]
    fn filter_keeps_only_zentao_assignments() {
        let content = "LANHU_TOKEN=unquoted values; with spaces\n# comment\nZENTAO_SERVER=https://env.example\nexport ZENTAO_ACCOUNT=env-user\nexport ZENTAO_PASSWORD='p#w'\nOTHER=1\n";

        let filtered = filter_zentao_lines(content);

        assert_eq!(
            filtered,
            "ZENTAO_SERVER=https://env.example\nexport ZENTAO_ACCOUNT=env-user\nexport ZENTAO_PASSWORD='p#w'"
        );
    }
}
