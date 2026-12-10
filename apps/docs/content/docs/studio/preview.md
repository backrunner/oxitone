---
title: "GPUI 原生预览与 DAW"
description: "使用 oxitone preview 与 oxitone daw 启动 macOS 原生 GPUI 工作室，体验 DAW <=> Code 双向源码同步与 VS Code 联动。"
order: 2
---

![Oxitone 原生 GPUI 工作室](/screenshots/preview-light.png)

Oxitone 内置基于 **GPUI** 与同一套 Rust 实时音频引擎打造的 macOS 原生桌面应用，提供两种模式：

- **`oxitone preview <entry>`**：只读实时监听模式。默认开启文件监听，修改并保存任意导入的 TypeScript 文件都会自动重新求值并在播放中热替换音频图；若出现语法或校验错误，则保留上一个有效的播放状态并展示诊断。
- **`oxitone daw <entry>`**：可编辑的 **源码驱动 DAW 模式（`DAW <=> Code`）**。你在播放列表、钢琴卷帘、混音台、速度轨、自动化曲线与插件面板中的编辑都会通过 Document Service 实时同步到 TypeScript 草稿，点击 Save 后通过日志化原子写入持久化到源文件，且 Undo/Redo 共享同一份工程历史。

## 构建并启动原生应用

在完成基础工作区构建后：

```sh
pnpm build:preview
pnpm install:cli

# 以只读预览打开离线示例
oxitone preview examples/offline/src/preview.ts

# 以双向 DAW 模式打开 43 轨旗舰工程
pnpm example:horizon:prepare
oxitone daw examples/after-the-horizon
```

应用启动后默认处于停止状态；按下 `Space` 或点击 Play 开始监听。包含 `oxitone.json` 的目录会自动解析 `entry`、`sourceRoots`、`exclude` 以及项目级/全局 `.oxp` 插件依赖。

## 单文件工程构建（`oxitone build`）

`oxitone build` 与 `oxitone preview` 使用 esbuild 将本地导入、JSON 与静态动态导入打包为单个带 SourceMap 的 ESM 文件：

```sh
oxitone build examples/after-the-horizon -o target/examples/after-the-horizon.mjs
oxitone preview target/examples/after-the-horizon.mjs
```

## VS Code 扩展联动

仓库 `packages/editor-vscode` 提供了配套 VS Code 扩展，可将编辑器中的 TypeScript 标签页连接到正在运行的 DAW Document Service，共享未保存草稿、冲突审阅与日志化保存：

```sh
pnpm --filter oxitone-vscode package
# 安装生成的 target/oxitone-vscode.vsix 后运行命令：
# Oxitone: Open Project in DAW / Oxitone: Connect to DAW Session
```

## 在 Bun 与 Deno 中驱动 DAW

```sh
bun run --bun packages/cli/dist/index.js daw examples/offline/src/preview.ts
deno run --node-modules-dir=manual --allow-read --allow-write --allow-env --allow-run --allow-ffi --allow-sys --allow-net \
  packages/cli/dist/index.js daw examples/offline/src/preview.ts
```

> 关于入口文件契约、编辑作用域限制、快捷键与故障排查的完整细节，请查阅英文同步文档 [Native Preview & GPUI DAW](/docs/en/studio/preview)。
