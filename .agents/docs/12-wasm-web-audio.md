# Wasm 与 Web Audio 宿主

用户要求扩展 macOS-first 架构到 Wasm runtime / Web Audio。复用 Rust core、graph、
transport、DSP、samples、instruments、mixer、render；不创建第二套 JavaScript 音频实现。

## 分层与能力

- `oxitone-wasm`（`crates/wasm`）通过独立 `[profile.wasm-release]` 编译为 `wasm32-unknown-unknown`：
  实时音频链路（`oxitone-dsp`/`instruments`/`mixer`/`render`/`transport`）保留 `opt-level=3`，
  外部依赖与冷路径控制/解码 crate（`oxitone-core`/`graph`/`samples`）使用 `opt-level="z"`，
  配合 `lto="fat"`、`panic="abort"`、`strip=true` 与 `--remap-path-prefix`；若环境安装了
  Binaryen `wasm-opt`，`scripts/build-wasm.mjs` 自动执行 `-Os` 二次优化。默认启用标准
  SIMD128，不使用 relaxed SIMD。无 SIMD 宿主通过 `OXITONE_WASM_SIMD=0 pnpm build:wasm`
  构建标量版本。两者复用相同的滤波器与 PCM 精度。变速读头的相邻相位卷积使用
  `f64x2` 处理同一声道的相邻采样点，单声道与立体声都按标量顺序合并结果。
  支持两档预置与按需
  Cargo feature 裁剪：默认 `full` 产出 `packages/web/dist/oxitone.wasm`（全量 40 效果器、
  7 乐器、5 visualizer、压缩解码、WAV/MIDI 导出与静态鼓机）；`lite` 产出
  `packages/web/dist/oxitone-lite.wasm`（纯实时播放：WAV/AIFF PCM 导入、11 个核心混音效果器、
  4 个核心乐器 `wavetable`/`sampler`/`multisampler`/`drumkit`，去除 `symphonia`/`encoding_rs`、
  离线导出与 DAW visualizer；调用未启用命令返回结构化错误而不破坏实例）。导出独立版本的
  C 风格 memory ABI；不依赖 JavaScript imports、WASI、文件系统、系统线程或设备。
- `@oxitone/web`（`packages/web`）提供 typed Wasm 控制、内存资产、离线输出与
  Web Audio session。Worker 内部使用零依赖的 `WasmRuntime` 直接桥接内存 ABI，不打包
  `@oxitone/protocol`/Zod（快照由主线程 `WebAudioSession` 与 Rust 双重校验）。Node、Bun
  和 Deno 可以从字节实例化同一个 Wasm 模块做离线导出。
- Web Audio 使用 Worker 调用 Rust process，AudioWorklet 仅消费共享 PCM ring；
  authoring、JSON、编译、解码、DSP 不进入 AudioWorklet 的 process。Web Audio
  强制要求的 JavaScript 宿主适配不承担音乐语义。需要安全上下文与跨源隔离。
- 浏览器复用 Project/Pattern/轨道/Mixer/Automation authoring 和 snapshot 协议。
  Node 文件、N-API、CoreAudio 与 GPUI 是平台宿主，不编译进 Wasm；对应能力使用
  内存资源、下载的 WAV/MIDI 和 Web Audio 输出。任意 macOS dylib 不能直接加载。
  自带鼓机通过统一 Plugin ABI 1.0（`oxitone_plugin_entry_v1`）静态编译集成；OXP 1.0 规范已定义 `wasm32-oxp` 目标用于跨架构打包分发（见 `27-oxp-plugin-standard.md`），动态 Wasm plugin linker 仍不在当前交付中。

## ABI v1 与生命周期

每个 Wasm instance 独占一个引擎，不跨实例共享 Rust 指针。control 命令携带
`protocolVersion: "1.0"`，使用受限 JSON 输入与结构化错误。这是独立 Wasm control 外壳；
内部 ProjectSnapshot 已支持 engine 1.1 的插件实例/scoped automation（见 [20](20-plugin-instances.md)），
不把 Wasm memory ABI 1 或 control 1.0 重新标成 1.1。
宿主通过 alloc/free 管理输入区域，读取 response pointer/length 后复制结果；
不得保留到下次控制命令后。PCM 指针在 compile 后查询，直到下次编译/释放保持有效。
指针数值有效不代表 JS TypedArray view 有效：任何 control 都可能 grow memory，TS facade
因此在 control 后重建 PCM views；宿主应在 process 前重新获得所需 view。
宿主必须传入自身有效分配的指针和准确长度，不得在同一实例并发或重入调用。

