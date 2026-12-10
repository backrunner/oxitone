---
title: "参与共建与安全策略"
description: "Oxitone 开源许可（MPL-2.0）、代码提交约定、模块边界规范与安全漏洞披露渠道。"
order: 3
---

欢迎以 Issue、Pull Request、插件示例或文档改进的方式参与 Oxitone 建设！

## 许可协议

Oxitone 以 **Mozilla Public License 2.0（MPL-2.0）** 开源发布。品牌字标所用字体 Manrope 遵循 SIL OFL 1.1；多采样乐器音色包各自保留其原始 CC0 / CC-BY 开源署名与许可说明。

## 开发与提交约定

- **提交规范**：遵循 Conventional Commits 格式 `type(scope): description`（小写类型与作用域，如 `feat(oxp): add solid container verification`）。
- **包与目录边界**：公开 TypeScript 契约放在 `packages/*/src`，Rust 原生实现放在 `crates/*`；`packages/native-generated` 为构建生成产物，切勿手改。
- **文件职责聚焦**：手写源码文件保持单一职责，建议控制在 150–250 行并在超过约 300 行前拆分模块。
- **无废弃垫片**：在未发布阶段，完成调用方、测试与文档迁移后直接移除被取代的旧契约，不保留冗余兼容层。
- **文档同步**：任何对外 API、协议或行为变更必须同步更新 `.agents/docs/` 规格说明、仓库 `docs/` 与测试用例。

## 安全策略

若你发现涉及插件加载、OXP 容器解析、路径穿越、内存安全或浏览器沙箱的安全问题，请勿公开提交 Issue，请通过 GitHub Security Advisory 或仓库 `SECURITY.md` 中列出的私密渠道报告，以便我们在公开披露前完成修复与校验。
