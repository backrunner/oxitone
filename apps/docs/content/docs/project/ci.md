---
title: "测试、基准与 macOS CI"
description: "Apple Silicon 与 Intel 双架构 macOS CI、Node/Bun/Deno 运行时一致性测试、无声输出约束与 Criterion DSP 基准。"
order: 2
---

主持续集成工作流定义在 `.github/workflows/macos.yml`，仅在推送至 `main` 或手动触发时执行，覆盖 Apple Silicon（macOS 15 / Node 24）和 Intel（macOS 15 / Node 24）两个架构，构建目标均为 macOS 13+。

每个架构并行执行两个任务，各自使用独立的 Cargo 缓存，超时上限均为 120 分钟。

- SDK 任务负责格式检查、构建、类型检查、VST3 集成、跨运行时与浏览器测试和离线示例。Preview 测试使用本次构建的可执行文件。
- 原生任务运行 Rust 工作区和 VST3 host/stream 测试，再依次运行五组 Criterion 基准。报告保存在 `native-<arch>` 构件中。

开发和基准构建在此工作流内省略调试符号。调试断言、采样次数和发布构建保持不变。

## 跨运行时一致性测试（`pnpm test:runtimes`）

构建完成 SDK、原生扩展和 Wasm 模块后，CI 会安装 Bun 1.3.14 和 Deno 2.9.8，并执行 `pnpm test:runtimes`：

- 比对 Node 24、Bun 和 Deno 生成的 WAV 与 MIDI 文件逐字节一致；
- 验证 Preview 工程求值、DAW 源码冲突检测、编辑保存以及原子文件替换重载；
- 验证 Deno 关闭 FFI 权限时纯编曲正常执行、调用原生接口返回预期权限错误；
- 分别输出各运行时的 `target/ci/source-daw-<runtime>.json` 基准数据。

## 静音测试原则

为了避免自动化测试打扰开发环境或受宿主机声卡影响，所有测试都禁止打开系统扬声器或修改系统默认音频设备：

- 原生传输、延迟和 VST3 一致性测试使用 `audioBackend: "simulated"` 模拟音频输出，在不调用 CoreAudio 的情况下演练 Rust 音频工作线程、环形缓冲和 PCM 回调；
- 浏览器测试强制要求 `AudioContext({ sinkId: { type: "none" } })` 无设备静音输出，如果运行环境不支持则直接失败，并在输出端上游断言非零 PCM 数据；
- 测试日志、截图和 Criterion 基准结果统一写入 `target/`，不提交到 Git。

> 关于 CI 超时设置、面板异常注入测试与发布门槛的完整说明见英文同步文档 [Testing, Benchmarks & macOS CI](/docs/en/project/ci)。
