---
name: zentao-cli
description: 通过 zentao-cli 命令行操作禅道（禅道v9.0.3 旧版 .json 接口）。当用户提到禅道、zentao、任务、task、Bug、缺陷、项目、project、工时、预估、指派、按姓名指派、评论、状态流转、用户账号查询，或要求查询/创建/编辑/关闭/解决任务与 Bug 时触发。Use when the user asks to query or modify ZenTao tasks, bugs, or projects.
---

# zentao-cli（禅道 CLI）Skill

用 `zentao-cli` 帮用户操作禅道。本工具对接禅道 v9.0.3 的旧版 `.json` 接口，覆盖 `login/logout/config/project/task/bug/user/update` 八类命令。

## 一、前置检查（开始前必须做）

1. **确认已安装**：`command -v zentao-cli`（Windows 为 `Get-Command zentao-cli`）；未安装则告知用户用一键安装：
   ```bash
   # Linux / macOS
   curl -fsSL https://raw.githubusercontent.com/lennan747/zentao-cli/master/install.sh | sh
   ```
   ```powershell
   # Windows（PowerShell 5.1+，x86_64；装到 %LOCALAPPDATA%\zentao-cli\bin，新终端生效）
   irm https://raw.githubusercontent.com/lennan747/zentao-cli/master/install.ps1 | iex
   ```
2. **确认已配置**：`zentao-cli config show` 看 `server`/`account` 是否已填（显示合并 `.env`/环境变量后的生效值；加载了 `.env` 时包含 `env_file`）。
   - 未配置 → `zentao-cli config set server <服务器地址>`、`zentao-cli config set account <账号>`
   - 也可在项目根 `.env` 写 `ZENTAO_SERVER`（或 `ZENTAO_URL`）/`ZENTAO_ACCOUNT`/`ZENTAO_PASSWORD`，CLI 会自动读取；`--env-file <FILE>` 或 `ZENTAO_CLI_ENV_FILE` 可指定其它路径。
   - 多套环境用 `--profile <name>` 区分（默认 `default`）。
3. **确认已登录**：会话文件存在才算登录（会话过期/未登录表现为退出码 3）。
   - 登录命令：`zentao-cli login [-s <地址>] [-a <账号>]`
   - **密码来源**：优先用 `.env`/环境变量中的 `ZENTAO_PASSWORD`，其次配置中已保存的密码（`zentao-cli config set password <密码>`，明文存 config.toml、权限 0o600），登录免交互；都没有时 `login` 是无回显交互式输入（`rpassword`），**AI 无法代输密码**，必须把命令交给用户在本终端输入。密码始终不进入命令行参数与日志。
   - **会话过期**：查询/写命令遇退出码 3 且已保存或环境/.env 提供密码时，会自动重登并重试一次；若仍失败再让用户重新 `login`。

### 在 DeepSeek Harness（DSH）中使用

DSH 通过 skill 根目录发现本 skill：用户级 `~/.dsh/skills/`、`~/.agents/skills/`（全局，推荐），项目级 `<项目>/.dsh/skills/`、`.agents/skills/`（仅该项目生效）。把整个 `zentao-cli/` 目录复制进去即可，DSH 会监视该目录，通常无需重启。

DSH 默认以 `workspace-write` 沙箱执行命令，**工作区外的 `~/.config/zentao-cli/` 不可写**：`config set`/`login` 会以 `Read-only file system` 失败（退出码 7）。此时用 `ZENTAO_CLI_HOME` 把配置目录放进工作区。DSH 每次 bash 调用都是全新 shell，环境变量不会保留，**每条命令前都要带**：

```bash
cd /path/to/project   # 含 .env 的项目根目录
ZENTAO_CLI_HOME="$PWD/.zentao-cli" zentao-cli config set server <服务器地址>
ZENTAO_CLI_HOME="$PWD/.zentao-cli" zentao-cli login
ZENTAO_CLI_HOME="$PWD/.zentao-cli" zentao-cli project list --format json
# 从其它目录调用时，显式指定 .env：
ZENTAO_CLI_HOME=/path/to/project/.zentao-cli zentao-cli --env-file /path/to/project/.env project list --format json
```

