# E=mc² 动漫社社区平台（Amine Web v2）

<div align="center">

**辽宁省实验中学（LNSY）E=mc² 动漫社高性能社区平台**

线上访问 · [www.lnssy-cykj.online](https://www.lnssy-cykj.online) · [贡献指南](./CONTRIBUTING.md) · [旧版归档 (`history` 分支)](https://github.com/rubbishbro/react-amine-web/tree/history)

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](./LICENSE)
[![Svelte 5](https://img.shields.io/badge/Svelte-5-ff3e00.svg)](https://svelte.dev/)
[![Rust](https://img.shields.io/badge/Rust-Axum%200.8-dea584.svg)](https://github.com/tokio-rs/axum)
[![PostgreSQL](https://img.shields.io/badge/PostgreSQL-14-336791.svg)](https://www.postgresql.org/)

</div>

---

## 📖 项目简介

本项目由 **辽宁省实验中学 E=mc² 动漫社** 同学共同开发与维护，服务于社团日常番剧讨论、同人创作、活动发布、即时私信与个人主页展示。

V2 使用 SvelteKit 和 Rust Axum，前端静态页面、API 和公开媒体通过同一域名提供服务。旧版 React 与 FastAPI 项目保留在 [`history` 分支](https://github.com/rubbishbro/react-amine-web/tree/history)。

### 功能与入口

| 页面 | 可用功能 |
| --- | --- |
| 社区首页 `/` | 「最新」展示最近发布的 3 篇帖子，「今日新番」按北京时间展示最多 6 部作品。两栏独立加载，右上角的「跳转至详情」分别打开帖子列表和季度新番。 |
| 帖子 `/posts` | 按板块筛选，置顶优先，每页 12 篇。支持上一页、下一页和页码跳转。查看详情后可以返回原来的分类和页码。 |
| 搜索 `/search` | 按关键词或 `#标签` 搜索帖子。帖子和用户分别分页，每页 12 篇帖子、6 位用户。 |
| 季度新番 `/anime` | 按星期查看放送表。优先使用 [Animecat](https://daily.animecat.top/open-api)，失败时尝试 [Bangumi](https://github.com/bangumi/api)。后端代理并缓存海报，缺图时显示占位内容。 |
| 个人主页与档案 `/user/{id}`、`/profile` | 主页统计全部已发布帖子。学校和班级不公开。更换邮箱需要当前密码和新旧邮箱的验证码，成功后所有设备需重新登录。 |
| 发帖 `/editor` | 支持 Markdown 预览、图片和音视频附件，单个文件最大 10 MiB。服务器对 JPEG 和 PNG 尝试 WebP 转码，转码后体积增大时保留原图。 |
| 私信 `/messages` | 支持 WebSocket 实时消息和撤回。先显示最近 50 条消息，可手动加载更早记录。仅当页面可见且消息出现在屏幕内时标为已读。 |
| 管理后台 `/admin` | 管理员可选择预设或自定义公网 HTTPS 服务商，设置站娘名称、模型、API 密钥和回复上限，测试连接、停用或恢复服务器默认配置。 |

---

## 🛠️ 技术栈

| 层级 | 技术选型 |
| --- | --- |
| **前端** | Svelte 5 + SvelteKit（TypeScript、`adapter-static`）、Tailwind CSS v4、`openapi-typescript` |
| **后端** | Rust（Axum 0.8 + Tokio + SQLx + Moka + `utoipa` OpenAPI + `pulldown-cmark` + `ammonia` + `image`） |
| **账号与会话** | Argon2id 密码哈希、旧 bcrypt 哈希升级、HttpOnly Cookie、刷新令牌轮换与重放检测、CSRF 防护 |
| **数据与缓存** | PostgreSQL 14 + Redis 7 + 进程内 Moka TTL 缓存 |
| **边缘与部署** | Cloudflare（HTTP/3 + Brotli）→ Nginx（HTTP/2 + `gzip_static`）→ systemd 单静态 musl 二进制 |
| **CI / CD** | GitHub Actions（前后端自动检测、OpenAPI 同步校验、首屏包体积门禁、musl 构建、版本切换与健康检查） |

---

## 📦 目录结构

```text
react-amine-web/
├── backend/              # Rust 后端服务（Axum + SQLx + utoipa）
│   ├── src/
│   │   ├── routes/       # 认证、帖子、评论、私信、新番、站娘和管理等路由
│   │   └── bin/          # export-openapi 类型导出工具
│   ├── migrations/       # PostgreSQL 迁移脚本
│   └── Cargo.toml
├── frontend/             # Svelte 5 + SvelteKit 前端应用
│   ├── src/
│   │   ├── routes/       # 首页、新番、社团介绍、个人主页、帖子、编辑器、私信、管理后台等
│   │   └── lib/          # 自动生成的 OpenAPI 客户端类型、状态管理与组件
│   └── package.json
├── deploy/               # Nginx / Caddy 网关与 systemd 生产服务配置
├── .github/              # GitHub Actions CI/CD 工作流、CODEOWNERS 与 PR 模板
├── CONTRIBUTING.md       # 协作开发与 PR 规范
└── LICENSE               # MIT License
```

---

## 🚀 本地快速开始

准备 Node.js 22+、pnpm 12、Rust stable 和 PostgreSQL 14+。开发环境可使用内存会话，生产环境需要 Redis。详细的 [本地开发和测试步骤](./CONTRIBUTING.md) 包含 Windows PowerShell 命令。

1. 创建独立的本地 PostgreSQL 数据库。首次运行时，将 [`backend/.env.example`](./backend/.env.example) 复制为 `backend/.env`，填写 `DATABASE_URL` 并替换示例密钥。未启动 Redis 时，把对应行改为 `REDIS_URL=`。
2. 在仓库根目录打开两个终端，分别启动后端和前端。后端启动时会自动运行数据库迁移。

**终端一 · 后端**

```bash
cd backend
cargo run --bin amine-server
```

**终端二 · 前端**

```bash
cd frontend
pnpm install --frozen-lockfile
pnpm dev --host 127.0.0.1
```

访问 [本地首页](http://127.0.0.1:5173/)。如无法加载帖子，打开 [后端健康检查](http://127.0.0.1:8080/api/v1/health) 并确认 `db_connected` 为 `true`。

未配置 SMTP 时，本地开发可开启 `EMAIL_CODE_DEBUG=true`，直接在页面查看验证码。生产环境禁用调试码，注册、找回密码和邮箱换绑需要可用的 SMTP 服务。

## 发布与维护

[生产部署工作流](./.github/workflows/deploy-prod.yml) 监听 `main` 上的前端、后端、部署目录和工作流自身的变更，也支持手动触发。仅推送功能分支或只修改 Markdown 文档不会自动部署。

[开发指南](./CONTRIBUTING.md) 说明了站娘密钥管理、邮件配置、数据库迁移、接口类型生成及提交前检查。

---

## 👥 开发团队

- [@rubbishbro](https://github.com/rubbishbro) - 项目负责人 / 架构与后端开发
- [@Lilizi-ovo](https://github.com/Lilizi-ovo) - 前端开发
- [@kondaidaidaisuki-dot](https://github.com/kondaidaidaisuki-dot) - 前端开发
- 感谢历届 E=mc² 动漫社成员（warma 等）的内容与建议支持

## 📝 参与贡献

欢迎提交 Issue 与 Pull Request，提交前请先阅读 [CONTRIBUTING.md](./CONTRIBUTING.md)。

## 📄 开源协议

本项目基于 [MIT License](./LICENSE) 开源。
