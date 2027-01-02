# Oxitone Plugin ABI 与动态加载

Engine 1.7 新增 Channel.midiRoutes：稳定实例 ID → 目标 Channel ID 数组，源可以是该
Channel 的乐器或 insert，目标为支持 MIDI 输入的原生乐器或嵌入式 Wavetable。控制线程验证能力、
引用、重复目标和环；执行按 Channel 拓扑顺序传递同段 sample offset，不引入一块延迟。
MIDI 使用插件发出的时间位置，音频 PDC 不改变 MIDI 时间；mute/solo/fader/mix/bypass
仅影响音频，不截断 MIDI note-off。MIDI 源 insert 不会自动收到 Channel 乐谱音符。
Stream 11 双向承载 MIDI 1.0 通道消息，主事件 bus 0，256 条/段（输入含参数和 authored notes）。
主总线 SysEx 使用预分配 payload：单条最多 4096 bytes，每段合计 16384 bytes，保留 sample offset。
捕获由 midiOutput 显式启用；未路由输出不捕获。Note Expression、非主事件总线、
无效位置/值和溢出报错，禁止丢弃最早事件继续播放。seek/reset 清空暂存事件。
Wavetable 在 Rust 图通过 Plugin.midi_input 接收 MIDI 1.0 通道消息，每段暂存至多 256 条，
稳定合并多个路由并忽略 SysEx。图含 MIDI 路由时保留隔离执行要求。
当前不支持 Mixer/Master 到 Channel 的反馈 MIDI、C ABI 1 MIDI 接收、硬件输出或
把插件运行时 MIDI 写入静态 SMF 导出；这些边界不改变 C ABI 1。
Rust PluginInstance.insert_links 在图构建阶段声明归一化参数到 insert 连续参数的映射。
编译时验证源、槽位及物理范围。C ABI 1 无此通道接口，独立导出插件拒绝创建含此类映射的实例。
Stream 11 支持物理音频输入/输出均为空、具有主 MIDI 输出的纯 MIDI 插件。工程将其作为
Channel 乐器节点，Rust adapter 仅提供静音给 stereo 混音图，实际 VST3 process 的
numInputs/numOutputs 仍为零。无 noteInput 的生成器拒绝乐谱和 MIDI 路由输入。

Engine 1.6 的 Mixer insert 路由使用 Rust factory.input_bus_count 和
PluginInstance.configure_input_buses/input_bus_mut，配合既有输出总线接口。
输入激活仅在 prepare 前进行；process 前将已补偿 PCM 复制到预分配的物理输入槽位，
借用结束后才调用 processor，不保留跨调用指针。没有能力的 factory/instance 明确拒绝。
只允许隔离执行的原生多总线适配器，C ABI 1 不变。完整路由/PDC 语义见 24。

Rust factory 可声明 configuration_dependent，并在控制线程 configured_factory 为一个
instanceId 返回恢复配置后的不可变工厂。其 class/version 必须保持不变；graph-local registry
供参数、automation、路由校验和实例创建共用，不替换全 engine 注册。RenderGraph 的原生
控制目录保留这些 descriptor 的只读副本供 Preview 实例详情和录制参数选择，不调用厂商。
静态/C ABI 1 工厂不参与协商；静态图不克隆注册表、不增加重复结构校验。C 调用表不变。

Rust PluginInstance 可提供 control-only `native_control` capability，返回独立可克隆控制句柄。
句柄声明协议名，接收该协议的版本化 JSON 并返回已校验结果；具体 adapter 负责严格验证。
编译器按 ref.instanceId 收集句柄，执行图不解析控制 JSON。没有此能力的 builtin/C ABI 1
实例返回 None；不扩展 C 调用表、不在 callback 访问控制目录。图发布/退役状态用原子值传递，
注册表 clone 不延长图的可编辑生命周期。VST3 facade 只允许 `vst3` capability。

PluginInstance.initial_parameters_applied 在 prepare 后声明 adapter 已负责参数初始化。
默认 false 保留 ABI 1 的首块参数事件；VST3 为 true，避免播放前的控制修改在首块被重复
authoring seed 覆盖。此能力只在控制线程查询，不改变后续时间线自动化的优先级。

