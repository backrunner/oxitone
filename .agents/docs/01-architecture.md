# Oxitone 总体架构

独立 macOS 应用与 CLI 共享同一套 Document Service、GPUI 工作区和 Rust 引擎。
`packages/cli/src/source/archive` 负责 TypeScript 工程目录与 `.oxi` 的转换及保存，
`apps/preview/src/desktop` 负责应用启动、文件关联和工程选择。打包入口为 `pnpm build:daw`。
两种宿主和持久化契约见[单文件源码工程与独立 DAW](29-oxi-desktop.md)。

发布前目标已改为 [代码/DAW 双向 authoring](../designs/source-daw/README.md)：Document
Service 拥有可变源码，GPUI 提交语义事务，Rust 继续独占实时执行。下文的 read-only、
core/native 耦合与旧协议描述是迁移基线，不再是目标限制。当前增量见
[source authoring 契约](15-source-authoring.md)，未完成的边界不能标记为协议 2。

## 分层原则

原生 SDK、CLI 与 Document Service 支持 Node.js 24+、Bun 1.3.14+、Deno 2.9.8+。
三者使用同一组 npm ESM 导出、同架构 Node-API 二进制与版本化协议。Deno 使用本地
`node_modules`，加载 native addon 时需要 FFI 权限。CLI 按宿主的包导出条件打包为 ES2022，
预览和 DAW 在同一运行时的新进程执行工程。macOS arm64/x64 CI 运行三宿主离线集成检查。
仓库构建使用 Node 24+、pnpm 和 Cargo。浏览器使用 `@oxitone/web`，VS Code 扩展在 Electron
extension host 中执行。

代码模块化、文件大小和依赖方向遵循 [工程化规范](22-engineering.md)。手写文件聚焦单一职责，
目标 150–250 行，接近 300 行时按领域边界拆分；不通过压缩格式规避。

TypeScript 是声明式 authoring layer：负责创建对象、组合 patterns、注册插件、保存项目和发出控制命令。Rust 是 execution layer：负责把快照编译成不可变 render graph，执行调度、DSP、混音、设备输出和离线导出。

数据流只有一条主路径：

```text
TS builders -> validated ProjectSnapshot -> versioned N-API / Wasm memory command
             -> Rust validator/compiler -> immutable RenderGraph
             -> realtime block renderer -> CoreAudio / shared PCM + Web Audio / WAV writer
             <- TransportSnapshot / meters / diagnostics
```

TypeScript 对 authoring 对象拥有所有权（包含 `Project`/`Pattern`/音源 helpers、OXP 打包与 Source-DAW 代码回写）；Rust 对编译后的图和实时状态拥有所有权，并通过纯 Rust 主包 `oxitone`（Engine Host SDK）、无外部依赖插件包 `oxitone-plugin`（Plugin ABI 1.0 SDK）与打包容器库 `oxitone-oxp`（OXP 1.0 SDK）向宿主/插件作者暴露执行层能力；声明式编曲 authoring 仍仅保留在 TypeScript。N-API 桥接 `oxitone-napi` 仅保留版本化 JSON 校验并委托给 `oxitone::Engine`，不持有独立业务状态或直接改变 Rust 内部状态的对象引用。

## 目标 workspace

