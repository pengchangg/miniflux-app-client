# Miniflux 桌面阅读客户端技术栈规划（Tauri 2 · macOS + Windows）

> 修订版：补充 WSL 本地开发/测试矩阵、Miniflux v1 API 细节、同步与 outbox 语义、安全工作流和 GitHub Actions CI/CD。

## Goal

为「以阅读为核心」的 Miniflux 桌面客户端确定技术栈与架构：复用 Miniflux 服务端作为订阅、抓取与状态的唯一事实来源，客户端只做「同步 + 阅读」——文章列表、阅读视图、已读/收藏、离线缓存、搜索与快捷键；不重复实现 Miniflux 已有的订阅源管理、抓取规则、用户与系统设置等功能。一套代码覆盖 macOS + Windows，轻量、低内存，具备托盘、通知、自动更新等完整桌面能力。

## Non-Goals

- 不实现 RSS 解析、抓取、去重、全文抓取规则（全部交给 Miniflux 服务端）。
- 不实现订阅源/分类增删改、OPML 导入导出、API Key 管理、用户管理、集成与通知规则配置。
- 不做多账号/多实例切换（首期单 Miniflux 实例单账号）。
- 不覆盖移动端、Linux、Web 作为发布目标；Linux/WSL 仅作为本地开发与测试环境，不发布 Linux 安装包。不使用 Electron。

## Changes

### 1. 总体架构：Tauri 2 + React 前端 + Rust 核心库 + 本地 SQLite

- **桌面框架**：Tauri 2.x（Rust + 系统 WebView：macOS WKWebView、Windows WebView2），安装包约 5–15MB。
- **前端**：React 19 + TypeScript + Vite；pnpm 管理依赖，Node 22 LTS。
- **Rust 侧**：
  - `crates/miniflux-core`：与 Tauri 解耦的纯 Rust 核心库（Miniflux API client、SQLite repository、同步/outbox 状态机、错误类型、配置模型），可在无 GUI 的 WSL/CI 中独立测试。
  - `src-tauri`：Tauri 壳层、commands、events、托盘、通知、keychain、定时任务与桌面插件。
- **职责边界**：前端不直接发 HTTP；只通过 Tauri commands 读本地数据、通过 events 接收变更通知。API Key 只存在于 Rust 侧，不传给前端。
- **事实来源**：Miniflux 服务端是唯一事实来源；本地 SQLite 是读缓存 + 待同步变更队列（outbox）。待推送 outbox 优先于远端同步结果，避免离线操作被覆盖。
- **工具链**：pnpm + Node 22 LTS；Rust stable；Tauri CLI v2；依赖版本通过 lockfile 锁定。

### 2. Miniflux 接入（按当前 v1 API 修正）

- **认证**：所有请求带 `X-Auth-Token: <API Key>`。首次配置输入「服务器地址 + API Key」（Miniflux Settings → API Keys 生成），用 `GET /v1/me` 校验连通性并用 `GET /v1/version` 记录服务端版本/能力；API Key 存 OS 钥匙串（macOS Keychain / Windows Credential Manager，`keyring` crate），不落 SQLite/localStorage。Linux/WSL 开发环境通过 `SecretStore` trait 的内存/环境变量实现测试，不依赖 Secret Service。
- **只读 API**：
  - `GET /v1/entries`（`status`、`starred`、`category_id`、`feed_id`、`search`、`globally_visible`、`order`、`direction`、`offset`、`limit`、`changed_after`）
  - `GET /v1/entries/ids`（批量 ID 对账）
  - `GET /v1/entries/{id}`
  - `GET /v1/feeds`、`GET /v1/categories`、`GET /v1/feeds/{id}/icon`
  - 所有列表请求显式传 `order`/`direction`/`limit`，不依赖默认排序（`GET /v1/entries` 默认 `published_at asc`）。
