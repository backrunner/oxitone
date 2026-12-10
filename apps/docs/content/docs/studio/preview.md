---
title: "原生预览与 GPUI DAW"
description: "使用 oxitone preview 与 oxitone daw 启动 macOS 原生应用，进行实时监听、源码双向编辑以及 VS Code 联动。"
order: 2
---

![Oxitone 原生 GPUI 预览界面](/screenshots/preview-light.png)

Oxitone 附带一个基于 GPUI 和同一套 Rust 音频引擎构建的 macOS 原生应用，通过 CLI 提供两种启动模式：

- **`oxitone preview <entry>`**：只读预览模式。默认开启文件监听，保存任意本地导入的 TypeScript 文件后会自动重新求值并在播放中切换音频图；如果代码编译或校验失败，会展示错误诊断并保持上一次有效工程继续播放。
- **`oxitone daw <entry>`**：可编辑的双向同步模式（`DAW <=> Code`）。播放列表、钢琴卷帘、混音台、速度轨、自动化曲线和插件面板上的编辑会经由 Document Service 实时同步到 TypeScript 草稿；点击 Save 时通过带恢复日志的原子写入保存源文件，且 Undo/Redo 共享同一份工程历史。

## 构建并启动

在完成基础工作区构建后：

```sh
pnpm build:preview
pnpm install:cli

# 以只读预览模式打开离线示例
oxitone preview examples/offline/src/preview.ts

# 以双向 DAW 模式打开 43 轨示例工程
pnpm example:horizon:prepare
oxitone daw examples/after-the-horizon
```

应用打开时默认处于停止状态，按 `Space` 或点击 Play 开始监听。当传入的目录包含 `oxitone.json` 时，CLI 会自动解析其中的 `entry`、`sourceRoots`、`exclude` 以及项目级和全局 `.oxp` 插件依赖。

## 单文件工程构建（`oxitone build`）

`oxitone build` 和 `oxitone preview` 使用 esbuild 将本地导入、JSON 和静态可解析的动态导入打包为单个附带 SourceMap 的 ESM 文件：

```sh
oxitone build examples/after-the-horizon -o target/examples/after-the-horizon.mjs
oxitone preview target/examples/after-the-horizon.mjs
```

## 与 VS Code 扩展联动

`packages/editor-vscode` 提供的 VS Code 扩展可将代码编辑器标签页连接到同一个 Document Service 会话，实现未保存改动同步、冲突检查与共享保存：

```sh
pnpm --filter oxitone-vscode package
# 安装生成的 target/oxitone-vscode.vsix 后运行命令：
# Oxitone: Open Project in DAW / Oxitone: Connect to DAW Session
```

## 使用 Bun 或 Deno 启动 DAW

```sh
bun run --bun packages/cli/dist/index.js daw examples/offline/src/preview.ts
deno run --node-modules-dir=manual --allow-read --allow-write --allow-env --allow-run --allow-ffi --allow-sys --allow-net \
  packages/cli/dist/index.js daw examples/offline/src/preview.ts
```

> 完整的入口文件契约、编辑作用域说明、快捷键列表与当前限制见英文同步文档 [Native Preview & GPUI DAW](/docs/en/studio/preview)。