```text
oxitone/
  packages/
    core/                 # @oxitone/core: TS domain models, builders, helpers
    protocol/             # @oxitone/protocol: versioned wire schemas and codecs
    oxp/                  # @oxitone/oxp: OXP 1.0 binary/bundle SDK, verifier, typegen & global/project resolver
    midi/                 # @oxitone/midi: deterministic SMF Type 1 export
    samples/              # @oxitone/samples: sample metadata/editing facade
    soundpacks/           # @oxitone/soundpacks: CC0/CC-BY multi-sample acoustic, orchestral & drum kit packs
    native/               # @oxitone/native: low-level facade and platform binary resolver
    native-darwin-*/      # @oxitone/native-darwin-arm64/x64: optional prebuilt N-API engine packages
    web/                  # @oxitone/web: Wasm memory ABI client + Worker/AudioWorklet host
    sdk/                  # oxitone: unified public authoring/native/sample entry
    native-generated/     # generated N-API TS declarations; never hand edit
    mcp/                  # @oxitone/mcp: optional MCP and generator plugin bridge for DAW authoring
    vst3/                 # @oxitone/vst3: isolated VST3 registration, discovery and offline SDK
    vst3-host-darwin-*/    # @oxitone/vst3-host-darwin-arm64/x64: optional native helper packages
    preview-darwin-*/     # @oxitone/preview-darwin-arm64/x64: optional GPUI preview/DAW app packages
    cli/                  # @oxitone/cli: render/export-midi/doctor and preview/watch runner
    editor-vscode/        # oxitone-vscode (private VSIX): VS Code buffers and Document Service adapter
  registry/               # Public npm catalog, approved publishers, pinned releases and static Worker configuration
    private/              # Separate authenticated HTTPS registry template and OpenAPI contract
  crates/
    core/                 # oxitone-core: IDs, units, errors, immutable data
    plugin/               # oxitone-plugin: zero-dependency safe Rust Plugin ABI 1.0 SDK
    oxp/                  # oxitone-oxp: OXP 1.0 binary container (OXP1), bundle SDK, verifier & resolver
    oxp-builtin/          # oxitone-oxp-builtin: standalone single-plugin ABI 1.0 cdylib wrapper for any built-in
    graph/                # oxitone-graph: validation and RenderGraph compiler
    transport/            # oxitone-transport: tempo, bars, event scheduling
    dsp/                  # oxitone-dsp: allocation-free DSP primitives
    instruments/          # oxitone-instruments: synth and instrument host
    samples/              # oxitone-samples: decode, edit, resample, cache
    mixer/                # oxitone-mixer: buses, sends, sidechain, effects
    render/               # oxitone-render: realtime and offline render engines
    oxitone/              # oxitone: public pure-Rust Engine Host SDK facade
    importers/            # oxitone-importers: multi-format DAW project importers (FL Studio .flp/.zip, extensible registry)
    cli/                  # oxitone-cli: native Rust `oxitone` CLI (native import/render/export-midi/doctor/oxp + Source-DAW TS delegation)
    io-macos/             # oxitone-io-macos: CoreAudio output adapter
    napi/                 # oxitone-napi: thin versioned bridge delegating to oxitone::Engine
    wasm/                 # oxitone-wasm: import-free memory ABI, same Rust engine and static drum plugin
    vst3-host/            # oxitone-vst3-host: isolated macOS helper + optional bounded native stream
    bench/                # oxitone-bench: criterion + callback harness
    example-drums/        # oxitone-example-drums: safe oxitone-plugin drum-machine cdylib example
    bitwave/              # oxitone-bitwave: standalone oxitone.bitwave chip instrument, Plugin ABI 1.0
    acemusic-mlx/         # oxitone-acemusic-mlx: offline generation and Metal stem separation daemon
  vendor/acemusic-mlx/    # pinned Git submodule providing acemusic-mlx and acemusic-daemon
  plugins/ace-music-v1/   # DAW generator manifest, installer and MCP stdio bridge
  apps/
    preview/              # oxitone-preview: GPUI read-only viewer; links engine crates directly
  schemas/                # JSON schema / protocol fixtures
  examples/               # executable projects: after-the-horizon (flagship), bitwave, drum-machine, offline, web
  benches/                # scenario manifests and golden assets
  .agents/
```

The first npm package may bundle `@oxitone/core`, `@oxitone/protocol`, and the native resolver for ergonomics. Subpath packages remain separately testable and must not create circular dependencies.

