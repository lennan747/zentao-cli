//! CLI 端到端测试：真实二进制 + wiremock 模拟禅道站点 + 隔离配置目录。

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use assert_cmd::Command;
use predicates::boolean::PredicateBooleanExt;
use tempfile::TempDir;
use wiremock::matchers::{body_string_contains, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn fixture(name: &str) -> String {
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.push("tests/fixtures");
    path.push(name);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("read fixture {}: {}", path.display(), e))
}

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

fn labels_in_order(output: &str, labels: &[&str]) -> bool {
    let mut pos = 0usize;
    for label in labels {
        match output[pos..].find(label) {
            Some(offset) => pos += offset + label.len(),
            None => return false,
        }
    }
    true
}

async fn mount_login_flow(server: &MockServer, probe_body: String) {
    Mock::given(method("GET"))
        .and(path("/user-login-Lw==.html"))
        .respond_with(ResponseTemplate::new(200))
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path("/user-refreshRandom.html"))
        .respond_with(ResponseTemplate::new(200).set_body_string("596986874"))
        .mount(server)
        .await;
    Mock::given(method("POST"))
        .and(path("/user-login.html"))
        .and(body_string_contains("account=example-user"))
        .respond_with(
            ResponseTemplate::new(200)
                .append_header("set-cookie", "zentaosid=abc123; path=/")
                .set_body_string("<html><body>ok</body></html>"),
        )
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path("/my-task.json"))
        .respond_with(ResponseTemplate::new(200).set_body_string(probe_body))
        .mount(server)
        .await;
}

#[tokio::test]
async fn login_then_query_reuses_session_across_processes() {
    let server = MockServer::start().await;
    mount_login_flow(&server, fixture("task-list.json")).await;
    Mock::given(method("GET"))
        .and(path("/project-index.json"))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("project-list.json")))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/project-view-43.json"))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("project-detail.json")))
        .mount(&server)
        .await;

    let home = TempDir::new().unwrap();

    // 登录：密码走 stdin（测试环境无 TTY）。
    zentao(&home)
        .args([
            "login",
            "--server",
            &server.uri(),
            "--account",
            "example-user",
        ])
        .write_stdin("secret\n")
        .assert()
        .success();

    // 会话文件权限必须受限（SEC-002）。
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let session_path: PathBuf = home.path().join("session-default.json");
        let mode = std::fs::metadata(&session_path)
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600, "session file must be 0600");
        let content = std::fs::read_to_string(&session_path).unwrap();
        assert!(
            !content.contains("secret"),
            "session must not contain password"
        );
    }

    // 新进程复用会话，无需再次输入密码（AUTH-003）。
    zentao(&home)
        .args(["project", "list", "--format", "json"])
        .assert()
        .success()
        .stdout(predicates::str::contains("示例项目-教育"));

    // JSON 输出必须是合法 JSON（FORMAT-001）。
    let output = zentao(&home)
        .args(["project", "get", "43", "--format", "json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let parsed: serde_json::Value = serde_json::from_slice(&output).expect("valid JSON");
    assert_eq!(parsed["name"], "示例项目-教育");
    assert_eq!(parsed["code"], "YDJY");
}

#[tokio::test]
async fn task_and_bug_commands_work() {
    let server = MockServer::start().await;
    mount_login_flow(&server, fixture("task-list.json")).await;
    Mock::given(method("GET"))
        .and(path("/task-view-947.json"))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("task-detail.json")))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/my-bug-assignedTo.json"))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("bug-list.json")))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/bug-view-41292.json"))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("bug-detail.json")))
        .mount(&server)
        .await;

    let home = TempDir::new().unwrap();
    zentao(&home)
        .args([
            "login",
            "--server",
            &server.uri(),
            "--account",
            "example-user",
        ])
        .write_stdin("secret\n")
        .assert()
        .success();

    zentao(&home)
        .args(["task", "list"])
        .assert()
        .success()
        .stdout(predicates::str::contains("示例任务-退款处理"))
        .stdout(predicates::str::contains("─"))
        .stdout(predicates::str::contains("优先级"))
        .stdout(predicates::str::contains("指派给"))
        .stdout(predicates::str::contains("● 进行中").or(predicates::str::contains("○ 等待中")));

    zentao(&home)
        .args(["task", "get", "947"])
        .assert()
        .success()
        .stdout(predicates::str::contains("示例任务-退款处理"))
        .stdout(predicates::str::contains("字段"))
        .stdout(predicates::str::contains("○ 等待中"));

    zentao(&home)
        .args(["bug", "list", "--assigned-to", "me"])
        .assert()
        .success()
        .stdout(predicates::str::contains("示例Bug-界面调整"));

    zentao(&home)
        .args(["bug", "get", "41292", "--format", "json"])
        .assert()
        .success()
        .stdout(predicates::str::contains("示例产品"));
}

