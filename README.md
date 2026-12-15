# Miniflux Reader

Tauri 2 + React + Rust 的 Miniflux 桌面阅读客户端基础骨架。完整架构与决策见
[`miniflux-reader-tech-stack-plan.md`](./miniflux-reader-tech-stack-plan.md)。

## 当前基线

- 前端：React 19 + TypeScript + Vite + Zustand + Tailwind CSS v4，带基础阅读壳层与快捷键。
- Rust 核心库：`crates/miniflux-core`
  - Miniflux v1 client（`X-Auth-Token`、`changed_after`、幂等批量 `PUT /v1/entries`）
  - outbox 期望状态合并、重试/错误分类、远端同步冲突规则
  - SQLite + FTS5 迁移与 repository（`sqlx`）
- Tauri 壳层：`src-tauri`，已配置基础插件与 capability。
- 测试：Vitest + Testing Library、Playwright Web E2E、Rust 单元/集成测试。
- CI/CD：`.github/workflows/ci.yml`、`.github/workflows/release.yml`。

## 本地开发（WSL / Linux）

```bash
# 工具链
corepack enable && corepack prepare pnpm@9.15.0 --activate
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"
rustup component add rustfmt clippy

# Tauri 2 Linux/WSL 依赖
sudo apt-get update
sudo apt-get install -y \
  build-essential pkg-config curl wget file \
  libwebkit2gtk-4.1-dev libxdo-dev libssl-dev \
  libayatana-appindicator3-dev librsvg2-dev patchelf

pnpm install
pnpm exec playwright install --with-deps chromium

pnpm test             # 前端单测
pnpm test:e2e         # Playwright Web 层
cargo test -p miniflux-core
cargo clippy -p miniflux-core --all-targets -- -D warnings
cargo fmt --all -- --check
pnpm tauri dev        # WSLg 下启动 Tauri Linux 开发窗口
```

## 图标

仓库内 `assets/app-icon.png` 由 `python3 scripts/gen-icon.py` 生成，随后通过
`pnpm tauri icon assets/app-icon.png` 生成 `src-tauri/icons/` 下各平台图标。

## CI

`.github/workflows/ci.yml` 在 push / PR 时执行：

1. 前端 lint、Prettier、typecheck、Vitest、Vite build；
2. Playwright Web E2E；
3. Rust core fmt / clippy / test；
4. `ubuntu-latest`、`windows-latest`、`macos-latest` 上的 Tauri shell 编译。

## 发布与自动更新配置

`.github/workflows/release.yml` 在推送 `v*` tag 或手动触发时构建并上传草稿 Release：

- macOS universal `.app` / `.dmg`，支持 Developer ID 签名与 notarytool 公证；
- Windows NSIS 安装包，可选导入 Authenticode 证书；
- 通过 `includeUpdaterJson: true` 上传 `latest.json` 与更新签名。

需要在 GitHub 仓库 Secrets 中配置：

| Secret                                          | 用途                                        |
| ----------------------------------------------- | ------------------------------------------- |
| `TAURI_SIGNING_PRIVATE_KEY`                     | Tauri updater 签名私钥                      |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`            | updater 私钥密码（可留空）                  |
| `APPLE_CERTIFICATE`                             | Apple Developer ID 证书（base64 p12，可选） |
| `APPLE_CERTIFICATE_PASSWORD`                    | Apple 证书密码                              |
| `APPLE_SIGNING_IDENTITY`                        | Developer ID Application 名称               |
| `APPLE_ID` / `APPLE_PASSWORD` / `APPLE_TEAM_ID` | 公证凭据                                    |
| `WINDOWS_CERTIFICATE`                           | Windows 代码签名证书（base64 pfx，可选）    |
| `WINDOWS_CERTIFICATE_PASSWORD`                  | Windows 证书密码                            |

发布前需要将 `src-tauri/tauri.conf.json` 中的 updater `pubkey` 与占位 endpoint
替换为真实值，并通过 `pnpm tauri signer generate` 生成密钥对（私钥只放 Secrets）。
