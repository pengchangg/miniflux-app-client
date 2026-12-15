# Miniflux 桌面阅读客户端技术栈规划（Tauri 2 · macOS + Windows）

## Goal

为「以阅读为核心」的 Miniflux 桌面客户端确定技术栈与架构：复用 Miniflux 服务端作为订阅、抓取与状态的唯一事实来源，客户端只做「同步 + 阅读」——文章列表、阅读视图、已读/收藏、离线缓存、搜索与快捷键；不重复实现 Miniflux 已有的订阅源管理、抓取规则、用户与系统设置等功能。一套代码覆盖 macOS + Windows，轻量、低内存，具备托盘、通知、自动更新等完整桌面能力。

## Non-Goals

- 不实现 RSS 解析、抓取、去重、全文抓取规则（全部交给 Miniflux 服务端）。
- 不实现订阅源/分类增删改、OPML 导入导出、API Key 管理、用户管理、集成与通知规则配置。
- 不做多账号/多实例切换（首期单 Miniflux 实例单账号）。
- 不覆盖移动端、Linux、Web；不使用 Electron。

## Changes

### 1. 总体架构：Tauri 2 + React 前端 + Rust 同步引擎 + 本地 SQLite

- **桌面框架**：Tauri 2.x（Rust + 系统 WebView：macOS WKWebView、Windows WebView2），安装包约 5–15MB。
- **前端**：React 19 + TypeScript + Vite 6。
- **Rust 侧**：承担 Miniflux API 调用、SQLite 访问、后台定时同步、outbox 推送、托盘与通知；前端不直接发 HTTP，只通过 Tauri commands 读本地数据、通过 events 接收变更通知。
- **事实来源**：Miniflux 服务端是唯一事实来源；本地 SQLite 是读缓存 + 待同步变更队列（outbox），冲突以服务端 updated_at 为准（last-write-wins）。
- **工具链**：pnpm + Node 22 LTS；Rust stable；Tauri CLI v2。

### 2. Miniflux 接入

- 认证：所有请求带 `X-Auth-Token: <API Key>`。首次配置输入「服务器地址 + API Key」（Miniflux Settings → API Keys 生成），用 `GET /v1/me` 校验连通性；API Key 存 OS 钥匙串（macOS Keychain / Windows Credential Manager，`keyring` crate），不落 SQLite/localStorage。
- 使用的只读 API：`GET /v1/entries`（`status`、`starred`、`category_id`、`feed_id`、`search`、`order`、`direction`、`offset`、`limit`、`changed_after`）、`GET /v1/entries/{id}`、`GET /v1/feeds`、`GET /v1/categories`、`GET /v1/feeds/{id}/icon`。
- 使用的写 API：`PUT /v1/entries/{id}/status`（read/unread/removed）、`PUT /v1/entries/{id}/bookmark`（收藏）、`PUT /v1/feeds/{id}/mark-all-as-read`、`PUT /v1/categories/{id}/mark-all-as-read`、`PUT /v1/users/{userID}/mark-all-as-read`。
- 可选能力：文章「抓取原文」按钮，仅触发 Miniflux 服务端已有能力，不在客户端重复实现提取逻辑。
- **同步策略**：
  - 触发时机：启动、窗口聚焦、手动刷新、每 5 分钟定时、托盘菜单。
  - 增量：按 `changed_after`（服务端 updated_at）拉取变更 + 拉取最新未读第一页，upsert 本地；首次全量分页拉取未读（`limit=100`）。
  - 本地写操作：先更新 SQLite 做乐观 UI，同时写 outbox；后台按顺序推送，失败指数退避重试，成功后清除。
  - 清理：已读非收藏文章保留最近 30 天（可配置），收藏永久保留；设本地缓存上限。

### 3. 本地数据（SQLite）

- 表：`feeds`、`categories`、`entries`（id、feed_id、title、url、content_html、author、published_at、updated_at、status、starred、reading_time）、`sync_state`、`outbox`、`settings`。
- `entries_fts`（FTS5）支持离线本地搜索；在线搜索走 Miniflux `search` 参数。
- `sqlx` + `sqlx::migrate!`（`src-tauri/migrations/`），开启 WAL。
- 缓存文章完整 HTML，离线可读；图片默认在线加载，离线图片缓存列为可选增强。

### 4. 阅读体验（客户端核心）