- 凭据支持 `.env`：自动从当前目录及其父目录查找最近的 `.env`，只加载 `ZENTAO_` 前缀变量（如 `ZENTAO_SERVER` / `ZENTAO_ACCOUNT` / `ZENTAO_PASSWORD`）；其它变量即使不符合 dotenv 语法也会被忽略。`ZENTAO_CLI_HOME=/path/to/project/.zentao-cli` 也可直接写在 `.env` 中（建议绝对路径）。
- 优先级：`login` 的 `--server`/`--account` 参数 > 进程环境变量 > `.env` > `config.toml`；空值回退到 `config.toml`。`.env` 是明文凭据，权限设 `0600` 并加入 `.gitignore`。
- `.zentao-cli/` 含会话与（若保存）明文密码：**加入 `.gitignore`、不要提交**；`zentao-cli config path` 可确认实际目录。
- 确需使用工作区外配置时，请用户针对具体命令批准放宽沙箱；**不要**自行用 full-access 执行写操作。

## 二、全局参数

| 参数 | 说明 |
|---|---|
| `--profile <name>` | 多环境配置，默认 `default` |
| `--format table\|json` | 输出格式，默认 `table`；`json` 输出合法 JSON（仅成功时） |
| `-v, --verbose` | 诊断日志到 stderr（不含密码与 Cookie） |
| `--env-file <FILE>` | 指定 `.env` 凭据文件；默认从当前目录及父目录查找最近的 `.env` |
| `ZENTAO_CLI_HOME` | 环境变量，覆盖配置目录（测试/脚本用） |
| `ZENTAO_CLI_ENV_FILE` | 环境变量，指定 `.env` 路径（优先级低于 `--env-file`） |
| `ZENTAO_SERVER` / `ZENTAO_ACCOUNT` / `ZENTAO_PASSWORD` | 凭据环境变量（可来自 `.env`）；`ZENTAO_URL` 为 `ZENTAO_SERVER` 别名；优先于 `config.toml` |

## 三、退出码（判断成败的唯一依据）

| 退出码 | 含义 | 处理 |
|---|---|---|
| `0` | 成功 | — |
| `3` | 认证/授权错误：密码错、会话过期、未登录、缺凭据 | 已保存密码时自动重登重试；否则引导用户 `login` |
| `4` | 资源不存在 / 无权限 | 确认 ID 是否正确、账号是否有权限 |
| `6` | 参数或配置无效（含 `.env` 加载错误）/ 远端校验拒绝 / 响应无法解析 / 网络或远端错误 | 检查参数/`.env` 与错误信息 |
| `7` | 内部错误 | 反馈 bug，附 `-v` 日志（自查不含敏感信息） |

错误输出到 **stderr**（`error: <信息>`，纯文本，即使 `--format json` 也不变），成功输出到 stdout。

## 四、命令速查

### 配置与认证
```bash
zentao-cli config init                     # 初始化配置模板（已存在则不动）
zentao-cli config path                     # 配置文件路径
zentao-cli config show                     # 显示生效配置（含 .env/环境变量；密码掩码为 ****；env_file 为已加载的 .env）
zentao-cli config set <key> <value>        # key: server / account / timeout(秒) / password（空串清除）
zentao-cli login [-s 地址] [-a 账号]       # 已存密码则免输入，否则交互输密码
zentao-cli logout
```

`.env` / 环境变量凭据：在项目根 `.env` 写 `ZENTAO_SERVER`（或 `ZENTAO_URL`）、`ZENTAO_ACCOUNT`、`ZENTAO_PASSWORD`；CLI 自动从当前目录向上查找，`--env-file` 或 `ZENTAO_CLI_ENV_FILE` 可显式指定。优先级：`login` 参数 > 进程环境变量 > `.env` > `config.toml`；只加载 `ZENTAO_*` 变量，空值回退到 `config.toml`；`config show` 的 `env_file` 可确认是否加载。

### 自更新
```bash
zentao-cli update --check                   # 只检查是否有新版本（有/无更新都返回退出码 0）
zentao-cli update --dry-run                 # 预览更新计划（目标版本/资产/下载地址），不下载
zentao-cli update [--version vX.Y.Z] [--yes]   # 下载校验后替换当前 exe（默认交互确认）
```

