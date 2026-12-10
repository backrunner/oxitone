# OXP 1.0 插件标准与 Plugin ABI 1.0 规范

本文定义 Oxitone 统一的 **Plugin ABI 1.0** 与 **OXP 1.0（Oxitone Plugin）** 独立分发规范，实现宿主主程序与音源/效果器/可视化插件的彻底解耦，并保持 `DAW <=> Code` 双向同步无缝工作。

## 1. 设计原则

1. **所有插件共享同一接口标准**：全部 52 个第一方内置插件（7 音源 + 40 效果器 + 5 可视化插件）与第三方插件均遵循同一 ABI 1.0 契约；渲染编译器不再对 `oxitone.*` ID 做特殊分支，`crates/oxp-builtin` 可将任意单个内置插件独立编译为导出 `oxitone_plugin_entry_v1` 的单插件动态库。
2. **一插件一 `.oxp`**：每个 `.oxp` 包（固实二进制或解包目录）仅包含一个独立插件（及其跨架构目标二进制、可选声明式 UI、自动生成的 `.d.ts` 类型、预设与资源）。
3. **双形态同构容器**：开发者可按场景自由选择产出：
   - **固实二进制（`solid`，`OXP1` 自定义容器）**：单文件分发，支持 `Store`（可选 4 KiB 页对齐）与 `DeflateRaw` 压缩，零额外外部压缩库依赖，O(1) 扫描 Entry 0 读取 `oxp.json`，带 Header CRC32、TOC CRC32、单条目 SHA-256 与全包 Footer SHA-256。
   - **解包目录包（`bundle`，`*.oxp/`）**：与 `OXP1` 内部逻辑路径完全同构的目录树，便于开发期快速迭代、macOS 原生代码签名与版本控制；内容摘要为排序 `<relpath>:<sha256>\n` 的规范 SHA-256。
4. **Node.js 式项目内 + 全局插件体系**：在项目根 `oxitone.json` 的 `plugins` 段声明依赖（`scope: "auto" | "project" | "global"`、SemVer 范围、可选 `sha256` 及逐目标哈希锁），项目内目录优先于全局目录（`OXITONE_PLUGINS_DIR` 与 OS 标准插件目录），`auto` 模式下项目包自动覆盖全局包。
5. **干净的 `DAW <=> Code` 双向同步**：用户 `.ts` 源码只保留声明式插件引用与参数配置，不写入 `.dylib`/`.so`/`.dll`/`.oxp` 路径或巨型 inline manifest；DAW 分配 `.oxp` 插件时在同一 Document Service 事务中原子更新 `song.ts` 与 `oxitone.json`（共享 Undo/Redo/Save 与冲突恢复），并通过 `oxitone oxp typegen` 生成 `.oxitone/plugins.d.ts` 提供完整 IDE 补全。

## 2. Plugin ABI 1.0 (`include/oxitone_plugin.h`)

权威 C 声明见 [`include/oxitone_plugin.h`](../../include/oxitone_plugin.h)，权威零外部依赖 Rust SDK 见 `crates/plugin`（`oxitone-plugin`），宿主侧校验与实例适配见 `crates/graph/src/abi_c` 与 `crates/render/src/plugins/`。

