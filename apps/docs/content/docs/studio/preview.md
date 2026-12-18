---
title: "原生预览与 GPUI DAW"
description: "构建 Oxitone.app，创建、编辑和分发 .oxi 单文件工程，使用 CLI 预览并与 VS Code 联动。"
order: 2
---

![Glass Harbor 播放中的编排区、钢琴卷帘和混音台](/screenshots/preview-light.png)

查看[浅色工作区原图](/screenshots/preview-light.png)或[深色工作区原图](/screenshots/preview-dark.png)。

上图是《Glass Harbor》播放时的原生工作区。上方编排区显示各轨片段，下方并排显示钢琴卷帘与混音台。点击编排总览可定位拍点，拖动总览可平移视口，按住 ⌘ 滚动则围绕鼠标位置缩放。点击轨道左侧的设备图标可以直接打开音源。

## 独立 Mac 应用

在仓库安装好依赖后运行以下命令。构建使用当前架构，需要带许可证的独立 Node 24+ 发行版。

```sh
pnpm build:daw
open target/release/Oxitone.app
```

若需压缩包，执行 `pnpm build:daw --zip`，构建会在应用旁输出 `Oxitone-macos-<arch>.zip`，并重新解压核对文件与签名。

应用包含 Node、SDK、原生引擎和 VST3 辅助程序。构建产物使用本机临时签名，公开分发需要另做 Developer ID 签名与公证。

需要演示素材时，给终端授予屏幕录制权限，构建后执行 `pnpm demo:daw`。它使用模拟音频输出，生成 `target/daw-review/release/Glass Harbor Demo.zip`，包含两个可编辑工程、13 张原生窗口截图、离线 WAV 和 MIDI。

打开 **Glass Harbor - Meters.oxi**，按空格播放，点 Master 上的 **Spectrum** 看整首曲子的频谱。点击同一通道条的 FX 数量，打开声谱图、示波器、相位仪或响度计。构建时会逐字节对比两份工程导出的 WAV 和 MIDI。

执行 `pnpm gallery:daw` 可生成 52 款内置设备的离线图册。解压 `target/daw-review/release/Oxitone Panels.zip`，打开 `index.html`，按 / 搜索，按方向键切换设备。每款设备都有深色宽面板和浅色窄面板，点击图片能查看原始窗口。五款分析器均显示模拟音频输出播放时采集的信号。

图片下方可以下载截图使用的 `.oxi`，也可直接在图册的 `examples/` 目录中找到它。用 Oxitone 打开后按空格播放。乐器在轨道左侧的图标里，效果器和分析器在混音台 Keys 通道的第一个插槽。采样类工程已包含音频素材。工程会运行 TypeScript，请只打开可信文件。

- 选择 **Glass Harbor**，将 24 小节示例另存到指定位置，按空格开始播放。试着打开 Glass motif 的波表音源或 Felt keys 的效果链。
- 用 ⌘N 新建单个 `.oxi` 文件，⇧⌘N 新建 TypeScript 项目目录，⌘O 打开已有歌曲。也可以把单个 `.oxi`、项目目录、`oxitone.json` 或 TypeScript 入口拖到欢迎页。拖入旧工程或从 Finder 双击打开时，先检查路径并确认是否运行源码。
- 在钢琴卷帘下方调节音符力度时，可按 0、64 和 127 的刻度对齐音符。旋钮与插件图形支持按住 Shift 精调。
- 在混音台点总线或 Master 的输入数量可查看来源。点已有连接跳转到相邻通道，通过 **Change output** 切换通道输出，或在总线上用 **Add send** 添加发送。Esc 收起候选列表。
- 打开工程、音频分析、预览和导出可能以当前用户权限运行 TypeScript。只运行可信工程。收到陌生工程时可先解包审阅源码。

## 单文件工程

`.oxi` 用一条压缩数据流保存 TypeScript 项目及素材。按 ⌘S 写回当前文档。按 ⇧⌘S 可将有效草稿另存为新的 `.oxi`，原文档仍保留未保存的修改。如果其他窗口改写了原文件，请先另存副本再重新打开。音频默认导出到原文件旁。

```sh
oxitone init draft.oxi
oxitone daw draft.oxi
oxitone unpack draft.oxi -o ./song
oxitone pack ./song -o version-two.oxi
oxitone project check version-two.oxi
oxitone render version-two.oxi mix.wav
oxitone export-midi version-two.oxi score.mid
```

打包和解包只读取清单和文件，不运行歌曲，也不覆盖已有目标。省略 `-o` 即在输入旁添加或去掉后缀。打包目录需要 `oxitone.json`。散放的 TS 歌曲可从 DAW 另存副本，只收集入口、项目内导入、草稿和使用的采样。单文件只读预览加载一次，执行 `build` 和 `project upgrade` 前需解包。

打包前检查整个目录，包括未引用的文件和本地插件。打包会跳过常见构建目录、版本库、已安装依赖、嵌套工程以及 `.env` 和 `.npmrc` 等文件。它不会使用 `.gitignore`，也无法识别所有敏感文件。采样应放在工程内，接收者需另行准备外部插件和依赖。

如果本地插件放在 `target`、`build` 或 `dist` 下，请在 `oxitone.json` 的 `plugins.directories` 列出插件所在目录，或在依赖的 `path` 中指定项目内的相对路径。打包会保留列出目录的所有直属 `.oxp` 文件或目录包，以及显式指定的本地 `.oxp`，跳过其他构建产物。分享前请检查插件是否支持接收者的 Mac 架构。

OXI1 仅接受普通文件和目录，最多 65,536 项，索引上限为 8 MiB，展开后上限为 8 GiB。SHA-256 校验用于检测损坏，不能证明来源可信。

脚本也可以从 `@oxitone/cli/source` 直接调用相同的打包与解包逻辑。两个操作都返回新目标的绝对路径，保留输入文件或目录。

```ts
import { packProject, unpackProject } from "@oxitone/cli/source";

const song = await packProject("./my-song", "./take.oxi");
const folder = await unpackProject(song, "./restored");
```

## CLI 查看与编辑

- **`oxitone preview <entry>`**：只读预览模式。目录与源码文件默认开启监听，保存任意本地导入的 TypeScript 文件后会自动重新求值并在播放中切换音频图；如果代码编译或校验失败，会展示错误诊断并保持上一次有效工程继续播放。
- **`oxitone daw <entry>`**：可编辑的双向同步模式（`DAW <=> Code`）。播放列表、钢琴卷帘、混音台、速度轨、自动化曲线和插件面板上的编辑会经由 Document Service 实时同步到 TypeScript 草稿；点击 Save 时通过带恢复日志的原子写入保存源文件，且 Undo/Redo 共享同一份工程历史。

## 构建并启动

在完成基础工作区构建后：

```sh
pnpm build:preview
pnpm install:cli

# 以只读预览模式打开离线示例
oxitone preview examples/offline/src/preview.ts

# 以双向 DAW 模式打开 50 轨示例工程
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