compile 先准备完整新图，失败保留上次合法图。资产通过 bytes 导入、Rust 解码/SHA-256
校验、按 snapshot edits 与采样率准备；不自动读取 assetUri 或发起网络请求。
process 只消费预分配状态，禁止内存增长/分配/释放、锁、JSON、时钟和宿主调用。
transport/parameter 命令在 process 外校验；WAV/MIDI 导出在控制侧生成 bytes。

ABI 导出（Wasm32 指针/长度均为 u32，所有调用均同步）：

| Export                                                | 合约                                                                                                     |
| ----------------------------------------------------- | -------------------------------------------------------------------------------------------------------- |
| `oxi_abi_version() -> u32`                            | 当前 1                                                                                                   |
| `oxi_alloc(len) -> ptr` / `oxi_free(ptr,len)`         | 输入必须来自本实例活跃分配；一次分配只释放一次；len=0 或 >64 MiB 返回空指针                              |
| `oxi_command(jsonPtr,jsonLen,dataPtr,dataLen) -> u32` | 0=成功，1=结构化错误；JSON ≤16 MiB，binary ≤64 MiB；binary 只供素材导入                                  |
| `oxi_response_ptr/len()`                              | UTF-8 `{protocolVersion:"1.0",ok,value}` 或 `{protocolVersion:"1.0",ok:false,error:{code,message,path}}` |
| `oxi_binary_ptr/len()`                                | 最近一次成功 WAV/MIDI 输出；下一条控制命令开始执行时释放                                                 |
| `oxi_left_ptr()` / `oxi_right_ptr()`                  | 两个预分配 planar f32 block，各 blockSize frames                                                         |
| `oxi_process() -> u32`                                | 0=正常，1=未编译，2=graph fault；不做 control 工作                                                       |
| `oxi_allocations()` / `oxi_deallocations()`           | Wasm 实例 allocator 累计 u32 counter（允许 wrap），供 process 检查                                       |

命令均有 `protocolVersion:"1.0"` 和 `type`：`compile{snapshot}`、
`importSample{format}`、`importSampleChunk{format,offset,totalBytes}`、
`stageSampleChunk{info,offset,totalBytes}`（都外加 binary）、
`cancelSampleImport`、`state`、
`transport{command:play|pause|stop|seek,frame?:decimalString,loopRegion?:[start,end]}`、
`setParameter{entityId,parameterId,value,atFrame?:decimalString}`、
`renderWav{frames:u32,startFrame?:decimalString,bitDepth?:16|24|"float32",dither?:"tpdf"|"none",resampleQuality?:"64-sinc"|"256-sinc"|"512-sinc"}`、
`exportMidi{options?:{ppq,tempoEventResolutionTicks}}`、
`resolveBeatDuration{snapshot,startBeat:BeatWire,durationSeconds}`、`dispose`。
位置范围为 0..2^53-1，loop 必须 end>start，默认 WAV 为 float32，始终不加抖动。
整数输出默认 `"tpdf"`，`"none"` 关闭。首路输出与同种子的原生渲染共用抖动序列。
离线重采样默认 `"256-sinc"`。指定档位只影响这次导出的素材准备和播放插值。
导出成功或失败均保留实时图、播放游标和原有实时重采样档位。
Web 不再接受数字 32 或布尔抖动开关。控制消息使用 ABI 的 `"1.0"`，其中
`importSample` 的返回值为原生 `SampleInfo`，使用共享协议的 `PROTOCOL_VERSION`。
`sourceBitDepth` 来自实际文件，无法确定时省略。
成功编译替换图时重置录制的参数事件，并把游标和循环按新采样率换算。循环边界
距离先在 `u64` 下限制为当前块长，再转为 Wasm32 的 `usize`。渲染 WAV 重放本版
捕获的宿主参数事件，最后一块按实际剩余长度处理。
WAV convenience 导出输出 PCM ≤256 MiB，写入前一次性预留整个文件并释放上一次导出（不足时返回错误而非 trap），不改变 active graph/transport；构建产物设定
1 GiB memory 上限。`importSample` 校验文件并返回元数据，释放解码 PCM 后保留编码字节。
Web SDK 对大于 64 MiB 的文件自动分块，整份文件上限为 256 MiB 加 44 字节，
可容纳内存导出的完整立体声 WAV。分块只解决传输限制，解码和编译仍须有足够内存。
第一块 offset=0，重新开始时释放旧缓冲。之后的非空块必须连续，格式、总字节数保持一致。
未完成返回 null，收齐后一次性校验并返回与单次导入相同的 `SampleInfo`。
失败、显式取消或其他控制命令都会丢弃未完成的缓冲，不发布部分素材。
分块仅在控制侧进行，直接导入每次传输 8 MiB，末块按余量传输。