- **入口符号**：`const OxiPluginEntryV1 *oxitone_plugin_entry_v1(void);`
- **版本与前缀校验**：`abi_major = 1`、`abi_minor = 0`，descriptor / entry / host / process / validate / transport 结构体均带 `struct_size` 前缀。
- **能力标志位（14 项）与可选控制/前瞻入口**：
  - `OXI_SIDECHAIN`、`OXI_REPORTS_TAIL`、`OXI_SUPPORTS_STATE`、`OXI_SUPPORTS_RESOURCES`、`OXI_CONFIG_MIGRATE`
  - `OXI_DYNAMIC_RESOURCES`（通过 `OxiHostCallbacksV1::load_sample` 按需借用最多 256 个宿主解码采样资源，lease 生命周期绑定至 `dispose`）
  - `OXI_AUDIO_PASSTHROUGH`、`OXI_AUDIO_TAP`、`OXI_UI_ONLY_PARAMS`（零延迟音频透传、分析 tap 与 UI-only 参数，替代引擎硬编码 `is_visualizer_plugin`）
  - `OXI_TRANSPORT_AWARE`（每块传递 `OxiTransportInfoV1`：拍位、BPM、拍号、播放/循环状态与 beat-lock 窗）
  - `OXI_MIDI_IN`、`OXI_MIDI_OUT`、`OXI_PREFER_ISOLATION`（MIDI 路由与隔离偏好声明）
  - `OXI_INITIAL_PARAMS_IN_CREATE`（控制线程 `create` 时直接通过 `OxiHostContextV1::initial_params` 读取初始参数，消除首块补发）
  - 可选函数指针 `validate_config`（接收 `OxiValidateContextV1`，支持跨参数/资源/状态校验）与 `sync_lookahead_frames`（报告节拍同步前瞻帧数，参与图 PDC 对齐；须 `<= latency_frames`）
- **参数与预算上限**：单插件最多 4096 个参数，单块实时处理最多 4096 个参数事件与 1024 个音符事件；`process` / `reset` / `tail_frames` / `latency_frames` / `sync_lookahead_frames` 严格零堆分配、无锁、非阻塞且经 `catch_unwind` 隔离。

## 3. OXP 1.0 自定义二进制格式 (`OXP1`)

小端序（Little-Endian），固定三段式结构：

```text
+-------------------------------------------------------------------+
| 64-byte Header                                                    |
|   [0..8]   magic           = "OXP1\0\r\n\x1A"                     |
|   [8..10]  format_major    = 1 (u16)                              |
|   [10..12] format_minor    = 0 (u16)                              |
|   [12..16] header_flags    = bit0: ALIGNED_4K (u32)               |
|   [16..24] manifest_offset = 64 (u64, Entry 0 offset)             |
|   [24..32] manifest_len    = byte length of oxp.json (u64)        |
|   [32..40] toc_offset      = byte offset of TOC (u64)             |
|   [40..44] toc_entry_count = N (u32, 1..=4096)                    |
|   [44..48] reserved1       = 0 (u32)                              |
|   [48..56] total_file_size = total archive length in bytes (u64)  |
|   [56..60] header_crc32    = IEEE CRC32 over bytes [0..56] (u32)  |
|   [60..64] reserved2       = 0 (u32)                              |
+-------------------------------------------------------------------+
| Entry 0: uncompressed UTF-8 oxp.json (at offset 64, O(1) read)    |
+-------------------------------------------------------------------+
| Entry 1..N-1: canonical UTF-8 sorted relative POSIX entries       |
|   (Store or DeflateRaw; optional 4096B zero-padding for Store)    |
+-------------------------------------------------------------------+
| Table of Contents (TOC) — N records                               |
|   Each record = 64-byte fixed header + path_len UTF-8 bytes:      |
|     [0..2]   path_len          (u16, 1..=512)                     |
|     [2..3]   kind              (u8, 0..=7)                        |
|     [3..4]   compression       (u8, 0=Store, 1=DeflateRaw)        |
|     [4..8]   flags             (u32, bit0: EXECUTABLE)            |
|     [8..16]  data_offset       (u64)                              |
|     [16..24] stored_size       (u64)                              |
|     [24..32] uncompressed_size (u64)                              |
|     [32..64] raw_sha256        ([u8; 32])                         |
|     [64..64+path_len] UTF-8 normalized POSIX relative path        |
+-------------------------------------------------------------------+
| 44-byte Footer                                                    |
|   [0..32]  archive_sha256  = SHA-256 over bytes [0..EOF-44]       |
|   [32..36] toc_crc32       = IEEE CRC32 over TOC bytes (u32)      |
|   [36..44] footer_magic    = "1PXO\0\r\n\x1A"                     |
+-------------------------------------------------------------------+
```

### 包内逻辑目录布局（固实包与目录包完全同构）