#[tokio::test]
async fn bug_get_shows_steps_images() {
    let server = MockServer::start().await;
    mount_login_flow(&server, fixture("task-list.json")).await;
    let data = r#"{"status":"success","data":"{\"title\":\"t\",\"productName\":\"示例产品\",\"bug\":{\"id\":\"41824\",\"projectName\":\"示例项目\",\"title\":\"带图Bug\",\"status\":\"active\",\"severity\":\"3\",\"pri\":\"3\",\"steps\":\"<p>步骤1</p><p><img src=\\\"data/upload/a.png\\\"></p>\"},\"actions\":{\"9001\":{\"id\":\"9001\",\"action\":\"opened\",\"actor\":\"admin\",\"date\":\"2026-07-13 10:00:00\",\"comment\":\"\",\"history\":[]}}}"}"#.to_string();
    Mock::given(method("GET"))
        .and(path("/bug-view-41824.json"))
        .respond_with(ResponseTemplate::new(200).set_body_string(data))
        .mount(&server)
        .await;

    let home = TempDir::new().unwrap();
    zentao(&home)
        .args([
            "login",
            "--server",
            &server.uri(),
            "--account",
            "example-user",
        ])
        .write_stdin("secret\n")
        .assert()
        .success();

    let expected_url = format!("{}/data/upload/a.png", server.uri());

    // JSON 模式：steps_images 绝对 URL 数组 + project_name + history
    zentao(&home)
        .args(["bug", "get", "41824", "--format", "json"])
        .assert()
        .success()
        .stdout(predicates::str::contains("steps_images"))
        .stdout(predicates::str::contains(&expected_url))
        .stdout(predicates::str::contains("\"project_name\": \"示例项目\""))
        .stdout(predicates::str::contains("\"history\""))
        .stdout(predicates::str::contains("\"action\": \"opened\""));

    // table 模式：按清单顺序只显示 9 字段；图片 URL 并入「重现步骤」单元格；
    // 不显示 指派给/优先级/所属产品/严重程度，也不显示独立的「重现步骤图片」行
    zentao(&home)
        .args(["bug", "get", "41824"])
        .assert()
        .success()
        .stdout(predicates::str::contains("ID"))
        .stdout(predicates::str::contains("所属项目"))
        .stdout(predicates::str::contains("历史记录"))
        .stdout(predicates::str::contains(&expected_url))
        .stdout(predicates::str::contains("重现步骤图片").not())
        .stdout(predicates::str::contains("指派给").not())
        .stdout(predicates::str::contains("所属产品").not())
        .stdout(predicates::str::contains("严重程度").not())
        .stdout(predicates::str::contains("优先级").not());

    // 表格字段顺序：ID → 状态 → 产品 → 所属项目 → 标题 → 重现步骤 → 创建者 → 创建日期 → 历史记录
    let out = zentao(&home)
        .args(["bug", "get", "41824"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        labels_in_order(
            &stdout,
            &[
                "ID",
                "状态",
                "产品",
                "所属项目",
                "标题",
                "重现步骤",
                "创建者",
                "创建日期",
                "历史记录"
            ]
        ),
        "bug get 表格字段顺序不符：\n{stdout}"
    );
}

#[tokio::test]
async fn logout_clears_session_and_next_query_requires_login() {
    let server = MockServer::start().await;
    mount_login_flow(&server, fixture("task-list.json")).await;

    let home = TempDir::new().unwrap();
    zentao(&home)
        .args([
            "login",
            "--server",
            &server.uri(),
            "--account",
            "example-user",
        ])
        .write_stdin("secret\n")
        .assert()
        .success();

    zentao(&home)
        .args(["logout"])
        .assert()
        .success()
        .stdout(predicates::str::contains("已退出登录"));

    // 未登录查询返回认证错误退出码 3。
    zentao(&home)
        .args(["task", "list"])
        .assert()
        .failure()
        .code(3)
        .stderr(predicates::str::contains("登录"));
}

#[tokio::test]
async fn wrong_password_fails_without_saving_session() {
    let server = MockServer::start().await;
    // 登录 POST 成功返回 200，但探测端点返回会话失效 → 凭据错误。
    mount_login_flow(&server, fixture("session-expired.json")).await;

    let home = TempDir::new().unwrap();
    zentao(&home)
        .args([
            "login",
            "--server",
            &server.uri(),
            "--account",
            "example-user",
        ])
        .write_stdin("wrong-password\n")
        .assert()
        .failure()
        .code(3)
        .stderr(predicates::str::contains("账号或密码错误"));

    assert!(
        !home.path().join("session-default.json").exists(),
        "failed login must not save session"
    );
}

#[tokio::test]
async fn login_uses_dotenv_credentials_without_stdin() {
    let server = MockServer::start().await;
    mount_login_flow(&server, fixture("task-list.json")).await;

    let home = TempDir::new().unwrap();
    std::fs::write(
        home.path().join(".env"),
        format!(
            "ZENTAO_SERVER={}\nZENTAO_ACCOUNT=example-user\nZENTAO_PASSWORD=secret\n",
            server.uri()
        ),
    )
    .unwrap();

    // 不向 stdin 写密码；成功的登录证明密码来自 .env。
    zentao(&home)
        .args(["login"])
        .assert()
        .success()
        .stderr(predicates::str::contains("环境变量中的密码登录"));

    let session = home.path().join("session-default.json");
    assert!(session.exists(), "login must save session");
    let content = std::fs::read_to_string(&session).unwrap();
    assert!(
        !content.contains("secret"),
        "session must not contain password"
    );
}

#[tokio::test]
async fn login_flags_override_dotenv_credentials() {
    let server = MockServer::start().await;
    mount_login_flow(&server, fixture("task-list.json")).await;

    let home = TempDir::new().unwrap();
    std::fs::write(
        home.path().join(".env"),
        "ZENTAO_SERVER=https://dotenv.invalid\nZENTAO_ACCOUNT=dotenv-user\nZENTAO_PASSWORD=secret\n",
    )
    .unwrap();

    zentao(&home)
        .args([
            "login",
            "--server",
            &server.uri(),
            "--account",
            "example-user",
        ])
        .assert()
        .success()
        .stderr(predicates::str::contains("环境变量中的密码登录"));
}

#[tokio::test]
async fn auto_relogin_uses_dotenv_password() {
    let server = MockServer::start().await;
    let expired = fixture("session-expired.json");
    let valid = fixture("task-list.json");
    let calls = Arc::new(AtomicUsize::new(0));
    let responder_calls = Arc::clone(&calls);
    Mock::given(method("GET"))
        .and(path("/my-task.json"))
        .respond_with(move |_: &wiremock::Request| {
            if responder_calls.fetch_add(1, Ordering::SeqCst) == 0 {
                ResponseTemplate::new(200).set_body_string(expired.clone())
            } else {
                ResponseTemplate::new(200).set_body_string(valid.clone())
            }
        })
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/user-login-Lw==.html"))
        .respond_with(ResponseTemplate::new(200))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/user-refreshRandom.html"))
        .respond_with(ResponseTemplate::new(200).set_body_string("596986874"))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/user-login.html"))
        .and(body_string_contains("account=example-user"))
        .respond_with(
            ResponseTemplate::new(200)
                .append_header("set-cookie", "zentaosid=abc123; path=/")
                .set_body_string("<html><body>ok</body></html>"),
        )
        .mount(&server)
        .await;

    let home = TempDir::new().unwrap();
    std::fs::write(
        home.path().join(".env"),
        format!(
            "ZENTAO_SERVER={}\nZENTAO_ACCOUNT=example-user\nZENTAO_PASSWORD=secret\n",
            server.uri()
        ),
    )
    .unwrap();
    // 模拟过期会话：首次查询返回会话失效，随后 CLI 用 .env 密码自动重登并重试。
    std::fs::write(
        home.path().join("session-default.json"),
        serde_json::json!({"server": server.uri(), "cookie": "stale"}).to_string(),
    )
    .unwrap();

    zentao(&home)
        .args(["task", "list"])
        .assert()
        .success()
        .stderr(predicates::str::contains("自动重登"))
        .stdout(predicates::str::contains("示例任务-退款处理"));
    assert!(calls.load(Ordering::SeqCst) >= 2);
}

#[tokio::test]
async fn empty_list_prints_hint() {
    let server = MockServer::start().await;
    mount_login_flow(&server, fixture("task-list.json")).await;
    Mock::given(method("GET"))
        .and(path("/project-index.json"))
        .respond_with(ResponseTemplate::new(200).set_body_string(
            r#"{"status":"success","data":"{\"title\":\"项目主页\",\"projects\":{}}"}"#,
        ))
        .mount(&server)
        .await;

    let home = TempDir::new().unwrap();
    zentao(&home)
        .args([
            "login",
            "--server",
            &server.uri(),
            "--account",
            "example-user",
        ])
        .write_stdin("secret\n")
        .assert()
        .success();

    zentao(&home)
        .args(["project", "list"])
        .assert()
        .success()
        .stdout(predicates::str::contains("（无数据）"));
}

#[tokio::test]
async fn long_task_name_is_truncated() {
    let server = MockServer::start().await;
    let long_name = "超长任务名称".repeat(20);
    let inner = serde_json::json!({
        "tasks": [{
            "id": "1",
            "project": "43",
            "projectName": "示例项目",
            "name": long_name,
            "status": "wait",
            "pri": "2",
            "assignedTo": "example-user",
        }],
        "pager": {"recTotal": 1, "recPerPage": 20, "pageTotal": 1, "pageID": 1},
    });
    let body = serde_json::json!({
        "status": "success",
        "data": inner.to_string(),
    })
    .to_string();
    mount_login_flow(&server, body).await;

    let home = TempDir::new().unwrap();
    zentao(&home)
        .args([
            "login",
            "--server",
            &server.uri(),
            "--account",
            "example-user",
        ])
        .write_stdin("secret\n")
        .assert()
        .success();

    zentao(&home)
        .args(["task", "list"])
        .assert()
        .success()
        .stdout(predicates::str::contains("..."));
}

#[tokio::test]
async fn update_check_reports_up_to_date() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/repos/lennan747/zentao-cli/releases/latest"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(serde_json::json!({"tag_name": "v0.1.1"})),
        )
        .mount(&server)
        .await;

    let home = TempDir::new().unwrap();
    zentao(&home)
        .env("ZENTAO_CLI_UPDATE_API", server.uri())
        .args(["update", "--check"])
        .assert()
        .success()
        .stdout(predicates::str::contains("已是最新"));
}

