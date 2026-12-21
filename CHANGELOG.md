# 变更日志

本项目遵循[语义化版本](https://semver.org/lang/zh-CN/)。所有值得注意的变更记录于此。

格式基于 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)。

## [0.4.0] - 2026-12-21

### 新增

- `.env` 凭据支持：启动时自动查找当前目录及父目录中最近的 `.env`，加载 `ZENTAO_SERVER`（别名 `ZENTAO_URL`）、`ZENTAO_ACCOUNT`、`ZENTAO_PASSWORD` 等 `ZENTAO_*` 变量；只加载 `ZENTAO_` 前缀变量，项目 `.env` 中其他工具的原始值不会影响解析。
- `--env-file <FILE>` 全局选项与 `ZENTAO_CLI_ENV_FILE` 环境变量，可显式指定 `.env` 文件；优先级为 `--env-file` > `ZENTAO_CLI_ENV_FILE` > 自动查找。
- 环境变量/`.env` 中的凭据优先于 `config.toml`（进程环境变量优先于 `.env`；`login --server/--account` 参数优先于两者），空值回退到 `config.toml`；会话过期自动重登同样使用合并后的凭据。
- `config show` 显示当前生效值，并在加载了 `.env` 时显示 `env_file` 字段。

### 变更

- 配置错误（如显式 `.env` 文件不存在、`ZENTAO_*` 行解析失败）使用退出码 6 并报告具体文件与错误。
- `config show` / `login` / 会话过期自动重登使用合并 `.env`/环境变量后的 profile。

## [0.3.0] - 2026-09-17

### 新增

- 多人任务落库：`task create --assigned-to` 给多人时按旧版团队模式提交（`assignedTo[]` ×N ＋ `multiple=1` + 每成员 `team[]`/`teamEstimate[]`，每人预计工时默认 0），禅道中落为多人任务（`task.team` 含全部成员）；单人提交不变。真实冒烟确认：仅提交团队字段时服务端回「保存成功」但不落库。
- 任务指派支持多人：`task assign <id> <账号或姓名>[,<账号或姓名>...]` 与 `task edit --assigned-to` 现接受多个值（逗号分隔或重复 flag，逐个姓名解析并去重），按**整体替换**语义提交团队——多人落为团队任务（成员工时沿用原值，新增成员 0），单人则转回单人任务并清空团队。真实冒烟确认：多人必须同时提交 `multiple=1` + `assignedTo=首成员` + 配对 `team*[]` 数组，否则服务端拒绝「多人任务不能指派给任务团队外的成员」。
- `task get` 新增「团队成员」字段：多人任务按禅道 `order` 升序列出成员账号（单人任务不显示该行）；JSON 输出新增 `team` 数组（空时省略）。

### 修复

- **不指派则不创建**：`task create` 未提供 `--assigned-to` 时服务端虽回「保存成功」但**实际不落库**，CLI 此前仍打印「已创建任务」。现前置拒绝（退出码 6，提示必须指定指派人），避免误报创建成功。
- create 写响应解析：兼容裸包络 `{"result","message","locate"}`（task-create 真实响应无 `status`/`data` 外层），此前误报「远端响应无法解析」。
- create 回执新 ID：create 的 locate 指向项目任务列表页（不含新 ID）时，按名称回查项目任务列表取最大 ID 作为回执 ID；回查无同名时维持 `id: null` + 提示。

### 变更

- 创建回执 table 格式调整为两行：第一行 `{id}: {标题}`、第二行 Web 链接 `{url}`（原为 `已创建任务/Bug: <标题>` + `链接: <url>`）；id 用原始数字、不补零，与 url 里的 `task-view-{id}` / `bug-view-{id}` 一致。json 输出单对象 `{"id","title","url"}` 不变；无法解析新 ID 时降级为标题 + 提示。
- 抄送解析：`task create` / `bug create` 的 `--mailto` 支持逗号分隔与重复传入，并按与指派相同的规则做姓名→账号解析；确认摘要新增「抄送」行展示映射。

## [0.2.1] - 2026-09-08

### 新增

- 创建回执：`task create` / `bug create` 成功后解析写响应 locate，table 格式输出 `已创建任务/Bug: <标题>` 与 Web 链接（`task-view-{id}.html` / `bug-view-{id}.html`），json 格式 stdout 输出单对象 `{"id","title","url"}`（无法解析新 ID 时 `id` 为 null）。
- 多人指派：`task create --assigned-to` 支持逗号分隔与重复传入（每个值独立姓名解析、去重），以多个 `assignedTo[]` 提交（旧版团队模式）；Bug 指派保持单人，多值输入报错（退出码 6）。
- 图片嵌入描述：`task create --image-url <url>`（可重复）以 `<img>` 追加到描述末尾，不走禅道上传（适配云存储已满的实例）；提交前 HEAD 探测可达性，不可达仅警告不阻断。

### 变更

- json 格式 stdout 契约收紧：写命令确认摘要与"已提交成功"提示在 `--format json` 下改走 stderr/不输出，stdout 仅保留 create 回执 JSON 对象。

## [0.2.0] - 2026-09-04

### 新增