```text
<pluginId>.oxp (solid file or directory bundle)
  oxp.json                                 # Entry 0: OxpManifest (oxpVersion: 1)
  binaries/
    darwin-universal/lib<name>.dylib       # 通用 macOS 二进制 (可选)
    darwin-arm64/lib<name>.dylib
    darwin-x86_64/lib<name>.dylib
    windows-x86_64/<name>.dll
    windows-arm64/<name>.dll
    linux-x86_64-gnu/lib<name>.so
    linux-arm64-gnu/lib<name>.so
    linux-x86_64-musl/lib<name>.so
    linux-arm64-musl/lib<name>.so
    wasm32-oxp/<name>.wasm
  ui/panel.json                            # 可选声明式 GPUI 面板 (uiVersion: "1.0")
  types/index.d.ts                         # 自动生成的 @oxitone/core 模块增强声明
  presets/<id>.json                        # 可选预设
  resources/...                            # 可选内置资源
```

## 4. 跨架构目标矩阵与解析优先级

支持的目标 ID（`oxpTargetIdSchema` / `crates/oxp/src/targets.rs`）：

| 宿主平台       | 解析优先级（由高到低）                   | 默认格式 |
| -------------- | ---------------------------------------- | -------- |
| macOS arm64    | `darwin-arm64` → `darwin-universal`      | `cdylib` |
| macOS x86_64   | `darwin-x86_64` → `darwin-universal`     | `cdylib` |
| Windows x86_64 | `windows-x86_64`                         | `cdylib` |
| Windows arm64  | `windows-arm64`                          | `cdylib` |
| Linux x86_64   | `linux-x86_64-gnu` → `linux-x86_64-musl` | `cdylib` |
| Linux arm64    | `linux-arm64-gnu` → `linux-arm64-musl`   | `cdylib` |
| Browser / Wasm | `wasm32-oxp`                             | `wasm`   |

固实 `.oxp` 在运行时按 `<cacheDir>/<binarySha256>/<target>/<filename>` 原子解压并校验二进制 SHA-256 与文件权限后加载，同一二进制 SHA-256 命中缓存直接复用；目录包 `*.oxp/` 拒绝符号链接与特殊文件，直接校验路径与 SHA-256 后就地 `dlopen`（零额外拷贝）。

## 5. 项目内与全局插件解析（`oxitone.json`）

```json
{
  "formatVersion": 1,
  "entry": "src/song.ts",
  "sourceRoots": ["src"],
  "plugins": {
    "policy": "signed-only",
    "resolveGlobal": true,
    "directories": ["plugins"],
    "dependencies": {
      "example.drums": {
        "version": "^1.0.0",
        "scope": "project",
        "sha256": "<64-hex>"
      },
      "acme.reverb": {
        "version": "^2.1.0",
        "scope": "global",
        "sha256": "<64-hex>"
      }
    }
  }
}
```

- **搜索目录顺序**：
  1. 项目内：`<projectRoot>/plugins` 及 `oxitone.json` `plugins.directories` 中声明的相对目录（拒绝逃逸项目根）。
  2. 全局（当 `plugins.resolveGlobal !== false`）：环境变量 `OXITONE_PLUGINS_DIR`（多路径按平台分隔符拆分），随后 OS 默认路径：
     - macOS：`~/Library/Audio/Plug-Ins/Oxitone`、`/Library/Audio/Plug-Ins/Oxitone`
     - Linux：`$XDG_DATA_HOME/oxitone/plugins`（默认 `~/.local/share/oxitone/plugins`）、`/usr/local/share/oxitone/plugins`
     - Windows：`%LOCALAPPDATA%\Oxitone\Plugins`、`%CommonProgramFiles%\Oxitone\Plugins`
- **`scope` 语义**：
  - `auto`（默认）：优先项目内匹配 SemVer 范围的最高版本，未命中时回退全局目录。
  - `project`：仅解析项目内目录（支持可选 `path` 显式指向项目内相对 `.oxp`）。
  - `global`：仅解析全局目录（当 `plugins.resolveGlobal === false` 时拒绝回退全局，且不允许声明项目相对 `path`）。