Engine 1.4 的乐器辅助输出通过 Rust trait 的 output_bus_count、configure_output_buses 和
output_bus 借用访问器实现；仅 prepare 可改变激活状态。辅助 PCM 在 process 后借用，不得分配。
默认 factory 只有 bus 0、拒绝辅助路由；C ABI 1 调用表和能力保持不变。
当前辅助路由只允许 requires_isolation 的 native adapter，错误传播在后台执行域；direct
graph 在 compile 拒绝此能力，callback 不进入可能构造错误对象的辅助输出路径。

新增静态 npm 插件目录格式和 GPUI/helper 验证入口见 [18-project-daw.md](18-project-daw.md)。
metadata format 1 不改变 ABI 1 的执行能力，不声称资源/state 已进入外部 C 插件。
VST3 helper、工程实例与 DAW 工作台见 [24-vst3-sdk.md](24-vst3-sdk.md)。VST3 使用独立的
`registerVst3` 契约和后台执行域，可分配为乐器/insert；不占用设备 callback，也不冒充 C ABI。
Rust trait 新增 control-only `try_create_configured` 与 `process_isolated`，C ABI 1 调用表不变。
VST3 stream 11 保留所有物理总线索引；工程 bus insert 将 mixer sidechain 映射到输入 bus 1，
prepare 时显式激活，缺省信号为零。乐器辅助输出通过 Channel.outputRoutes 路由；
Mixer 效果实例通过 Engine 1.6 insertRoutes 选择多个辅助输入与输出。
注册核对真实 category，带音频输入的 Instrument 不会被误分类成 Effect。
VST3 descriptor 的 state schema 为 `oxitone.vst3.configuration@1`；不支持 state 的 C 工厂
拒绝该字段，不能静默丢弃。`getPluginInfo` 返回 format，VST3 的 abiMajor 为 null。
stream 3 的精确 transport 通过隔离 helper 内的本地 MIT loader 扩展实现；保留来源与
LICENSE，见 `vendor/vst3-host/OXITONE.md`。它不更改 C ABI 1 的调用表或兼容性。
同一扩展公开可选的单调 editor-event overflow counter；不支持检测的 backend 不得启动
手势日志。Helper control 1 的 begin/value/end 游标日志、实际音频块定位与预算见 [24](24-vst3-sdk.md)。
厂商回调和日志仍在隔离 helper，设备 callback 不读取日志、不执行参数回调或 JSON。
VST3 参数去重必须比较本段已排入的最新值，再查前段缓存。A→B→A 在同段内保留 B 与
返回 A 两个事件及其 sample offset；不能因最后值等于起始缓存而丢掉恢复事件。去重后的
参数加音符仍受 256 事件预算约束，失败不得提前更新用于后续恢复的参数缓存。

已整体迁移至 **C Plugin ABI 1.0** 与 **OXP 1.0 独立插件标准**（完整容器、SDK、跨架构与全局/项目内解析规范见 [27-oxp-plugin-standard.md](27-oxp-plugin-standard.md)）：

- C 入口符号为 `oxitone_plugin_entry_v1`，`abi_major = 1`、`abi_minor = 0`，descriptor / entry / host / process / validate / transport 结构体均带 `struct_size` 前缀校验，不保留未发布草案的兼容分支。
- 14 项能力位覆盖全部第一方与第三方插件：`OXI_SIDECHAIN`、`OXI_REPORTS_TAIL`、`OXI_SUPPORTS_STATE`、`OXI_SUPPORTS_RESOURCES`、`OXI_CONFIG_MIGRATE`、`OXI_DYNAMIC_RESOURCES`、`OXI_AUDIO_PASSTHROUGH`、`OXI_AUDIO_TAP`、`OXI_UI_ONLY_PARAMS`、`OXI_TRANSPORT_AWARE`、`OXI_MIDI_IN`、`OXI_MIDI_OUT`、`OXI_PREFER_ISOLATION`、`OXI_INITIAL_PARAMS_IN_CREATE`（配合可选入口函数指针 `validate_config` 与 `sync_lookahead_frames`）。
- 全部 52 个内置音源/效果器/可视化插件均已迁移到统一 ABI 1.0 路径（消除引擎侧对 `oxitone.slicer`/`oxitone.convolver`/visualizer ID 的特殊分支），并可通过 `crates/oxp-builtin`（`OXITONE_OXP_PLUGIN_ID=<id>`）将任意单个内置插件独立编译导出为 `oxitone_plugin_entry_v1` 并打包为独立 `.oxp`。
- 新增 `OxiTransportInfoV1`、`OxiHostCallbacksV1`（动态资源加载，单实例最多 256 个采样 lease）、`OxiValidateContextV1`、`sync_lookahead_frames`、`initial_params` 与 `OxiResourceViewV1.loop_start`/`loop_end`（半开循环区间 `[loop_start, loop_end)`，保障 `oxitone.sampler`/`oxitone.multisampler` 循环采样跨 C ABI 1.0 位级一致）；单插件参数上限提升至 4096，单块参数事件上限提升至 4096。
- 新增 `registerOxp` / `inspectOxp` 与全链路 `loadBuiltins` 开关（`EngineOptions.loadBuiltins`、`Project.withLoadBuiltins(false)`、`oxitone.json` `plugins.loadBuiltins`、`PreviewSnapshotFrame.loadBuiltins`；默认 `true`，设 `false` 可运行零内置插件的纯 `.oxp` 解耦宿主）。
- Wasm host、`example.drums` 与全部 C/Rust conformance fixtures 均已整体迁移到 `oxitone_plugin_entry_v1`。