- `update` 不需要登录，也不需要配置；仅支持 Linux x86_64 / macOS arm64 / Windows x86_64。
- **`update` 命令自 v0.2.0 起提供**：若报 `unrecognized subcommand 'update'`（如用户在 v0.1.1），指引用户重跑一键安装脚本升级（见"前置检查"），升级后即可用 `update`。
- Windows 下旧 exe 改名为 `zentao-cli.exe.old`；镜像/代理可用 `ZENTAO_CLI_UPDATE_API` / `ZENTAO_CLI_UPDATE_DOWNLOAD` 覆盖 GitHub 地址。

### 项目（只读）
```bash
zentao-cli project list [--status wait|doing|done|suspended|closed|all]
zentao-cli project get <id>
```

### 用户（只读）
```bash
zentao-cli user list                        # 全部用户（账号 → 真实姓名）
zentao-cli user search <关键词>             # 账号/姓名包含匹配（大小写不敏感）
```

### 任务
```bash
zentao-cli task list [-s wait|doing|done|pause|cancel|closed] [-a me]   # 数据来自「我的任务」；-s 本地过滤；-a 仅支持 me
zentao-cli task get <id>                        # 多人任务额外显示「团队成员」行
zentao-cli task create <项目ID> --name <名称> \
  [--desc 描述] [--pri 1-4] [--type design|devel|test|study|discuss|ui|affair|misc|production|management] \
  [--estimate 小时] [--est-started YYYY-MM-DD] [--deadline YYYY-MM-DD] \
  [--module 模块ID] [--assigned-to 账号或姓名[,账号或姓名...]] [--image-url URL]... [--mailto 账号或姓名[,账号或姓名...]]... 
zentao-cli task edit <id> [--name] [--desc] [--assigned-to 账号或姓名[,账号或姓名...]] [--pri 0-4] [--type] \
  [--status wait|doing|done|pause|cancel|closed] [--estimate] [--consumed] [--left] \
  [--deadline] [--est-started] [--comment]
zentao-cli task assign <id> <账号或姓名[,账号或姓名...]> [--comment]   # 多人=整体替换团队
zentao-cli task start <id> --left <小时> [--consumed] [--real-started "YYYY-MM-DD HH:MM:SS"] [--assigned-to] [--comment]
zentao-cli task finish <id> --consumed <小时>   # consumed 必填且 >0
zentao-cli task cancel <id>                     # 取消
zentao-cli task close <id>                      # 关闭
zentao-cli task activate <id>                   # 激活（done/cancel/closed -> wait）
zentao-cli task comment <id> <内容>
```

### Bug
```bash
zentao-cli bug list [-s active|resolved|closed] [-a me]   # 数据来自「指派给我」；-s 本地过滤；-a 仅支持 me
zentao-cli bug get <id>
zentao-cli bug create <产品ID> --title <标题> \
  [--steps 复现步骤] [--module 模块ID] [--project 项目ID] \
  [--severity 1-4] [--pri 0-4] [--assigned-to 账号或姓名] \
  [--opened-build 版本] [--deadline YYYY-MM-DD] [--keywords 关键词] \
  [--type codeerror|designchange|newfeature|others|...] [--os all|windows|...]
zentao-cli bug edit <id> ...
zentao-cli bug assign <id> <账号或姓名>
zentao-cli bug resolve <id> ...    # -> resolved
zentao-cli bug activate <id>       # resolved/closed -> active
zentao-cli bug close <id>
zentao-cli bug confirm <id>        # 确认 Bug
zentao-cli bug comment <id> <内容>
```

## 五、AI 使用准则（务必遵守）

### 读操作
- 一律加 `--format json`，用退出码判断成败；成功时解析 stdout 的 JSON。
- `list` 的 JSON 结构统一为分页对象：
  ```json
  { "items": [ ... ], "total": 3, "page": 1, "per_page": 20, "total_pages": 1 }
  ```
- `get` 的 JSON 是对象详情本体（字段随实体而异，直接按返回字段读）。
- 富文本字段（任务/项目 `desc`、Bug `steps`）内嵌图片会额外提取为绝对 URL 数组：`desc_images` / `steps_images`（无图片时省略）。需要看图片时可把 URL 转给用户或用工具打开；表格输出中 URL 内嵌在对应字段单元格末尾。
- Bug 详情含 `project_name`（所属项目名）与 `history`（动作日志数组：`date`/`actor`/`action`/`comment`/`fields[{field,old,new}]`，无历史时省略）；`action` 为英文（opened/assigned/resolved/closed…）。需要展示历史时用 `bug get` 表格输出（已本地化为中文，格式 `时间 操作人 动作: 字段 旧值 → 新值`）。
- 需要结构化判断时（如“是否存在某任务”），读 `total` 或遍历 `items`，不要解析 `table` 输出。

