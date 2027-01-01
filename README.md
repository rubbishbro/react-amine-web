# E=mc² 动漫社社区平台（Amine Web v2）

<div align="center">

**辽宁省实验中学（LNSY）E=mc² 动漫社高性能全栈社区平台**

[🌐 线上访问 (www.lnssy-cykj.online)](https://www.lnssy-cykj.online) · [📖 协作开发指南](./CONTRIBUTING.md) · [📦 旧版归档 (`history` 分支)](https://github.com/rubbishbro/react-amine-web/tree/history)

[![CI - Backend](https://github.com/rubbishbro/react-amine-web/actions/workflows/ci-backend.yml/badge.svg?branch=main)](https://github.com/rubbishbro/react-amine-web/actions/workflows/ci-backend.yml)
[![CI - Frontend](https://github.com/rubbishbro/react-amine-web/actions/workflows/ci-frontend.yml/badge.svg?branch=main)](https://github.com/rubbishbro/react-amine-web/actions/workflows/ci-frontend.yml)
[![Deploy Production](https://github.com/rubbishbro/react-amine-web/actions/workflows/deploy-prod.yml/badge.svg?branch=main)](https://github.com/rubbishbro/react-amine-web/actions/workflows/deploy-prod.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](./LICENSE)

![Svelte 5](https://img.shields.io/badge/Svelte-5-ff3e00.svg)
![Rust Axum](https://img.shields.io/badge/Rust-Axum%200.8-dea584.svg)
![PostgreSQL 14](https://img.shields.io/badge/PostgreSQL-14-336791.svg)
![Live2D Cubism 4](https://img.shields.io/badge/Live2D-Cubism%204-ff6b93.svg)

</div>

---

## 📖 项目简介

本项目由 **辽宁省实验中学 E=mc² 动漫社** 同学共同开发与维护，服务于社团日常番剧讨论、同人创作、活动发布、即时私信、个人主页展示与 AI 看板娘互动。

**v2 架构全面重构**（由原 React + FastAPI 跨源部署升级为 **Svelte 5 + Rust Axum 同源全栈**），针对 **2C4G 轻量香港 VPS** 做了从边缘缓存到进程内存的全链路性能优化。旧版 React + FastAPI 代码及完整提交记录归档在 [`history` 分支](https://github.com/rubbishbro/react-amine-web/tree/history)。

### ⚡ 实测性能指标（2C4G 香港 VPS · Cloudflare 代理）

| 指标 | 实测表现 | 实现手段 |
| --- | --- | --- |
| **前端入口 JS 体积** | **2.8 KB gzip**（CI 红线 ≤ 65 KB） | Svelte 5 静态编译 + Live2D / PixiJS 动态懒加载拆分 |
| **Rust 后端常驻内存** | **~10 MB RSS** | 静态 musl 单二进制 + Tokio 异步运行时 |
| **热接口响应延迟** | **< 2 ms** | Moka 进程内 TTL 缓存 + PostgreSQL 索引优化 |
| **二次访问热缓存** | 整页 **9.8 KB** · FCP **548 ms** · Live2D **231 ms** | Nginx `gzip_static` + Brotli 预压缩 + 30d/1y `immutable` 缓存 |
| **首次空缓存冷加载** | 整页 **1.61 MB**（优化前 7.77 MB，**-79.3%**） | 番剧封面后端缩放压缩（-87.9%）+ Live2D WebP 贴图（-69%）+ 并发预加载 + Cloudflare Cache Rule |

---

## ✨ 功能与页面一览

| 页面 / 模块 | 核心功能 |
| --- | --- |
| **社区首页 `/`** | 「最新」展示最近发布的 3 篇帖子，「今日新番」按北京时间展示最多 6 部作品；两栏独立加载，支持一键进入完整列表与番剧表。 |
| **帖子列表 `/posts`** | 支持 8 大社团板块筛选、置顶优先与分页跳转（每页 12 篇）；查看帖子详情后返回保留原分类与页码。 |
| **帖子详情与发布 `/post/{id}`、`/editor`** | 后端 `pulldown-cmark` + `ammonia` 预渲染安全 HTML（防 XSS）；支持 Markdown 实时预览、拖拽上传图片与音视频（≤ 10 MiB，自动 WebP 转码）、0ms 乐观更新点赞收藏与嵌套评论回复。 |
| **季度新番 `/anime`** | 按星期秒切高清放送表，优先 [Animecat](https://daily.animecat.top/open-api) 并自动降级 [Bangumi](https://github.com/bangumi/api)；后端代理并压缩缓存海报（640×900 高清 JPEG q84），前端自动识别横版海报防裁切。 |
| **东方 Live2D 交互站娘** | 支持 **博丽灵梦、雾雨魔理沙、芙兰朵露** 三角色秒切；接入 OpenAI 兼容大模型（默认 DeepSeek）通过原生 `[mood:...][motion:...]` 协议零开销驱动 8 套表情、动作组与 `ParamMouthOpenY` 口型同步；支持鼠标眼神跟随、点击头/身互动台词、桌面端左侧并排对话坞与移动端按需唤醒。 |
| **个人主页与档案 `/user/{id}`、`/profile`** | 展示头图、头像、自定义头衔、5 栏统计、Markdown 个人简介（自动识别外链）、关注列表与近期动态；学校/班级仅对本人及管理员可见；支持头像/头图 WebP 上传与双邮箱验证码安全换绑。 |
| **全局搜索 `/search`** | 支持关键词及 `#标签` 搜索，帖子（每页 12 篇）与用户（每页 6 人）独立分页并直达个人主页。 |
| **实时私信与通知 `/messages`、`/notifications`** | 基于 Tokio Hub 与 60s 一次性 Ticket 的 WebSocket 实时私信（支持撤回、按屏可见标记已读、分页加载历史记录），以及站内互动通知与社团公告。 |
| **社团介绍与管理 `/about`、`/admin`** | 完整保留社团十余年故事与部门卡片展示；`/admin` 提供用户筛选、头衔设置、禁言/封禁与全站公告管理（站娘加密配置接口 `/api/v1/admin/mascot` 保留在后端，供后续独立管理面板接入）。 |

---

## 🏗️ 系统架构与技术栈

```text
Browser (HTTP/3 + View Transitions + Lazy Live2D WebGL)
   │
   ▼
Cloudflare Edge (HTTP/3 · Brotli · /live2d/* & /_app/immutable/* Edge Cache)
   │
   ▼
HK VPS Nginx (HTTP/2 · gzip_static · Static SPA & /live2d/ & /static/uploads/)
   │
   ▼
Rust Axum Server (127.0.0.1:8080 · ~10 MB RSS · Moka Cache · WebSocket DM Hub)
   ├── PostgreSQL 14 (SQLx Migrations · 社区核心数据)
   ├── Redis 7 (刷新令牌轮换 / 重放检测 / 限流 / 一次性 WS Ticket)
   └── DeepSeek / Bangumi / Animecat Upstream APIs
```

| 层级 | 技术选型 |
| --- | --- |
| **前端** | Svelte 5 + SvelteKit（TypeScript、`adapter-static`）、Tailwind CSS v4、`openapi-typescript`、PixiJS v7 + `pixi-live2d-display`（异步按需加载） |
| **后端** | Rust（Axum 0.8 + Tokio + SQLx + Moka + `utoipa` OpenAPI + `pulldown-cmark` + `ammonia` + `image`） |
| **账号安全** | Argon2id（自动平滑升级旧 bcrypt 哈希）、HttpOnly Cookie 双令牌轮换 + 重放检测、CSRF 双重提交校验、Redis 登录与验证码限流 |
| **边缘与部署** | Cloudflare → Nginx → systemd 单静态 `x86_64-unknown-linux-musl` 二进制 + 原子软链切换与健康检查自动回滚 |
| **CI / CD** | GitHub Actions（`rustfmt` + `clippy -D warnings` + 单元/集成测试 + OpenAPI 同步门禁 + `svelte-check` + 65 KB 入口包预算 + `Production` 自动部署） |

---

## 📦 目录结构

```text
react-amine-web/
├── backend/              # Rust 后端服务（Axum + SQLx + utoipa）
│   ├── src/
│   │   ├── routes/       # 认证、用户、关系、帖子、评论、互动、私信、新番、站娘、管理等路由
│   │   └── bin/          # export-openapi 类型导出工具
│   ├── migrations/       # PostgreSQL SQL 迁移脚本
│   ├── tests/            # 后端集成测试
│   └── Cargo.toml
├── frontend/             # Svelte 5 + SvelteKit 前端应用
│   ├── src/
│   │   ├── routes/       # 全站页面路由（首页、帖子、新番、个人主页、编辑器、私信、管理后台等）
│   │   └── lib/          # 自动生成的 OpenAPI 客户端、状态管理、Live2D 引擎与公共组件
│   └── package.json
├── deploy/               # Nginx / Caddy 网关与 systemd 生产服务配置
├── .github/              # GitHub Actions CI/CD 工作流、CODEOWNERS 与 PR 模板
├── CONTRIBUTING.md       # 本地开发、测试、规范与部署详解
└── LICENSE               # MIT License
```

> Live2D 运行时与三角色静态模型文件（`core/`、`reimu/`、`marisa/`、`flandre/`）不进入 Git 仓库，生产环境托管于 VPS `/opt/amine-web/shared/live2d/` 并经 Nginx + Cloudflare 边缘缓存分发。

---

## 🚀 本地快速开始

前置环境：**Node.js ≥ 22**、**pnpm 12**、**Rust stable**、**PostgreSQL 14+**（本地开发 Redis 可选，生产环境必需）。详细步骤（含 Windows PowerShell 命令、SMTP 与集成测试配置）请参阅 [CONTRIBUTING.md](./CONTRIBUTING.md)。

1. 创建独立的本地 PostgreSQL 数据库，复制 [`backend/.env.example`](./backend/.env.example) 为 `backend/.env` 并填写 `DATABASE_URL` 与随机密钥（本地无 Redis 时留空 `REDIS_URL=`）。
2. 在两个终端中分别启动后端与前端（后端启动会自动执行数据库迁移）：

```bash
# 终端一 · 启动 Rust 后端
cd backend
cargo run --bin amine-server

# 终端二 · 启动 SvelteKit 前端
cd frontend
pnpm install --frozen-lockfile
pnpm dev --host 127.0.0.1
```

访问 `http://127.0.0.1:5173/`（后端健康检查：`http://127.0.0.1:8080/api/v1/health`）。修改后端接口后，运行以下两条命令同步 OpenAPI 与前端 TypeScript 类型：

```bash
cd backend && cargo run --bin export-openapi -- ../frontend/src/lib/api/openapi.json
cd ../frontend && pnpm gen:api
```

---

## 🔄 发布与维护

- [`deploy-prod.yml`](./.github/workflows/deploy-prod.yml) 绑定 GitHub `Production` 环境，监听 `main` 分支中 `backend/`、`frontend/`、`deploy/` 或工作流自身的变更自动编译 musl 静态二进制与预压缩前端，通过 rsync 原子切换并校验 `/api/v1/health`（失败自动回滚）。
- 仅修改 Markdown 文档或推送功能分支不会触发生产发布。

---

## 👥 开发团队

- [@rubbishbro](https://github.com/rubbishbro) - 项目负责人 / 架构与全栈开发
- [@Lilizi-ovo](https://github.com/Lilizi-ovo) - 全栈与前端开发
- [@kondaidaidaisuki-dot](https://github.com/kondaidaidaisuki-dot) - 前端开发
- 感谢历届 E=mc² 动漫社成员（warma 等）的内容贡献与建议支持

## 📝 参与贡献

欢迎提交 Issue 与 Pull Request，提交前请先阅读 [CONTRIBUTING.md](./CONTRIBUTING.md)。

## 📄 开源协议

本项目基于 [MIT License](./LICENSE) 开源。
