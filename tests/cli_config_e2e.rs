//! config 子命令端到端测试：path/show/set/init 在隔离配置目录下运行。

use std::fs;

use assert_cmd::Command;
use predicates::prelude::PredicateBooleanExt;
use tempfile::TempDir;

fn zentao(home: &TempDir) -> Command {
    let mut cmd = Command::cargo_bin("zentao-cli").unwrap();
    cmd.env("ZENTAO_CLI_HOME", home.path());
    cmd.current_dir(home.path());
    for key in [
        "ZENTAO_CLI_ENV_FILE",
        "ZENTAO_SERVER",
        "ZENTAO_URL",
        "ZENTAO_ACCOUNT",
        "ZENTAO_PASSWORD",
    ] {
        cmd.env_remove(key);
    }
    cmd
}

#[test]
fn config_path_prints_config_file_location() {
    let home = TempDir::new().unwrap();
    zentao(&home)
        .args(["config", "path"])
        .assert()
        .success()
        .stdout(predicates::str::contains("config.toml"));
}

#[test]
fn config_init_creates_template_once() {
    let home = TempDir::new().unwrap();
    zentao(&home)
        .args(["config", "init"])
        .assert()
        .success()
        .stdout(predicates::str::contains("已初始化"));
    zentao(&home)
        .args(["config", "init"])
        .assert()
        .success()
        .stdout(predicates::str::contains("已存在"));
    assert!(home.path().join("config.toml").exists());
}

#[test]
fn config_set_and_show_roundtrip() {
    let home = TempDir::new().unwrap();
    zentao(&home)
        .args(["config", "set", "server", "https://x.com/"])
        .assert()
        .success();
    zentao(&home)
        .args(["config", "set", "account", "demo-user"])
        .assert()
        .success();
    zentao(&home)
        .args(["config", "set", "timeout", "60"])
        .assert()
        .success();

    zentao(&home)
        .args(["config", "show", "--format", "json"])
        .assert()
        .success()
        .stdout(predicates::str::contains("\"server\": \"https://x.com\""))
        .stdout(predicates::str::contains("\"account\": \"demo-user\""))
        .stdout(predicates::str::contains("\"timeout_seconds\": 60"));
}

#[test]
fn config_set_rejects_unknown_key() {
    let home = TempDir::new().unwrap();
    zentao(&home)
        .args(["config", "set", "foo", "x"])
        .assert()
        .code(6)
        .stderr(predicates::str::contains("不支持的配置键"));
}

#[test]
fn config_set_password_show_masks_and_clear() {
    let home = TempDir::new().unwrap();
    zentao(&home)
        .args(["config", "set", "password", "s3cret"])
        .assert()
        .success()
        .stdout(predicates::str::contains("****"));

    // show 只输出掩码，不泄露明文
    zentao(&home)
        .args(["config", "show", "--format", "json"])
        .assert()
        .success()
        .stdout(predicates::str::contains("\"password\": \"****\""))
        .stdout(predicates::str::contains("s3cret").not());

    // 空串清除
    zentao(&home)
        .args(["config", "set", "password", ""])
        .assert()
        .success()
        .stdout(predicates::str::contains("已清除"));

    zentao(&home)
        .args(["config", "show", "--format", "json"])
        .assert()
        .success()
        .stdout(predicates::str::contains("\"password\": \"\""));
}

#[test]
fn config_set_rejects_invalid_timeout() {
    let home = TempDir::new().unwrap();
    zentao(&home)
        .args(["config", "set", "timeout", "abc"])
        .assert()
        .code(6)
        .stderr(predicates::str::contains("非负整数"));
}

#[test]
fn dotenv_auto_discovered_and_overrides_config() {
    let home = TempDir::new().unwrap();
    fs::write(
        home.path().join("config.toml"),
        "default_profile = \"default\"\n\n[profiles.default]\nserver = \"https://config.example\"\naccount = \"config-user\"\ntimeout_seconds = 60\npassword = \"config-secret\"\n",
    )
    .unwrap();
    fs::write(
        home.path().join(".env"),
        "ZENTAO_SERVER=https://env.example/\nZENTAO_ACCOUNT=env-user\nZENTAO_PASSWORD=env-secret\n",
    )
    .unwrap();

    zentao(&home)
        .args(["config", "show", "--format", "json"])
        .assert()
        .success()
        .stdout(predicates::str::contains(
            "\"server\": \"https://env.example\"",
        ))
        .stdout(predicates::str::contains("\"account\": \"env-user\""))
        .stdout(predicates::str::contains("\"password\": \"****\""))
        .stdout(predicates::str::contains("\"env_file\": \""))
        .stdout(predicates::str::contains(".env\""))
        .stdout(predicates::str::contains("config-user").not())
        .stdout(predicates::str::contains("config-secret").not());
}

#[test]
fn dotenv_is_discovered_from_parent_directory() {
    let project = TempDir::new().unwrap();
    let nested = project.path().join("code").join("sub");
    fs::create_dir_all(&nested).unwrap();
    fs::write(
        project.path().join(".env"),
        "ZENTAO_SERVER=https://parent.example\nZENTAO_ACCOUNT=parent-user\nZENTAO_PASSWORD=parent-secret\n",
    )
    .unwrap();
    let home = TempDir::new().unwrap();

    zentao(&home)
        .current_dir(&nested)
        .args(["config", "show", "--format", "json"])
        .assert()
        .success()
        .stdout(predicates::str::contains(
            "\"server\": \"https://parent.example\"",
        ))
        .stdout(predicates::str::contains("\"account\": \"parent-user\""))
        .stdout(predicates::str::contains(".env\""));
}