为降低新建和双向编辑时每次独立求值的装载与读集复核开销，`@oxitone/core` 的 JS 将内部模块
合并为共享分块，保留 `index` 和 `package.json` 中三个条件导入各自的 Node、browser 入口。
每次加载的 `@oxitone/protocol` 只用一个 JS 入口，构建期的 `generate` 与 `gen/output`
分离，确保浏览器和求值进程不加载生成器，schema 路径仍以 `dist/gen/output.js` 定位仓库。
声明文件仍逐模块生成。其他包默认保持模块路径，尤其是 CLI worker 和 Wasm 的相对资源路径。
每次求值继续在新进程内执行，并逐个复核实际加载的文件。

统一入口 `oxitone`（packages/sdk）依赖 core、samples、native；可选 `oxitone/oxp`、`oxitone/vst3`、`oxitone/mcp` 与
`oxitone/soundpacks` 子路径分别转出 `@oxitone/oxp`、`@oxitone/vst3`、`@oxitone/mcp` 与 `@oxitone/soundpacks`，
不会改变主入口运行时；core/samples/midi/oxp 依赖底层 `@oxitone/native` 或 `@oxitone/protocol`，不能反向依赖统一入口。
保留原有低层函数导出并新增 Project、Pattern、音源 helpers、importSample 等 authoring 导出，
无循环依赖。

仓库根是私有 `oxitone-workspace`，不能与公开 facade `oxitone` 同名；否则 pnpm
会混淆 workspace 依赖顺序，首次构建时可能在 native 类型生成前构建 core。

根 build/lint/typecheck 包含 `packages/*` 与 `examples/*`，按 workspace 依赖顺序
构建。`@oxitone/cli` 依赖 core 的项目文件加载器，避免重复实现便携工程版本/hash/
路径校验；读取 snapshot 与准备资源仍分别归 protocol 与 Rust。

ACE 的两个 Rust 依赖由根 `Cargo.toml` 的 `[patch.crates-io]` 指向同一个
`vendor/acemusic-mlx` 子模块，消费方使用精确版本。构建和离线解析仍使用仓库
锁定的源码。上游 crate 由子模块自己的 workspace 管理，维护 Oxitone 时不格式化
或改写子模块源码。升级时同时核对 gitlink、版本和 `Cargo.lock`。

## Package ownership