- **写 API（统一使用幂等的批量期望状态接口）**：
  - 单条/批量已读与收藏：`PUT /v1/entries`，body `{"entry_ids":[...], "status":"read"|"unread", "starred":true|false}`（至少传 status 或 starred 之一）。**不使用** `PUT /v1/entries/{id}/bookmark` 的 toggle 语义，避免 outbox 重试把状态翻回去。
  - 全部/分类/订阅源标记已读：`PUT /v1/users/{userID}/mark-all-as-read`、`PUT /v1/categories/{categoryID}/mark-all-as-read`、`PUT /v1/feeds/{feedID}/mark-all-as-read`。注意服务端语义是按「请求时」的未读集合处理；离线场景不直接回放这三个接口，而是把本地当前已缓存的 entry IDs 记为期望状态，重连后按 `PUT /v1/entries` 分批推送（详见同步策略）。
  - 当前 v1 entry 状态仅 `read` / `unread`；不再假设存在 `/v1/entries/{id}/status` 或 `removed` 状态。本地清理/隐藏用本地字段实现，并核对目标服务端版本能力。
- **可选能力**：文章「抓取原文」按钮调用 `GET /v1/entries/{id}/fetch-content?update_content=true`（有副作用，需确认交互与加载态，成功后触发本地刷新）。
- **图标**：`GET /v1/feeds/{id}/icon` 返回 Icon JSON（`mime_type` + base64 `data`），且需要认证头；由 Rust 拉取并缓存，通过 data URL 或自定义协议提供 WebView 显示。
- **字段映射**：API 正文字段为 `content`（本地列可叫 `content_html`），变更时间为 `changed_at`（Unix 时间戳/ISO），不是 `updated_at`；`published_at` 按服务端用户时区返回，本地统一存 UTC。
- **同步策略**：
  - 触发时机：启动、窗口聚焦（防抖）、手动刷新、每 5 分钟定时（带抖动）、托盘菜单；同步任务单飞，避免重叠执行。处理 429/5xx 退避，401/403 暂停并提示重新配置。
  - 首次同步：分页拉取未读 + 收藏条目（不能只拉未读，否则离线看不到已读收藏），`limit=100`，同时同步 feeds/categories。
  - 增量：`GET /v1/entries?order=changed_at&direction=asc&changed_after=<cursor>&limit=100`，保留少量重叠时间窗并按 id upsert 去重，游标在事务中推进。
  - 盲区处理：`changed_at` 只在 status/starred/share code 变化时更新，**标题/正文编辑不会更新它**，删除也不会体现为条目变更。因此周期性用 `GET /v1/entries/ids`（未读/收藏集合）对账，清理服务端已不存在的本地条目；定期刷新 feeds/categories 并处理删除/变更；可增加低频全量刷新保证正文更新。
  - 本地写操作：先更新 SQLite 做乐观 UI，同时写 outbox（记录期望状态，而非增量操作）；同一 entry 的多次操作合并为最终 status/starred。有 pending outbox 的条目，远端同步不覆盖其本地期望状态；推送成功后清除 outbox。
  - 离线 mark-all：只对本地已缓存的匹配条目做乐观更新并写 outbox，重连后按显式 entry_ids 分批推送；与单条标未读的先后顺序按 outbox 顺序/合并规则处理。
  - 错误分类：401/403 暂停同步并提示重新配置；404/400 视为不可重试并丢弃对应 outbox 项；429/5xx 指数退避重试并记录 last_error。
  - 清理：已读非收藏文章保留最近 30 天（可配置），收藏永久保留；设本地缓存上限并定期清理/VACUUM。

### 3. 本地数据（SQLite）

- 表：
  - `feeds`、`categories`（含 `hide_globally` 等视图字段，图标缓存）
  - `entries`（id、feed_id、title、url、comments_url、author、content_html、published_at、changed_at、status、starred、reading_time；本地清理/隐藏状态单独字段）
  - `sync_state`（cursor/changed_after、最后同步时间、版本信息）
  - `outbox`（id、entity_type、entity_id、desired_status、desired_starred、attempts、next_retry_at、last_error、created_at）
  - `settings`
