---
title: "参考手册导览"
description: "Oxitone TypeScript 工作区包、Rust Crate 架构映射，以及完整 API、40 款立体声效果器与迁移指南入口。"
order: 1
---

本节汇集 Oxitone 的全部核心接口契约、内置音源与效果器目录以及开发期变更迁移说明。

## TypeScript 工作区包

| 包名 | 职责说明 |
| --- | --- |
| `oxitone` | 统一原生编曲入口，聚合 `Project`、构建器、预设、采样导入、原生引擎门面与 `oxitone/oxp` |
| `@oxitone/core` | `Project`、乐句/轨道构建器、内置音源/效果器辅助函数、自动化与便携工程读写 |
| `@oxitone/oxp` | OXP 1.0 打包 SDK（`OXP1` 固实与目录包）、完整性校验器、`typegen` 与 `oxitone.json` 解析器 |
| `@oxitone/samples` | `importSample` 元数据解析与规范化 WAV 采样缓存 |
| `@oxitone/soundpacks` | 81 款开源许可（CC0 / CC-BY）多采样乐器预设与 9 套采样鼓组 |
| `@oxitone/midi` | 标准 MIDI（SMF）导出门面与选项/报告类型 |
| `@oxitone/protocol` | 版本化协议 Schema、规范化编码与稳定错误码 |
| `@oxitone/native` | 底层原生引擎门面、`.oxp` 注册与平台二进制解析 |
| `@oxitone/web` | 浏览器与 Wasm 入口（`WasmEngine`、`WebAudioSession`、`oxitone.wasm`、`oxitone-lite.wasm`） |
| `@oxitone/cli` | `oxp`、`daw`、`preview`、`build`、`inspect`、`render`、`export-midi`、`soundpacks`、`doctor` 命令 |

## 核心 Rust Crates

- **`crates/oxitone`**：纯 Rust 宿主引擎门面，用于非 JS 原生宿主集成。
- **`crates/plugin`（`oxitone-plugin`）**：零宿主依赖的 Plugin ABI v3 开发 SDK。
- **`crates/oxp`（`oxitone-oxp`）**：原生 `OXP1` 固实容器与 `*.oxp/` 目录包读写与安全校验器。
- **`crates/oxp-builtin`**：将全部 52 款内置插件逐一构建为独立 ABI v3 `.oxp` 包的封装 crate。
- **`crates/engine` / `crates/dsp` / `crates/graph` / `crates/render`**：实时音频图编译、合成器/效果器 DSP、总线混音与离线导出核心。

## 深入查阅

- [TypeScript 与原生 API 指南](/docs/reference/api)
- [40 款内置立体声效果器目录](/docs/reference/effects)
- [兼容性与迁移说明](/docs/reference/migrations)