| Layer                 | Owns                                                                                                     | Must not own                                        |
| --------------------- | -------------------------------------------------------------------------------------------------------- | --------------------------------------------------- |
| `@oxitone/core`       | IDs, TS builders, Chord/Arp, validation hints                                                            | audio buffers, device handles, native state         |
| `@oxitone/protocol`   | schema version, encode/decode, compatibility                                                             | DSP decisions or mutable runtime state              |
| `@oxitone/mcp`        | optional MCP transport, tool-schema to DAW form projection, async task/take normalization                | realtime graph, audio buffers, direct source writes |
| `@oxitone/vst3`       | optional local VST3 inspection/offline-render client and versioned helper contract                       | realtime graph, DAW/GUI, editor ownership           |
| `@oxitone/samples`    | non-destructive edit descriptors and metadata                                                            | decoding in JS or realtime transforms               |
| `@oxitone/soundpacks` | SHA-256-pinned soundpack manifests, local cache installer, multisampler/drumkit/channel builders         | JS PCM decoding/DSP, bundled audio binaries in npm  |
| `@oxitone/oxp`        | OXP 1.0 `OXP1` custom binary & bundle SDK, verifier, `.d.ts` typegen, project/global resolver            | DSP execution, dlopen, realtime buffers             |
| `oxitone-plugin`      | safe Rust Plugin ABI 1.0 traits, POD C ABI definitions, panic-guarded trampolines, manifest builder      | heap allocations on audio path, engine/graph state  |
| `oxitone-oxp`         | Rust OXP 1.0 `OXP1` binary/bundle parser & `OxpBuilder`, cache extraction, global/project resolver       | realtime audio callback, DAW UI, AST writeback      |
| `oxitone-oxp-builtin` | single-plugin ABI 1.0 cdylib exporter (`OXITONE_OXP_PLUGIN_ID`) for all 52 first-party plugins           | host lifecycle, multi-plugin aggregation            |
| `oxitone-bitwave`     | standalone eight-voice chiptune instrument and manifest from `oxitone-plugin`                            | built-in registration, host and device access       |
| `oxitone`             | pure-Rust Engine Host SDK (`Engine`, `LoadedProject`), plugin registration, transport, export            | declarative music authoring builders, AST writeback |
| `oxitone-importers`   | multi-format DAW project importers (`ProjectImporter` registry, FLP/ZIP parser, IR, TS/Snapshot emitter) | realtime audio callback, DAW UI, GPL parser code    |
| `oxitone-cli`         | native Rust `oxitone` binary (`import`, `render`, `export-midi`, `doctor`, `oxp` + TS CLI delegate)      | AST writeback, JS/TS runtime execution              |
| `oxitone-napi`        | thin N-API JSON/command bridge delegating to `oxitone::Engine` and `oxitone-importers`                   | render loop, graph ownership, business logic        |
| `oxitone-graph`       | graph validation、编译成不可变 `RenderPlan`（纯数据）、plugin manifests                                  | OS APIs, N-API, file I/O, 插件实例所有权            |
| `oxitone-dsp`         | sample/block DSP primitives                                                                              | allocation, locks, logging, clocks                  |
| `oxitone-io-macos`    | CoreAudio setup/callback/device enumeration                                                              | project semantics or plugin policy                  |
| `oxitone-render`      | 插件实例与运行时状态、transport-driven graph rendering、offline WAV sink、SMF MIDI export                | TypeScript objects, UI concerns                     |
| `oxitone-transport`   | tempo map/time signature、事件调度、automation evaluator 与 tempo lane 烘焙                              | 音频 buffer、插件实例                               |
| `oxitone-preview`     | GPUI viewer 状态归约、scope 分析（UI 线程）、transport 交互                                              | 音频语义、authoring 写回、编辑能力                  |

## Plugin model

Instruments and effects implement the same conceptual lifecycle in Rust and advertise a matching TS manifest:

1. `descriptor()` is static metadata: stable plugin ID, version, channel layout, parameter specs, tail policy.
2. `prepare(PrepareContext)` runs off the audio thread when sample rate/block size changes.
3. `process(ProcessContext)` runs per block and is realtime-safe.
4. `reset()` is a realtime-safe flush used by seek/loop; `dispose()` runs on the control thread.

Phase 1 plugins implement the stable C ABI in `08-plugin-abi.md` and ship in two forms: statically linked Rust crates registered at build time, or dynamically loaded `.dylib` distributed through npm platform packages. Built-in instruments/effects use Rust traits with the same descriptor/lifecycle contract; third-party libraries use the C entry table and an owned adapter. The optional `@oxitone/vst3` package starts a separate Rust helper for exact-class inspection, project instruments/inserts and offline WAV rendering, and reads/writes explicit preset files. Project registration and DAW source transactions carry hash-pinned class metadata and configuration. `oxitone-render` uses an explicit isolated background executor for these nodes; the hardware callback only consumes completed PCM. Ordinary built-in/C graphs retain their hard realtime executor. The vendor editor and current playback-instance controls return captured state through source transactions. Stream 11 preserves physical mono/stereo bus slots and activation, with Project bus-insert sidechain support and Touch/Write recording. Engine 1.4 routes instrument auxiliary outputs through Channel.outputRoutes with shared events, independent PDC and explicit activation; Engine 1.6 routes Mixer insert auxiliary inputs and outputs by stable instance identity, with activation, complete PDC and stems. Engine 1.5 adds explicit automation priority for DAW recording layers, whose editable Sources and Playlist clips use the shared source transaction and Undo/Save history. Engine 1.7 routes Channel instance MIDI output to downstream native instruments in the same segment; stream 11 carries bounded MIDI and SysEx payloads in both directions. MIDI graphs always use background execution and preserve channel-ID audio summation order. None of these extensions change C ABI v1. See `24-vst3-sdk.md`.