### 写操作（铁律，按顺序）
1. **先 `get <id>` 拉全量**，了解当前字段基线。
2. **先 `--dry-run` 预览**：`zentao-cli task edit <id> ... --dry-run`，把将提交的字段展示给用户。
3. **向用户展示摘要并征得明确确认**后，才去掉 `--dry-run` 执行。
4. **不得在未经用户同意时使用 `--yes`**。写命令默认交互确认；无 TTY 时会拒绝执行（除非 `--yes`）。
5. 编辑会连同当前对象全部字段基线一并提交（旧版接口对未提交字段按空值处理），**务必先 get 再 edit**。
6. **create 回执（创建成功后必须给）**：`task create` / `bug create` 成功后，按固定**两行**格式把回执发给用户——第一行 `{id}: {标题}`，第二行 Web 链接 `{url}`：
   ```text
   1003: 阅达教育【首页-热销书单】文案调整
   https://<server>/task-view-1003.html
   ```
   - `--format json` 下 stdout 为单对象 `{"id","title","url"}`，直接用其中字段拼出上述两行；**id 用原始数字、不补零**，第一行的 id 与第二行 url 里的 `task-view-{id}` / `bug-view-{id}` 是同一个数字。
   - `id` 为 null（响应未解析出新 ID）时，只给标题并说明「未获取到 ID，请在禅道中查看」。
   - table 格式下 CLI 已按这两行打印（首行绿色 `{id}: {标题}`，次行 `{url}`），原样转给用户即可。
   - `id` 由 CLI 从写响应 locate 或按名称回查项目任务列表得到，Agent 无需自行查询；两者皆无时才为 null。
   - task 与 bug 回执格式一致。
7. **多人指派**：
   - `task create --assigned-to`：**必填**（不给指派人时禅道回「保存成功」但实际不创建，CLI 前置拒绝，码 6）。逗号分隔/重复；>1 人时按旧版团队模式提交（`assignedTo[]` ×N ＋ `multiple=1` + 每成员 `team[]`/`teamEstimate[]`，每人预计工时 0），禅道落为多人任务。
   - `task assign <id> a,b` / `task edit <id> --assigned-to a,b`：同样支持多人，语义为**整体替换团队**——列出的人成为全部成员；给单人则转回单人任务并清空团队；不改指派时保持当前团队。已有成员工时沿用，新增成员 0；改单人成员工时请用禅道页面。
   - Bug 仅单人，多值会报错（码 6）。
8. **图片进描述**：禅道云存储可能已满（上传报"超出空间限制"）——不要走禅道上传，用 `--image-url <外部可访问URL>`（可重复）把图片嵌入描述；CLI 会 HEAD 探测并在不可达时警告。
9. **自然语言建任务**：用户描述里常含「指派给：A、B、C；抄送给 D、E；要求今天内完成」——把指派给/抄送给的姓名逐个填入 `--assigned-to` / `--mailto`（逗号分隔，CLI 逐个解析姓名→账号），把相对日期换算成 `--deadline YYYY-MM-DD`（"今天内完成"= 当天）；先用 `--dry-run` 把全部映射展示给用户确认后再提交。

### 指派人解析（账号或姓名）
- 写命令的指派人参数（`--assigned-to` / `assign <位置参数>`）可填**账号或姓名**：账号精确 → 姓名精确 → 账号/姓名包含匹配（大小写不敏感）。多值（逗号/重复）时逐个解析后用一次用户列表查询，不做重复拉取。
- Agent 不确定账号时，先 `zentao-cli user search <姓名> --format json` 查询；也可以直接填姓名让 CLI 解析。
- 唯一命中：自动采用，`--dry-run` 摘要显示映射 `输入 → 账号（姓名）`——把该映射展示给用户确认。
- **非 TTY（Agent 场景）多候选会直接报错（退出码 6）**，stderr 列出全部候选 `账号（姓名）`；从中让用户确认后**用精确账号重试**。TTY 下则是编号交互选择。
- 0 命中报错（退出码 6）并给相近候选建议；用户列表获取失败时纯 ASCII 输入按账号原样直通（stderr 有警告），姓名输入报错。
- `--mailto`（抄送，task/bug create）与指派同规则：逗号分隔/重复多值、账号或姓名解析；`--dry-run` 摘要的「抄送」行展示映射，需一并给用户确认。

