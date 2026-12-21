use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// `.env`/环境变量中的禅道服务器地址；优先于 `config.toml`。
pub const ENV_SERVER: &str = "ZENTAO_SERVER";
/// 禅道服务器地址的兼容别名；`ZENTAO_SERVER` 未设置时生效。
pub const ENV_SERVER_ALIAS: &str = "ZENTAO_URL";
/// `.env`/环境变量中的登录账号；优先于 `config.toml`。
pub const ENV_ACCOUNT: &str = "ZENTAO_ACCOUNT";
/// `.env`/环境变量中的登录密码；优先于 `config.toml`。
pub const ENV_PASSWORD: &str = "ZENTAO_PASSWORD";

/// 单个 profile 配置。密码为可选字段：显式设置后才写入 config.toml，
/// 未设置则保持 None（不落盘）。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Profile {
    pub server: String,
    pub account: String,
    #[serde(default)]
    pub timeout_seconds: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
}

/// 应用配置。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub default_profile: String,
    #[serde(default)]
    pub profiles: HashMap<String, Profile>,
}

impl Config {
    pub fn load<P: AsRef<Path>>(path: P) -> anyhow::Result<Self> {
        let path = path.as_ref();
        if !path.exists() {
            return Ok(Self::default());
        }
        let content = std::fs::read_to_string(path)?;
        let config: Self = toml::from_str(&content)?;
        Ok(config)
    }

    pub fn save<P: AsRef<Path>>(&self, path: P) -> anyhow::Result<()> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let content = toml::to_string_pretty(self)?;
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, content)?;
        std::fs::rename(&tmp, path)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perm = std::fs::metadata(path)?.permissions();
            perm.set_mode(0o600);
            std::fs::set_permissions(path, perm)?;
        }
        Ok(())
    }

    pub fn config_dir() -> PathBuf {
        // 测试和临时环境可通过 ZENTAO_CLI_HOME 覆盖配置目录。
        if let Ok(dir) = std::env::var("ZENTAO_CLI_HOME") {
            if !dir.is_empty() {
                return PathBuf::from(dir);
            }
        }
        directories::ProjectDirs::from("com", "example", "zentao-cli")
            .map(|d| d.config_dir().to_path_buf())
            .unwrap_or_else(|| PathBuf::from(".zentao-cli"))
    }

    pub fn config_path() -> PathBuf {
        Self::config_dir().join("config.toml")
    }

    /// 返回合并 `.env` / 环境变量覆盖后的 profile。
    ///
    /// 覆盖规则：`ZENTAO_SERVER`（别名 `ZENTAO_URL`）、`ZENTAO_ACCOUNT`、`ZENTAO_PASSWORD`
    /// 非空时覆盖 `config.toml` 中当前 profile 的对应字段；环境变量优先于 `.env`，
    /// `.env` 由启动时加载到进程环境。其余字段继续使用 `config.toml`。
    pub fn effective_profile(&self, profile: &str) -> Profile {
        self.effective_profile_with(profile, |key| std::env::var(key).ok())
    }

    fn effective_profile_with<F>(&self, profile: &str, get: F) -> Profile
    where
        F: Fn(&str) -> Option<String>,
    {
        let mut effective = self.profiles.get(profile).cloned().unwrap_or_default();
        if let Some(server) =
            nonempty_trimmed(&get, ENV_SERVER).or_else(|| nonempty_trimmed(&get, ENV_SERVER_ALIAS))
        {
            effective.server = server.trim_end_matches('/').to_string();
        }
        if let Some(account) = nonempty_trimmed(&get, ENV_ACCOUNT) {
            effective.account = account;
        }
        if let Some(password) = get(ENV_PASSWORD).filter(|value| !value.is_empty()) {
            effective.password = Some(password);
        }
        effective
    }
}

