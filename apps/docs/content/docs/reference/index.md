---
title: "参考手册"
description: "Oxitone 的 TypeScript 包清单、Rust Crate 划分，以及 API 指南、40 款立体声效果器与迁移说明入口。"
order: 1
---

本节列出 Oxitone 的工作区模块划分，以及核心 API、内置效果器和迁移说明的索引。

## TypeScript 工作区包

| 包名 | 说明 |
| --- | --- |
| `oxitone` | 统一原生编曲入口，聚合 `Project`、构建器、预设、采样导入、原生引擎门面与 `oxitone/oxp` |
| `@oxitone/core` | `Project`、乐句/轨道构建器、内置音源/效果器辅助函数、自动化与便携工程读写 |
| `@oxitone/oxp` | OXP 1.0 打包 SDK（`OXP1` 单文件与目录包）、完整性校验器、`typegen` 与 `oxitone.json` 解析器 |
| `@oxitone/samples` | `importSample` 元数据解析与规范化 WAV 采样缓存 |
| `@oxitone/soundpacks` | 81 款开源许可（CC0 / CC-BY）多采样乐器预设与 9 套采样鼓组 |
| `@oxitone/midi` | 标准 MIDI（SMF）导出门面与选项/报告类型 |
| `@oxitone/protocol` | 版本化协议 Schema、确定性序列化编码与稳定错误码 |
| `@oxitone/native` | 底层原生引擎门面、`.oxp` 注册与宿主机二进制解析 |
| `@oxitone/web` | 浏览器与 Wasm 入口（`WasmEngine`、`WebAudioSession`、`oxitone.wasm`、`oxitone-lite.wasm`） |
| `@oxitone/cli` | `oxp`、`daw`、`preview`、`build`、`inspect`、`render`、`export-midi`、`soundpacks`、`doctor` 命令 |

## 核心 Rust Crates

- **`crates/oxitone`**：纯 Rust 宿主引擎门面，用于非 JavaScript 原生程序直接调用。
- **`crates/plugin`（`oxitone-plugin`）**：不依赖宿主内部实现的 Plugin ABI 1.0 开发 SDK。
- **`crates/oxp`（`oxitone-oxp`）**：原生 `OXP1` 容器与 `*.oxp/` 目录包读写、安全校验与缓存提取库。
- **`crates/oxp-builtin`**：将全部 52 款内置插件逐一编译为独立 ABI 1.0 `.oxp` 包的封装 crate。
- **`crates/engine` / `crates/dsp` / `crates/graph` / `crates/render`**：音频图编译、合成与效果器 DSP、总线混音以及离线渲染核心。

## 本节文档

- [TypeScript 与原生 API 指南](/docs/reference/api)
- [40 款内置立体声效果器](/docs/reference/effects)
- [兼容性与迁移说明](/docs/reference/migrations)
