---
title: "测试、基准与 macOS CI"
description: "了解 Apple Silicon 与 Intel 双架构 macOS CI、Node/Bun/Deno 运行时一致性校验、无声水槽约束与 Criterion DSP 基准。"
order: 2
---

Oxitone 的核心持续集成流水线定义在 `.github/workflows/macos.yml`，在推送至 `main` 或手动触发时运行，同时覆盖 **Apple Silicon（macOS 15 / Node 24）** 与 **Intel（macOS 15 / Node 24）** 双架构矩阵，构建目标均为 macOS 13+。

## 跨运行时一致性校验（`pnpm test:runtimes`）

在构建完成 SDK、原生插件与 Wasm 模块后，CI 会安装 **Bun 1.3.14** 与 **Deno 2.9.8**，并运行 `pnpm test:runtimes`：

- 对比 Node 24、Bun 与 Deno 产出的 WAV 与 MIDI 文件逐字节一致；
- 验证 Preview 求值、DAW 源码冲突处理、编辑保存与原子文件替换重载；
- 验证 Deno 在关闭 FFI 权限时纯编曲正常执行、调用原生接口返回预期权限错误；
- 分别输出各运行时的 `target/ci/source-daw-<runtime>.json` 性能基准报告。

## 无声测试原则（严禁打开扬声器）

所有自动化测试严格禁止播放系统音频或修改宿主机默认音频设备：

- 原生传输、延迟与 VST3 一致性测试使用 `audioBackend: "simulated"`，在不触碰 CoreAudio 的前提下完整演练 Rust 音频工作线程、环形缓冲区与 PCM 回调；
- 浏览器测试强制要求 `AudioContext({ sinkId: { type: "none" } })`，若无声水槽不可用则直接失败，并在无声水槽上游断言非零 PCM 波形；
- 所有测试产物、日志与 Criterion 基准数据集中存放在 `target/` 下，绝不提交构建产物到 Git。

> 完整的 CI 超时边界、面板失败注入烟测与发布准入门槛请查阅英文同步文档 [Testing, Benchmarks & macOS CI](/docs/en/project/ci)。
