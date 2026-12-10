---
title: "40 款内置立体声效果器"
description: "Oxitone 全部 40 款基于 ABI 1.0 的内置立体声效果器分类、代码示例与混音使用提示。"
order: 3
---

Oxitone 内置 40 款立体声效果器，全部基于统一的 Plugin ABI 1.0 实现，既可以直接作为内置插件使用，也可以通过 `pnpm build:oxp --all` 单独打包成 `.oxp`。所有插入效果器都支持 `mix`（`0..1`，默认 `1`）、`bypass`、参数自动化、离线渲染、Wasm 和原生 GPUI 面板。

```ts
import { Project, createAutomationNamespace, effect } from "oxitone";

const project = new Project();
project.setTempo(140);

const chords = project.addMixerChannel({
  name: "Chords",
  inserts: [
    effect("nonlinearFilter", { cutoffHz: 6500, driveDb: 6, resonance: 0.2 }),
    effect("multibandDynamics", { depth: 0.25, upwardDb: 9 }),
    effect("spreader", { bassMonoHz: 220, amount: 0.3 }),
  ],
});

const automation = createAutomationNamespace();
chords.automate("insert.0.parameter.cutoffHz", automation.sine({ periodBeats: 1, min: 0.35, max: 0.85 }));
project.master.addEffect(effect("limiter", { ceilingDb: -1, releaseMs: 120 }));
```

## 效果器分类列表

| 分类 | `effect(kind)` 名称 | 主要用途 |
| --- | --- | --- |
| 动态与母带 | `compressor`、`busCompressor`、`limiter`、`maximizer`、`gate`、`compactor`、`multiband`、`multibandDynamics`、`transientShaper`、`multibandTransient`、`deEsser` | 峰值/RMS 压缩、4x 前瞻母带限制、门限/闪避、三段上下行动态、瞬态塑形与齿音抑制 |
| 均衡与滤波 | `eq`、`dynamicEq`、`filter`、`nonlinearFilter`、`spectralBalancer`、`isolator`、`bassContour` | 4 段参数/动态 EQ、2x 过采样非线性滤波、8 段自适应频谱平衡、三段隔离器与低频轮廓 |
| 失真、饱和与激励 | `saturator`、`clipper`、`distortion`、`tape`、`warmth`、`exciter`、`bassEnhancer`、`bitcrush` | 2x/4x 过采样饱和与削波、15/30 ips 磁带染色、电子管/变压器温暖染色、低频谐波激励与降采样 |
| 空间、延迟与调制 | `reverb`、`convolver`、`delay`、`chorus`、`flanger`、`phaser`、`resonator`、`autoPan` | 立体声混响、脉冲响应卷积、拍同步乒乓延迟、合唱/镶边/移相、四模态共鸣器与自动声像 |
| 音高、声场与工具 | `pitchShifter`、`frequencyShifter`、`spreader`、`stereoImager`、`utility`、`balance` | 变调/移频、三段 M/S 声场展宽（含低频单声道收敛）、增益、声像与极性相位控制 |

## 使用提示

- 调整 `multibandDynamics` 的处理量时，应调节自身的 `depth` 参数，而不是插槽的 `mix`。四阶 LR4 分频器会引入相位偏移，直接调低 `mix` 与干声叠加会产生相位抵消。
- 展宽和弦或中低频时，建议把 Sub 低频保留在单独的居中通道，或通过 `spreader` 的 `bassMonoHz` 将低频收拢为单声道。
- 辅助函数参数使用物理单位（Hz、dB、ms、半音）；自动化轨使用经描述符映射后的归一化值（`0..1`）。

> 40 款效果器的逐项参数摘要见英文同步文档 [40 Built-in Electronic Effects](/docs/en/reference/effects)。