- **布局**：左侧栏（全部/未读/收藏 + 分类与订阅源只读列表 + 未读数）｜中间文章列表（标题、摘要、来源、时间、未读点）｜右侧阅读面板。窄窗口自动折叠为「列表 ↔ 阅读」两态。
- **阅读视图**：DOMPurify 清洗后渲染 HTML；链接与图片重写（外链用 `tauri-plugin-opener` 在系统浏览器打开，图片懒加载）；排版设置（字号、无衬线/衬线、行宽、行高、亮/暗/跟随系统主题）；代码块、引用、图片自适应。
- **操作**：已读/未读、收藏、全部/分类/订阅源标记已读、打开原文、复制链接、刷新、搜索。
- **已读判定**：打开即已读 / 滚动到底已读 / 手动，可配置；未读计数实时更新。
- **快捷键**：`j/k` 导航、`m` 已读、`s` 收藏、`u` 未读、`Enter/o` 打开、`v` 原文、`g u` 未读视图、`g s` 收藏视图、`/` 搜索、`r` 刷新、`?` 帮助。
- **离线**：已缓存文章完全可读；离线期间已读/收藏进 outbox，联网后自动同步；界面显示同步状态。
- **托盘**：未读数、同步状态、刷新/退出菜单；新文章桌面通知默认关闭（可选）。
- **设置页**：服务器地址与 API Key（重新配置）、排版、已读判定、缓存清理、刷新间隔、更新通道。

### 5. 前端技术栈

- 路由：React Router v7（阅读主界面 + 首次配置/设置）。
- 状态：Zustand 管理 UI/筛选/阅读状态；数据通过 Tauri commands 读取、Tauri events 驱动刷新，不引入 TanStack Query，避免与本地缓存形成双缓存。
- 样式组件：Tailwind CSS v4 + shadcn/ui（Radix）。
- 图标：lucide-react；长列表虚拟滚动：TanStack Virtual。
- 表单校验：React Hook Form + Zod（首次配置/设置）。

### 6. Rust 侧结构与桌面插件

```text
src-tauri/src/
├── main.rs / lib.rs
├── miniflux/        # reqwest API client、类型、错误
├── db/              # sqlx pool、repository、migrations
├── sync/            # 定时任务、增量同步、outbox 推送、清理
├── auth/            # keychain 存取 API Key
├── commands/        # Tauri commands（entries/feeds/settings/sync）
└── error.rs
```

- 插件：`tauri-plugin-single-instance`、`tauri-plugin-updater`、`tauri-plugin-notification`、`tauri-plugin-opener`、`tauri-plugin-dialog`/`fs`（设置导入导出）、`tauri-plugin-window-state`、`tauri-plugin-log`；托盘用内置 `TrayIconBuilder`。
- 安全基线：Tauri 2 capability 最小权限；`tauri.conf.json` 严格 CSP（`img-src` 允许 `https: data:`）；更新包强制验签。

### 7. 打包与分发

- macOS：universal `.app` + `.dmg`，Developer ID Application 签名 + notarytool 公证，hardened runtime。
- Windows：NSIS 安装包，Authenticode 签名，WebView2 兜底安装。
- CI：GitHub Actions + `tauri-apps/tauri-action` 双平台矩阵，产出安装包与 `latest.json`；`stable`/`beta` 更新通道。

### 8. 测试与质量

- 前端：Vitest + Testing Library；Playwright 覆盖 Web 层关键阅读流程。
- Rust：Miniflux client（mock HTTP server）、同步/outbox 状态机、SQLite repository 单测（临时库）；`cargo test`、`clippy -D warnings`、`cargo fmt --check`。
- 静态检查：ESLint flat + Prettier。
- 发布前手工冒烟：双平台安装、首次配置、同步、离线、托盘、更新。

## Verification

- 输入 Miniflux 地址 + API Key 校验通过，展示只读的订阅源/分类与未读数。
- 拉取未读文章；客户端标记已读/收藏后 Miniflux Web 端同步生效，反之亦然。
- 断网可读已缓存文章，离线已读/收藏在恢复网络后推送成功、outbox 清空。
- 排版、快捷键、搜索（在线/离线）、打开原文、托盘未读数正常。
- 双平台 release 产出已签名安装包，vN → vN+1 自动更新成功。

## Assumptions

- Miniflux 版本支持标准 v1 API（含 `changed_after`、mark-all-as-read、feed icon）；若服务端版本较旧，降级为按未读列表比对同步。
- 不实现本地全文提取（Readability），阅读视图直接渲染 Miniflux 返回的清洗后 HTML；仅保留触发服务端抓取原文的按钮。
- 离线图片缓存与桌面新文章通知作为后续可选增强，首期不阻塞阅读主流程。
- 更新托管默认 GitHub Releases；若用私有服务器仅替换 updater endpoint 与 CI 上传步骤。
