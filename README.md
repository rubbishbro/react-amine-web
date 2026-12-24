# E=mc² 动漫社社区平台（Amine Web v2）

<div align="center">

**辽宁省实验中学（LNSY）E=mc² 动漫社高性能社区平台**

线上访问：[www.lnssy-cykj.online](https://www.lnssy-cykj.online) · [贡献指南](./CONTRIBUTING.md) · [旧版归档 (`history` 分支)](../../tree/history)

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](./LICENSE)
[![Svelte 5](https://img.shields.io/badge/Svelte-5-ff3e00.svg)](https://svelte.dev/)
[![Rust](https://img.shields.io/badge/Rust-Axum%200.8-dea584.svg)](https://github.com/tokio-rs/axum)
[![PostgreSQL](https://img.shields.io/badge/PostgreSQL-14-336791.svg)](https://www.postgresql.org/)

</div>

---

## 📖 项目简介

本项目由 **辽宁省实验中学 E=mc² 动漫社** 同学共同开发与维护，服务于社团日常番剧讨论、同人创作、活动发布、即时私信与个人主页展示。

**v2 架构全面重构**（由原 React + FastAPI 跨源部署升级为 **Svelte 5 + Rust Axum 单域全栈**），专为 **2C4G 轻量香港 VPS** 极致优化：

- ⚡ **极速首屏与切页体验**：Svelte 5 静态编译产物 + Gzip/Brotli 预压缩，入口包 ~3.5 KB gzip，接入原生 View Transitions API 与吸顶毛玻璃导航。
- 🦀 **毫秒级低内存 Rust 后端**：Axum + Tokio + SQLx + Moka 内存缓存，线上常驻内存 **~10 MB RSS**，热接口响应 **< 2 ms**。
- 🔐 **生产级账号安全**：Argon2id（平滑升级旧 bcrypt 哈希）、HttpOnly Cookie 双令牌轮换 + 刷新重放检测、Redis 限流、CSRF 防护。
- 🖼️ **自动媒体优化**：上传图片在服务端纯 Rust 自动转码压缩为 WebP；Markdown 正文与个人简介服务端预渲染（`pulldown-cmark` + `ammonia` 防 XSS）。
- 📺 **高清季度新番表**：接入 Bangumi 番组计划高清封面 + 服务端 Moka 缓存，支持横图自适应防裁切与按日秒切。
- 💬 **实时私信与站娘助手**：基于 Tokio 内存 Hub 与一次性 Ticket 的 WebSocket 实时私信（支持撤回）及悬浮 AI 站娘小安。

> 注：v1 旧版 React + FastAPI 代码及完整提交记录已归档保留在 [`history`](../../tree/history) 分支。

---

## 🛠️ 技术栈

| 层级 | 技术选型 |
| --- | --- |
| **前端** | Svelte 5 + SvelteKit（TypeScript、`adapter-static`）、Tailwind CSS v4、`openapi-typescript` |
| **后端** | Rust（Axum 0.8 + Tokio + SQLx + Moka + `utoipa` OpenAPI + `pulldown-cmark` + `ammonia` + `image`） |
| **数据与缓存** | PostgreSQL 14 + Redis 7 + 进程内 Moka TTL 缓存 |
| **边缘与部署** | Cloudflare（HTTP/3 + Brotli）→ Nginx（HTTP/2 + `gzip_static`）→ systemd 单静态 musl 二进制 |
| **CI / CD** | GitHub Actions（前后端自动检测、OpenAPI 同步校验、首屏包体积门禁、静态 musl 原子热部署与失败自动回滚） |

---

## 📦 目录结构

```text
react-amine-web/
├── backend/              # Rust 后端服务（Axum + SQLx + utoipa）
│   ├── src/
│   │   ├── routes/       # 15 个业务路由模块（认证/帖子/评论/私信/新番/管理等）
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

### 前置依赖
- **Rust**（stable）+ PostgreSQL 14+ & Redis 7+
- **Node.js ≥ 22** + **pnpm 12**

### 1. 启动后端
```bash
cd backend
cp .env.example .env      # 配置 DATABASE_URL / REDIS_URL / JWT_SECRET
cargo run --bin amine-server
# 健康检查：http://127.0.0.1:8080/api/v1/health
```

### 2. 启动前端
```bash
cd frontend
pnpm install
pnpm dev
# 本地开发：http://127.0.0.1:5173（自动代理 /api 与 /static 到 127.0.0.1:8080）
```

### 3. 同步前后端 API 类型
修改后端接口字段后执行：
```bash
cd backend && cargo run --bin export-openapi -- ../frontend/src/lib/api/openapi.json
cd ../frontend && pnpm gen:api
```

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