Web Audio 播放期间，`session.importSample` 只复制调用方指定的字节区间。生产 PCM 的 Worker
把这份副本和同一个已编译的 Wasm 模块交给短期子 Worker，使用独立实例按上述规则解码校验。
两份线性内存各自受 1 GiB 限制，临时实例会增加浏览器的内存峰值。校验期间控制请求仍然
串行，播放定时器继续运行。子 Worker 不可用或 45 秒内未返回时，终止子 Worker 并返回
`DeviceUnavailable`，暂停后可直接导入。会话只对队首控制请求计时，每个请求从成为
队首起有 60 秒。正常返回和可恢复错误都使下一项开始计时。后续请求的到达不能延长
队首时限。队首超时以 `RealtimeFault` 终止会话并拒绝全部待处理请求。
播放实例用 `stageSampleChunk` 按 128 KiB 接收原始文件，块间补充 PCM。每块的 `info`
必须是相同的 `SampleInfo`，不可混用两种分块命令。Rust 增量验证 SHA-256，检查解码预算，
拒绝覆盖同一内容的冲突元数据（同一容器容许 MP4/M4A 两种标签）。末块只返回文件摘要。
同一份 ISO 容器可以在一个快照内以 MP4 与 M4A 标签同时引用，导入次序不影响编译。
该命令只暂存编码文件。首次生成缓存前还需比对实际解码的完整元数据，避免原始 ABI 调用者
伪造格式、声道或位深。JS 仅在摘要一致时向调用方返回子 Worker 的校验结果。

WAV/AIFF 和声明总帧数的 FLAC 在分配完整 PCM 前检查可用字节，未知总帧数的 FLAC
先用单块缓冲计数，其他压缩格式逐包检查。原始声道和下混期间的立体声输出一起计入
解码峰值。无法容纳时返回 `BudgetExceeded`，拒绝用错误的格式标记绕过容器校验。
编译时仅在 prepared cache（内容 hash、edit、引擎采样率、转换档位）未命中时重新解码并立即
释放解码 PCM。同采样率素材跨档位共享编辑后的平面。离线非默认档位需要的转换副本在
同一次导出内复用，导出结束即释放。编译及 WAV 重建图前，Rust 以
当前分配量为起点，逐个计算未命中缓存的临时峰值。原始声道解码与下混、裁剪和
重采样两个阶段分别计量后取较大者，仅准备好的 PCM 持续占用容量。
目标时钟与源一致时，编辑后的平面直接进入缓存，跳过重采样和额外的整段复制。
相同键只计一次。仅这些分配就超过 1 GiB 时，写入缓存前返回 `InvalidProject` 并保留原图，
不自动降采样或降位深。该下界不包含堆碎片、解码器额外开销、静态数据和新建图的状态。
普通 JSON/资源/graph 验证失败可恢复。Wasm trap/OOM 需要新实例，
不能保证保留该实例的旧图。dispose 释放图和资产，原始 ABI 允许后续重新编译；TS dispose
终止 wrapper 生命周期，后续调用报 InvalidProject。

## 输出与验收

Web Audio 采样率以 AudioContext 实际值为准；项目不匹配时显式拒绝，不能错误播放。
共享 ring 有界，producer/consumer 各自拥有游标，以 Atomics 发布；短缺输出零并累计
underrun。pause/seek/换图必须 flush 旧 PCM，不能在新位置混入缓存音频。
无效代码或快照不替换已接受工程。关闭 session 终止 Worker、断开节点并释放自有 context。

