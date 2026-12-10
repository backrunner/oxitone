---
title: "参与贡献与安全策略"
description: "MPL-2.0 开源许可、提交信息格式、模块划分约定与安全问题反馈方式。"
order: 3
---

欢迎通过 Issue、Pull Request、插件示例或文档补充参与 Oxitone 开发。

## 开源许可

Oxitone 使用 **Mozilla Public License 2.0（MPL-2.0）** 许可。品牌字标使用的 Manrope 字体遵循 SIL OFL 1.1；可选下载的采样音色包各自保留原始的 CC0 / CC-BY 署名与许可要求。

## 开发约定

- **提交格式**：使用 Conventional Commits（`type(scope): description`，类型与作用域均为小写，例如 `feat(oxp): add solid container verification`）。
- **目录职责**：公开 TypeScript 接口放在 `packages/*/src`，Rust 原生实现放在 `crates/*`；`packages/native-generated` 为构建自动生成的绑定文件，请勿手工修改。
- **文件粒度**：每个手写源码文件聚焦单一职责，通常控制在 150–250 行，超过约 300 行前按职责拆分。
- **及时清理旧实现**：在未发布阶段，完成调用方、测试和文档迁移后直接移除被取代的接口，不保留冗余兼容层。
- **文档与代码同步**：改动对外 API、协议格式或运行时行为时，需同步更新 `.agents/docs/` 规格说明、仓库 `docs/` 与自动化测试。

## 安全漏洞反馈

如果发现涉及插件加载、OXP 容器解析、路径穿越、内存安全或浏览器沙箱的问题，请不要直接公开提交 Issue，而是通过 GitHub Security Advisory 或仓库 `SECURITY.md` 中提供的私密渠道联系维护者。
