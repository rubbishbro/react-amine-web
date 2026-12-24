## 变更摘要

<!-- 一句话说明本次 PR 解决了什么问题或新增了什么功能，如有相关 Issue 请写 Closes #123 -->

## 影响范围

- [ ] 前端 (`frontend/` - Svelte 5 + SvelteKit)
- [ ] 后端 (`backend/` - Rust Axum)
- [ ] 数据库迁移 (`backend/migrations/`)
- [ ] 鉴权 / 安全边界
- [ ] 部署 / CI 配置 (`.github/` / `deploy/`)
- [ ] 性能优化

## 验证与证据

<!-- 请根据改动类型提供对应验证证据 -->
- **前端改动**：附上桌面端 + 移动端截图/录屏（及预览链接）
- **后端改动**：说明已新增或通过的 `cargo test` 用例
- **性能改动**：附上首屏包体积（Bundle Size）或接口响应耗时前后对比

## 契约与兼容检查

- [ ] 若修改了后端 API 请求/响应结构，已重新生成 `frontend/src/lib/api/schema.d.ts`
- [ ] 若包含数据库迁移，已确认兼容现有生产数据且具备回滚预案
- [ ] 未提交任何 `.env`、密钥、Token 或大体积未压缩原始图片（背景/插画须转 WebP/AVIF）
- [ ] 本地已通过对应检查（后端 `cargo fmt --check && cargo clippy && cargo test`；前端 `pnpm check && pnpm build`）

## 回滚方案

<!-- 默认：git revert 本 PR 后触发重新部署；如含数据库结构变更请说明回滚步骤 -->