- 索引：`entries(status, published_at)`、`entries(feed_id, published_at)`、`entries(starred, published_at)` 等；开启 WAL、`busy_timeout`，写操作串行化（后台同步与用户操作共用写通道）。
- `entries_fts`（FTS5）支持离线本地搜索；确认 SQLite 编译启用 FTS5，中文内容评估 `trigram` tokenizer 或明确 CJK 分词方案，FTS 索引与 entries 在事务/触发器中保持一致。
  - 在线搜索走 Miniflux `search` 参数（PostgreSQL `websearch_to_tsquery` 语法），本地 FTS5 语法/分词/排序不同；UI 明确在线/离线搜索能力与结果差异。
- `sqlx` + `sqlx::migrate!`（`src-tauri/migrations/` 或 core migrations 目录），开启 WAL。若使用 `sqlx::query!` 编译期宏，提供 `.sqlx` 离线数据或 CI `DATABASE_URL`。
- 缓存文章完整 HTML 文本可离线阅读；图片默认在线加载，离线显示占位，图片缓存列为可选增强。明确验收标准为「离线文本与排版可读」，不承诺远程图片离线可用。

### 4. 阅读体验（客户端核心）

- **布局**：左侧栏（全部/未读/收藏 + 分类与订阅源只读列表 + 未读数）｜中间文章列表（标题、摘要、来源、时间、未读点）｜右侧阅读面板。窄窗口自动折叠为「列表 ↔ 阅读」两态。列表使用 TanStack Virtual 虚拟滚动。
- **阅读视图**：DOMPurify 清洗后渲染 HTML；相对链接按服务端地址重写；外链仅允许 `http/https` 并由 `tauri-plugin-opener` 在系统浏览器打开；图片懒加载；排版设置（字号、无衬线/衬线、行宽、行高、亮/暗/跟随系统主题）；代码块、引用、图片自适应。
- **操作**：已读/未读、收藏、全部/分类/订阅源标记已读、打开原文、复制链接、刷新、搜索。
- **已读判定**：打开即已读 / 滚动到底已读 / 手动，可配置；未读计数实时更新。
- **快捷键**：`j/k` 导航、`m` 已读、`s` 收藏、`u` 未读、`Enter/o` 打开、`v` 原文、`g u` 未读视图、`g s` 收藏视图、`/` 搜索、`r` 刷新、`?` 帮助。
- **离线**：已缓存文章文本与排版完全可读；离线期间已读/收藏进 outbox，联网后自动同步；界面显示同步状态。
- **托盘**：未读数、同步状态、刷新/退出菜单；新文章桌面通知默认关闭（可选）。
- **设置页**：服务器地址与 API Key（重新配置）、排版、已读判定、缓存清理、刷新间隔、更新通道。设置导入导出不包含 API Key。

### 5. 前端技术栈

- 路由：React Router v7（阅读主界面 + 首次配置/设置）。
- 状态：Zustand 管理 UI/筛选/阅读状态；数据通过 Tauri commands 读取、Tauri events 驱动刷新，不引入 TanStack Query，避免与本地缓存形成双缓存。
- 样式组件：Tailwind CSS v4 + shadcn/ui（Radix）。
- 图标：lucide-react；长列表虚拟滚动：TanStack Virtual。
- 表单校验：React Hook Form + Zod（首次配置/设置）。
- 测试接缝：封装 `src/lib/tauri.ts` 对 commands/events 的访问，浏览器/Playwright 环境可注入 mock 实现，不依赖真实 Tauri 即可测试 Web 层阅读流程。

### 6. Rust 侧结构与桌面插件

```text
crates/miniflux-core/
├── src/
│   ├── lib.rs
│   ├── miniflux/        # reqwest API client、类型、错误、版本能力
│   ├── db/              # sqlx pool、repository、migrations
│   ├── sync/            # 增量同步、游标/对账、outbox 推送/退避
│   ├── outbox.rs        # 幂等期望状态与合并规则
│   ├── auth.rs          # SecretStore trait/模型
│   └── error.rs
└── tests/               # mock HTTP、临时 SQLite、同步/outbox 测试

src-tauri/src/
├── main.rs / lib.rs
├── commands/            # Tauri commands（entries/feeds/settings/sync）
├── auth/                # keyring 实现（macOS Keychain / Windows Credential Manager）
├── scheduler.rs         # 定时/聚焦/手动同步调度
├── tray.rs / events.rs
└── error.rs
```

