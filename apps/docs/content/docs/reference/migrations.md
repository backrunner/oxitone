---
title: "兼容性与迁移说明"
description: "了解协议版本策略、从 Plugin ABI v1/v2 与裸动态库迁移到统一 ABI v3 / OXP 1.0，以及核心行为变更。"
order: 4
---

Oxitone 当前处于预发布（pre-1.0）阶段，项目格式与原生协议主版本为 `1.0`。不支持的持久化格式会被直接拒绝，不会静默改写或删除用户恢复数据。

## 主要演进对照

| 早期用法 | 当前标准 API / 行为 |
| --- | --- |
| 分别安装多个编曲子包 | 直接使用统一入口 `oxitone`（聚合编曲、预设、采样、原生门面与 `oxitone/oxp`）；底层模块继续使用 `@oxitone/native` 避免循环依赖 |
| Plugin ABI v1 / v2 (`oxitone_plugin_entry_v1` / `v2`) | 全面升级为统一 **Plugin ABI v3**（`oxitone_plugin_entry_v3`、`abiMajor: 3`、14 项能力标志、`validate_config`、`sync_lookahead_frames`、扩展资源视图与走带时钟）；已移除旧 v1/v2 兼容垫片 |
| 在歌曲 `.ts` 中硬编码本地 `.dylib` 路径与内联清单 | 使用 `oxitone oxp pack` 打包为独立 `.oxp`（`OXP1` 固实或 `*.oxp/` 目录包），在 `oxitone.json` 中声明项目/全局依赖，并在代码中使用无路径的 `plugin()` / `instrumentPlugin()` / `effectPlugin()` 与 `oxitone oxp typegen` |
| 仅耦合运行内置插件 | 全部 52 款内置插件均遵循 ABI v3 并可通过 `crates/oxp-builtin` 独立编译打包；传入 `loadBuiltins: false` 即可运行纯 `.oxp` 解耦宿主 |
| 仅用 JSON 快照保存工程 | 使用 `Project.save` / `Project.load` 保留便携采样资产与完整可编辑构建器 |
| 手动给 Slicer 设置 `tempoFactor` | 改用 `tempoSync: "repitch"`；`tempoFactor` 现由引擎宿主自动跟随工程变速轨计算 |
| 未知插槽自动化路径 | 统一使用 `insert.<index>.parameter.<id>`、`insert.<index>.mix` 或 `insert.<index>.bypass` |
| 解析 CLI 错误文本 | CLI 错误统一在 `stderr` 输出结构化 JSON，包含稳定 `code` 与 `details` |

> 完整英文迁移说明与历史行为细节请查阅同步页面 [Compatibility & Migration Notes](/docs/en/reference/migrations)。
