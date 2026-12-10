---
title: "浏览器与 WebAssembly"
description: "将 Rust 音频引擎编译为无导入的 oxitone.wasm 与轻量版 oxitone-lite.wasm，在浏览器与 Wasm 运行时执行同一套 DSP。"
order: 3
---

Oxitone 可将完整的 Rust 音频引擎编译为一个 **零外部导入（import-free）的 `wasm32-unknown-unknown` 模块**。Node、Wasmtime 与现代浏览器运行的是完全相同的音频图编译器、调度器、合成器、采样器、效果链、总线混音与 WAV/MIDI 编码器。

## 两个内置构建产物

| 产物 | 导出路径 | 包含能力 |
| --- | --- | --- |
| `oxitone.wasm`（完整版） | `@oxitone/web/oxitone.wasm` | 全部 52 款内置插件、压缩格式解码（FLAC/MP3/MP4/OGG/AAC）、WAV & MIDI 内存导出与示例鼓机静态 ABI v3 适配 |
| `oxitone-lite.wasm`（轻量实时版） | `@oxitone/web/oxitone-lite.wasm` | 保留 WAV/AIFF PCM 导入、核心混音效果器（`eq`、`filter`、`compressor`、`gate`、`limiter`、`delay`、`reverb`、`chorus`、`saturator`、`utility`、`balance`）及核心音源（`wavetable`、`sampler`、`multisampler`、`drumkit`），剔除压缩解码器与离线导出器以大幅缩减体积 |

## 构建并启动浏览器示例

```sh
rustup target add wasm32-unknown-unknown --toolchain stable
pnpm build:wasm
pnpm example:web
```

打开控制台输出的本地地址（默认 `http://127.0.0.1:4173`）并点击 Play 授权浏览器 `AudioContext`。支持实时输出波形、进度拖拽、8 秒 WAV 下载以及编辑 `examples/web/src/song.ts` 自动热更新。

若仅需轻量产物，运行 `pnpm build:wasm:lite`；若安装了 Binaryen 的 `wasm-opt`，构建脚本会自动执行 `wasm-opt -Os` 体积优化。

## 在非浏览器或离线环境调用 `WasmEngine`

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
  const wavBytes = engine.renderWav({ tailSeconds: 0.25 });
  console.log("Rendered bytes:", wavBytes.byteLength);
} finally {
  engine.dispose();
}
```

浏览器实时回放请使用 `@oxitone/web` 提供的 `WebAudioSession`（基于 Web Worker + `SharedArrayBuffer` + `AudioWorklet`），AudioWorklet 回调仅从共享环形缓冲区复制已渲染 PCM，确保零主线程卡顿。

> 完整的浏览器响应头（COOP/COEP）、采样上传与特性裁剪参数请查阅英文同步文档 [Wasm & Web Audio](/docs/en/studio/web)。
