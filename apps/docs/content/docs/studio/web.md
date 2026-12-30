---
title: "浏览器与 WebAssembly"
description: "将 Rust 音频引擎编译为无导入的 oxitone.wasm 与轻量版 oxitone-lite.wasm，在浏览器和 Wasm 运行时中执行相同 DSP。"
order: 3
---

Oxitone 可将 Rust 音频引擎编译为一个不依赖外部宿主导入的 `wasm32-unknown-unknown` 模块。浏览器、Node 和 Wasmtime 执行的是与原生引擎完全相同的音频图编译器、调度器、合成器、采样器、效果链、总线混音与 WAV/MIDI 编码器。

## 两种预置构建产物

| 产物 | 导出路径 | 包含内容 |
| --- | --- | --- |
| `oxitone.wasm`（完整版） | `@oxitone/web/oxitone.wasm` | 全部 52 款内置插件、压缩音频解码（FLAC/MP3/MP4/OGG/AAC）、内存 WAV/MIDI 导出与示例鼓机静态 Plugin ABI 适配 |
| `oxitone-lite.wasm`（轻量播放版） | `@oxitone/web/oxitone-lite.wasm` | 保留 WAV/AIFF PCM 导入、常用混音效果器（`eq`、`filter`、`compressor`、`gate`、`limiter`、`delay`、`reverb`、`chorus`、`saturator`、`utility`、`balance`）与核心音源（`wavetable`、`sampler`、`multisampler`、`drumkit`），移除压缩解码器和离线导出器以减小下载体积 |

## 构建并运行浏览器示例

```sh
rustup target add wasm32-unknown-unknown --toolchain stable
pnpm build:wasm
pnpm example:web
```

打开终端显示的本地地址（默认 `http://127.0.0.1:4173`）后点击 Play 激活浏览器 `AudioContext`。页面支持实时输出示波器、进度拖动、8 秒 WAV 下载，以及修改 `examples/web/src/song.ts` 后的自动热更新。

在下载按钮旁的 **Resampling** 选择重采样档位，默认 `256-sinc`。播放前即可下载 24 位 WAV。
此时使用快照采样率，内置 Glass 示例使用 48 kHz。加载播放工程后，导出沿用该工程的采样率。

如果只需要轻量产物，可运行 `pnpm build:wasm:lite`；若宿主机已安装 Binaryen 的 `wasm-opt`，构建脚本会自动执行 `wasm-opt -Os`。

## 在离线或非浏览器环境使用 `WasmEngine`

```ts
import { readFile } from "node:fs/promises";
import { Pattern, Project, WasmEngine } from "@oxitone/web";

const project = new Project({ sampleRate: 48000, seed: 7 });
project
  .addTrack()
  .use(project.addChannel())
  .add(new Pattern({ lengthBeats: 4, notes: [{ pitch: 60, start: 0, duration: 1, velocity: 0.8 }] }))
  .at({ bar: 1 });

const engine = await WasmEngine.create(await readFile("packages/web/dist/oxitone.wasm"));
try {
  engine.compile(project);
  const wavBytes = engine.renderWav({ frames: 96000, resampleQuality: "512-sinc" });
  console.log("Rendered bytes:", wavBytes.byteLength);
} finally {
  engine.dispose();
}
```

示例在 48 kHz 下导出两秒浮点 WAV。`resampleQuality` 可选 `"64-sinc"`、`"256-sinc"`（默认）
或 `"512-sinc"`，只影响本次导出的素材重采样和播放插值。输出采样率沿用工程设置，
`bitDepth` 和 `dither` 可分别指定。

在浏览器中实时播放请使用 `@oxitone/web` 提供的 `WebAudioSession`。它在 Web Worker 中渲染音频块并写入 `SharedArrayBuffer`，AudioWorklet 回调只从共享环形缓冲复制 PCM，不会阻塞主线程。

> COOP/COEP 响应头配置、内存采样上传以及自定义 Cargo feature 裁剪参数见英文同步文档 [Wasm & Web Audio](/docs/en/studio/web)。
