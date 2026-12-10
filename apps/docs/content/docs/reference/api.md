---
title: "TypeScript 与原生 API 指南"
description: "掌握 Project、时间与乐句、7 款内置音源（波表/加法/噪声/采样/鼓组/切片）、混音发送、自动化与持久化 API。"
order: 2
---

本指南概述 Oxitone 当前开发版的核心 TypeScript 编曲接口与原生门面能力。所有运行时错误均通过 `OxitoneError` 暴露稳定 `code`、说明与可选路径信息。

## 工程、时间与乐句

- `new Project({ name?, seed?, sampleRate?, blockSize? })` 创建可编辑工程（默认 `48000 Hz`、`128` 帧）。请固定 `seed` 以保证概率音符与导出抖动的确定性。
- `project.setTempo(bpm, curve?)` 与 `project.addTempoSegment({ startBeat, bpm, curve? })` 支持 `step`、`linear`、`exponential` 变速曲线（范围 `20..999 BPM`）。
- 小节编号从 `1` 开始，拍偏移从 `0` 开始；音符起始时间、时值与片段长度以拍为单位，包络时间以秒为单位。
- `project.snapshot()` 返回脱离构建器的只读规范快照；持久化修订号推荐使用 `revisionBigInt`。

## 7 款一等内置音源

```ts
import {
  additive,
  drumkit,
  noise,
  sampler,
  slicer,
  wavetable,
} from "oxitone";

const lead = wavetable({
  oscA: { bank: "analog", position: 0.35, octave: 1, unison: 7, detune: 18 },
  oscB: { wave: "sine", octave: 0, level: 0 },
  sub: { wave: "triangle", octave: -1, level: 0.15 },
  fm: 0.12,
  filter: { type: "lowpass", cutoff: 6000 },
  amp: { attack: 0.01, decay: 0.3, sustain: 0.65, release: 0.2 },
});

const organ = additive({ harmonics: [1, 0.7, 0.5, 0.3] });
const riser = noise({ color: "white", width: 0.7 });
const keys = sampler(sample, { rootKey: 60, loop: "forward" });
const chops = slicer(sample, { slices: { grid: 8 }, tempoSync: "repitch" });
const kit = drumkit(
  [
    { sample: kickSample, rootKey: 36, role: "kick" },
    { sample: hatClosed, rootKey: 42, role: "hat", chokeGroup: 1 },
    { sample: hatOpen, rootKey: 46, role: "hat", chokeGroup: 1 },
  ],
  { playMode: "oneshot", kick: { level: 1.15 } },
);
```

此外，`oxitone/soundpacks` 提供 **81 款开源多采样乐器预设**（含 Steinway/Salamander/Felt 钢琴、吉他、贝斯、管弦乐、打击乐与 9 套真实鼓组），按需下载并经 SHA-256 校验缓存于 `~/.cache/oxitone/soundpacks`：

```sh
oxitone soundpacks install felt-piano classical-guitar vibraphone studio-jazz-kit
oxitone soundpacks verify all
```

## 混音总线、发送与自动化

- 通道、总线（Bus）与主控（Master）均支持任意顺序的效果器插槽（`inserts`）、推子前/后发送（`send`）及外部侧链（`sidechain`）。
- 自动化使用 `createAutomationNamespace()` 构建曲线，插槽参数路径遵循 `insert.<index>.parameter.<id>`、`insert.<index>.mix` 与 `insert.<index>.bypass`。

## 持久化、导出与纯 Rust 宿主

- `project.save(path)` / `Project.load(path)` 保留便携采样资产与完整可编辑构建器状态。
- `project.renderWav({ path, tailSeconds?, loadBuiltins? })` 离线导出确定性 WAV；`project.exportMidi(path)` 导出标准 SMF MIDI。
- 纯 Rust 宿主应用可直接引入 `crates/oxitone` 与 `crates/plugin`（ABI v3 SDK）。

> 完整的函数签名、选项表与高级原生门面契约详见英文同步页面 [Authoring & Native API Guide](/docs/en/reference/api)。
