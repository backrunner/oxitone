---
title: "TypeScript 与原生 API 指南"
description: "Project、时间与乐句、7 款内置音源、混音总线、自动化曲线、持久化保存与纯 Rust 宿主接口概览。"
order: 2
---

本页概述 Oxitone 当前开发版的常用 TypeScript 编曲接口与原生门面能力。所有运行时错误均通过 `OxitoneError` 返回稳定的 `code`、错误信息及可选路径字段。

## 工程、时间与乐句

- `new Project({ name?, seed?, sampleRate?, blockSize? })` 创建可编辑工程（默认 `48000 Hz`、`128` 帧）。固定 `seed` 可确保概率音符和导出抖动结果可复现。
- `project.setTempo(bpm, curve?)` 与 `project.addTempoSegment({ startBeat, bpm, curve? })` 支持 `step`、`linear`、`exponential` 三种变速曲线（范围 `20..999 BPM`）。
- 小节编号从 `1` 开始，拍偏移从 `0` 开始；音符起始时间、时值和片段长度以拍为单位，包络时间以秒为单位。
- `project.snapshot()` 返回脱离构建器的只读快照对象；持久化修订号建议使用 `revisionBigInt`，避免超过 JavaScript 安全整数范围。

## 7 款内置音源

```ts
import {
  additive,
  drumkit,
  noise,
  noisePreset,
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
const wind = noisePreset("distantWind", { drift: { rateHz: 0.3, pan: 0.25 } });
const riser = noise({
  color: "white",
  width: 0.9,
  filter: { type: "bandpass", cutoff: 320, lowCutHz: 120, resonance: 0.35 },
  sweep: { toHz: 11800, beats: 16, curve: 0.2, fade: 0.8 },
});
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

噪声音源以音符触发。上例的 `riser` 从 320 Hz 扫到 11.8 kHz，音符持续 16 拍即可在 4/4 拍中覆盖四小节。
`sweep.curve` 为正时后段加速，为负时前段更快。`fade` 从 −1（淡出）到 +1（淡入），0 保留原音量包络。
`drift` 给截止频率、音量和声像加入独立的平滑随机变化，适合长音。固定 `seed` 即可重现同一段演奏。
内置 14 个预设，`noisePreset("pureWhiteNoise")` 提供全频白噪声，`noisePreset("whiteImpactFall")`
可接在上升音效之后。需要配套效果链时，用 `applyPreset` 加载 `createNoiseChannelPreset(id, overrides?)`。

此外，`oxitone/soundpacks` 内置了 81 款开源多采样乐器预设（涵盖多款三角/立式钢琴、吉他、贝斯、管弦乐、打击乐和 9 套真实鼓组），按需下载并通过 SHA-256 校验后缓存在 `~/.cache/oxitone/soundpacks`：

```sh
oxitone soundpacks install felt-piano classical-guitar vibraphone studio-jazz-kit
oxitone soundpacks verify all
```

## 混音总线、发送与自动化

- 通道、总线（Bus）和主控（Master）均支持任意顺序的效果器插槽（`inserts`）、推子前/后发送（`send`）以及外部侧链（`sidechain`）。
- 自动化曲线通过 `createAutomationNamespace()` 构建，插槽参数路径为 `insert.<index>.parameter.<id>`、`insert.<index>.mix` 或 `insert.<index>.bypass`。

## 持久化、导出与纯 Rust 宿主

- `project.save(path)` 与 `Project.load(path)` 负责便携工程读写，保留采样资产和完整可编辑状态。
- `project.renderWav({ path, tailSeconds?, resampleQuality? })` 离线导出 WAV。`project.exportMidi({ path })` 导出标准 SMF MIDI。
- `renderWav` 和 `renderAudio` 默认使用 `"256-sinc"`。快速试听可选 `"64-sinc"`，要保留更靠近奈奎斯特频率的高频可选 `"512-sinc"`。
  一次导出的素材重采样、变速插值和编码前采样率转换共用该档位。命令行使用 `--resample-quality`，桌面导出窗口使用 **Resampling**。
  位深、抖动和编码参数独立设置，例如 `quality` 单独控制 MP3 或 Ogg 的 VBR 编码质量。
- 纯 Rust 宿主应用可以直接引用 `crates/oxitone` 与 `crates/plugin`（Plugin ABI SDK）。

> 完整的类型签名、选项说明与底层原生门面接口见英文同步文档 [Authoring & Native API Guide](/docs/en/reference/api)。