#[tokio::test]
async fn update_check_reports_newer() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/repos/lennan747/zentao-cli/releases/latest"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(serde_json::json!({"tag_name": "v9.9.9"})),
        )
        .mount(&server)
        .await;

    let home = TempDir::new().unwrap();
    zentao(&home)
        .env("ZENTAO_CLI_UPDATE_API", server.uri())
        .args(["update", "--check"])
        .assert()
        .success()
        .stdout(predicates::str::contains("有新版本"))
        .stdout(predicates::str::contains("9.9.9"));
}

#[tokio::test]
async fn update_dry_run_previews_without_downloading() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/repos/lennan747/zentao-cli/releases/latest"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(serde_json::json!({"tag_name": "v9.9.9"})),
        )
        .mount(&server)
        .await;

    let home = TempDir::new().unwrap();
    zentao(&home)
        .env("ZENTAO_CLI_UPDATE_API", server.uri())
        .env("ZENTAO_CLI_UPDATE_DOWNLOAD", server.uri())
        .args(["update", "--dry-run"])
        .assert()
        .success()
        .stdout(predicates::str::contains("目标版本"))
        .stdout(predicates::str::contains("9.9.9"))
        .stdout(predicates::str::contains("releases/download/v9.9.9"))
        .stdout(predicates::str::contains("[dry-run] 未执行"));
}
