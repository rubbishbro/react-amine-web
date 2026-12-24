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

### 2.5 站娘 API 配置

管理员登录后打开 `/admin` 的「站娘 API 设置」，选择兼容 OpenAI Chat Completions 的服务，填写模型 ID、API Key、站娘名称和回复上限。「测试连接」会发送一条简短的真实请求，可能计费，不会保存配置。保存后下一次对话就会使用新设置。

- 首次上线时，后端启动会自动运行数据库迁移。没有在线配置时，站娘沿用服务器的 `LLM_*` 环境变量。
- 建议在首次在线保存前为 `MASCOT_CONFIG_KEY` 设置 32 个随机字节的十六进制编码（64 个字符），可用 `openssl rand -hex 32` 生成。密钥只放在后端环境中，所有实例使用同一值。未设置时会从至少 32 字节且非示例值的 `JWT_SECRET` 派生加密密钥。更换加密密钥或用于派生的密钥后，需重新填写服务商 API Key。
- 内置 DeepSeek、阿里云百炼、硅基流动和 OpenAI 地址。选择「自定义服务商」可直接填写兼容 OpenAI Chat Completions 的公网 HTTPS 域名和路径，例如 `https://api.example.com/v1`。粘贴完整接口地址时会自动去掉末尾的 `/chat/completions`。保存时检查域名解析，「测试连接」会实际调用服务且不保存设置。
- 自定义服务使用公网域名直连，禁止跳转。需要内网网关时，服务器维护者可将受信任的完整基础地址用英文逗号分隔写入 `LLM_ALLOWED_BASE_URLS` 并重启后端。生产环境仅支持 HTTPS。当前站娘允许访客对话，选用服务时请考虑对话数据和调用费用。
- 已存的密钥不会在页面回显。同地址留空会保留原密钥，切换地址需要输入新密钥。「停用」会保留在线配置，「恢复服务器默认」会删除在线配置和对应密钥，重新使用服务器环境变量。
- 后端集成测试 `cargo test --test mascot_settings` 需要指向独立测试 PostgreSQL 的 `DATABASE_URL`，测试账号需要建库权限。测试使用本地模拟模型，不需要服务商凭证。

### 2.6 邮箱、媒体、私信与新版数据迁移

- 在 `/profile` 选择「更换邮箱」。当前密码验证通过后，原邮箱和新邮箱各收到一个验证码，提交成功后所有设备需重新登录。开发环境可以使用调试码，正式部署时设置 `ENVIRONMENT=production` 并配置 SMTP。默认使用 587 端口和 STARTTLS。
- 公开上传和私信附件各支持单文件 10 MiB。开发环境由 Vite 代理 API、私信 WebSocket 和公开图片。使用仓库中的生产配置时，将 `UPLOAD_DIR` 指向 `/opt/amine-web/shared/uploads`，`PRIVATE_DM_DIR` 指向 `/opt/amine-web/shared/private_dm`。私信目录不应对外提供静态访问。
- 私信接口从最新一页开始，使用 `before_id` 获取更早的历史记录。已读接口要求提交 `message_ids` 数组，请同步发布前后端。
- 放送表优先使用 [Animecat](https://daily.animecat.top/open-api)，失败时尝试 [Bangumi](https://github.com/bangumi/api)。设置空的 `ANIMECAT_API_BASE` 可关闭 Animecat。日历默认每小时更新，两个来源都不可用时最多保留 72 小时的上次成功数据。海报按需获取，进程内缓存上限 48 MiB，重启后重新加载。
- 后端启动时，迁移 `20261224000003` 根据互动明细及未删除评论重新计算帖子统计。迁移期间会阻塞帖子写入，建议在低峰时段执行。可用独立 PostgreSQL 测试库运行 `cargo test --test phase_one`，测试不会调用真实邮件或新番服务。

### 2.7 首页、分页与账号状态

- 首页分别加载最新 3 篇帖子和北京时间当天的前 6 部新番。帖子接口加 `latest=true` 时按创建时间倒序，同一时间按 ID 倒序。独立的 `/posts` 列表默认保留置顶优先。
- `/posts?category=论坛闲聊&page=2` 保留分类与页码。旧首页分类链接会自动跳转。帖子、个人主页和搜索结果每页 12 篇，搜索用户每页 6 人，使用独立的 `users` 页码。搜索接口支持 `post_skip` 和 `user_skip`，返回两类结果各自的总数。
- 用户主页统计全部已发布帖子。学校与班级仅在本人和有权限的管理员接口中返回，不进入公开资料、搜索和关注列表。
- 会话服务短暂不可用时保留登录凭据，页面提供重新验证入口。可用独立 PostgreSQL 测试库运行 `cargo test --test phase_two`。更新时先发布后端，再发布前端。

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