ringFrames 为 512..65536 的 2 次幂。常规预渲染量在 48 kHz 及以下为 2048 帧，
更高采样率按 2048/48000 秒向上对齐到 256 帧，最多 32768 帧。默认 ring 为
预渲染量两倍向上取整的 2 次幂（48/96/192 kHz 分别 4096/8192/16384 帧）。
指定 ring 时用其容量限制预渲染量。每次 `session.update(project, { buffering })`
默认 `interactive`。可选的 `playback` 将稳定播放的目标水位翻倍，上限为 ring 容量，
不改变图、采样率和处理精度；48 kHz 默认 ring 下可增加约 43 ms 调度余量和即时调参等待。
blockSize 仍须放得下交互模式的预渲染窗口。非法模式返回 `InvalidProject`；只有成功
编译后才替换先前的策略。完整歌曲示例采用 playback，Glass 保持 interactive。
Worker 在同步编译前和播放中导入时尽量补足两倍预渲染量，按每轮开始时的剩余空间和目标水位限制工作量。
不足目标时提前生成下一整块，可多排队至多一块减一帧。若 ring 放不下整块，Worker
复制并保留未写入的部分，下次优先发布；flush 一并丢弃余帧。左右平面长度必须相等。
flush 递增 epoch，consumer 推进自己的 READ 到 flush target 并
发布 ACK 后 producer 才能写新 PCM；期间输出零。展示游标追踪实际消费帧，不能从已
wrap 的 render-head 简单减去 bufferedFrames（会跳过首次 loop 前的段落）。
Worker 的普通 compile 先构建后换图，但大型编译会占用同一 producer：可能 drain ring；
子 Worker 只负责导入校验，换图仍没有无缝准备保证。源代码 watch 的 build/runtime 异常保留工程，且只在
Rust 接受后更新展示；无限循环 authoring 需调用方的有界 Worker，不承诺自动抢占。

验收包括真实 Wasm 实例有声处理、native/wasm PCM 容差对拍、内存样本/效果链/MIDI/WAV、
参数事件/seek/失败恢复、process 内存稳定、实际浏览器 AudioWorklet 输出与有声 demo。
用 `OXITONE_WEB_TEST_SAMPLE_RATE` 分别运行 44100/48000/88200/96000/176400/192000 Hz 无设备浏览器测试。
每档在播放期间导入 44.1 kHz float32 立体声信号并拒绝截断文件，验证有效图仍播放且没有新增欠载。
右声道峰值为 2⁻²⁷。左声道常规输入为 2⁻²⁰，设置 `OXITONE_WEB_LIVE_IMPORT=1` 时为 0.5，
同时将输入扩展到 64 MiB 加 44 字节并检查实际游标推进。
参考图使用干声，浏览器图在 Channel 上混入 37% 的中性 Utility，在 Master 上再串联一个
全湿中性 Utility。原生导出的浮点 WAV、完整版及轻量版 Wasm 的实时 PCM
还须分别对比插入前后的声道值，确保逐位一致。
随后停播、编译，播放已导入的片段。信号经过 Worker 与正式 AudioWorklet，在无设备输出之前用
仅复制 PCM 的测试节点抓取 8192 帧。扣除启动前的整块零填充，两声道共用同一偏移，
相对于相同构建的 Wasm 逐块参考，信号与差值能量比超过 100 dB，期间新增欠载为 0。
示例切歌时禁用下载，避免导出上一首。切换失败时恢复先前选项，原图仍可播放和导出。
首次加载失败可重新选歌。
示例的 Resampling 初始及切回默认档时省略 `resampleQuality`，沿用引擎的 `256-sinc`。
首次播放前可直接下载最长 8 秒的 PCM24 WAV，
保留快照采样率，内置 Glass 使用 48 kHz。已加载工程沿用当前工程时钟。浏览器测试逐档下载，
核对文件与同档 Wasm 输出逐字节一致，并检查离线导出没有创建 AudioContext。
记录 Wasm/Worker microbench、浏览器 underrun 和运行环境，不把这些记录当成设备长测。
准备完整示例后，用 `OXITONE_WEB_FULL_SONGS=continuous node examples/web/scripts/smoke.mjs`
连续播放一圈。检查游标从头前进到末尾并回绕，记录峰值、缓冲帧数和欠载时间线到
`target/examples/wasm/full-browser-trace.json`，整圈新增欠载应为 0。

测试约束：用户要求测试不走系统音频设备。浏览器自动化必须在任何图连接前使用
AudioContext sinkId:{type:'none'}，不可用即失败；启动 Chromium 另加 --mute-audio。
测试页创建时立即安装保护，导航后在每个新文档的脚本运行前重新安装。在初始空白页、
非安全上下文或不支持 sinkId 的环境中，先拒绝构造 AudioContext，避免浏览器忽略输出选项。
报告记录 sink.type=none，检查真实 PCM 和 worklet 上游数据。原生集成测试明确选择
audioBackend=simulated，保留 worker/ring/transport/latency 断言而不打开 CoreAudio。
