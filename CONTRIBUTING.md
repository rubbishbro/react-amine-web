# Amine Web v2 协作开发指南（CONTRIBUTING）

本指南介绍 [Amine Web v2](./README.md) 的本地开发、服务配置、回归测试及发布流程。

---

## 1. 架构与目录结构

```text
react-amine-web/
├── backend/              # v2 后端：Rust (Axum + Tokio + SQLx + Moka + utoipa)
│   ├── src/
│   ├── migrations/       # PostgreSQL 迁移脚本
│   └── Cargo.toml
├── frontend/             # v2 前端：Svelte 5 + SvelteKit (TypeScript + Tailwind v4)
│   ├── src/
│   └── package.json
├── deploy/               # 生产网关（Nginx / Caddy）与 systemd 服务配置
└── .github/              # CI 门禁、自动部署与 PR 模板
```

> 旧版 React + FastAPI（v1）历史代码与提交记录已完整归档在 [`history`](https://github.com/rubbishbro/react-amine-web/tree/history) 分支。

---

## 2. 开发环境与功能配置

### 2.1 准备环境

前端使用 Node.js 22+ 和 pnpm 12。后端使用 Rust stable 和 PostgreSQL 14+。本地开发可选 Redis 7，生产环境需要 Redis。

先创建独立的本地数据库，确保开发账号可以在该库内建表。以下命令都从仓库根目录开始。**已有 `backend/.env` 时保留原文件**，对照 [配置示例](./backend/.env.example) 补齐缺少的字段。

**Windows PowerShell**

```powershell
if (-not (Test-Path -LiteralPath 'backend/.env')) {
    Copy-Item -LiteralPath 'backend/.env.example' -Destination 'backend/.env'
}
```

**Linux / macOS**

```bash
test -f backend/.env || cp backend/.env.example backend/.env
```

| 配置项 | 本地设置 |
| --- | --- |
| `ENVIRONMENT`、`BIND_ADDR` | 保留 `development` 和 `127.0.0.1:8080`。 |
| `DATABASE_URL` | 填写本地 PostgreSQL 连接串。后端启动会自动执行 [数据库迁移](./backend/migrations/)，请先确认库名。 |
| `REDIS_URL` | 使用本地 Redis 地址，或写成 `REDIS_URL=` 以启用进程内会话。内存模式下重启后要重新登录。 |
| `JWT_SECRET`、`ADMIN_SECRET_KEY` | 分别替换为独立的随机密钥。不要把实际值提交到仓库。 |
| `EMAIL_CODE_DEBUG` | 本地无 SMTP 时设为 `true`。页面会显示注册、重置密码和换绑邮箱的调试码，仅限本机开发。 |

### 2.2 启动后端

```bash
cd backend
cargo run --bin amine-server
```

打开 [健康检查](http://127.0.0.1:8080/api/v1/health)，确认 `db_connected` 为 `true`。Windows 上如果已经构建过当前代码，也可从 `backend` 运行 `.\target\debug\amine-server.exe`。修改 Rust 源码或迁移脚本后，请重新构建。

### 2.3 启动前端

在另一个终端中执行以下命令。

```bash
cd frontend
pnpm install --frozen-lockfile
pnpm dev --host 127.0.0.1
```

访问 [本地首页](http://127.0.0.1:5173/)。Vite 将 `/api`、私信 WebSocket 和 `/static` 请求转发至 `127.0.0.1:8080`。如果更换了前端端口，请同步修改后端 `CORS_ORIGINS` 并重启后端。

### 2.4 同步接口类型

修改后端 API 后，在仓库根目录依次执行以下命令。将更新后的 `frontend/src/lib/api/openapi.json` 和 `schema.d.ts` 一起提交。后端 CI 会重新导出并比对 OpenAPI 文件。

```bash
cd backend
cargo run --bin export-openapi -- ../frontend/src/lib/api/openapi.json
cd ../frontend
pnpm gen:api
```

### 2.5 站娘 API 与 Live2D 资源配置

后端保留了完整的加密站娘配置接口（`GET/PUT/DELETE /api/v1/admin/mascot` 与 `POST /api/v1/admin/mascot/test`），供后续独立管理面板接入；当前生产环境优先通过 VPS `/opt/amine-web/shared/.env` 中的 `LLM_*` 环境变量配置模型（如 `deepseek-flash`）。Live2D 静态模型与 Cubism Core 运行时存放在 VPS `/opt/amine-web/shared/live2d/`（不提交进 Git 仓库），由 Nginx `/live2d/` 与 Cloudflare Cache Rule 缓存分发。

- 首次上线时，后端启动会自动运行数据库迁移。没有在线配置时，站娘沿用服务器的 `LLM_*` 环境变量。
- 建议在首次在线保存前为 `MASCOT_CONFIG_KEY` 设置 32 个随机字节的十六进制编码（64 个字符），可用 `openssl rand -hex 32` 生成。密钥只放在后端环境中，所有实例使用同一值。未设置时会从至少 32 字节且非示例值的 `JWT_SECRET` 派生加密密钥。更换加密密钥或用于派生的密钥后，需重新填写服务商 API Key。
- 内置 DeepSeek、阿里云百炼、硅基流动和 OpenAI 地址。选择「自定义服务商」可直接填写兼容 OpenAI Chat Completions 的公网 HTTPS 域名和路径，例如 `https://api.example.com/v1`。粘贴完整接口地址时会自动去掉末尾的 `/chat/completions`。保存时会检查域名解析结果。
- 自定义服务使用公网域名直连，禁止跳转。需要内网网关时，服务器维护者可将受信任的完整基础地址用英文逗号分隔写入 `LLM_ALLOWED_BASE_URLS` 并重启后端。生产环境仅支持 HTTPS。当前站娘允许访客对话，选用服务时请考虑对话数据和调用费用。
- 在线填写的密钥加密存入 PostgreSQL，页面不会回显。同地址留空会保留原密钥，切换地址需要输入新密钥。「停用」会保留在线配置，「恢复服务器默认」会删除在线配置和对应密钥，重新使用服务器环境变量。
- 后端集成测试 `cargo test --test mascot_settings` 需要指向独立测试 PostgreSQL 的 `DATABASE_URL`，测试账号需要建库权限。测试使用本地模拟模型，不需要服务商凭证。

### 2.6 邮箱、媒体、私信与新版数据迁移

- 在 `/profile` 选择「更换邮箱」。当前密码验证通过后，原邮箱和新邮箱各收到一个验证码，提交成功后所有设备需重新登录。
- 注册、重置密码和换绑邮箱共用 SMTP。正式部署时设置 `ENVIRONMENT=production`，填写 `SMTP_HOST`、`SMTP_USERNAME`、`SMTP_PASSWORD` 和 `SMTP_FROM_EMAIL`。默认使用 `SMTP_PORT=587` 和 `SMTP_USE_TLS=true`（STARTTLS）。生产模式始终禁用调试码。
- 公开上传和私信附件各支持单文件 10 MiB。开发环境由 Vite 代理 API、私信 WebSocket 和公开图片。使用仓库中的生产配置时，将 `UPLOAD_DIR` 指向 `/opt/amine-web/shared/uploads`，`PRIVATE_DM_DIR` 指向 `/opt/amine-web/shared/private_dm`。私信目录不应对外提供静态访问。
- 私信默认先加载最新 50 条记录，使用 `before_id` 获取更早的历史记录。已读接口要求提交 `message_ids` 数组，请同步发布前后端。
- 放送表优先使用 [Animecat](https://daily.animecat.top/open-api)，失败时尝试 [Bangumi](https://github.com/bangumi/api)。设置空的 `ANIMECAT_API_BASE` 可关闭 Animecat。日历默认每小时更新一次，可用 `BANGUMI_CACHE_SECONDS` 调整。两个来源都不可用时，可继续使用最近 72 小时内成功加载的数据。海报按需获取，进程内缓存上限 48 MiB，缓存 12 小时，重启后重新加载。
- 后端启动时，迁移 `20261224000003` 根据互动明细及未删除评论重新计算帖子统计。迁移期间会阻塞帖子写入，建议在低峰时段执行。可用独立 PostgreSQL 测试库运行 `cargo test --test phase_one`，测试不会调用真实邮件或新番服务。

### 2.7 首页、分页与账号状态

- 首页分别加载最新 3 篇帖子和北京时间当天的前 6 部新番。帖子接口加 `latest=true` 时按创建时间倒序，同一时间按 ID 倒序。独立的 `/posts` 列表默认保留置顶优先。
- `/posts?category=论坛闲聊&page=2` 保留分类与页码。旧首页分类链接会自动跳转。帖子、个人主页和搜索结果每页 12 篇，搜索用户每页 6 人，使用独立的 `users` 页码。搜索接口支持 `post_skip` 和 `user_skip`，返回两类结果各自的总数。
- 用户主页统计全部已发布帖子。学校与班级仅在本人和有权限的管理员接口中返回，不进入公开资料、搜索和关注列表。
- 会话服务短暂不可用时保留登录凭据，页面提供重新验证入口。可用独立 PostgreSQL 测试库运行 `cargo test --test phase_two`。如果前后端分开发布，请先更新后端。

### 2.8 提交前验证

- 在空白测试库中，用同一账号发布 13 篇同分类帖子。打开第二页，点击帖子再返回。确认分类和页码保留，首页「最新」按创建时间排序，个人主页统计全部 13 篇。
- 运行后端集成测试时，先在当前终端设置指向独立 PostgreSQL 测试库的 `DATABASE_URL`，测试账号需要建库权限。不要使用生产数据库。

## 3. 分支与 PR 规范

1. 从 `main` 创建功能分支，向 `main` 提交 PR。禁止向 `main` 强制推送。旧版代码保留在 `history` 分支。
2. 分支名可使用 `feat/<module>-<desc>`、`fix/<module>-<desc>`、`perf/<desc>` 或 `chore/<desc>`。提交信息遵循 Conventional Commits，使用 `feat:`、`fix:`、`perf:`、`refactor:`、`docs:` 或 `ci:` 等前缀。
3. 单个 PR 尽量控制在 400 行改动以内。较大模块可拆分成多个能独立通过 CI 的 PR。按 [PR 模板](./.github/PULL_REQUEST_TEMPLATE.md) 说明验证结果和回滚方案。
4. 在对应目录执行与改动相关的检查。

| 目录 | 本地检查 | 工作流 |
| --- | --- | --- |
| `backend/` | `cargo fmt --all -- --check`、`cargo clippy --all-targets --all-features -- -D warnings`、`cargo test --all-targets` | [后端 CI](./.github/workflows/ci-backend.yml) 还会检查接口定义。 |
| `frontend/` | `pnpm check` 和 `pnpm build` | [前端 CI](./.github/workflows/ci-frontend.yml) 限制入口 JS 的 gzip 总体积不超过 65 KiB。 |

避免加载阻塞页面渲染的外部字体。Markdown 编辑器、代码高亮和 Live2D 等大模块按需加载，静态背景和插画使用 WebP 或 AVIF。

## 4. 生产部署

[部署工作流](./.github/workflows/deploy-prod.yml) 使用 GitHub 的 `Production` 环境。`main` 收到涉及 `backend/`、`frontend/`、`deploy/` 或该工作流文件的推送时会触发部署。也可以手动运行并指定 `deploy_ref`。普通功能分支推送及纯 Markdown 变更不会自动发布。

[systemd 服务](./deploy/amine-v2.service) 从 `/opt/amine-web/shared/.env` 读取生产配置。发布前确认数据库、Redis、上传目录和邮件配置，涉及数据库迁移时先备份。部署工作流会切换 `current` 指向的版本，重启服务并请求健康检查。若持续失败且存在上一版本，会切回上一版本。**切换应用版本不会撤销已经执行的数据库迁移。**
