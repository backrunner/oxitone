---
title: "插件架构与 ABI"
description: "Oxitone 如何通过统一的 Plugin ABI 接口与 OXP 打包格式，让全部 52 款内置插件和第三方插件共享同一套运行与分发机制。"
order: 1
---

Oxitone 的音源、效果器和分析可视化器全部基于两套配套标准开发，既可以让插件脱离主程序独立分发，也能完整保持 `DAW <=> Code` 双向源码编辑：

- **[Plugin ABI](/docs/plugins/oxp)**（`include/oxitone_plugin.h`、`oxitone-plugin` crate）：统一的 C ABI 入口 `oxitone_plugin_entry_v1`。第三方 Rust/C 插件和全部 52 款内置插件（7 款音源、40 款立体声效果器、5 款 DAW 可视化器）都实现同一套接口。
- **[OXP 打包标准](/docs/plugins/oxp)**（`@oxitone/oxp`、`oxitone/oxp`、`oxitone-oxp` crate、`oxitone oxp ...` CLI）：单插件打包和分发格式，支持自定义单文件容器 `OXP1` 和同构目录包 `*.oxp/`，内含跨架构二进制、声明式 `ui/panel.json` 以及自动生成的 TypeScript 类型定义。
- **[插件面板与声明式 UI](/docs/plugins/plugin-ui)**：内置插件、`.oxp` 包与动态库共用同一套 GPUI 面板 Schema。

## ABI 接口能力

Plugin ABI 将音源、效果器和可视化器所需的宿主能力统一在一套 C ABI 规范中：

| 能力 | 说明 |
| --- | --- |
| 统一入口符号 | 导出 `oxitone_plugin_entry_v1`，声明 `abiMajor: 1`、插件 ID、版本、声道布局与参数列表 |
| 14 项能力标志 | 明确声明插件是否需要采样资源、动态资源租约、侧链输入、走带时钟、前瞻延迟、结构化状态、可视化探针或配置校验 |
| 扩展采样视图 (`OxiResourceViewV1`) | 向插件传递 PCM 采样帧、循环点区间（`loop_start_frames` / `loop_end_frames`）以及动态多资源租约 |
| 走带时钟 (`OxiTransportInfoV1`) | 实时提供当前 BPM、拍号、拍位置和播放状态，供拍同步 LFO、Delay 或音序器使用 |
| 编译期校验与延迟同步 | 提供 `validate_config` 与 `sync_lookahead_frames`，在构建音频图时完成参数校验与延迟补偿（PDC） |
| 零宿主依赖 Rust SDK | `crates/plugin`（`oxitone-plugin`）提供安全的 Rust 封装与参数描述辅助工具，不依赖主引擎内部类型 |

## 内置插件与 `loadBuiltins`

默认情况下，引擎会自动注册编译在内部的 52 款插件（`loadBuiltins: true`）。每款内置插件也都可以通过 `crates/oxp-builtin` 单独编译成 `.oxp`。运行 `pnpm build:oxp --all` 可生成 56 个独立包，包括 Bitwave、Patina 和两个示例插件。

**Bitwave**（`oxitone.bitwave`）是独立分发的 8-bit 乐器，提供双脉冲、阶梯三角波、长短循环噪声和 16 个预设。工程声明依赖后，用 `instrumentPlugin("oxitone.bitwave", { dutyA: 1, arp: 3 })` 创建小三和弦琶音。打开 **Color**，调高 Warmth 加入模拟饱和，或调高 Crush 并选择 3 到 12 位的量化精度。两种效果默认关闭，可以叠加。

在仓库中运行 `pnpm example:bitwave`，即可在 `examples/bitwave/target/` 生成本机插件和三版等响度试听曲 `star-hop.wav`、`star-hop-analog.wav`、`star-hop-bitcrush.wav`。

**Patina**（`oxitone.patina`）是独立分发的六级复古染色与介质质感效果器，集成了晃动与磁带掉磁、2× 过采样多电路饱和（Tube / Tape / Transistor / Transformer）、采样率降频与三模式位深量化、七种介质箱体频响（Flat / Vinyl / Cassette / Tube Radio / Telephone / Small Speaker / Dark Felt）、输入跟随表面底噪及低频单声道聚拢，内置三页 GPUI 面板和 14 套预设。运行 `pnpm example:patina` 可在 `examples/patina/target/` 构建插件并导出试听曲 `velvet-attic.wav`。

如果需要完全通过外部 `.oxp` 插件运行工程，传入 `loadBuiltins: false` 即可关闭编译期内置注册：

```ts
import { Project } from "oxitone";

const project = new Project();
// 关闭内置注册后，包括内置音源与效果器在内的所有插件均从项目或全局 .oxp 加载
await project.renderWav({
  path: "out.wav",
  loadBuiltins: false,
});
```

44 轨示例工程 *After the Horizon* 已在 `loadBuiltins: false` 下完整验证通过，输出母带 WAV 与默认模式逐字节一致。

## 相关文档

- [OXP 打包、跨架构分发与 `oxitone.json` 解析](/docs/plugins/oxp)
- [插件面板与声明式界面 (`ui/panel.json`)](/docs/plugins/plugin-ui)
- [40 款内置立体声效果器目录](/docs/reference/effects)