- 用户查询命令 `zentao-cli user list` / `user search <关键词>`：输出「账号 → 真实姓名」映射（table/json）。数据来自旧版页面响应顶层附带的全量 `users` 映射（主源 `my-task.json`，备源 `project-all-0.json`），普通权限账号可访问。
- 写命令指派人姓名解析：所有 `--assigned-to` 与 `task/bug assign <位置参数>` 支持账号或姓名输入（账号精确 → 姓名精确 → 账号/姓名包含匹配，大小写不敏感）。唯一命中自动采用并在确认摘要显示映射 `输入 → 账号（姓名）`；多候选时 TTY 下编号交互选择、非 TTY 报错并列出候选（退出码 6）；0 命中报错并给相近候选建议；用户列表获取失败时纯 ASCII 输入按账号原样直通（附警告），姓名输入报错（退出码 6）。
- 自更新命令 `zentao-cli update`：查询最新版本、下载发布资产、SHA256 校验、解包并替换当前可执行文件（支持 Linux x86_64 / macOS arm64 / Windows x86_64；默认交互确认，`--yes`/`--dry-run`/`--check`/`--version`/`--repo` 可选；镜像可用 `ZENTAO_CLI_UPDATE_API` / `ZENTAO_CLI_UPDATE_DOWNLOAD` 覆盖）。Windows 下旧文件改名为 `zentao-cli.exe.old`。
- 详情富文本图片提取：`project get` / `task get` / `bug get` 提取 `desc`/`steps` 中的 `<img>` 为绝对 URL 列表（`desc_images` / `steps_images`，无图片时省略），表格输出中图片 URL 内嵌在「描述 / 重现步骤」单元格末尾，且富文本段落换行与原页面一致（不再压成单行）。
- Bug 详情历史记录：`bug get` 解析 `data.actions` 为 `history` 动作日志（`date`/`actor`/`action`/`comment`/`fields`），表格输出本地化为中文（`时间 操作人 动作: 字段 旧值 → 新值`）。
- Bug 详情项目名：`BugDetail.project_name`（来自 `bug.projectName`），表格「所属项目」显示名称而非 ID。

### 变更

- 写命令指派人参数的空白输入（空串/纯空格）统一视为「未提供」，不再向表单提交空值；`task/bug assign` 的位置参数为空时直接报错（退出码 6）。
- 详情表格字段按固定顺序渲染：Bug 为 `ID → 状态 → 产品 → 所属项目 → 标题 → 重现步骤 → 创建者 → 创建日期 → 历史记录`（隐藏 指派给/优先级/所属产品/严重程度）；项目/任务按逻辑顺序统一（JSON 输出字段与顺序不受影响）。

## [0.1.1] - 2026-08-28

### 新增

- 一键安装支持 Windows：`install.ps1`（PowerShell 5.1+，x86_64），`irm ... | iex` 一行安装到 `%LOCALAPPDATA%\zentao-cli\bin` 并自动加入用户 PATH；强制 SHA256 校验。
- 配置可选保存密码（`config set password`，明文存 config.toml，权限 0o600，`config show` 掩码）；`login` 已存密码时免交互。
- 会话过期自动恢复：`project/task/bug` 遇退出码 3 且已保存密码时自动重登并重试一次。
- 面向 AI Agent 的安装指南 `docs/install-guide.md`（双语）与 README 一句话安装。

### 修复

- 发布资产 `SHA256SUMS` 现包含全部平台三行（修复多 job 同名上传互相覆盖，仅余一行的问题）；install.sh 在 macOS 的校验因此恢复正常。
- install.sh 在 macOS Intel 上提前明确报错（未提供该架构预编译二进制）。

## [0.1.0] - 2026-08-28

### 新增

- 只读查询：`project` / `task` / `bug` 的 `list` 与 `get`，支持状态过滤与 `--format json`。
- 登录会话：旧版表单协议（`verifyRand` + `MD5(MD5(密码)+verifyRand)`），密码不落盘、不进命令行与日志。
- 写操作：任务与 Bug 的创建、编辑、指派、状态流转与评论，默认交互确认（`--yes` / `--dry-run` 可选）。
- 安全护栏：编辑全量基线提交、状态前置校验、`task start` 强制 left>0、`task finish` 强制 consumed>0。
- 多环境配置：`config` 子命令与 `--profile` 多套服务器/账号。
- 输出美化：极简表格、中文列头与字段名、状态中文标签与配色、长文本折行与超长截断、HTML 实体解码。
- CI 与发布：GitHub Actions 门禁 + tag 触发发布多平台二进制与 `SHA256SUMS`。
- 一键安装：`install.sh`（下载 + SHA256 校验 + 安装到 `~/.local/bin`）。

[Unreleased]: https://github.com/lennan747/zentao-cli/compare/v0.3.0...HEAD
[0.3.0]: https://github.com/lennan747/zentao-cli/compare/v0.2.1...v0.3.0
[0.2.1]: https://github.com/lennan747/zentao-cli/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/lennan747/zentao-cli/compare/v0.1.1...v0.2.0
[0.1.1]: https://github.com/lennan747/zentao-cli/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/lennan747/zentao-cli/releases/tag/v0.1.0