- 插件：`tauri-plugin-single-instance`、`tauri-plugin-updater`、`tauri-plugin-notification`、`tauri-plugin-opener`、`tauri-plugin-dialog`/`fs`（设置导入导出）、`tauri-plugin-window-state`、`tauri-plugin-log`；托盘用内置 `TrayIconBuilder`。
- 安全基线：Tauri 2 capability 最小权限；`tauri.conf.json` 严格 CSP（`script-src 'self'`；`img-src` 允许 `https: data:` 以满足远程图片/缓存图标，考虑作为隐私选项限制跟踪像素）；日志脱敏 API Key；更新包强制验签；keyring 阻塞调用放 `spawn_blocking`。
- 提供 `SecretStore` trait：生产用 keyring，测试/开发用内存或环境变量实现，避免 WSL 无 Secret Service 阻塞。

### 7. 环境、开发与测试矩阵

- **当前 WSL 环境定位**：WSL2 + Debian 13 可用作本地开发与快速测试环境，仓库放在 Linux 文件系统（如 `/home/...`），不在 `/mnt/c` 上跑 pnpm/cargo。
- **WSL/Linux 可覆盖**：
  - 前端：Vitest + Testing Library；Playwright headless Chromium（Web 层，mock Tauri IPC）。
  - Rust 核心：`cargo fmt --check`、`cargo clippy -- -D warnings`、`cargo test -p miniflux-core`（mock HTTP server、临时 SQLite、outbox/同步状态机）。
  - Tauri Linux 壳层开发窗口（WSLg，需安装 `libwebkit2gtk-4.1-dev` 等依赖；必要时设置 `WEBKIT_DISABLE_COMPOSITING_MODE=1`）。Linux 仅用于开发调试，不发布。
- **WSL/Linux 不可替代**：
  - macOS：universal `.app`/`.dmg`、Developer ID 签名、notarytool 公证、WKWebView/Keychain 行为。
  - Windows：WebView2、NSIS 安装包、Authenticode 签名、Credential Manager、托盘/通知行为。
  - 自动更新端到端验证（需要目标平台签名产物与托管 endpoint）。
- **CI 目标平台**：GitHub Actions 的 `windows-latest`、`macos-latest` 负责构建/打包/签名/发布；`ubuntu-latest` 负责快速单测、lint、Tauri Linux 编译检查和 Playwright。
- **真实服务契约测试**：CI 中可选启动固定版本 Miniflux + PostgreSQL service container，验证认证、同步参数、批量状态更新和 mark-all 语义；至少覆盖目标版本与最低支持版本。

### 8. GitHub Actions CI/CD

- **CI（`.github/workflows/ci.yml`，push/PR）**：
  - `frontend`：Node 22 + pnpm（corepack），`pnpm install --frozen-lockfile`、ESLint、Prettier check、TypeScript typecheck、Vitest、Vite build。
  - `e2e`：安装 Playwright Chromium，运行 Web 层关键阅读流程测试（mock Tauri IPC）。
  - `rust-core`：Ubuntu，`cargo fmt --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`（或先 `-p miniflux-core`），检查 SQLite FTS5。
  - `tauri-build`：矩阵 `ubuntu-latest` / `windows-latest` / `macos-latest`，安装对应系统依赖，`pnpm tauri build --debug` 或 `cargo check` + Tauri bundle 冒烟；缓存 Cargo 与 pnpm。
  - 可选 `contract`：Miniflux service container 契约测试。