- **完整性与策略**：若声明了 `sha256` 或 `targets[target].sha256`，宿主在解析和加载前双重校验；`plugins.policy` 为 `"signed-only"`（默认）或 `"any"`；`plugins.loadBuiltins` 默认 `true`，设为 `false` 时宿主、CLI 与 GPUI Preview 均以零内嵌插件模式启动并允许 `oxitone.*.oxp` 接管全部第一方插件。

## 6. 专用打包 SDK 与 CLI

- **Rust SDK（`crates/oxp` / `oxitone::oxp`）**：`OxpBuilder`、`OxpPackFormat::Solid(SolidWriteOptions)` / `OxpPackFormat::Bundle`、`convert_oxp` / `solid_to_bundle` / `bundle_to_solid`、`OxpPackage::open`、`list_entries`、`list_presets`、`read_preset`、`read_resource`、`inspect_oxp`、`resolve_plugin`、`generate_plugin_dts`。
- **TypeScript SDK（`@oxitone/oxp` / `oxitone/oxp`）**：`packOxp`、`packOxpFromConfig`、`convertOxp`、`openOxp`、`inspectOxp`、`verifyOxp`、`listOxpEntries`、`listOxpPresets`、`readOxpPreset`、`readOxpResource`、`readOxpDeclarativeUi`、`readOxpTypes`、`loadProjectOxpManifest`、`resolveProjectOxp`、`discoverAllOxpPlugins`、`resolveProjectOxpDependencies`、`generatePluginDts`、`generateProjectPluginsDts`。
- **CLI 命令（`oxitone oxp ...`）**：
  - `oxitone oxp init <pluginId> [--dir <path>] [--lang rust|c] [--kind effect|instrument] [--name <name>] [--vendor <vendor>] [--license <spdx>]`
  - `oxitone oxp pack --config <oxp-pack.json> [-o <out.oxp>] [--format solid|bundle] [--compression deflate|store]`
  - `oxitone oxp pack --manifest <plugin.json> --target <target>=<file> [--format solid|bundle] [--compression deflate|store] [--align-4k] [--ui <panel.json>] [--preset <id>:<name>=<file>] [--resource <entry>=<file>] [-o <out.oxp>]`
  - `oxitone oxp convert <input.oxp> <output.oxp> --format solid|bundle [--compression deflate|store] [--align-4k|--no-align-4k]`
  - `oxitone oxp inspect <plugin.oxp>`
  - `oxitone oxp verify <plugin.oxp> [--sha256 <hex>]`
  - `oxitone oxp list [--project <dir>] [--global-only]`
  - `oxitone oxp install <plugin.oxp> [--global | --project <dir>] [--no-manifest]`
  - `oxitone oxp typegen [--project <dir>] [--out <file.d.ts>]`
- **宿主加载与解耦开关**：
  - Rust：`Engine::new(Some(EngineOptions { load_builtins: Some(false), .. }))` + `engine.register_oxp(&RegisterOxpOptions { .. })`。
  - TypeScript：`createEngine({ loadBuiltins: false, allowPlugins: "any" })` + `registerOxp(engine, { path, expectedOxpHash })`；工程层 `project.withLoadBuiltins(false).withPluginPolicy("any").withOxpRegistration(...)` 与 `plugin(...)` / `instrumentPlugin(...)` / `effectPlugin(...)`（借助 `.oxitone/plugins.d.ts` 模块增强获得静态参数类型）。
- **独立批量构建与历史示例迁移**：
  ```sh
  # 一键增量编译并打包全部 52 个第一方插件 + example.drums + fixture.gain（共 54 个独立 .oxp）
  pnpm build:oxp --all

  # 或单独编译某一个内置插件 cdylib
  OXITONE_OXP_PLUGIN_ID=oxitone.wavetable cargo build --release -p oxitone-oxp-builtin
  ```
  `examples/drum-machine`（Midnight Circuit，5 个 `.oxp`）与 `examples/after-the-horizon`（After the Horizon，26 个 `.oxp`）均已全面迁移到 `loadBuiltins: false` 纯 `.oxp` 路径执行，并与内嵌内置插件保持 WAV 位级 SHA-256 一致。
