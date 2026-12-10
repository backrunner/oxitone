---
title: "兼容性与迁移说明"
description: "协议版本策略、从 Plugin ABI v1/v2 与裸动态库迁移到统一 ABI v3 / OXP 1.0，以及近期行为变更对照。"
order: 4
---

Oxitone 目前处于预发布阶段（pre-1.0），项目格式与原生协议主版本为 `1.0`。遇到不支持的持久化格式版本时，引擎会直接拒绝加载，不会擅自改写或删除用户的恢复数据。

## 常见迁移对照

| 旧用法 | 当前推荐用法 / 行为 |
| --- | --- |
| 分别安装多个编曲子包 | 统一从 `oxitone` 导入编曲构建器、预设、采样和 `oxitone/oxp`；底层包继续依赖 `@oxitone/native` 以避免循环依赖 |
| Plugin ABI v1 / v2 (`oxitone_plugin_entry_v1` / `v2`) | 升级为统一 Plugin ABI v3（`oxitone_plugin_entry_v3`、`abiMajor: 3`、14 项能力标志、`validate_config`、`sync_lookahead_frames`、扩展采样视图与走带时钟）；已移除旧 v1/v2 兼容层 |
| 在歌曲 `.ts` 中硬编码本地 `.dylib` 路径和内联清单 | 使用 `oxitone oxp pack` 打包为独立 `.oxp`（`OXP1` 单文件或 `*.oxp/` 目录包），在 `oxitone.json` 中声明项目/全局依赖，在代码中用无路径的 `plugin()` / `instrumentPlugin()` / `effectPlugin()` 配合 `oxitone oxp typegen` |
| 只能使用耦合编译的内置插件 | 全部 52 款内置插件均符合 ABI v3 并可通过 `crates/oxp-builtin` 单独打包；传入 `loadBuiltins: false` 即可仅用 `.oxp` 运行 |
| 仅导出 JSON 快照保存工程 | 使用 `Project.save` / `Project.load` 保存便携采样资产和完整可编辑状态 |
| 手动给 Slicer 赋 `tempoFactor` | 改用 `tempoSync: "repitch"`；`tempoFactor` 现由引擎根据工程变速轨自动计算 |
| 旧格式插槽自动化路径 | 统一改为 `insert.<index>.parameter.<id>`、`insert.<index>.mix` 或 `insert.<index>.bypass` |
| 解析 CLI 纯文本报错 | CLI 报错统一向 `stderr` 输出结构化 JSON，包含稳定 `code` 和 `details` 字段 |

> 完整的英文变更记录与细节说明见同步文档 [Compatibility & Migration Notes](/docs/en/reference/migrations)。