- **CD（`.github/workflows/release.yml`，推送 `v*` 标签 / 手动触发）**：
  - 矩阵 macOS（universal）与 Windows（NSIS），复用 `tauri-apps/tauri-action` 构建、签名、公证并上传 GitHub Release 产物。
  - 生成/上传 `latest.json`（stable/beta 通道），配置 `tauri-plugin-updater` 公钥与签名密钥；强制验签。
  - 所需 Secrets：`TAURI_SIGNING_PRIVATE_KEY`、`TAURI_SIGNING_PRIVATE_KEY_PASSWORD`、Apple `APPLE_CERTIFICATE`/`APPLE_CERTIFICATE_PASSWORD`/`APPLE_ID`/`APPLE_PASSWORD`/`APPLE_TEAM_ID`（或 App Store Connect API key）及 Windows 代码签名证书相关 secrets；缺失时 Release 构建失败或显式跳过签名（仅限手动预演，不发布正式版）。
  - 版本号、CHANGELOG 与 `latest.json` 通道保持一致；发布前跑完整 CI 并保留产物校验和。

### 9. 打包与分发

- macOS：universal `.app` + `.dmg`，Developer ID Application 签名 + notarytool 公证，hardened runtime。
- Windows：NSIS 安装包，Authenticode 签名，WebView2 兜底安装。
- CI：GitHub Actions + `tauri-apps/tauri-action` 双平台矩阵，产出安装包与 `latest.json`；`stable`/`beta` 更新通道。
- 更新托管默认 GitHub Releases；若用私有服务器仅替换 updater endpoint 与 CI 上传步骤。

### 10. 测试与质量

- 前端：Vitest + Testing Library；Playwright 覆盖 Web 层关键阅读流程；ESLint flat + Prettier check。
- Rust：Miniflux client（mock HTTP server，验证认证头、`changed_at`/`content` 映射、批量状态/收藏期望值、`/v1/version`）；同步游标/重叠窗口/对账；outbox 合并、幂等、重试与错误分类；SQLite repository 与 FTS5 单测（临时库/迁移）；`cargo test`、`clippy -D warnings`、`cargo fmt --check`。
- 平台验收：GitHub Actions 双平台构建；发布前手工冒烟（双平台安装、首次配置、同步、离线、托盘、更新）。
- 性能目标（验收时测量）：记录 idle RSS、冷启动时间、安装包体积和 SQLite 体积基线，避免“轻量/低内存”不可验证。

## Verification

- 输入 Miniflux 地址 + API Key，`/v1/me` 与 `/v1/version` 校验通过，展示只读的订阅源/分类与未读数。
- 首次同步拉取未读 + 收藏；增量同步能处理状态/收藏/正文更新与删除对账；客户端标记已读/收藏后 Miniflux Web 端同步生效，反之亦然。
- 断网可读已缓存文章的文本与排版（远程图片占位）；离线已读/收藏/标记已读集合在恢复网络后通过幂等 `PUT /v1/entries` 推送成功、outbox 清空且不翻回状态。
- 排版、快捷键、搜索（在线/离线差异符合预期）、打开原文、订阅源图标、托盘未读数正常。
- WSL 本地基础测试（前端 Vitest、Rust core 测试、lint/typecheck）通过；GitHub Actions CI 全部通过。
- 双平台 release 产出已签名安装包，vN → vN+1 自动更新成功。

## Assumptions

- Miniflux 版本支持标准 v1 API（含 `changed_at`/`changed_after`、批量 `PUT /v1/entries`、mark-all-as-read、feed icon、`/v1/version`）；若服务端版本较旧或字段不同，启动时通过版本/能力探测降级，并记录兼容性。
- 不实现本地全文提取（Readability），阅读视图直接渲染 Miniflux 返回的清洗后 HTML；仅保留触发服务端抓取原文的按钮。
- 离线图片缓存与桌面新文章通知作为后续可选增强，首期不阻塞阅读主流程；离线验收仅承诺文本与排版。
- 更新托管默认 GitHub Releases；若用私有服务器仅替换 updater endpoint 与 CI 上传步骤；发布签名密钥由 GitHub Secrets 管理，不提交仓库。
