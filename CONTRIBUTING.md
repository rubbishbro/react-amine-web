# Amine Web v2 协作开发指南（CONTRIBUTING）

欢迎参与 **LNSY 动漫社社区平台 v2（Svelte 5 + Rust Axum）** 开发！本文帮助团队成员在 5 分钟内跑通本地环境并规范提交 PR。

---

## 1. 架构与目录结构

```text
react-amine-web/
├── backend/              # v2 后端：Rust (Axum + Tokio + SQLx + Moka + utoipa)
│   ├── src/
│   ├── migrations/       # PostgreSQL SQL 迁移（单一真相源）
│   └── Cargo.toml
├── frontend/             # v2 前端：Svelte 5 + SvelteKit (TypeScript + Tailwind v4)
│   ├── src/
│   └── package.json
├── deploy/               # 生产网关 (Caddyfile) 与 systemd 服务配置
├── .github/              # CI 门禁、自动部署与 PR 模板
├── Amine-Web-fastapi/    # v1 旧后端（迁移参考，勿在 v2 新增功能）
└── Amine-Web-react/      # v1 旧前端（迁移参考，勿在 v2 新增功能）
```

---

## 2. 本地 5 分钟启动

### 2.1 前置依赖
- **前端**：Node.js ≥ 22 + `pnpm`（`corepack enable` 或 `npm i -g pnpm`）
- **后端**：Rust stable（`rustup`）+ 本地 PostgreSQL 14+ & Redis 7+

### 2.2 启动后端
```bash
cd backend
cp .env.example .env      # 按需填写本地 DATABASE_URL / REDIS_URL
cargo run --bin amine-server
# 健康检查: http://127.0.0.1:8080/api/v1/health
```

### 2.3 启动前端
```bash
cd frontend
pnpm install
pnpm dev
# 本地开发地址: http://127.0.0.1:5173（自动代理 /api 与 /static 到 127.0.0.1:8080）
```

### 2.4 前后端 API 类型自动同步（重要）
后端修改接口请求/响应结构后，请运行以下两条命令并一并提交：
```bash
cd backend && cargo run --bin export-openapi -- ../frontend/src/lib/api/openapi.json
cd ../frontend && pnpm gen:api
```
> CI 会自动校验 `openapi.json` 是否最新，避免“后端改了字段、前端线上报错”。

---

## 3. 分支与 PR 规范

1. **禁止直接向 `main` 或 `v2/rewrite` 强推**：一律从目标集成分支拉取特性分支：
   - `feat/<module>-<desc>`：新功能（如 `feat/posts-markdown-preview`）
   - `fix/<module>-<desc>`：缺陷修复（如 `fix/dm-ws-reconnect`）
   - `perf/<desc>`：性能优化
   - `chore/<desc>`：依赖、文档或 CI 调整
2. **Commit 信息规范**：使用 Conventional Commits 前缀：`feat:` / `fix:` / `perf:` / `refactor:` / `docs:` / `ci:`。
3. **小步快跑**：单个 PR 有效改动尽量控制在 **400 行以内**；大模块拆分成多个可独立过 CI 的 PR。
4. **提交前本地自检**：
   - 后端：`cargo fmt --all -- --check && cargo clippy --all-targets -- -D warnings && cargo test`
   - 前端：`pnpm check && pnpm build`
5. **性能红线（CI 自动拦截）**：
   - 禁止在 `index.html` 引入国内不可达的阻塞外部字体（如 Google Fonts）。
   - 禁止将 Markdown 编辑器、代码高亮全量包或 Live2D 运行时打进首页首屏 chunk（首屏入口 JS gzip 预算 ≤ **65 KB**）。
   - 静态背景/插画图片必须压缩为 WebP 或 AVIF。