fn nonempty_trimmed<F>(get: &F, key: &str) -> Option<String>
where
    F: Fn(&str) -> Option<String>,
{
    get(key)
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn config_roundtrip_preserves_fields() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("config.toml");

        let mut config = Config {
            default_profile: "default".to_string(),
            profiles: std::collections::HashMap::new(),
        };
        let profile = Profile {
            server: "https://x.com".into(),
            account: "demo-user".into(),
            timeout_seconds: 60,
            password: None,
        };
        config.profiles.insert("default".into(), profile);

        config.save(&path).unwrap();
        let loaded = Config::load(&path).unwrap();

        assert_eq!(loaded.default_profile, "default");
        let p = loaded.profiles.get("default").unwrap();
        assert_eq!(p.server, "https://x.com");
        assert_eq!(p.account, "demo-user");
        assert_eq!(p.timeout_seconds, 60);
    }

    #[test]
    fn load_missing_file_returns_default() {
        let dir = TempDir::new().unwrap();
        let loaded = Config::load(dir.path().join("nope.toml")).unwrap();
        assert!(loaded.profiles.is_empty());
        assert!(loaded.default_profile.is_empty());
    }

    #[test]
    fn load_missing_timeout_defaults_to_zero() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, "default_profile = \"default\"\n\n[profiles.default]\nserver = \"x\"\naccount = \"a\"\n")
            .unwrap();
        let loaded = Config::load(&path).unwrap();
        assert_eq!(loaded.profiles["default"].timeout_seconds, 0);
    }

    #[test]
    fn password_roundtrip_and_absent_defaults_to_none() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("config.toml");

        let mut config = Config {
            default_profile: "default".to_string(),
            profiles: std::collections::HashMap::new(),
        };
        let mut profile = Profile {
            server: "https://x.com".into(),
            account: "demo-user".into(),
            timeout_seconds: 60,
            password: None,
        };
        profile.password = Some("secret".to_string());
        config.profiles.insert("default".into(), profile);

        config.save(&path).unwrap();
        let loaded = Config::load(&path).unwrap();
        assert_eq!(
            loaded.profiles["default"].password.as_deref(),
            Some("secret")
        );

        // 旧配置无 password 字段时解析为 None
        let legacy = dir.path().join("legacy.toml");
        std::fs::write(&legacy, "default_profile = \"default\"\n\n[profiles.default]\nserver = \"x\"\naccount = \"a\"\n").unwrap();
        let loaded_legacy = Config::load(&legacy).unwrap();
        assert_eq!(loaded_legacy.profiles["default"].password, None);
    }

    #[cfg(unix)]
    #[test]
    fn save_sets_config_file_mode_0600() {
        use std::os::unix::fs::PermissionsExt;

        let dir = TempDir::new().unwrap();
        let path = dir.path().join("config.toml");
        Config::default().save(&path).unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn effective_profile_applies_env_overrides() {
        let mut config = Config::default();
        config.profiles.insert(
            "default".into(),
            Profile {
                server: "https://config.example".into(),
                account: "config-user".into(),
                timeout_seconds: 60,
                password: Some("config-secret".into()),
            },
        );
        let values = HashMap::from([
            (ENV_SERVER, " https://env.example/ "),
            (ENV_ACCOUNT, "env-user"),
            (ENV_PASSWORD, "env-secret"),
        ]);

        let effective = config.effective_profile_with("default", |key| {
            values.get(key).map(|value| (*value).to_string())
        });

        assert_eq!(effective.server, "https://env.example");
        assert_eq!(effective.account, "env-user");
        assert_eq!(effective.password.as_deref(), Some("env-secret"));
        assert_eq!(effective.timeout_seconds, 60);
    }

    #[test]
    fn effective_profile_ignores_empty_env_and_falls_back_to_config() {
        let mut config = Config::default();
        config.profiles.insert(
            "default".into(),
            Profile {
                server: "https://config.example".into(),
                account: "config-user".into(),
                timeout_seconds: 0,
                password: Some("config-secret".into()),
            },
        );
        let values = HashMap::from([(ENV_SERVER, "  "), (ENV_ACCOUNT, ""), (ENV_PASSWORD, "")]);

        let effective = config.effective_profile_with("default", |key| {
            values.get(key).map(|value| (*value).to_string())
        });

        assert_eq!(effective.server, "https://config.example");
        assert_eq!(effective.account, "config-user");
        assert_eq!(effective.password.as_deref(), Some("config-secret"));
    }

    #[test]
    fn effective_profile_accepts_url_alias_and_creates_missing_profile() {
        let config = Config::default();
        let values = HashMap::from([(ENV_SERVER_ALIAS, "https://url.example/")]);

        let effective = config.effective_profile_with("custom", |key| {
            values.get(key).map(|value| (*value).to_string())
        });

        assert_eq!(effective.server, "https://url.example");
        assert!(effective.account.is_empty());
        assert_eq!(effective.password, None);
    }
}