Wasm host 静态链接自带 `example.drums`，调用相同 `oxitone_plugin_entry_v1` 和
`plugins::from_entry` 校验/适配路径。Wasm 目标不编译 libloading/CoreAudio；
原生 .dylib 不能上传后执行。OXP 1.0 支持在包内声明 `wasm32-oxp` 目标用于 Wasm 分发；动态 Wasm plugin linker
不在当前交付中，详见 `12-wasm-web-audio.md`。

本文定义第三方 Instrument/Effect 的注册、C ABI 和生命周期。实现位于
`oxitone-graph::abi_c`（记录与 descriptor 校验）、`oxitone-render::plugins`
（加载和实例）、`oxitone-napi` 和 `oxitone` TypeScript facade。

当前 ABI v1 不提供插件自带 UI 入口。Preview 已能从已验证 descriptor 为内置/动态
插件生成多窗口只读详情，并通过 Project.registerPluginUi 注册自定义 GPUI 原生布局。
已实现的布局协议、后续独立 native UI ABI 与实时反馈规划见 `11-plugin-ui.md`。
UI 不改变此处 audio ABI；宿主尚不加载 native UI companion symbol。

## 注册与所有权

```ts
import { createEngine, registerPlugin, compile, renderWav, dispose } from "oxitone";

const engine = createEngine({ allowPlugins: "any" }); // 本地 unsigned fixture
try {
  const registered = registerPlugin(engine, {
    libraryPath: plugin.libraryPath,
    manifest: plugin.manifest,
    expectedHash: plugin.sha256, // 可选，64 位十六进制 SHA-256
  });
  compile(engine, project.snapshot());
  renderWav(engine, project.snapshot(), { path: "mix.wav" });
} finally {
  dispose(engine);
}
```

- 注册是同步的控制线程操作；只加载显式路径，不扫描目录、不联网。
- `manifest` 必填，格式由 `PluginManifest` 与
  `schemas/plugin-manifest.schema.json` 定义：pluginId、pluginVersion、
  abiMajor/abiMinor、minHostVersion、可选 maxHostVersionExclusive、kind、输入/输出布局、完整有序参数表、
  sidechainInput、reportsTail 和可选 maxPolyphony。
- 宿主先检查 manifest 版本、读取文件 hash、执行签名策略，再加载库和解析
  `oxitone_plugin_entry_v1`。库的初始化器可能在 descriptor 校验之前运行。
- 推荐使用 `registerOxp(engine, { path, expectedOxpHash })` 直接注册独立 `.oxp` 包（固实 `OXP1` 或解包目录 `*.oxp/`），免去手动拼接本机库路径与重复传参 `manifest`。
- C descriptor 与 manifest 必须一致，包括参数顺序、标签、范围、默认值、
  smoothing、rate、mapping、automation。automation 缺省与 false 等价。
- one-pole smoothing 的 wire 拼写统一为 `one-pole`（与 TS/manifest schema 一致）；
  Rust 与 TS 均只接受 `one-pole`，旧内部拼写 `onePole` 已删除，fixtures 同步使用公开拼写。
- 每个 engine 有独立注册表。相同 ID/version 且相同文件 hash 重复注册幂等；
  同 ID/version 的不同二进制报错。同一 ID 的不同版本可以在一个 engine 中并存，每个实例按
  `pluginId@pluginVersion` 精确选择。内置插件只保留自己的确切版本，不允许被动态库覆盖；同 ID 的其他版本可以注册。
  快照引用未注册的版本时，错误列出该 ID 已注册的版本。
