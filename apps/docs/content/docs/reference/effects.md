---
title: "40 款内置立体声效果器"
description: "Oxitone 全部 40 款基于 ABI v3 的内置立体声效果器目录、使用示例与干湿比/分频混音建议。"
order: 3
---

Oxitone 引擎内置 **40 款立体声效果器**，全部通过统一 Plugin ABI v3 实现，既可直接作为内置插件调用，也可通过 `pnpm build:oxp --all` 独立打包为 `.oxp`。所有插入效果器统一支持 `mix`（`0..1`，默认 `1`）、`bypass`、参数自动化、离线渲染、Wasm 与原生 GPUI 面板。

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

## 效果器分类速查

| 分类 | `effect(kind)` 名称 | 核心用途 |
| --- | --- | --- |
| **动态与母带** | `compressor`、`busCompressor`、`limiter`、`maximizer`、`gate`、`compactor`、`multiband`、`multibandDynamics`、`transientShaper`、`multibandTransient`、`deEsser` | 峰值/RMS 压缩、4x 前瞻母带限制器、门限/闪避、三段上下行动态（OTT 风格）、瞬态塑形与齿音消除 |
| **均衡与滤波** | `eq`、`dynamicEq`、`filter`、`nonlinearFilter`、`spectralBalancer`、`isolator`、`bassContour` | 4 段参数/动态 EQ、2x 过采样非线性模拟滤波、8 段自适应频谱平衡、DJ 三段隔离器与低频轮廓 |
| **失真、饱和与激励** | `saturator`、`clipper`、`distortion`、`tape`、`warmth`、`exciter`、`bassEnhancer`、`bitcrush` | 2x/4x 过采样饱和与削波、15/30 ips 磁带机、三极管/变压器温暖染色、心理声学低频谐波与位深降采样 |
| **空间、延迟与调制** | `reverb`、`convolver`、`delay`、`chorus`、`flanger`、`phaser`、`resonator`、`autoPan` | 高密度立体声混响、脉冲响应卷积、拍同步乒乓延迟、合唱/镶边/移相、四模态共鸣器与自动声像 |
| **音高、声场与工具** | `pitchShifter`、`frequencyShifter`、`spreader`、`stereoImager`、`utility`、`balance` | 变调/移频、三段 M/S 声场展宽（含低频单声道收敛）、增益/声像/极性与相位校准 |

## 关键混音建议

- 调整 `multibandDynamics` 处理强度时请使用其自身的 **`depth`** 参数而非插槽的 `mix`，避免四阶 LR4 分频器与干声并联产生相位抵消。
- 展宽和弦或中低频时，建议将 Sub 低频保留在独立的居中通道或通过 `spreader` 的 `bassMonoHz` 收拢低频。
- 辅助函数参数使用物理单位（Hz / dB / ms / 半音），自动化轨使用经描述符映射的归一化值（`0..1`）。

> 全部 40 款效果器的逐项参数摘要请查阅英文同步目录 [40 Built-in Electronic Effects](/docs/en/reference/effects)。