### 状态流转约束
- `task start`：`--left` 必须 >0（为 0 时禅道会把“开始”当作“完成”并指派回创建人，CLI 直接拒绝）。
- `task finish`：`--consumed` 必填且 >0。
- `edit --status`：仅在你显式指定时才提交，避免触发服务端工作流校验；能用专用子命令（`start/finish/cancel/close/activate`）就用专用子命令，不要用 `edit --status` 硬改。

### 数据范围
- `task list` 只返回「我的任务」；`bug list` 只返回「指派给我」；`project list` 返回全部可见项目。旧版接口 `-a/--assigned-to` 仅支持 `me`。

## 六、枚举值速查

| 实体 | 字段 | 取值 |
|---|---|---|
| project | status | `wait` 等待 / `doing` 进行中 / `done` 已完成 / `suspended` 已挂起 / `closed` 已关闭 |
| task | status | `wait` 未开始 / `doing` 进行中 / `done` 已完成 / `pause` 已暂停 / `cancel` 已取消 / `closed` 已关闭 |
| task | pri | `1` 最高 / `2` / `3` / `4` 最低（edit 时允许 0） |
| task | type | `design` / `devel` / `test` / `study` / `discuss` / `ui` / `affair` / `misc` / `production` / `management` |
| bug | status | `active` 激活 / `resolved` 已解决 / `closed` 已关闭 |
| bug | severity | `1`-`4` |
| bug | type | `codeerror` 代码错误 / `designchange` 设计变更 / `newfeature` 新功能 / `others` 其他 / … |

## 七、安全与风险声明

- 本工具会被 AI 调用以在禅道上执行写操作，存在误操作风险。**写操作必须经用户明确确认**（见第五部分铁律）。
- **不得**把服务器地址、账号、任务/Bug 内容、会话信息输出到公开渠道或写入仓库提交。
- `.env` 为明文凭据：权限设 `0600`、加入 `.gitignore`，不要提交或分享；只加载 `ZENTAO_` 前缀变量。
- `-v` 日志不含密码与 Cookie，但粘贴给别人前仍要自查一遍。
- 密码**可选**保存到配置（明文，config.toml 权限 `0o600`），未保存时仅登录时经无回显终端读取；会话文件权限 `0o600`；配置文件位置见 `config path`。密码始终不进入命令行参数与日志。

## 八、故障排查

| 现象 | 原因 | 处理 |
|---|---|---|
| 退出码 3 | 未登录 / 会话过期 / 密码错 | 已存密码则自动重登重试；否则 `zentao-cli login` |
| 退出码 4 | 找不到资源 / 无权限 | 用 `list` 确认 ID；确认账号权限 |
| 退出码 6 | 参数或远端拒绝 | 核对枚举取值与必填项；重跑并读 stderr |
| 退出码 6 + 「配置错误: 指定的 .env 文件不存在...」 | `--env-file` / `ZENTAO_CLI_ENV_FILE` 路径错误 | 修正路径；自动查找需当前目录或父目录有 `.env` |
| 退出码 6 + 「配置错误: 解析 .env 失败」 | `ZENTAO_*` 行语法错误（如未闭合引号） | 修正对应行；`#`/`$`/空格值用单引号；无关变量会被忽略 |
| 退出码 6 + 「找到多个匹配」 | 指派人姓名匹配到多个用户 | stderr 已列候选 `账号（姓名）`，与用户确认后用精确账号重试 |
| 退出码 6 + 「未找到用户」 | 指派人姓名/账号无命中 | 看 stderr 相近候选建议，或 `user search <关键词>` 查询 |
| 退出码 6 + 「必须指定指派人」 | `task create` 未给 `--assigned-to` | 补上指派人；禅道不指派时不会真正创建任务 |
| `task start` 被拒 | `--left` 为 0 或缺省为 0 | 显式传 `--left >0` |
| `task finish` 被拒 | `--consumed` 缺或 0 | 显式传 `--consumed >0` |
| `Read-only file system`（退出码 7） | DSH 沙箱阻止写工作区外的配置目录 | 按第一部分 DSH 小节用 `ZENTAO_CLI_HOME="$PWD/.zentao-cli"` 重试 |