- compile 和 renderWav 使用该 engine 的注册表；后者仍按传入 snapshot 独立编译。
  `Project.compile()` 创建新 engine；使用第三方插件时，通过上述 facade 显式注册。
- descriptor 字符串被复制为宿主拥有的数据。实例持有动态库引用，先调用
  dispose 再释放库；注册表销毁不会使存活实例的函数指针失效。
- 实时换图将旧图送入有界回收队列，由控制线程执行插件销毁和卸载。
  回收队列满时延后取命令；命令队列满时报 RealtimeFault，不返回成功确认。
  当前实时 session 不接受 sampleRate/blockSize 变化，需要重建 session。
  graph swap 保留 transport 和 automation origin，声音状态从已 prepare 的新图开始，
  当前不跨图延续旧实例尾音。离线导出长度由 tailSeconds 指定，暂不根据
  动态实例的 tail_frames 自动延长。

## ABI 1.0

宿主为乐器、轨道插入、总线插入和主限制器创建实例时，`resample_quality` 均取当前
渲染图的重采样档位，默认 `256-sinc`。离线导出传入 `resampleQuality` 后，即便插件
没有绑定采样资源，创建上下文仍携带该档位。插件内部的固定过采样倍数由插件自行决定。

权威 C 声明在 `include/oxitone_plugin.h`，权威 Rust C-ABI POD 定义在无外部依赖的 `oxitone-plugin` crate（`crates/plugin/src/abi.rs`），`oxitone-graph::abi_c` 直接重导出同一组 POD 类型与校验函数（`cstr`、`descriptor_from_c`）。使用平台原生对齐，禁止 packing；边界上没有 Rust trait object、String、Vec 或泛型。

### Pure Rust Plugin SDK (`oxitone-plugin`)

Rust 插件作者通过独立、零外部依赖的 `oxitone-plugin` crate（支持 `#![forbid(unsafe_code)]`，兼容原生目标与 `wasm32-unknown-unknown`）编写 ABI 1.0 插件：

- **`Plugin` trait 与 `const` 元数据**：实现 `oxitone_plugin::Plugin`（`const META: PluginMeta`、`create`、`prepare`、`process(&mut self, block: &mut ProcessBlock<'_>)`、`reset`、`tail_frames`、`latency_frames`、`sync_lookahead_frames`、`validate_config`）；`PluginMeta` 与 `ParamSpec` 在编译期校验布局、`Enum`/`Log`/`Bipolar` 范围映射和重复参数 ID。
- **零分配 & panic 隔离边界**：宏 `export_plugin!(Type)`（导出 `oxitone_plugin_entry_v1` 并实现 `StaticPluginEntry`）与 `declare_plugin_entry!(vis static IDENT: Type)` 生成 `catch_unwind` 包装的 `extern "C"` trampolines；`ProcessBlock` 仅在栈上构造非重叠 `inputs`/`outputs`/`sidechain` 切片并做指针/边界检查，在 `process`/`reset`/`tail_frames`/`latency_frames`/`sync_lookahead_frames` 上零堆分配且不跨 C 边界 unwind。
- **Manifest 生成、OXP 打包与嵌入式注册**：控制线程可调用 `manifest_json_from_meta(&P::META)` 生成标准 ABI 1.0 `PluginManifest` JSON，并通过 `oxitone-oxp::OxpBuilder` 或 `oxitone oxp pack` 打包为 `.oxp`；纯 Rust 宿主也可通过 `oxitone::Engine::register_embedded_plugin::<P>()` 静态注册或 `register_oxp` 动态注册。

```c
const OxiPluginEntryV1 *oxitone_plugin_entry_v1(void);
```

入口返回静态元数据和函数表；前缀是 `abi_major, abi_minor, struct_size`。
major 必须为 1，struct_size 至少覆盖宿主 v1 记录，minor 扩展只能追加兼容字段。
descriptor/entry/manifest 的 ABI 版本必须互相匹配。所有 C 字符串是有效、NUL 结尾的 UTF-8。

清单用严格 SemVer 声明宿主范围，包含 `minHostVersion`，排除可选的
`maxHostVersionExclusive`。上界必须高于下界。Rust SDK 的 `PluginMeta::max_host_version_exclusive`
写入清单，C descriptor 布局保持不变。发现时标记不兼容，显式注册时在加载动态库前拒绝。