The native `stream` feature adds a persistent isolated helper and preallocated Rust PCM/event queues.
Only a background IO worker accesses sockets/processes; the realtime port only validates, copies and
queues bounded blocks. The native ScheduledPort assembles segments, schedules results at an explicit
fixed sample latency, and latches silence on missed deadlines or epoch discontinuity. It reports total
latency but has no graph PDC or absolute seek/loop binding. Invalidation requires control-side retirement
and a fresh session. Controller/AudioSlot provides bounded prepared replacements, a monotonic epoch
floor and control-side process/buffer retirement. It does not bind the slot into RenderGraph or implement
transport/PDC. Queue capacity does not select latency. The client builds without the VST3 loader.

独立 `.oxp` 分发与宿主解耦（详见 [27-oxp-plugin-standard.md](27-oxp-plugin-standard.md)）：

- 所有第一方（全部 52 个内置插件）与第三方音源/效果器/可视化插件统一遵守 **Plugin ABI 1.0**（`oxitone_plugin_entry_v1`），并可打包为单个独立的 `<pluginId>.oxp`（固实 `OXP1` 二进制或同构解包目录 `*.oxp/`，内含跨架构目标二进制、声明式 UI、自动 `.d.ts` 与预设）。
- 宿主支持 `EngineOptions.loadBuiltins: false` 完全解耦模式，仅通过 `registerOxp` 按需加载 `.oxp` 包；加载、容器与目标 SHA-256 校验、签名策略、ABI 1.0 descriptor 比对与 `prepare` 均在控制线程完成，实时回调永不触碰 I/O 或 JS。
- 工程在 `oxitone.json` 的 `plugins.dependencies` 中以 Node.js 风格声明项目内（`plugins/`）或全局（`OXITONE_PLUGINS_DIR` / OS 插件目录）`.oxp` 依赖，DAW 分配插件时原子更新 `oxitone.json` 与干净的 `.ts` 源码，不再向用户代码写入本机库路径或巨型 inline manifest。
- 传统 npm 平台包（`registerPlugin`）继续可用并已升级至 ABI 1.0。

任何插件不得在 descriptor 之外接收未声明参数；跨版本参数迁移由插件自身在 `prepare` 前声明。

## State and concurrency

- Authoring state: mutable in TS, serialized with monotonically increasing `revision`.
- Compile state: immutable `ProjectSnapshot` validated off-thread; compiler produces `RenderGraph`.
- Realtime state: preallocated graph state, transport cursor, voices, delay lines and meters.
- Control queue: bounded SPSC/MPSC lock-free queue from control thread to audio thread. Commands carry revision and sample-frame target.
- Meter queue: bounded lock-free queue from audio to control thread; dropped meters are acceptable, dropped transport acknowledgements are not.
- Graph swap: prepare a complete graph off-thread, atomically publish it, retire the old graph after the callback leaves it.

## IDs, units, and compatibility

All entities use opaque, globally unique string IDs (`trk_`, `pat_`, `chn_`, `mix_`, `smp_`, `auto_`). IDs are stable across serialization and never array indexes. Authoring uses beats/bar positions as rational numbers; DSP uses `u64` sample frames; wall-clock seconds appear only in device/render settings. Wire messages include `protocolVersion` (`major.minor`) and reject unknown major versions.

## Architectural non-goals

- No MIDI import in Phase 1.
- No microphone/input capture.
- No second DSP implementation in JavaScript. Wasm/Web Audio reuse the Rust engine
  through the host boundary specified in `12-wasm-web-audio.md`.
- No shared mutable TS/Rust object graph.
- No GUI editor required for the SDK release.