#[test]
fn env_file_selection_precedence() {
    let home = TempDir::new().unwrap();
    fs::write(
        home.path().join(".env"),
        "ZENTAO_SERVER=https://auto.example\nZENTAO_ACCOUNT=auto-user\n",
    )
    .unwrap();
    let from_env = home.path().join("from-env.env");
    fs::write(&from_env, "ZENTAO_SERVER=https://envvar.example\n").unwrap();
    let from_flag = home.path().join("from-flag.env");
    fs::write(
        &from_flag,
        "ZENTAO_SERVER=https://flag.example\nZENTAO_ACCOUNT=flag-user\n",
    )
    .unwrap();

    // ZENTAO_CLI_ENV_FILE 优先于自动查找。
    zentao(&home)
        .env("ZENTAO_CLI_ENV_FILE", &from_env)
        .args(["config", "show", "--format", "json"])
        .assert()
        .success()
        .stdout(predicates::str::contains(
            "\"server\": \"https://envvar.example\"",
        ))
        .stdout(predicates::str::contains("from-env.env\""));

    // --env-file 优先于 ZENTAO_CLI_ENV_FILE。
    zentao(&home)
        .env("ZENTAO_CLI_ENV_FILE", &from_env)
        .args([
            "--env-file",
            from_flag.to_str().unwrap(),
            "config",
            "show",
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicates::str::contains(
            "\"server\": \"https://flag.example\"",
        ))
        .stdout(predicates::str::contains("\"account\": \"flag-user\""))
        .stdout(predicates::str::contains("from-flag.env\""));
}

#[test]
fn shell_env_overrides_dotenv() {
    let home = TempDir::new().unwrap();
    fs::write(
        home.path().join(".env"),
        "ZENTAO_SERVER=https://dotenv.example\nZENTAO_ACCOUNT=dotenv-user\nZENTAO_PASSWORD=dotenv-secret\n",
    )
    .unwrap();

    zentao(&home)
        .env("ZENTAO_SERVER", "https://shell.example")
        .env("ZENTAO_ACCOUNT", "shell-user")
        .args(["config", "show", "--format", "json"])
        .assert()
        .success()
        .stdout(predicates::str::contains(
            "\"server\": \"https://shell.example\"",
        ))
        .stdout(predicates::str::contains("\"account\": \"shell-user\""))
        .stdout(predicates::str::contains("\"password\": \"****\""));
}

#[test]
fn unrelated_malformed_dotenv_lines_are_ignored() {
    let home = TempDir::new().unwrap();
    fs::write(
        home.path().join(".env"),
        "LANHU_TOKEN=raw cookie; with spaces; and = signs\nZENTAO_SERVER=https://ok.example\nZENTAO_ACCOUNT=ok-user\n",
    )
    .unwrap();

    zentao(&home)
        .args(["config", "show", "--format", "json"])
        .assert()
        .success()
        .stdout(predicates::str::contains(
            "\"server\": \"https://ok.example\"",
        ))
        .stdout(predicates::str::contains("\"account\": \"ok-user\""));
}

#[test]
fn malformed_zentao_dotenv_reports_error() {
    let home = TempDir::new().unwrap();
    fs::write(home.path().join(".env"), "ZENTAO_PASSWORD=\"unterminated\n").unwrap();

    zentao(&home)
        .args(["config", "show"])
        .assert()
        .failure()
        .code(6)
        .stderr(predicates::str::contains("解析 .env 失败"))
        .stderr(predicates::str::contains("unterminated").not());
}

#[test]
fn missing_explicit_env_file_is_reported() {
    let home = TempDir::new().unwrap();
    let missing = home.path().join("missing.env");

    zentao(&home)
        .args(["--env-file", missing.to_str().unwrap(), "config", "show"])
        .assert()
        .failure()
        .code(6)
        .stderr(predicates::str::contains("不存在"));
}

#[test]
fn dotenv_can_set_cli_home() {
    let root = TempDir::new().unwrap();
    let project = root.path().join("project");
    fs::create_dir_all(&project).unwrap();
    let custom_home = root.path().join("custom-home");
    fs::write(
        project.join(".env"),
        format!("ZENTAO_CLI_HOME={}\n", custom_home.display()),
    )
    .unwrap();

    let mut cmd = Command::cargo_bin("zentao-cli").unwrap();
    cmd.current_dir(&project);
    cmd.env_remove("ZENTAO_CLI_HOME");
    for key in [
        "ZENTAO_CLI_ENV_FILE",
        "ZENTAO_SERVER",
        "ZENTAO_URL",
        "ZENTAO_ACCOUNT",
        "ZENTAO_PASSWORD",
    ] {
        cmd.env_remove(key);
    }

    cmd.args(["config", "path"])
        .assert()
        .success()
        .stdout(predicates::str::contains(
            custom_home.join("config.toml").display().to_string(),
        ));
}