生命周期：

| 方法           | 线程与约束                                                                    |
| -------------- | ----------------------------------------------------------------------------- |
| create         | 控制线程，接收仅在调用期间有效的 host context；返回独占实例，NULL 表示失败    |
| prepare        | 控制线程，可分配；参数为 sample rate、最大 block frames，返回 0 成功          |
| process        | 实时路径，返回 0 成功；非 0 触发节点静音                                      |
| reset          | 实时安全的 flush，seek/loop/换图可调用；保留参数设置，清空 voices/delay state |
| tail_frames    | 实时安全；仅 reportsTail 为 true 时读取                                       |
| latency_frames | 实时安全；仅 prepare 可改变，宿主参与 PDC                                     |
| dispose        | 控制线程，释放实例；此时库仍已加载                                            |

每个实例的调用串行化，但不同实例可能来自不同控制线程；实例必须能在线程间转移。
process/reset/tail/latency 不得分配或释放 heap、加锁、阻塞、I/O、日志、读取时钟或调用 JS。
禁止跨 C 边界 unwind；Rust 插件应使用不会 unwind 的入口并在插件内部处理错误。

- 音频是宿主拥有的 non-interleaved f32 buffer；所有表的 count 都是实际可访问长度。
  process 的指针只在该次调用期间有效，不得保留或越界访问。
- 宿主图是 stereo。mono 输入以 `f64` 计算 (L+R)/2 后写入 `f32`，防止两个有限输入相加溢出。mono 输出复制到 L/R。
  sidechain 存在时固定提供两个声道，缺省时 count 为 0。
- note 事件含 frame_offset、kind（0 on / 1 off）、pitch（0..127）和 velocity（0..1）。
- 参数通过 descriptor 索引传递物理值，frame_offset 小于 frames；
  同帧事件保持输入顺序。插件自行实现 smoothing。跨 note/parameter 列表的同帧优先级
  为 note-off、parameter、note-on。
- v3 最多 4096 个参数、每次 process 最多 4096 个参数事件与 1024 个音符事件；宿主先校验事件和缓冲区。
  prepare 最大 block 为 65,536，sample rate 上限 768 kHz；latency 上限为 10 秒。
- create/prepare 必须建立 descriptor 默认参数；声明 `OXI_INITIAL_PARAMS_IN_CREATE` 的插件可在 `create` 中直接读取 `initial_params`。
  ABI 1.0 完整支持静态/动态 sample resources、structured state、`OxiTransportInfoV1` 与 `sync_lookahead_frames`。

Channel/Mixer/Master insert 的初始参数、host events 和 automation 在每个 render
segment 内按参数索引合并，最后的值生效。暂存空间在 compile 时按 descriptor
参数数预分配；ABI 事件借用的参数 ID 仅在 process 调用期间有效。

## 故障与信任边界

`getPluginDiagnostics(engine)` 返回按 ID/version 排序的
`{ pluginId, pluginVersion, faults }` 数组。faults 是该注册插件所有实例累计的
静音故障次数，包含 offline render；一次实例故障只计数一次，reset/成功 prepare
解除 latch 后的新故障重新计数。

- process 返回非零、输出出现 NaN/Inf、处理期间 latency 改变或宿主 context 不合法：
  当前实例输出静音并 latch，其余实例和图继续处理。动态边界始终检查有限输出，
  成本由 plugin_process benchmark 覆盖。
- create 返回 NULL 或 prepare 返回非零：compile 报 RealtimeFault，保留旧可播放图。
- hash、签名、descriptor/manifest 不匹配：PluginManifestMismatch。
- ABI major 或宿主版本不匹配、入口 record 太短、入口 symbol 缺失均返回 PluginAbiMismatch。
- 路径或动态库加载失败：AssetUnavailable。

原生插件与宿主同进程，是显式信任的本机代码。ABI 校验不能防止任意无效指针、
越界写、崩溃或无限循环；SHA-256 校验也不是沙箱，不涵盖库的依赖或加载期间被
并发替换的文件。库文件及依赖在加载和使用期间必须保持可信、不可变。
逐节点 deadline watchdog 和进程外/WASM 隔离尚未实现；现有 worker deadline
诊断不等于插件超时隔离。

`allowPlugins` 默认在 release 为 signed-only，在 debug 为 any；显式 any 允许
unsigned 开发库。macOS signed-only 使用 `codesign --verify --strict` 及 Apple
信任锚要求，拒绝 unsigned/ad-hoc 签名。此校验不证明 notarization 或依赖链策略；
发布签名和公证仍是独立门禁。非 macOS 平台目前拒绝 signed-only。

## 插件分发与授权边界

官方和已审核的第三方插件以独立 `@scope/oxp-slug` 包发布，包含固实的 `plugin.oxp`、
生成的 `index.d.ts`、说明和可选许可证。插件 ID 为 `scope.slug`。禁止安装脚本和依赖。
宿主从本地 OXP1 选择目标并校验，播放、编译和注册不访问 npm。详见 [27 §5.3](27-oxp-plugin-standard.md)。

第一方独立插件版本来自 `registry/official.json`，必须同时进入 ABI、清单和 npm 元数据。
`export_singleton_entry` 接受独立版本，不改变嵌入式工厂的版本，也不改变 ABI 结构。
macOS 正式发布要求 Developer ID 签名和公证。目录审核校验团队签名和来源，不能代替公证。

第三方可按 [27 §5.4](27-oxp-plugin-standard.md) 使用自有 HTTPS 服务分发 OXP1。
产品 ID 和访问要求只进入签名索引。`plugin.license` 仍表示软件许可证，个人 License ID、账号和访问令牌不得写入清单、ABI 或插件状态。
安装和更新时由 Node 下载器处理鉴权。注册、编译、离线渲染和实时回调只使用本地包，保留既有加载与签名策略。

## Conformance 与验证

仓库自带 `example.drums@1.0.0` 开发示例（`crates/example-drums`），采用 `#![forbid(unsafe_code)]` + `oxitone-plugin` 实现并通过真实 Rust cdylib（及 Wasm 静态入口）导出 `oxitone_plugin_entry_v1`，不占用内置 ID。四个固定 one-shot 声部：MIDI 36 底鼓、38 军鼓、
42 闭镲、46 开镲；同 pad 重触发，闭镲终止开镲，忽略 note-off。`volume` 为 0..1
线性音量（无平滑），`decay` 为 0.5..2 的时长倍数（note-on 时采样）。reset
保留参数、清空声部并重置固定 noise seed；process 不分配，声音不依赖 block size。
这是随仓库提供的可重建示例，不是已发布或已签名的内置产品包。

`pnpm example:drums` 构建并显式注册上述音源与参考 C `fixture.gain` 效果器，
执行初始参数、host 参数、automation 和无故障检查，然后输出 16 小节歌曲、
鼓机独奏、MIDI、可恢复项目、snapshot 与 hash/peak/LUFS 报告。无需采样下载或设备；
重新加载项目后仍需在同一 engine 注册两个库，库路径不写入项目。

- `crates/render/tests/fixtures/gain.c`：纯 C 参考效果器；同一源码可静态编译为
  runner 或动态库，测试逐样本 bitwise parity、参数排序、mono、sidechain、
  null factory、prepare 失败和故障 latch。
- `fixtures/instrument.rs`：真正通过 rustc 编译的 Rust cdylib，验证 note、tail/reset。
- `plugins_validation.rs`：ABI prefix、缺失 symbol、兼容 minor、错误缓冲区，
  以及 process/reset 的宿主 heap 分配/释放计数。
- realtime retirement tests 覆盖 direct 和 worker 换图、设备链回收以及满队列关闭。
- `packages/native/test/plugins/plugins.test.ts` 经过真实 N-API 注册、引擎隔离、compile、
  WAV parity/gain 和故障诊断；不需要音频设备。
- 命令：`cargo test -p oxitone-render --test plugins --test plugins_validation --lib`，
  `pnpm --dir packages/native test`，
  `cargo bench -p oxitone-bench --bench plugin_process`。

内置 Rust 插件默认静态注册以提供开箱即用体验，同时全部 52 个内置插件均已统一实现 ABI 1.0 契约，并可通过 `crates/oxp-builtin`（`OXITONE_OXP_PLUGIN_ID=<id>`）逐一独立编译为导出 `oxitone_plugin_entry_v1` 的单插件动态库与 `.oxp` 包；`crates/oxp-builtin/tests/builtin_oxp_parity.rs` 与 `crates/oxitone/tests/oxp_decoupled.rs` 验证了 `load_builtins: false` 解耦宿主与内置引擎的逐字节 WAV 一致性。纯 C 静态/动态 fixture 继续验证实际 C 边界。
