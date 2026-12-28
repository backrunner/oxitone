# 计划与实现核对（更新至 2026-12-28）

2026-12-18 新增 [OXI1 单文件源码工程与独立 macOS DAW](29-oxi-desktop.md)，
复用现有 TypeScript 目录和 Document Service。GPUI 首屏默认编排、钢琴及 Mixer，
支持全曲导航、设备直达、窄布局和[内置插件交互视图](11-plugin-ui.md)。
`apps/preview/demo` 提供可另存的 Glass Harbor 工程。
[实测记录](../reports/2026-12-18-daw-oxi.md)包含原生交互、界面重绘、工程往返和声音一致性检查。

2026-12-28 完成[音频精度与输入输出检查](../reports/2026-12-28-audio-quality.md)。
另见[设备时钟和整曲播放复测](../reports/2026-12-28-realtime-playback.md)，
涵盖设备变化、不同缓冲长度的输出、欠载和长时间播放。
[后续复测](../reports/2026-12-28-stereo-and-loops.md)和
[分组数据](../../benchmarks/results/2026-12-28-stereo-and-loops.json)记录了弱声道混合、
效果器小信号、ACE 母带真峰值、循环复位和完整浏览器输出。
修复文件有效位数、多通道下混、采样准备缓存失效、实时设备首帧与布局、分轨位深、
跨采样率的事件与循环定位、浏览器缓冲和 Metal 模型时钟转换。总线累加使用双精度，
引擎 PCM 与插件接口保持 float32。修复低采样率 Vorbis 声道损失与短文件裁剪偏差。
FLAC 导出保留工程时钟，并与整数 WAV 共用双精度量化。报告标明文件是否符合可流式
解码子集，DAW 在 macOS 系统解码器可能读不到音频时建议用 WAV。修复 32 位 FLAC 解码的
声道差值溢出、ALAC 位深缺失和 MP4/M4A 导入的编码延迟。
读取 AIFF 声道布局，修复七声道 ALAC 路由和 ID3 标记的 AAC 格式识别，
检查 Wasm 解码与下混的峰值内存。原生与 Web 共用 WAV 位深、抖动选项和采样信息。
加入外部文件与双解码器检查、原生与 Web 逐样本验证、18 个频点的多格式对比与模拟回调基准。
半带滤波按实际运行系数验证镜像抑制。固定比率重采样显式展开四路双精度乘加，
降低调试构建的实时负载。长测可指定模拟设备时钟并报告工程与设备两种采样率。
设备变更采用 `pause` 时，原设备的时钟、缓冲大小、输出流、虚拟格式或首选立体声
通道变化会刷新输出链路。旧回调在收到失效通知后清零输出。合成内存覆盖相同字节
跨度的格式切换和分平面输出，物理设备切换仍待验收。
模拟 direct 切换到 44.1 kHz 后，恢复播放的 37,632 个声道样本与离线结果一致。
原生 `session.outputLatency()` 同时报告项目和当前设备的采样率。47,999.75 Hz 的
模拟设备切换保留完整小数，延迟各项继续使用项目帧。
可变回调长度的设备使用缓冲模式。按当前最长请求预填队列和报告设备缓冲延迟，
为之前的短请求保留对齐余量。最大帧数变化也会触发输出刷新。
设备分多次拉取一个工程块时，回调仅在可写空间足够时通知休眠中的生产者。
切换设备按新时钟和转换器重新确定所需帧数，控制命令仍立即唤醒。
欠载消息显示拉取总帧数及补零帧数，换图后按对应图的通道列表显示活跃音符提示。
旧事件无法匹配时标为未知。长消息在完整 UTF-8 字符处截断。
Web 增加可选的连续播放缓冲、无设备输出的
逐样本校验和采样准备容量检查。分块传输支持长浮点 WAV，同采样率直接复用编辑后的平面。
播放中由独立 Worker 校验导入文件，在分块核对摘要期间继续渲染 PCM。大型换图仍建议先停播。
原生并行渲染只等已领取本批任务的辅助线程。收尾时撤销剩余任务邀请，异常路径也要等写入完成。
空闲的 DSP 辅助线程按通知唤醒，去掉了每 2 ms 一次的轮询。
合成器在准备时按槽构造声部池，避免 DAW 后台导出时耗尽宿主线程的栈空间。
完整示例的高采样率工程可能超出 1 GiB Wasm 上限。补齐低码率 MP3 的无缝播放标签，
校验 macOS AAC 长期平均码率。每个文件报告实际采样率、适用的位深与抖动或目标码率。
DAW 显示主文件设置和编码前读数，
`pnpm check:delivery` 独立检查解码后音量、真峰值和超满幅样本。

2026-12-23 重做 DAW 外观与内置设备面板：圆角分区、卡片式插件库、⌘K 命令面板，以及 52 种设备的
材质、铭牌、输出表、指针表、电子管和键盘（[11](11-plugin-ui.md)、[23](23-daw-controls.md)）。
原生窗口冒烟覆盖深浅主题、1060 × 720 和 440 × 540，使用模拟输出，未做人工交互验收。

2026-12-22 重做 _After the Horizon_ demo（120 bars、44 轨、45 channels、25 buses、28 个 OXP）。
Drop I 与终段副歌以两小节为单位，由五声部 growl rack 应答；Drop II 为 16 小节 cut-up。
Wasm WAV 导出改为一次性预留整个文件，修复长曲超出 1 GiB 时的 trap。母带 −9.89 LUFS、
−1.21 dBTP。数值来自渲染 PCM，没有人工试听。[测量归档](../../benchmarks/results/2026-12-22-horizon-cutup.json)、
[制作说明](../../examples/after-the-horizon/PRODUCTION.md)。

2026-12-15 Wavetable 新增 PCM 周期提取、粒子与短时频谱重合成、双相位变形及谐波拉伸。
嵌入式引擎支持 MIDI 1.0 下区演奏控制、双总线、音频速率 LFO 2、立体声映射、琶音器与
宏驱动 insert。另有五个[完整演奏预设](../../examples/offline/docs/PERFORMANCE.md)。交换格式限 Oxitone。

2026-12-15 Wavetable 扩展至 202 个参数，保留前 111 个索引。新增 C、双滤波、
独立单周期帧、2×/4× 过采样、节拍曲线、16 槽矩阵、28 个八帧库、主滤波旁路与交错 unison。
SDK 支持 9 包 170 个预设，独立试听页提供筛选和下载。[Club 系列](../../examples/offline/docs/CLUB-BANK.md)
覆盖主舞台和重型 Dubstep、Progressive House、Future House 与提亮的 Future Bass。
Saturator 和 Distortion 在 prepare 对齐预设增益。宿主对照使用本地编译的
[Vial 1.0.6](../../examples/offline/docs/VITAL-AB.md)，商业版主观听感仍未验证。
详见 [合成规范](13-electronic-production.md) 与 [音色审计](../../examples/offline/docs/GENRE-BANK.md)。

2026-12-10 CLI / SDK 发布基础设施与个人 Homebrew Tap 落地：

- **npm 多架构平台包与 OIDC 自动发布**：新增 `@oxitone/native-darwin-{arm64,x64}` 与 `@oxitone/preview-darwin-{arm64,x64}`（与现有 `@oxitone/vst3-host-darwin-{arm64,x64}` 同构，带 `LICENSES/` 依赖声明与 `prepack --check`），`@oxitone/native-generated` 发布产物去除本地 `*.node` 并修正 NAPI-RS 生成包名为 `@oxitone/native`；`@oxitone/cli` 新增 `--version`/`-v`、`OXITONE_PREVIEW_PATH` 覆盖与 `oxitone` 直接依赖，确保全局安装可在独立工程解析 `"oxitone"`；新增 `scripts/release/`（版本校验/同步、拓扑打包与 npm Trusted Publishing OIDC 发布、ad-hoc / 可选 Developer ID 签名公证、只读离线 Homebrew bundle 打包与独立 `/tmp` 冒烟、Formula 生成）与 `.github/workflows/release.yml`。
- **共享个人 Homebrew Tap**：初始化 `backrunner/homebrew-tap`（整合 `peerline`、`procwatch`、`rucycle`、`xcore-bridge` 及后续 `oxitone` 自动同步），macOS CI 同步修复 `runtime-consumer.mjs`（81 套音色包）与 `vst3-insert-routes.mjs`（unity-center 居中增益）。

2026-12-10 Plugin ABI 1.0 与 OXP 1.0 独立插件标准一期全量落地：

- **统一 Plugin ABI 1.0 & 52 个内置插件全面解耦**：升级 `include/oxitone_plugin.h`、`crates/plugin`、`crates/graph`、`crates/render`、`crates/example-drums`、`crates/wasm`、`crates/bench` 至 `oxitone_plugin_entry_v1`（`abiMajor: 1`，14 项能力位、4096 参数、动态资源 `OxiHostCallbacksV1`、`OxiTransportInfoV1`、`sync_lookahead_frames`、`initial_params` 与 `validate_config`），移除渲染编译器中对 `oxitone.slicer`/`oxitone.convolver`/visualizer ID 的硬编码特殊分支；新增 `crates/oxp-builtin` 支持以 `OXITONE_OXP_PLUGIN_ID=<id>` 将任意内置插件单独编译为 ABI 1.0 动态库；`EngineOptions.loadBuiltins: false` 完整验证零内置插件解耦宿主及与嵌入式引擎的逐字节 WAV 一致性。
- **OXP 1.0 自定义二进制格式 (`OXP1`) + 同构目录包 + 双语言打包 SDK**：新增 Rust `crates/oxp`（`oxitone-oxp`）与 TypeScript `packages/oxp`（`@oxitone/oxp`、`oxitone/oxp`）及 CLI `oxitone oxp <pack|inspect|verify|list|install|typegen>`，支持一插件一 `.oxp`、固实 `OXP1` 二进制（`Store`+可选 4 KiB 页对齐 / `DeflateRaw`、O(1) Entry 0 manifest、Header/TOC CRC32、条目+全包 SHA-256）与解包目录 `*.oxp/` 双形态产出、10 种跨架构目标矩阵，并通过 TS↔Rust 跨语言二进制与 WAV 一致性测试。
- **Node.js 式项目内 + 全局插件体系与 `DAW <=> Code` 双向同步**：`oxitone.json` 新增 `plugins` 段（`policy`、`resolveGlobal`、`directories`、`dependencies` 含 `scope: "auto"|"project"|"global"` 与 SHA-256 锁）；`ProjectDocument` 纳入 `oxitone.json` 原子编辑与 Undo/Redo/Save 历史，DAW 分配 `.oxp` 插件时保持 `song.ts` 纯声明式干净（不写入 `.dylib`/`.oxp` 路径或 inline manifest），自动加载包内声明式 `ui/panel.json`，并提供 `@oxitone/core` `plugin()` 类型增强与 `oxitone oxp typegen`（`.oxitone/plugins.d.ts`）。完整规范见 [27-oxp-plugin-standard.md](27-oxp-plugin-standard.md)。

2026-12-07 完整能力收口增量：

- **Code <=> DAW 全结构编辑与文件生命周期**：新增 20 项 `ProjectEdit` 结构/路由/时间线/Clip 属性编辑（Track/Channel/Bus/Pattern CRUD、路由与 Send/Master Send、TempoMap/TimeSignatureMap/Markers、PatternClip/SampleClip 属性），打通 Track 局部 tempo 换算、共享 AutomationClip 自动分离、VST3 fallback 捕获、`renameFile`/`deleteFile`/`createDirectory` 全文件生命周期，以及 GPUI Mixer 路由/增删、Playlist 增删与 Code 面板新建/删除标签交互。
- **实时性能与增量求值**：热换图跨图复用持久化 `SampleCache`（文件 metadata + SHA-256 校验跳过重复解码/SRC）；新增原子 `active_graph_generation` 换图确认与带 generation 标记的无锁实时参数拖拽预演（Escape 取消回滚原值，陈旧事件在音频线程 O(1) 丢弃）；TS 求值新增 `tsconfig.json` `paths` 解析与 AST 插桩结果 LRU 缓存。
- **音乐来源随机与非破坏窗口**：实现 `oxitone-random-v2`（`NoteSpec.originKey` + `PatternClipSpec.sourceSeed`）、`sourceOffsetBeats`、非破坏左边缘裁剪 `trimStart` 与保持相位的 `split`（Pattern/Sample Off+Repitch+Stretch/Automation 均经位一致/相位连续回归验证），并解除概率音符与 `slice` 窗口的编辑限制。
- **C Plugin ABI v2、插件管理、GPUI 资源向导与 VS Code 增强**：整体迁移至 `oxitone_plugin_entry_v2`（`abiMajor: 2`、`event_token`、`OxiResourceViewV2` 托管 lease、`OxiStateViewV2`、`validate_config`/`migrate_config`、`reset(reason)`），完成 `example.drums`/Wasm/C+Rust conformance 迁移与零分配验证；支持跨包平台插件发现（`platform.package`）与 `node_modules` 残留回滚报告；新增 GPUI Sampler/Slicer/Convolver/ABI 2 交互式资源选择器；VS Code 扩展补齐 `oxitone:` 文件系统 `rename`/`delete`/`createDirectory`/`readDirectory` 与实时诊断/补全；新增模拟 sink 高频热换图 + 实时参数洪峰 + 传输压力测试（`realtime_stress`）。
- **明确区分的外部硬件/凭据门禁**：仅剩需要外部物理环境或凭据的发布门禁未在本地自动化运行——Apple Developer 代码签名/公证、npm 平台包正式发布、最低 macOS 13 物理机与真实 CoreAudio 设备热插拔/长时 soak 验收。

发布前清理：源码编辑统一使用 ProjectDocument，已删除早期单 Pattern 文档、专用 evaluator/
worker、旧 exports 和 source-session 基准。journal 只接受 version 2，事务只接受单调 stream ID，
DocumentView.projectRoot 必填；未发布兼容分支不再保留。对应取消/监听/async factory/npm
本地化用例迁移到完整工程测试。CLI build 清理 dist，避免把已删除模块打入 npm 包。

最新 [代码/DAW 全实现审查](../reports/2026-09-09-source-daw-review.md) 修复 7 项源码/同步/
长会话缺陷，并逐项核对完整交付矩阵。真实 VS Code 与 GPUI 回归通过不代表所有能力交付；
Arrangement/窗口/随机、插件 ABI 2 与安装迁移、完整 IDE 和发布门禁仍未完成。
本轮继续补上源码发现与外部磁盘同步的分块读取预算：单文件 8 MiB、工程 32 MiB 在读取
阶段生效，ProjectDocument 不再二次使用无界 `readFile`；source ownership 回归已覆盖单文件和聚合上限。
同时新增插件生命周期控制任务：install/upgrade/uninstall/repair 经过严格包名校验和无 shell argv，
由 Document Service 串行执行并在完成后重新求值；Project Document 也支持保守的非重叠行级三方合并；
ABI 2、迁移和网络/签名发布门禁仍未完成。

源码新建链路已补齐：未保存 `.ts`/`.mts` 模块可相对 import/re-export 并接受 DAW 音符编辑；
journal 2 用 null 区分缺失与空文件，创建/撤销删除/Redo 重建共用保存和恢复。
ProjectDocument 先恢复再发现文件；回归覆盖并发创建、外部空文件冲突、强杀与发布链接恢复。
VS Code 使用服务 projectRoot，创建命令与项目命令串行；GPUI Add package 保留搜索词，
无效输入与忙碌状态保留包名并显示诊断。完整交付门禁仍按最新审查表追踪。

代码/DAW 新设计已开始实现，独立状态见 [15-source-authoring.md](15-source-authoring.md)：
Pattern 保留 chord/arp/组合生成，支持有来源的集合 edit、共享 DAG format 1 往返，以及
Node 侧 AST 表达式写回原语。新增测试覆盖无 ID、单轮修改、保存 TS 后 fresh build；
engine protocol/ABI 仍为现有基线。来源插桩、Document Service 和 GPUI 音符通路已接入；
source automation range 已接入原生与 GPUI；lane range、ABI 2 和全部 GPUI 编辑/插件管理器
仍未完成，不能宣称整个 DAW 已交付。

后续增量实现单 Pattern MVVM 文档原语、源码所有权、作用域感知的 Pattern import、
本地拆散候选/确认和直接 literal Note 回写，范围与 adapter 限制见 [16](16-pattern-document.md)。
真实工程选定边界插桩、独立进程 adapter、未保存 overlay、文件 watch/显式冲突、生产 TS Save
及多文件 journal/强杀恢复已提供，见 [17](17-project-source-session.md)。后续完整 Project 求值、
原生图校验、GPUI 音符手势/作用范围/拆散 review、跨文件 Save、editor IPC 和冲突解决已接通，
并新增 GPUI 全内置/外部静态目录与独立 helper 验证；精确范围和未完成门禁见
[18-project-daw.md](18-project-daw.md)。
插件初始参数/host mix/bypass、作用范围及 npm 串联 rack 拆散已通过真实 C 插件与 GPUI
保存重开验证，见 [19](19-plugin-configuration-source.md)。engine 1.1 实例与 scoped automation、
GPUI 串联重排及无 ID 源码保存已验证，见 [20](20-plugin-instances.md)。实时 typed commands、
GPUI 插件添加/替换仍待完成。VS Code linked buffers、未保存同步、journal Save、冲突 review
与同 socket 重连见 [21](21-editor-session.md)；普通文件 tab 仍只有 disk watch。

最初以 `9423ad3` 为核对基线；下表更新为当前实现，后文保留各阶段证据。
提交继续使用 `BackRunner <dev@backrunner.top>` 与 `type(scope): description`。
表格依据源码、正式测试和分发目录核对；“已有”不等于整个里程碑通过验收。

测试约束：自动测试一律使用离线 PCM、原生模拟 sink 或浏览器无设备 sink，不打开或
切换系统输出设备。历史记录中的 BlackHole/有声设备测试方案已由此规则替代；硬件
相关验收仍缺少证据，不能用静音模拟测试宣称完成。

| 里程碑                   | 已有实现与依据                                                                                                                                                                                          | 尚未完成或缺少验收证据                                                                                        |
| ------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------- |
| M0 工程与协议            | pnpm/Cargo workspace、版本协议、canonical fixtures、N-API smoke tests、macOS arm64/x64 CI（locked install/build/schema/tests/examples/bench）                                                           | 远端 CI 首跑尚无记录；最低 macOS 13 runtime 验收仍待完成                                                      |
| M1 时间轴/MIDI           | Project/Track/Pattern/Clip、Chord/Arp、tempo/time-signature、Track tempo/enabled/midiChannel、确定性 SMF writer 与边界测试                                                                              | 当前已识别的 authoring 缺口已关闭；持续维护确定性/边界回归                                                    |
| M2 音源/采样             | Rust synth/Sampler/Multisampler/Slicer、解码/编辑/SRC、SampleClip stretch/repitch、C ABI、TS Sample/Clip/fit 和四种内置音源入口、缓存/provenance；多 bank/warp/FM、双 LFO/矩阵、独立 Sub/八度与电子鼓机 | 当前已识别的功能缺口已关闭；全规格 golden 和发布环境验证继续追踪                                              |
| M3 Mixer/Automation/导出 | TS mixer/insert authoring，Rust mixer/PDC/26 effects（含非线性滤波、多段动态、卷积、母带 limiter）、完整 insert 自动化/host 参数路径、tempo bake、WAV/stem/loudness 与回归测试                          | 全规格 golden/PDC/export 的自动化发布门禁仍需建立和复核                                                       |
| M4 实时与设备            | CoreAudio HAL、render-ahead/direct、transport/loop、设备适配/诊断、Session 换图及 bar/beat/marker/timecode 入口、换图回收与模拟设备测试                                                                 | 修正循环负载后的 10/60 分钟 soak、真实设备切换/拔插和 callback 指标仍需验收                                   |
| M5 npm/DX/插件           | 统一 `oxitone` authoring/native/sample 入口，Project/Session 动态插件注册，descriptor 查询，instrument/effect/Channel preset；CLI、便携工程与有声示例                                                   | npm 平台包/发布/签名公证、干净安装验收和逐节点 deadline watchdog                                              |
| M6 Preview               | runner/watch、带版本 IPC、GPUI arrangement/piano/channel rack/mixer/scopes/transport、原生换图与错误恢复、插件多窗口与声明式原生布局/固定 Mix、CLI preview、unsigned 开发 app bundle                    | 完整物理交互验收、独立 NSView companion/effective 参数遥测、正式 npm 平台包、签名分发及大工程虚拟列表继续追踪 |
| M7 稳定性/发布           | 定向回归、插件 conformance、基准 harness                                                                                                                                                                | fuzz/sanitizer、持续负载 endurance、故障注入/资源上限、SBOM/签名公证和自动发布门禁                            |

规格中的项目目录保存/读取（formatVersion、资产相对路径、原子写入）已在后续阶段提供，
详见下文；preset 已在 2026-09-07 后续阶段提供。canonical snapshot 编解码本身不能替代这些功能。

## 审查与性能记录的解释

- 全面扩展全乐器 soundpack 资产库，新增 23 套高质量多力度/多采样乐器与鼓组资产包（所有采样保持上游无损原始数据，音色与空间全部通过 Oxitone 内置 `effect(...)` 效果链塑形），总曲库由 58 扩充至 **81 个 manifest（80 个固定 commit/SHA-256 资产包 + `felt-piano`）**，新增 `synth` 分类与 `synth()` 快捷构造器：
  - 摇滚/流行/电子乐队（7 套）：`overdrive-guitar` / `distortion-guitar`（FreePats FSBS dist1/dist2，CC0）、`lately-bass`（FreePats TX81Z Lately Bass，CC0）、`soprano-saxophone` / `alto-saxophone` / `baritone-saxophone`（`sfzinstruments/MTG.SoloSax`，CC-BY-4.0，补齐完整萨克斯家族并自动修正巴萨低音半音调音偏移）、`modern-rock-kit`（`sfzinstruments/WilkinsonAudio.NakedDrums`，CC-BY-4.0，近场底鼓/军鼓 + 立体声吊麦通鼓/镲片，`oxitone.drumkit@1.0.0` 现含 9 套鼓组）。
  - 世界民族与特色乐器（6 套，全 CC0）：`handpan`（FreePats Hang D-Minor，中点扩展为全半音可奏区间 `[52..79]`）、`accordion`（FreePats Button Accordion HN，`defaults.transpose: -0.25` 精确校准至 A440 标准音高）、`dan-tranh`（VCSL 越南 16 弦筝）、`harmonica`（VCSL Hohner Super 64 半音阶口琴）、`balafon`（VCSL 西非巴拉风）、`wine-glasses`（FreePats 20 根音水晶酒杯）。
  - 复古模拟合成器与经典键盘（6 套，全 CC0）：`analog-brass` / `string-machine` / `clavinet` / `celesta`（`User1362/cc0-obxf-multisamples` 24-bit/48kHz 立体声采样）、`synth-choir`（FreePats Synth Pad Choir 12 根音三全音分布）、`sweep-pad`（FreePats 13 根音模拟 Sweep Pad）。
  - 深度贝斯与钢弦吉他（4 套，全 CC0）：`jazz-bass`（`karoryfer.fashionbass` 5 力度层）、`growl-bass`（`karoryfer.growlybass` 4 力度层并按实测基频下移 1 八度校准至标准演奏音高 `[21..67]`）、`electric-upright-bass`（`karoryfer.ergo` 3 力度层电立式贝斯）、`steel-guitar`（`karoryfer.emilyguitar` 4 力度层复古钢弦民谣吉他）。
- 新增八套原声与经典电声钢琴 soundpack 资产包（保留上游未破坏原始采样，通过内置 Oxitone 效果链塑形），曲库扩充至 58 个 manifest（57 个资产包 + `felt-piano`，共 16 款钢琴），`SoundpackLicense` 增加 `CC-BY-4.0`：
  - `pop-grand` 与 `concert-hall-grand`：取自 `sfzinstruments/BengtNilsson.HeadroomPiano`（`CC-BY-4.0`，固定 commit）的 Yamaha C3 近场拾音（Close Mic，150 FLAC）与 Decca Tree 厅堂拾音（150 FLAC），各 30 根音 × 5 力度层；`piano()` 新增 `pop`/`edm`/`house`/`bright`/`headroom` 与 `hall`/`concert-hall`/`decca` 风格别名。
  - `kawai-grand` 与 `tx81z-piano`：取自 `sgossner/VCSL`（`CC0-1.0`，固定 commit）的 Kawai Grand Player 近场拾音（98 WAV）与 Yamaha TX81Z 硬件 FM Piano 1（66 WAV，22 根音 × 3 力度层）；`piano()` 新增 `kawai`/`stage` 与 `tx81z`/`rave` 风格别名。
  - `cp80-electric-grand`、`wurlitzer-ep200` 与 `pianet-t`：取自 `sfzinstruments/GregSullivan.E-Pianos`（`CC-BY-3.0`，固定 commit）的 Yamaha CP80（81 FLAC）、Wurlitzer EP200（42 FLAC）与 Hohner Pianet T（33 attack FLAC）；`piano()` 新增 `cp80`/`electric-grand`、`wurlitzer`/`wurli`/`reed`、`pianet` 风格别名。
  - `rhodes-stage`：取自 `sfzinstruments/jlearman.jRhodes3d`（`CC-BY-4.0` 采样 / `CC0` 音乐使用，固定 commit）的 1977 Fender Rhodes Mark I Stage 73 全长立体声采样（65 FLAC，5 力度层）；`piano()` 新增 `rhodes`/`tine`/`stage-73` 风格别名。

此前 demo（2026-12-08，音色包修订后的混音复核）：

- 引擎的立体声平衡在居中时为单位增益（原等功率律每级 −3.01 dB），偏置时较响一侧为单位增益。
  `gain-staging.ts` 的 `channelStage` 为每个 channel 推子补回：居中合成器 `STAGE`（1/√2），采样器与
  鼓组再乘一级 voice 的 `STAGE`，偏置 channel 取较响一侧的等功率增益；bus 推子与 bus 电平自动化乘
  `STAGE`，master 不再设 √2 电平。limiter/maximizer 重建余量由 0.92 dB 改为 0.09 dB，master 两级
  ceiling 各降 0.83 dB（maximizer −1.5、limiter −1.3）。
- `piano.ts` 按音色包为每个录音给出的 startFrame、removeDc、declip、normalizePeakDb、淡入淡出处理，
  并在起点后 6 s 截断。音色包对部分根音改了 region 增益并归一化最弱力度层；各话筒对的 trim 减去
  这一变化（region 增益相对该力度层中位数之差加归一化增益），所有层所有根音与目标相差 ≤0.05 dB。
- 小提琴（+3.8 dB）、手鼓三件（−2 至 −2.4 dB）、rock crash（−1.9）、rim、toms、hats、kick、snare、
  吉他、大提琴、ghost 因录音变化移动的电平由推子恢复。
- 测量（[归档](../../benchmarks/results/2026-12-08-horizon-pack-revalidation.json)）：−10.11 LUFS、
  −1.29 dBTP；每个 channel 与 bus 与上一轮相差 ≤0.08 dB，channel ≤ −6.01 dBTP，bus ≤ −4.62 dBTP；
  各段相差 ≤0.03 dB。数值来自渲染 PCM，没有人工试听。

此前一轮 demo（2026-12-08，增益结构、分组压缩与无削波母带）：

- `gain-staging.ts`：每个乐器 channel 峰值 ≤ −6 dBTP，每条 bus ≤ −4.5 dBTP，master 输入（各 bus 之和）
  −6.3 dBTP；此前 supersaw +3.3 dBFS、Circuit 军鼓 +1.9 dBTP、growl bus +0.4 dBFS、总和 +3.3 dBTP，
  由 master 削波器与引擎保护限幅器掩盖。各组 channel 降 `BUS_TRIM_DB`（钢琴 1.5…和弦 9.5 dB），
  bus 首个 utility 补回，使电平相关的 multiband/饱和/削波/限幅处理工作点不变；kick/snare 削波器输出
  与其他鼓 bus 送组量各低 5 dB，组首 utility 补回；所有 bus 以 `MIX_BUS_DB`（−8 dB）送 master。
- growl bus 的 kick sidechain 同时到达该 bus 的全部检测器，原末级 limiter 检测的是 kick，从未动作；
  改为无 push 的 maximizer（无 sidechain 输入）在 −3.1 dBFS 保持 growl 峰值。
- 和弦（2:1，约 2.3 dB GR）、lead（3:1，约 3.7 dB）、弦乐/吉他（2:1，break 约 2.8 dB）新增压缩器。
  master：20 Hz 高通、280 Hz 削减、2:1 glue（drop 约 1.6–1.8 dB GR）、M/S 宽度 1.1（原 crossover imager
  使 drop 峰值抬高 2.7 dB）、maximizer（`character` 0，push 12 dB，ceiling −0.7，release 25 ms，拟合
  `MASTER_LOUDNESS_LUFS` −10）、limiter −0.5 dB 兜底；不再削波。Drop I 的 5 ms 增益匹配残差 −35 dB，
  旧链同输入 −11 dB。图延迟 1188 → 1500 帧。
- 测量（[归档](../../benchmarks/results/2026-12-08-horizon-gain-staging.json)）：−10.13 LUFS、−1.22 dBTP；
  各段与上一轮差 ≤0.35 dB（break、reprise、outro 低约 0.5 dB），Build II→Undertow 抬升 2.1 dB；
  song-profile p99 0.36–0.45 ms、0 超时；Wasm 731 MB、与原生最大 PCM 差 3.3e-6。数值来自渲染 PCM，没有人工试听。

此前一轮 demo（2026-12-07，Yamaha C3 五力度层、调音与混响）：

- multisampler region 新增可选 `tuneCents`（−100…100，语义同 SFZ `tune`），引擎以
  `rootKey − tuneCents/100` 作为该区根音；Rust/TS 校验与 JSON schema 同步，未设置时 wire 不变。
- 两组话筒均加载五个力度层；`VELOCITY_CURVE` 把各层下移（1–44/45–74/75–99/100–115/116–127），
  伴奏落在第二、三层，旋律落在最响两层。录音按根音测得 −2…+13 cent 的拉伸调律，
  `piano-tuning.ts` 取五层两对话筒十次读数的均值逐区回调到 A=440；开头 F# 与 A 由 +7/+6 cent 变为 0。
  各录音截至 6 s 并在最后 1.5 s 淡出（最长音符 3.2 s），Wasm 编译后 731 MB。每对话筒先按自身录音
  逐根音拉平，再以两对相加的渲染拟合一组共用修正（所有层所有根音与目标相差 ≤0.05 dB）。近场宽度
  0.35、厅堂对推子 0.4（约低 1 dB）；long hall 发送 1、hall 0.35；EQ 3 kHz/8 kHz 各 +7 dB，压缩 3:1。
  开头与 Lift 中与 pluck/脉冲同响的钢琴音落在小节线上（此前滞后 5–64 ms）。
- 测量（[归档](../../benchmarks/results/2026-12-07-horizon-piano-dynamics.json)）：−9.93 LUFS、
  −1.13 dBTP；小节 41–48 钢琴总线 −24.3…−25.2 dBFS，side−mid −6.9 dB（此前 −10.4），long hall
  回送比总线低 2.3 dB（此前 4.2）；旋律经总线从力度 0.3 到 0.97 升约 7 dB，2–4 kHz 升约 20 dB。
  数值来自渲染 PCM，没有人工试听。

此前一轮 demo（2026-12-07，Yamaha C3 双话筒钢琴）：

- 两架钢琴改用 `pop-grand`（近场）与 `concert-hall-grand`（Decca tree 厅堂）——同一台 Yamaha C3、同一批击键
  的两组话筒（`CC-BY-4.0`，Bengt Nilsson）。每条钢琴轨同时驱动两个 channel：近场对宽度 0.15，
  `piano-levels.ts` 逐根音修正电平；厅堂对 160 Hz 高通，推子为近场的 1/4（录音高 7 dB，净低约 5 dB）。
  两组话筒相距约 12 ms 形成梳状滤波，近场修正量在两对相加后的引擎渲染上拟合（击键后 60 ms–0.7 s，
  三轮收敛到每键 −0.17 dB 的直线 ±0.1 dB）。只加载 firm（L3）与 hard（L5）两层，hard 仅用于键 68–83、
  力度 ≥106 的旋律。总线：65 Hz 高通、EQ（200/280 Hz −4/−3.5 dB，3 kHz +5 dB，8 kHz +4 dB）、
  10 ms release limiter 先压平 C5/A5/C6 偏高的击槌、4:1 压缩、−8 dBFS limiter。
- 测量（[归档](../../benchmarks/results/2026-12-07-horizon-yamaha-piano.json)）：−9.95 LUFS、−1.12 dBTP；
  小节 41–48 钢琴总线 −23.8…−25.0 dBFS，side−mid −10.4 dB（Steinway −4.0 dB）；旋律键 69–83 经总线
  −35.1…−33.1 dBFS，随音高平滑下降；钢琴总线正拍占比 85%、第一拍 40%（Steinway 83%/32%）。
  Wasm 实例保留编码字节、仅在 prepared cache 未命中时解码，编译后 620 MB（此前 906 MB 时整曲渲染在
  1 GiB 上限下 trap），与 native 最大 PCM 差 7.2e-7，处理阶段无分配。数值来自渲染 PCM，没有人工试听。

此前一轮 demo（2026-12-07，drop 收尾、桥段、钢琴与 EDM 鼓组）：

- 新增 soundpack `modern-edm-kit`：取自公有领域的 `tidalcycles/uzu-drumkit`（Unlicense，固定 commit）的
  28 个电子鼓 one-shot，按 GM 键位映射，军鼓、clap 与闭镲各有两层力度；`drumKit()` 新增 `edm`/`modern`
  风格别名，`SoundpackLicense` 增加 `Unlicense`。曲库现为 50 个 manifest。
- demo 的 drop 不再淡出：每个乐句最后一小节保留完整 fill，下一段的第一拍落一个满力度 kick、两个 crash、
  新和弦的 supersaw、impact 与下行 sine，并整体送入 hall；此前四小节逐渐退出的律动、长 pitch dive 和
  不在网格上的钢琴弱起被删除。桥段钢琴重写在八分音符网格上，沿用开头 pulse 的 3+3+2 分组，每个小节线
  都有低音；小节 53–56 由远处的 kick（每小节第一拍）和第二、四拍的踩镲带回脉冲，吉他改为正拍八分音符，
  Build II 前四小节钢琴在回归的律动上演奏 hook。钢琴改用 Steinway B 的 medium 与 hard 两层（不再加载
  soft 层），总线以 EQ、4:1 压缩和 −9 dBFS limiter 取代 exciter。Kick、采样军鼓、clap、踩镲、tom、
  rim click、ride 和一层 crash 来自 `modern-edm-kit`，kick 与军鼓分别调到 C#2 和 F#3；Circuit 只保留
  军鼓 body 与 build 的滚奏。采样 kick 在低力度下音量下降很少，build 的滚奏段由推子自动化减半。
- 工程为 43 轨、42 instrument channels、24 mixer buses、3518 notes、80 个注册采样。
  离线 48 kHz/24-bit：182.20 s、−10.10 LUFS、−1.14 dBTP；三个 drop 段 RMS −10.9/−11.1/−10.9 dBFS、
  crest 9.7–9.9 dB；pre-drop gap 到落点 20.6/23.5 dB；Drop I 之后的四小节乐句比 drop 末句低 6.3 dB。
  以 master 上每个八分音符 ±30 ms 内的起音能量衡量脉冲位置：小节 45–52 落在八分网格上的比例由 27% 升到
  73%，其中落在四个正拍上的比例由 44% 升到 67%；小节 53–56 的正拍比例由 31% 升到 66%。小节 41–48 的
  钢琴总线为 −24.6…−25.5 dBFS（此前 −25.1…−27.7），side−mid 由 −7.7 dB 升到 −4.0 dB；鼓组在小节 41
  为 −20.8 dBFS，之后静音（此前在小节 41–44 由 −22.1 淡出到 −33.7 dBFS）。Drop I 的 kick、军鼓和鼓组
  总线与此前相差不超过 0.7 dB。Wasm 全曲与 native 的最大 PCM 差为 8.3e-7，编译后占用 767.4 MB
  （此前 725.4 MB，上限 1 GiB），处理阶段无分配。`song-profile` 在 bar 24/80：p95 0.300/0.326 ms、
  p99 0.340/0.377 ms、max 0.499/0.488 ms（deadline 2.667 ms，无超时；离线整图处理，未测设备 callback
  与 xrun）。备选钢琴（Salamander）与鼓采样按录音测量后取舍；数值来自渲染 PCM，本轮没有人工试听。
  [测量归档](../../benchmarks/results/2026-12-07-horizon-break-piano-kit.json)。

此前引擎与 demo（2026-12-06，音质：干净度、高频与空间）：

- 引擎（对所有工程生效）：Reverb 由每声道 4 comb + 2 allpass 改为 8 线 FDN（输入扩散、Hadamard 反馈、
  线长漂移、逐线 RT60 与阻尼），参数与默认值不变、冲激响应能量与旧实现相差 0.4 dB 以内；Limiter/Maximizer 的增益
  经 lookahead 内的两级滑动平均到位，不再阶跃；oversampler 改为 Kaiser half-band（20 kHz 内平坦，
  折叠带抑制 ≥ 64 dB，延迟不变）；wavetable mip 由每八度一级改为三级；Wavetable/Noise 的
  `resonance: 0` 为 Butterworth（Q 0.707，此前 0.5）。
- 测量（合成测试信号，离线渲染）：混响冲激响应 100 ms 处回声密度 0.77（此前 0.23，噪声为 1.0），
  尾音最强共振高出邻域 14 dB（此前 22–43 dB，同衰减噪声 10.8 dB），首个声音在 predelay 后 11 ms
  （此前 37 ms）；62+97 Hz 强低频下 −37 dBFS 的 3 kHz 探测音周围的杂散：limiter −31.9 dB（此前
  −23.9 dB），maximizer `character: 0` −24.4 dB（此前 −18.3 dB）；默认 saw 在 110–880 Hz 各音高
  的谐波延伸到 18–20 kHz（此前 12–14 kHz 以上缺失），10 kHz 处滤波器衰减 0.1 dB（此前 0.9 dB）。
- demo：鼓组 clipper 多削 3 dB 并降低输出，和弦、lead、bassline、growl 总线各以 limiter 收尾；master
  去掉 60 Hz 与 11 kHz 搁架，maximizer `character` 由 0.35 改为 0、release 120 ms、ceiling −0.4 dB；
  和弦与 lead 的滤波器、高搁架和到 hall 的发送提高，lead 的 unison 展开；混响返回 `width` 回到 1；
  钢琴总线加 exciter。master 峰值控制对 Drop I 造成的失真由 −21.7 dB 降到 −27.0 dB（8/16 kHz 倍频程
  由 −15.7/−15.6 dB 降到 −19.8/−19.5 dB，均相对同一线性混音）。
- 工程为 43 轨、43 instrument channels、24 mixer buses、3360 notes、101 个注册采样。
  离线 48 kHz/24-bit：182.20 s、−10.12 LUFS、−1.12 dBTP；三个 drop 段 RMS −10.8/−10.9/−10.8 dBFS、
  crest 9.6–9.7 dB（此前 −9.6 dBFS、7.9 dB：响度降低 0.75 LU 以换取干净度）；Drop I 的 16 kHz 倍频程
  +3.4 dB、500 Hz–4 kHz 的 side−mid 由 −7.4…−9.9 dB 升到 −6.3…−7.5 dB，hall 返回 +8.9 dB。Wasm 全曲与 native 的最大 PCM 差为
  8.3e-7，编译后占用 725.4 MB（上限 1 GiB），处理阶段无分配。每 128 帧：reverb 2.8 → 5.0 µs，
  limiter 7.8 → 8.5 µs，maximizer 9.4 → 10.2 µs。数值来自渲染 PCM，本轮没有人工试听。
  [测量归档](../../benchmarks/results/2026-12-06-sound-quality.json)。

此前 demo（2026-12-06，采样、鼓细节与钢琴混响）：

- 踩镲、ghost 军鼓和 side stick 改用 rock kit 的多力度录音；新增 `world-percussion-kit` 的铃鼓、
  bongo/conga 和两种 maracas 击法，以及独立的 Percussion 总线。Tops 总线新增一条不低于 2.5 kHz 的
  低通自动化，`drum-motion.ts` 的表由四列变为五列。Kick 的 beater 与 click 层提高，并少量送入鼓房间。
  钢琴由 Salamander 改为 `steinway-grand`（CC0），只注册乐谱用到的键位与力度层；demo 不再自带
  钢琴下载器，Salamander 的 hash 清单移到 `scripts/soundpacks/salamander-assets.json` 供 soundpack 同步脚本使用。
  钢琴到长混响的发送由 0.3 提到 0.6，总线上的左话筒混合改为分频立体声宽度。
- 工程为 43 轨、43 instrument channels、24 mixer buses、3360 notes、101 个注册采样。
  离线 48 kHz/24-bit：182.20 s、−9.37 LUFS、−1.56 dBTP；三个 drop 段 RMS −9.6/−9.8/−9.6 dBFS、
  crest 7.9 dB；pre-drop gap 到落点 24.8/26.8 dB。Drop I 的 tops 总线降低 5 dB（8 kHz 倍频程 −6 dB、
  16 kHz −8 dB），小节 6–8 的踩镲降低 6–7 dB；ghost 所在小节的 fill 总线由低于 −52 dBFS 升到
  −33…−38 dBFS；长混响返回比钢琴总线低 5–7 dB（此前 11–13 dB）；小节 45–48 钢琴总线逐小节相差
  2.2 dB（此前 6.1 dB）。Wasm 全曲与 native 的最大 PCM 差为 8.3e-7，编译后占用 717.5 MB
  （此前 920.5 MB，上限 1 GiB），处理阶段无分配。备选钢琴按录音逐键测量后取舍；数值来自渲染 PCM，
  本轮没有人工试听。[测量归档](../../benchmarks/results/2026-12-06-horizon-samples.json)。

此前 demo（2026-12-06，鼓组进出、钢琴与高频）：

- 鼓组进入和退出时经过同一张表里的四个自动化量：kick/snare/fill 总线末端的低通、tops 推子、
  鼓组推子和鼓组到 hall 的发送。Drop 内低通保持 20 kHz、发送为 0。Drop I 之后加入一个 crash
  和四小节逐渐退出的半拍律动。新增 3.8 秒、不受 ducking 影响的长混响总线，承载钢琴、弦乐、
  吉他和 pluck，每个 drop 最后一小节的和弦与 lead 也送入其中。两个混响返回在 drop 前的空拍关闭。
  桥段钢琴把延音踏板写进音长，旋律保持在同一个录音力度层。Ducking 深度随触发它的力度缩放。
- 工程为 39 轨、39 instrument channels、23 mixer buses、3166 notes、127 个注册采样。
  离线 48 kHz/24-bit：182.20 s、−9.28 LUFS、−1.49 dBTP；三个 drop 段 RMS −9.7/−9.9/−9.7 dBFS、
  crest 8.0 dB；pre-drop gap 到落点 24.7/26.7 dB。Drop I 之后的四小节乐句比 drop 末句低 7.2 dB
  （此前 9.6 dB）；小节 5–8 的鼓组为 −30/−29/−25/−22 dBFS（此前 −27/−26/−21/−19）；
  Drop I 中声道 16 kHz 倍频程降低 3.0 dB、8 kHz 降低 1.0 dB。Wasm 全曲与 native 的最大 PCM 差为
  7.2e-7，编译后占用 920.5 MB（上限 1 GiB），处理阶段无分配。数值来自渲染 PCM 与频谱图，
  本轮没有人工试听。[测量归档](../../benchmarks/results/2026-12-06-horizon-transitions.json)。

此前 demo（2026-12-06，150 BPM 重写）：

- _After the Horizon_ 改为 F# minor、150 BPM、112 bars、九个段落：39 轨、39 instrument
  channels、22 mixer buses、3150 notes、127 个注册采样。Drop I 陈述并上行应答 hook；
  Drop II 先由 lead/voice 与三个 growl bass 逐小节对答八小节，再进入带八度 lead、
  十六分琶音和 ride 的十六小节终段副歌。鼓组经 group bus 汇总，mid bass 由 kick
  sidechain 压缩，master 以 hard clipper、20 Hz 高通和 maximizer 收尾。
- 离线 48 kHz/24-bit：182.20 s、−8.99 LUFS、−1.37 dBTP；三个 drop 段 RMS −9.8/−9.9/−9.8
  dBFS、crest 8.2–8.3 dB；pre-drop gap 到落点 23.6/24.7 dB。Wasm 全曲与 native 的最大
  PCM 差为 7.2e-7，编译后占用 920 MB（上限 1 GiB）。数值来自渲染 PCM 与频谱图，
  本轮没有人工试听。
- 同轮修复 wavetable unison 超过 8 voices 时的 `u8` Nyquist mask 溢出，并在
  `docs/effects.md` 记录 `multibandDynamics` 应使用 `depth` 而非 insert `mix`。
  [测量归档](../../benchmarks/results/2026-12-06-horizon-energetic.json)。

此前 demo（2026-09-08，build/drop 鼓组与段落平衡）：

- 保留 F# minor、140 BPM、104 bars 和两个 Drop 的全部主旋律音符，扩展为 36 轨、
  36 instrument channels、16 mixer buses、5239 notes。底鼓主体/攻击、军鼓 crack/
  185 Hz body/noise tail/错位 clap 分层，tops 和 build 独立总线；ride/shaker、tom
  fills、crash/reverse、递进滚奏与 tonal riser 发展过渡，新增 pulse/edge 和弦音色。
- 滚奏由四分音符加速至三十二分音符，调音升高、尾音缩短、低频收紧，Drop 前一拍
  留出短暂空隙。钢琴装饰音独立到 0.5 level（原共享 1.15），降低力度并收暗音色。
  Limiter 在 Drop 使用 8 dB 输入；intro/build 16、break 12、reprise 10、outro 14 dB，
  在空隙中切换，避免既压平鼓组、又让安静段落过弱。研究来源与访问限制见
  [制作说明](../../examples/after-the-horizon/PRODUCTION.md)。
- Native 全曲 181.286 s、−13.07 LUFS、−2.21 dBTP；Build→Drop section RMS 增幅
  4.49/4.96 dB，Drop crest 10.43/10.32 dB、low side/mid <−22.1 dB。全曲军鼓
  150 Hz–6 kHz 窗口的中位增幅从 −1.11/−1.04 改善到 +0.66/+0.95 dB；其余声部
  与 ducking 也参与该值。独立 kick bus RMS 从 −29.12 到 −24.38 dBFS，当前独立
  snare/tops 为 −24.57/−34.80 dBFS；旧 snare/tops 混在一起，不作相同分组比较。
- 新增段落差值 2–8 dB、gap/arrival >12 dB、军鼓中位窗口增幅 >0、独立鼓总线
  能量门禁；保留原 PCM/true peak/mono bass/原旋律回归。片段直接裁切最终 PCM，
  没有额外归一化；单文件 bundle 已更新，原生 headless preview 接受 36 轨/52 samples，
  初始停止、零 rejected/plugin faults。当前证据见
  [鼓组与过渡归档](../../benchmarks/results/2026-09-08-horizon-drum-energy.json)。
- lint/typecheck、rustfmt、486 项 Rust 测试（0 failed/1 ignored）、9 项 demo 测试通过。
  Native 两段各 4000 blocks 的 p95/p99 为 2.00/2.07、2.07/2.14 ms；超过 2.67 ms
  单块预算的次数为 6/0。Wasm Drop I p95/p99 为 3.34/3.45 ms，已超单块预算；
  全曲离线导出 Native/Wasm 为 1.343×/0.844× realtime，Wasm 密集段持续实时能力
  尚不达标，不能用正确导出替代性能验收。没有打开系统音频设备，callback/xrun 未测。
- Wasm 52 份资产全曲 PCM 对拍最大差 4.77e−7；4000 blocks 内 598,736,896-byte
  linear memory 与分配/释放计数不变。没有放宽引擎 DSP、安全或内存边界。

历史 demo 与 CLI（2026-09-08，钢琴和低频分层）：

- `oxitone` 已安装到当前开发机 `~/.local/bin`；`pnpm install:cli` 可重建链接。
  `oxitone build entry.ts -o project.mjs [--watch]` 将本地 TS/JS/JSON 与静态 import
  合为单个 ESM 文件，保留源码资源路径；SDK/native/采样仍为外部依赖。Preview 真正
  执行 bundle，错误代码保留 last-good。全局命令及 24 轨/52 samples 的单文件原生预览已验证。
- 新增 `softPiano`/`grandPiano` helpers，复用 Rust multisampler；Salamander 录音固定
  commit、逐文件 SHA-256，显式 prepare 下载。普通测试用本地小 fixture，不依赖网络。
- 编曲为 24 轨、23 instrument channels、3648 notes、104 bars/140 BPM；原 Drop 主旋律
  不变。持续 sub、泛音 bassline 独立总线，120 ms kick duck；FM、vowel、sync stabs、
  Reese 交替，supersaw 下移并延长，intro/break 有分力度钢琴，snare 叠 clap。
- Native 全曲 181.286 s、−12.07 LUFS、−1.41 dBTP；Drop crest 10.32…10.39 dB，
  low side/mid <−21.7 dB；单独 bus stems 验证低频贡献，避开底鼓能量的混淆。
- Native Drop I/final chorus 的离线 process p99 为 1.55/1.59 ms（128 frames/48 kHz，
  两个区间均零 deadline exceedances）；Wasm Drop I p99 为 2.48 ms。全曲最大 PCM 差
  4.77e−7；4000 blocks 内 582,942,720-byte Wasm memory、分配/释放计数不变。
  Native/Wasm 全曲导出为 1.706×/1.110× realtime；完整设备长测仍未验收。
- 验证和当前 native/Wasm 性能见
  [钢琴/低频归档](../../benchmarks/results/2026-09-08-horizon-piano-bass.json)。
  测试没有使用系统音频设备，设备 callback/xrun 与商业作品听感不能据此宣称达标。

历史 demo 编曲与混音（2026-09-08，20 轨效果器版本）：

- 原八小节主旋律在两个 Drop 的音高、节奏、时值与力度保持一致。工程为 20 轨、19
  instrument channels、3234 notes、104 bars/140 BPM；新增 chord pluck、Reese bridge
  bass 与 final halo，分层进入、句尾留空、FM/formant 交替、不同起落包络和 delay throws。
- 精选新增效果器用于音色/总线/空间与母带；没有增加采样依赖，MIDI 分配仅在导出副本。
- 最终离线 native 全曲 181.286 s、−13.33 LUFS、−2.42 dBTP；Drop crest 10.43…10.73 dB，
  low side/mid <−24.9 dB，Build→Drop RMS 增幅 >3.6 dB。Wasm 全曲最大 PCM 差 4.77e−7，
  4000 blocks 的 allocations/deallocations/26,345,472-byte memory 均不增长。
- Native 完整导出 2.008×、Wasm 1.094× realtime。实际图离线 process p99 为
  1.57/2.83 ms（Drop I/final chorus），Wasm Drop I 此次为 18.68 ms；存在 deadline
  exceedances，实时性能验收仍未通过。没有打开系统音频设备，callback/xrun 未测。
- 可复现命令、完整参数快照 hash、环境和测量见
  [新版归档](../../benchmarks/results/2026-09-08-horizon-arrangement.json)。

历史电子合成、旧版全曲和 smoke 修正（2026-09-07…08，以下音乐指标已被新版取代）：

- Wavetable 保留原 46 个参数索引，扩展为 111 个：A/B 独立 octave/level、六种 Sub
  波形及独立 octave、三组八帧 bank、warp/FM/ring、双 LFO、曲线 ADSR、四个 macro 和
  八条固定矩阵路由。TS/Rust/GPUI 合约、共享波形可视化与三页布局同步；详见
  [电子合成规格](13-electronic-production.md)。
- 新增 4× 过采样失真与三段上下行动态，delay 增加 ping-pong/高通/ducking，并修正
  stereo time smoother 每声道推进导致的时间偏差；鼓机扩展调音、瞬态与分音色衰减。
- Lofi、钢琴 demo 和下载准备流程已移除；Multisampler SDK 能力保留。Melodic Dubstep
  为全合成 17 轨、104 bars/140 BPM，包含两次不同的 drop、独立 sub/mid/vowel bass、
  supersaw 和弦、主题/回答、过渡和明确的轨道/总线/母带效果链。
- 工程编译、音频与预览不受 MIDI 16-channel 限制；demo 编曲不分配 MIDI 通道，只有
  导出副本共享通道。集成测试覆盖 17 轨编译成功、原快照 MIDI 导出报错、副本导出成功。
- Panel watch smoke 有意注入 syntax/runtime/plugin/layout 错误，检验 last-good 与多窗口
  恢复；默认显示分阶段结果，原始日志写入 target，`--verbose` 可展开。真实失败仍退出
  非零并显示日志。原生 C fixture 与动态鼓机冷构建放入异步 setup，避免同步编译阻塞
  Vitest RPC 或 Cargo 锁等待占用功能测试预算；C fixture 同一变体只构建一次。
  TS workspace 按包顺序测试，core/CLI/Wasm 串行文件并使用 30 秒默认预算，避免大量
  native 波表 prepare/离线导出争用资源；CLI 子进程异步执行，IPC 超时立即关闭失效连接，
  清理异常不覆盖原始失败且保证关闭 viewer。不将测试超时预算用于实时性能达标判定。
- `cargo fmt --all --check` 与 Rust workspace 467 tests 通过（另 1 个显式 benchmark
  ignored）。最终 native 全曲 181.286 s、−14.24 LUFS、−2.51 dBTP，3246 notes、17
  note tracks，所有段落有声，动态鼓机 faults=0，MIDI 副本成功导出且工程无 MIDI 分配。
- 完整 Wasm 导出逐样本最大差 4.77e−7；4000 个 Drop 处理块保持 18,808,832 bytes，
  allocations/frees/growth 均为 0。Wasmtime 48.0.0 的 1000 块/内存 WAV 检查同样通过。
  Chromium 153 的默认工程/全曲 Drop/代码 watch 短测均使用 sink=none，errors/underruns=0。
  这些短测不代替持续负载验收；本次负载下 Wasm process p99=13.65 ms，超过 2.67 ms
  deadline，native/Wasm 完整导出分别为 0.471×/0.123× realtime，性能验收尚未通过。
  完整环境、置信区间、音乐指标与限制见 [归档](../../benchmarks/results/2026-09-08-electronic-production.json)。
- 本机有其他项目并发负载，当前 microbench 的稳定性能回归结论需受控环境复核；未测设备
  callback/xrun。静音的全曲指标与 PCM 一致性验证不等于商业作品听感验收。

以下保留历史阶段结果，旧的双 demo/钢琴与参数数量不代表当前工程。

历史：合成器、可视化与旋律发展（2026-09-07）：

- 原生 Wavetable 新增同相位 wave morph、Organ/Glass、unison phase/spread、Sub/Noise
  与逐声部四形状 LFO 的五条路由；46 个 descriptor 参数，旧默认参数输出保持兼容。
- SDK options、native validation、automation 参数路径与共享 UI schema 同步更新。
  新增 oscillator/filterResponse/lfoCurve/modulation 四类 GPUI source 可视化；两页展示
  A/B/filter/output 与 LFO/routes/两组 ADSR，亮暗主题与显示专用 2D/3D 切换。
- 两首 demo 重写为八小节 hook、重复与回答、主题碎片/回归、tonic outro；第二次
  dubstep Drop 增加 Prism 副旋律与更开的和弦。七组新音色预设全部走 Rust DSP。
- `pnpm build/lint/typecheck/test/schemas`、`cargo fmt --all --check`、`cargo test --workspace`
  通过（222 TS / 456 Rust tests）；后续布局收紧、DSP 测试拆分也通过各自定向检查。
  覆盖各调制路径实际改变 PCM、默认兼容、noise/reset 确定性、64/128/256 block parity、
  非对齐起音、mono/legato glide、65-note 抢占/参数事件/seek 的 allocations=frees=0。
- `node scripts/smoke/smoke-preview-panels.mjs --synth` 通过：合成器可视化与实际 dylib 效果器
  多窗口在 syntax/runtime/native 拒绝时保留 last-good；坏参数绑定保留合法布局，
  修复后同时更新参数、Mix 与布局。实际 demo 亮暗主题/调制页截图保存在 target。
- 最终全曲 183.00 / 181.286 s、−17.48 / −16.15 LUFS、−4.22 / −3.60 dBTP；
  各段有声、无削波、native drum faults=0。基准与音频 hash 见
  [记录](../../benchmarks/results/2026-09-07-synth-motion.json)。音频和截图不进 Git。
- 此轮是六种内置波形与单 LFO 的增量能力，未实现 Serum 全功能、任意波表导入、FM、
  tempo-map-following LFO、effective plugin telemetry 或原生 UI companion；M4/M7
  设备长测与发布验收状态不变。旋律结构测试不代替人的听感判断。

历史：新增两首完整 demo 与钢琴（2026-09-07）：

- `examples/drum-machine/src/full/`：Lofi 80 BPM / 60 bars / 183 s，Melodic Dubstep
  140 BPM / 104 bars / 181.286 s（均含 3 s tail）。原创主题、段落/收尾、独立轨道、return、
  sidechain 与自动化均以 SDK authoring 表达；WAV/MIDI/snapshot/report 写入 ignored target。
- `multisampler()` 与 native `oxitone.multisampler`：1…256 区域、32 声部、键位/力度查表、
  transpose/ADSR/loop。非法范围、重叠、缺失资源、音高/力度、保存恢复音频一致性与零分配 seek/抢占有测试。
- 显式 `pnpm example:songs:prepare` 下载固定 commit、逐文件 SHA-256 校验的 CC0 VSCO upright，
  13 key zones × 3 dynamics（MIDI 39…91），普通 build/test 不下载。钢琴和动态鼓机有 GPUI 面板，
  两个工程入口支持既有 watch 与最后有效状态恢复。
- `pnpm build/lint/typecheck/test/schemas`、`cargo fmt --all --check`、`cargo test --workspace`
  通过（217 TS / 447 Rust tests）；两首实际 WAV 的 LUFS 为 -18.23 / -16.14、true peak 为
  -4.22 / -3.68 dBTP，native drum faults 均为 0。GPUI 工程截图及钢琴/效果器独立窗口重开检查通过。
- 39 区域/32 声部/128 frames 微基准：reset+首块 1.509 ms、持续处理 1.137 ms；
  [归档](../../benchmarks/results/2026-09-07-full-songs-multisampler.json)。这是内存 microbench，
  未测物理设备 callback/CPU 占用/xrun，不代替 M4 实时验收。

- `.agents/reviews/2026-09-05/` 是历史审查，保留当时失败证据，不代表当前 HEAD
  仍有全部 19 项缺陷。`crates/render/tests/regressions.rs` 已纳入原有 17 个定向
  复现；回收/队列和插件用例在其余正式测试中。当前通过情况由新一轮检查记录确认。
- CHANGELOG 已说明旧 M4 soak 在有限内容结束后主要渲染静音，不能作为持续 DSP
  负载验收。当前 harness 循环内容，但尚无新的长期验收记录。
- 本表不把源码存在视为性能达标，也不把本机检查视为干净 npm 安装验收。

## 推进顺序

1. **本轮已完成（2026-09-06）**：TS mixer/Channel insert authoring，覆盖快照隔离、
   revision、非法路由和实际 native WAV 输出；复用现有协议 1.0，不改变 DSP callback。
2. **已完成入口（2026-09-06）**：Sample/SampleClip 与 fit helpers 已补齐 TypeScript
   authoring 和 snapshot 连接；Track `enabled`/`midiChannel` 与只读文件导入 facade 已完成。
   Track `tempo` 的 authoring、独立时钟换算及音频/MIDI 验证已于后续阶段补齐。
3. insert 参数自动化、Session 换图/播放位置、项目持久化与可编辑恢复已完成；继续预设。
4. macOS CI 和用户示例已建立；继续首跑记录、npm 平台包与持续有声负载/设备验收。
5. 实现 Preview，完成 fuzz/endurance/发布门禁。各项出口分别记录证据。

## 本轮落地与验证（2026-09-06）

- 已新增可编辑的 `project.master`、`addMixerChannel`、Channel 路由/效果链、
  pre/post-fader send、sidechain send、bus/send automation 和 swing/mute/solo。
  Master 与跨项目引用规则在 authoring 边界校验，完整反馈环由 Rust compiler 拒绝。
- 新增 5 个 authoring 测试和 5 个真实 native WAV/compile 集成测试；后者验证极性效果、
  dry/wet 与 bypass、发送增益、pre/post-fader、detector 不混入音频、send 自动化、
  stems、cycle path 和无效插件参数。具体 API 见 `04-api-contracts.md`。
- `pnpm build`（含 release native addon）、`pnpm lint`、`pnpm typecheck`、
  `pnpm test`（142 tests）、`cargo fmt --all --check`、`cargo test --workspace`
  （372 tests）通过。性能敏感 DSP/实时路径未修改；混音微基准不替代长期设备验收。
- Apple M4 / macOS 27.0 / Rust 1.98.0，48 kHz / 128 frames：8 bus、sidechain、
  每 bus 4 EQ 的 Criterion slope estimate 分别为 10.01 / 14.69 / 159.24 μs；
  warmup 1 s、measurement 3 s、30 samples，各场景未检测到显著回退。
  详见 [基准归档](../../benchmarks/results/2026-09-06-mixer-authoring.json)。callback
  p95/p99、设备与 xrun 未在微基准中测量，记录为 null，不视为 0。
- 本节保留起始基线的缺口以便对照；M3 的 TS mixer/Channel insert 空入口在本轮
  关闭，其余列出的缺口继续追踪。下一步优先 Sample/SampleClip authoring 与导入 facade。

## Sample/Track 后续推进（2026-09-06）

- 已提供 Track `enabled`/`midiChannel`，用真实 native MIDI 导出验证禁用 Track 和显式
  channel 分配；跨项目同 ID 的 Channel 不再能被误绑定。
- 修复 Sample bigint 帧数、显式 ID、trim 范围及音乐长度校验，失败构造不注册实体；
  draft 可重试。`fitBars` 使用起始拍号且保留完整长度，`fitToContent` 使用 trim 后帧数。
- 此阶段最初遗留的 `fitToContent` tempo ramp/lane 换算和 repitch 显式 duration
  缩放，已在 `ab36241` 关闭，并添加有效时钟、onset 和 WSOLA reset 验证。

- 新增 `@oxitone/samples#importSample` 和无 engine 的版本化 `inspectSample` 命令。
  Rust 返回源 hash、格式、解码维度与 provenance，JS 不持有 PCM。完成 WAV/AIFF 识别、
  6 声道降混、AAC/M4A 真文件、24→48 kHz SRC/trim、相对目录迁移、文件变更/缺失、
  损坏容器及 native 协议错误测试；两次有声 WAV 渲染逐字节一致。
- 目前只提供元数据 descriptor 导入，未实现缓存 WAV 写入或 provenance 持久化；
  继续追踪项目保存/加载、内置音源便捷入口和原表中的其余缺口。
- `pnpm schemas`、`pnpm build`（release native addon）、`pnpm lint`、`pnpm typecheck`、
  TS 测试（168 tests）、`cargo fmt --all --check`、`cargo test --workspace`（382 tests）
  通过。新增 timing query、tempo-lane loop 和 sample playback reset 测试也已通过。
- Apple M4 / macOS 27.0 / Rust 1.98.0，48 kHz stereo，30 samples：1 秒 PCM16
  inspector slope estimate 为 0.835 ms，10 秒 float32 为 10.477 ms。测量包含文件读取、
  hash、完整解码和释放，使用 warm filesystem cache；首次建立该场景基线，无回退结论。
  [基准归档](../../benchmarks/results/2026-09-06-sample-import.json) 记录置信区间、实际
  测量时长和环境；未测设备/callback/xrun 的值为 null，不替代长期实时验收。
- Apple M4 / macOS 27.0 / Rust 1.98.0，48 kHz stereo / 128 frames：repitch reset +
  首块输出 97.05 µs，WSOLA reset + 首块输出 311.65 µs；reset/replay 分配计数为 0。
  [播放基准归档](../../benchmarks/results/2026-09-06-tempo-sample-playback.json) 记录了
  测量参数和未覆盖的 callback/xrun 限制。

## Track 独立 tempo（2026-09-06）

- Track setter、Rust 局部时钟、Pattern scheduler/MIDI 映射、SampleClip 三种播放模式、
  fitToContent、loop 截止点与 timeline end 已接通。step/linear/exponential/tempo lane
  下的 MIDI conductor 实际重放时间与音频事件以明确容差对拍；全局斜坡改变时局部
  SampleClip 音频逐样本一致。callback reset/seek 的分配和释放均为 0。
- native release build、lint、typecheck、TS 170 tests、Rust 384 tests、fmt 通过。
- [基准记录](../../benchmarks/results/2026-09-06-track-tempo.json)：30 samples，Track
  repitch reset/首块 173.27 µs、stretch 447.15 µs。首次测量受并发负载显著影响，
  同二进制复测仍高于早期基线；回归验收暂不下结论，需受控环境复测。未测 callback/xrun。
- M1 原表中 Track 三个 authoring 属性缺口均已关闭，M2 的缓存导入、内置音源便捷入口，
  M3 insert automation 与 M4 Session 等其余能力仍按推进顺序执行。

## Session 更新与位置（2026-09-06）

- `Session.update` 保留 engine ID；编译拒绝保留旧版本和导出。Project.play 自动更新
  authoring revision，Session 直接操作使用编译版本。释放幂等且 Project 不再复用已释放 Session。
- bar+beat、marker ID、seconds、frame(s) 起播/seek 均已暴露，位置按编译快照解析；
  Rust 按实际 engine sample rate 转换秒数，检查越界/互斥，失败保留游标。首次 play 前
  重编译现在也保留 transport 状态。真实设备切换和持续负载验收仍是独立缺口。
- release native build、TS 175 tests、Rust 385 tests、lint、typecheck、fmt 通过。
  4 个 Session 测试与 native smoke 覆盖快照隔离、失败更新、位置和生命周期；复用
  Rust worker/direct 的换图、游标、队列和回收测试。SDK play 转发用 spy，不视为设备 soak。
- [控制线程基准](../../benchmarks/results/2026-09-06-session-update.json)：16 tracks /
  32 lanes 编译计划 2.843 ms（95% CI 2.789..2.898），未测 native 往返、换图延迟或 callback。

## 项目目录与资源迁移（2026-09-06）

- `Project.save`、`saveProject`、`loadProject` 提供 formatVersion/projectId、canonical
  manifest、内容寻址资产、hash 校验与 temp/fsync/原子发布。目录移动且源素材删除后，
  native compile 和 WAV 输出保持可用；二次保存的 manifest 与音频逐字节一致。
- compile、Project.compile、Session.update/renderWav 支持或保留 assetBaseDir。加载
  拒绝路径逃逸及损坏资源；保存失败保留已发布 manifest。TS 不解码 PCM，不改变 callback。
- release native build、schemas、lint、typecheck、fmt、Rust 385 tests 与 TS 178 tests
  通过。首轮 TS 有 6 项默认 5 秒超时；单 worker / 30 秒重跑全部 core/native 通过。
  其后系统临时卷 ENOSPC 阻止 MIDI suite 启动，迁到 BRData 临时目录后其余 suites 通过。
- [文件 I/O 基准](../../benchmarks/results/2026-09-06-project-files.json)：1 秒 stereo
  float32 资源、5 次预热、30 次测量，保存 median/p95 为 54.00/175.74 ms，加载为
  5.59/45.39 ms。BRData 卷、并发主机负载；首次基线，不代表回退或 realtime 验收。
- `Project.fromSnapshot` 与 `Project.load` 已恢复可编辑 builders，并保留稳定 ID、音符
  ID/顺序、有理数拍点、clip 默认字段和 tempo/automation wire state。预设、标准化 WAV
  缓存及 provenance 持久化继续推进。原表的 Preview、分发、长时设备与发布门禁仍未完成。

## 可编辑工程恢复（2026-09-06）

- `Project.load` 直接返回可编辑 Project，保留资源目录；compile、Session.update、导出与
  再保存默认复用该目录。省略的 Master、未放置 Pattern、note ID/顺序、精确 rational
  beat、插件 state、send/insert 顺序、automation loop/hold 与显式默认值均可往返。
- 使用 `revisionBigInt` 保存完整 u64 revision；旧 number getter 超出安全整数范围时
  明确报错。u64 耗尽时拒绝编辑且不修改状态。生成 ID 跳过恢复实体，显式重复 ID 拒绝。
- 新增 6 个恢复测试和 1 个 snapshot 测试，扩展目录迁移集成：有声 WAV、seeded MIDI
  恢复前后字节一致；移动目录后加载、编译、修改 gain、更新 Session 和保存到新目录通过。
  缺失资源/归属、重复 ID、无效 trim/duration 和版本边界均有拒绝测试。
- `pnpm build`（release native）、`pnpm lint`、`pnpm typecheck`、`pnpm test`
  （185 tests）、`cargo fmt --all --check`、`cargo test --workspace`（385 tests）通过。
  本阶段 TS 使用默认 timeout；临时目录仍在 BRData 卷。
- [恢复基准](../../benchmarks/results/2026-09-06-project-restore.json)：Apple M4 / Node
  26.5.0，32 Tracks/2048 notes/32 lanes，20 次预热、100 次测量；恢复加 snapshot
  median/p95/p99 为 11.44/12.61/12.80 ms。首个控制线程基线，不包含 native compile、
  callback 或 xrun；Rust 执行路径未变，不替代 M4/M7 的实时验收。

## Insert 参数自动化（2026-09-06）

- Channel/MixerChannel/Master 的 `insert.<index>.mix/bypass` 与
  `insert.<index>.parameter.<pluginParameterId>` 已统一支持 automation 和
  `setParameter`，控制线程校验 descriptor、索引、automation 标志和物理值范围。
  同时修复 send ratio host target 误拒绝与 Master outgoing ratio 的错误接受。
- 初始值先于 host event 和 automation；beat 参数可随有效 tempoMap/tempo lane
  换算，并支持 seconds/beat 模式切换。新目标只携带整数索引，参数暂存空间按
  descriptor 预分配并合并同帧更新，避免原 Channel 64 事件截断。
- 新增 10 项 Rust integration 场景覆盖三种宿主、首块优先级、64/128/256 block
  的 frame 120/240 边界、PDC、beat/seconds、范围和零 allocation/free。
  320 参数队列测试通过 Miri；TS native WAV 与真实 C 动态插件测试覆盖 facade parity。
- release native build、TS 187 tests、lint/typecheck、fmt 和专项 benchmark 通过。
  Rust workspace 的 `jitter_within_horizon_causes_no_underrun` 在当前机器失败；
  原提交 4bcc217 的隔离工作树也出现 6 xruns，独立 render 包测试曾通过。
  该既有模拟调度问题单独追踪，不能记作全量检查通过或实时 soak 验收。
  对该项显式 skip 后，其余 Rust workspace 检查全部通过；没有放宽断言或隐藏失败。
- [专项基准](../../benchmarks/results/2026-09-06-insert-automation.json)：Apple M4，
  1 Track / 3 buses / 4 inserts / 4 lanes，compile mean 32.03 µs、resolve 51.60 ns、
  render 128 frames mean 168.99 µs。没有设备、callback 或 xrun 测量。

## 实时缓冲深度与模拟调度修复（2026-09-06）

- 同采样率 worker 现在可以填满配置的 4-block ring；此前无条件预留 SRC 余量，
  导致实际最多填入 3 blocks。重采样分支仍保留额外帧余量，设备链重建后判断随之更新。
- 模拟 sink 调度落后时等待新 period，不连续补拉。隔离 jitter 注入在 horizon
  恢复后才继续，避免把恢复期的暂停累积成持续过载；超过 horizon 的单次暂停仍
  由 extreme-jitter 测试验证错误计数与 transport 连续性，没有放宽 xrun 断言。
- 新增 4 项确定性测试验证完整填满/补满、SRC 余量和正常/延迟时钟调度。
  原先失败的 jitter 用例现已通过；`cargo test --workspace` 全部 400 tests 通过，
  无 skip/ignore。`pnpm build`、187 项 TS tests、lint/typecheck、fmt 全部通过。
- 修复短基准 `--tracks 1` 时重复 lane target 的配置，并记录实际 automation lane 数；
  simulated 报告不再把系统默认设备标成受测设备。
- [10 秒模拟基准](../../benchmarks/results/2026-09-06-buffered-horizon.json)：
  Apple M4 / 48 kHz / 128 frames，1 Track / 4 lanes，隔离 jitter probability 0.3、
  max 2 periods、seed 11；3,761 blocks，xruns/deadlineMisses/NaN/queueDrops 均为 0。
  worker p99 直方图桶上界 1.049 ms，deadline 2.667 ms，ring 观测达到 512 frames。
  这不关闭真实 CoreAudio、10/60 分钟长测、设备拔插或资源预算的验收缺口。

## 标准化采样缓存与来源持久化（2026-09-07）

- `importSample(path, { cacheDir, assetBaseDir? })` 与版本化 native `cacheSample`
  在 Rust 控制线程生成内容寻址的 float32 WAV；原采样率、解码 PCM、有效 forward loop
  保留，源文件不变。发布使用 temp/fsync/hard-link，拒绝损坏/链接缓存，失败清理临时文件。
- 两种导入的 provenance 现在经 SampleRef、TS/Rust snapshot、可编辑恢复和项目文件
  保存；原 hash/format 与缓存 hash/format 分开，无机器路径。实际 AAC 文件转码后删除
  源文件、移动并再次保存工程，原始/缓存/恢复后的 native WAV 逐字节一致。
- 修正 WAV smpl 的 inclusive endpoint 到内部半开区间转换，避免少播放最后一帧。
  覆盖 mono/stereo/downmix、AIFF、并发发布、写入中断、hash 损坏和非法 metadata。
- `pnpm schemas`、release native build、lint/typecheck、191 TS tests、fmt 和
  `cargo test --workspace` 的 406 tests 全部通过，无 skip/ignore。
  本机全局 pnpm 11.25.0 的自动切换缓存损坏，使用任务缓存中安装的仓库指定 11.11.0
  完成检查，未修改项目 packageManager 或全局安装。
- [控制线程基准](../../benchmarks/results/2026-09-07-sample-cache.json)：Apple M4 /
  48 kHz stereo PCM16 1 秒，30 samples；缓存复用 10.49 ms、首次发布 7.25 ms。
  包含完整读/解码、WAV 写入、hash 与 fsync；复用另校验已有文件。首次基线，主机并发
  负载下测量，不代表 realtime 或设备验收；callback、设备、xrun 未测。

## 内置音源入口与 Slicer 速度跟随（2026-09-07）

- `wavetable`、`sampler`、`slicer` 提供类型化选项与严格校验；Channel instrument 可替换。
  帧标记保持 u64 精度，完整选项经真实 native compile/render 验证，Slicer 工程保存、
  删除源文件后恢复，WAV 逐字节一致。
- Slicer repitch 更新新触发和活跃 voice，支持 step/linear/exponential 和 tempo lane；
  显式音乐长度、trim、reverse/rate、缺省时钟和 Track override 规则均有验证。
  超范围 tempo 因子、非法模式和宿主保留参数赋值提前拒绝。
- 修复 Sampler/Slicer seek 未清零 ADSR 导致重放跳过 attack；重放逐样本一致，
  seek/process allocation/free 均为 0。音源参数队列按 descriptor 预分配，128 参数
  加同帧 host/automation 优先级通过，原先 64 事件截断已移除。
- release native build、schemas、lint/typecheck、196 TS tests、fmt 和 Rust workspace
  的 412 tests 全部通过，无 skip/ignore。新增 6 个 Rust integration 和 5 个 TS 测试。
- [专项基准](../../benchmarks/results/2026-09-07-slicer-tempo.json)：Apple M4 / 48 kHz /
  128 frames，单 voice 的整图 reset/首块为 49.24 µs，持续有声段为 55.35 µs。
  首轮与构建/测试重叠，已在结束后复测；新场景首次基线，无前提交回退结论，未测设备
  callback/xrun，不替代 10/60 分钟验收。

## CI、离线示例与便携 CLI（2026-09-07）

- macOS 15 arm64/Intel 的 CI 均使用 Node 24；构建原生 addon/SDK/示例，
  检查 schema 漂移，执行全部 TS/Rust tests、示例及 Slicer/insert benchmark。
  CoreAudio 冒烟使用明确选定的 BlackHole 虚拟输出；不替代真实设备验收。
- `examples/offline` 已生成 synth/automation/delay 的两小节 WAV/MIDI，再缓存并
  Slicer 重排素材，经历 150→180 BPM ramp。保存/恢复后的有声 WAV hash 一致。
  README、API 使用指南、迁移和 CI 说明已建立，明确当前 workspace 与 npm 分发的区别。
- CLI 读取工程目录/标准 manifest 或 snapshot。相对素材基于输入 JSON 的目录解析，
  移动工程、异 cwd 调用、WAV/MIDI 与 SDK parity、版本/损坏/缺失输入、失败保留输出
  均有真实子进程/native 验证；stderr 现在提供结构化 JSON 错误。
- actionlint、shellcheck、frozen install、schema drift、native build、lint/typecheck、
  198 TS tests、412 Rust tests、fmt 与离线示例全部通过，无 skip/ignore。
  远端 CI 尚未执行，不记作干净 runner 验收。
- [文件加载专项基准](../../benchmarks/results/2026-09-07-cli-project-files.json)：
  1 秒 stereo float32 资产，5 次预热/30 次测量，保存 median/p95 17.30/64.60 ms，
  加载 0.59/0.66 ms。验证 CLI 复用的项目 I/O 层，未测子进程启动或设备 callback，
  不作为实时或远端 CI 验收证据。

该阶段剩余重点（历史记录）：预设；CI 首跑及 npm 单包/平台分发；Preview runner/GPUI；
持续有声负载及设备拔插、资源预算/watchdog、fuzz/sanitizer/SBOM/签名公证等发布门禁。
这些项仍未完成，逐项实现和记录出口证据后才能关闭对应里程碑。

## 动态音源/效果器联调与自带鼓机音乐（2026-09-07）

- 增加未发布示例 crate `oxitone-example-drums`，输出真实 Rust cdylib。四个固定
  原生合成声部支持力度、同 pad 重触发、开闭镲 choke、volume/decay 参数与 reset；
  无外部采样。C 函数表复用公开 ABI 类型，process/reset/tail 分配与释放计数均为 0。
- `examples/drum-machine` 经真实 N-API → Rust → drum cdylib → C gain 动态库 → WAV
  验证：unity 与 dry PCM 一致，音源音量/效果器增益减半均为 6.0205999 dB；初始值、
  host、automation 的输出一致，automation 覆盖同帧 host，64/128/256 block hash
  一致，衰减参数影响音频，非法参数拒绝，两插件 fault 均为 0。
- `pnpm example:drums` 输出原创《Midnight Circuit / 午夜回路》：112 BPM、16 小节、
  约 36.29 秒，含鼓机、贝斯、和声、旋律、breakdown、过门和淡出；另有鼓机独奏、
  MIDI（鼓为 channel 10）、snapshot、可恢复项目及报告。恢复 WAV 逐字节一致。
  原生分析 -17.05 LUFS / -2.05 dBTP，FFmpeg 独立复核 -17.0 LUFS / -2.0 dBTP。
- release native build、lint、typecheck、fmt、199 TS tests、415 Rust tests 与
  actionlint 全部通过，无 skip/ignore。根 test 和 macOS CI 纳入动态链验证与示例。
- [专项基准与验证归档](../../benchmarks/results/2026-09-07-dynamic-drums.json)：
  Apple M4 / 48 kHz / 128 frames，真实动态 C gain adapter 约 0.301 µs，四声部
  drum C entry 约 7.33 µs；后者静态链接同一函数表，不含宿主 adapter，置信区间较宽。
  两项均为 microbenchmark；未测真实设备 callback、worker 长测或 xrun，不关闭
  上述发布门禁。鼓机为仓库自带开发示例，尚未发布为签名平台包。

## SDK 补齐与 GPUI 代码预览（2026-09-07）

- 核对 SDK public source 后补齐统一 `oxitone` 入口、Project/Session 插件注册与
  descriptor 元数据，以及 canonical instrument/effect/Channel preset。底层包改名
  `@oxitone/native` 避免依赖环；旧 `oxitone` 原生函数继续 re-export。采样预设目录
  移动、hash/路径校验、失败应用原子性、恢复前后有声 WAV 一致均有测试。
- 修复 TS/Rust 的 signed-only、adapt-device、follow-default 与 one-pole wire
  拼写差异；Rust 保留旧 camelCase 解码别名。Project 注册保留实际 hash，未来
  compile/render 和已有 Session 使用同一验证结果；动态鼓机链已验证高低层 parity。
- `oxitone preview` 使用 esbuild 本地依赖 watch、独立 tsx worker、150 ms 防抖、
  generation 取消、10 秒超时与 64 MiB 帧限制。Unix IPC 一帧 in-flight，慢编译时
  合并待发状态；重复内容跳过，native 拒绝后允许下一次 watch 重试。
- GPUI 链接原生 Rust 引擎，展示轨道/clip、钢琴窗、Channel/Mixer 路由和 peak/RMS、
  Master scope true peak、波形/频谱/XY，以及 marker/ruler/位置输入/loop transport。
  authoring 只读；有效 tempo/Track tempo 和 sample clip 编译边界用于呈现。
  Opt-in telemetry 预分配，FFT/true-peak 在 UI；满 ring 丢分析帧并计数。
- Native IPC 冒烟验证播放中换图、失败保持旧图且游标前进、旧 revision 拒绝、代码
  错误恢复、重复内容去重/失败重试、超时/过期执行和显式 runtime asset watch。
  macOS accept 继承 O_NONBLOCK 曾导致消息间隙断线，已修正并由多帧测试覆盖。
- Release GPUI 和 unsigned `.app` 已构建；鼓机工程在真实 GPUI 进程接受了 revision 1，
  IPC 返回 4 Tracks / 54 Patterns。当时机器锁屏、界面不完整，未记作视觉或真实设备播放验收。
  后续确认另有 GPUI `font-kit` 未启用导致文字后端为空，不能仅归因于锁屏（见下方修复记录）。`docs/preview.md` 提供直接运行的入口与限制。
- `pnpm build`（release native）、lint、typecheck、209 TS tests、421 Rust tests、
  rustfmt、schema 再生成无漂移、frozen install、actionlint/plist 检查通过，无 skip。
  CLI 用实际 `.app` executable 启动，保留 viewer PID 以保证退出时回收；真实 GPUI
  接受工程和进程/socket 清理通过。独立 1 秒 headless 鼓机播放游标达到 48,128，
  xruns/pluginFaults 均为 0，仅是模拟输出启动冒烟。
- [专项基准](../../benchmarks/results/2026-09-07-preview.json)：Apple M4 / 48 kHz /
  128 frames、4 Channels，30 samples；关闭采集 30.047 µs，启用并模拟约 30 Hz 消费
  31.514 µs（增加约 4.9%）。PCM 逐样本一致，process/seek allocation/free 均为 0。
  没有设备 callback p95/p99 或长期 xrun 测量，不关闭 M4/M7 的发布门禁。

当前仍需独立完成：远端 CI 首跑、macOS 最低版本和完整视觉交互、签名 npm 平台分发；
10/60 分钟有声负载、设备拔插、资源预算/watchdog、fuzz/sanitizer/SBOM/公证。
这些验收不能由本地源码与模拟输出测试替代。

## Preview 自绘标题区与系统外观（2026-09-07）

- 隐藏独立系统标题栏/标题文字，56 px 自绘区域整合工程名、只读标识和构建状态。
  保留原生交通灯，非交互区调用 AppKit 原生拖动，双击遵循 macOS 偏好；Scopes
  按钮不在拖动目标内，全屏回收交通灯留白。原生对象仅在 UI 线程短暂持有。
- 启动读取窗口 appearance，并订阅系统 Light/Dark（含 Vibrant）变化；所有面板、
  琴键、轨道颜色、meter/scope、诊断和 hover/active/focus 共用语义主题。
  外观更新只通知重绘，不修改 snapshot、编译图或音频状态。
- 两套主题通过文字 ≥ 4.5:1、分析信号 ≥ 3:1 的对比度检查，覆盖 clip 混色背景。
  `pnpm lint`、`pnpm typecheck`、`cargo fmt --all --check`、422 Rust tests 均通过，
  无失败/忽略。Release unsigned app 已重建，Info.plist 校验通过。
- 新 bundle 经 CLI 加载鼓机工程，IPC 返回 revision 1、4 Tracks / 54 Patterns；
  显式退出后 viewer 和 socket 目录正常回收。此冒烟未启动真实设备播放。
- 专项基准：Apple M4 / 48 kHz / 128 frames / 4 Channels，1 秒预热、3 秒测量、
  30 samples；baseline 30.167 µs、telemetry 31.629 µs。Criterion 分别报告无明显
  变化/噪声阈值内变化；不测 UI 布局、设备 callback p95/p99 或长期 xrun。
- 当前桌面仍锁屏，原生拖动/交通灯/全屏及运行中主题切换的视觉交互验收待未锁屏
  桌面完成；配色测试和进程冒烟不能替代这些项目。

## Preview 文字修复、Playlist 与 Mixer 设计及浏览交互（2026-09-07）

- 确认并修复文字缺失根因：关闭 GPUI 默认 features 后没有启用 `font-kit`，落入 dummy
  文字后端；现在启用原生字体与中文 fallback，并在 GUI 启动时检查字体目录非空。
  锁屏另外会抑制 display-link 刷新，两者不能混为同一问题。
- Playlist 使用固定 Track 侧栏/小节标尺、真实 note 缩略图、彩色 Pattern 标题，按
  首次出现为未命名 Pattern 编号并缓存标签，首次打开适配工程；长时间轴按可见范围生成刻度。
- 钢琴窗覆盖全部 128 MIDI keys，独立琴键/局部拍标尺/velocity lane，适配短音符及
  鼓机音符范围；双轴滚动、可拖动滚动条、时间/行高缩放、快捷键和 Loop clip 可用。
- Mixer 改为紧凑通道条、固定 Master、pan/level 只读图示和 peak/RMS 分段表；独立
  效果器/路由 inspector、双轴滚动、键盘选择并显示通道。上下/左右面板分隔线可拖动，
  Scope 增加网格、友好名称和暂停状态。浅/深色共同通过含 Pattern 标题混色的对比度检查。
- Opt-in 截图模式驱动真实 NSView 绘制后用系统窗口截图，不生成假界面、不启动播放、
  不改系统主题；深色 1440×920、浅色 1060×720 实际截图完成。GPUI 键盘分发与按
  实测布局坐标执行的滚动/拖动控制器冒烟通过，验证缩放、滚动条、Mixer 选择及自动滚动。
  物理鼠标/触控板、原生拖动/交通灯/全屏、运行中系统主题切换仍待未锁屏桌面验收。
- 全套测试暴露既有 extreme-jitter 测试竞态：xrun atomic 与事件队列独立采样，首次读到
  xrun 不能假定同批含 Underrun。修正测试为限时等待两者并保留游标继续推进断言；音频处理逻辑未变。
- [专项基准](../../benchmarks/results/2026-09-07-preview-ui.json)：Apple M4 / 48 kHz /
  128 frames / 4 Channels，baseline 29.628 µs、telemetry 31.390 µs；1 秒预热、3 秒
  测量、30 samples。未测 GPUI 布局/绘制或设备 callback p95/p99/xrun，不据此推断 UI 帧率。
- `pnpm lint`、`pnpm typecheck`、`cargo fmt --all --check` 与 427 项 Rust 工作区测试通过，
  无失败/忽略。包含 10 项 viewer 测试与扩展后的双主题对比度覆盖。
- Release `.app` 已重建并通过最终深/浅色截图与最小窗口导航冒烟，Info.plist 校验通过。
  同时修复开发 bundle 原地覆盖旧 Mach-O 后的 `SIGKILL (Code Signature Invalid)`：
  构建脚本使用临时文件 + rename 创建新 inode。连续两次构建后由 CLI 直接启动 bundle
  executable、加载鼓机与截图退出均通过；仍是未做 Developer ID 签名/公证的本地开发包。

## 音源/效果器多窗口详情与自定义 UI 规划（2026-09-07）

- Mixer 音源条双击、音源 inspector 入口和 Channel/Mixer/Master 的效果器槽位可打开
  独立详情窗口；同地址复用窗口，不同地址可并排查看。沿用自绘标题区、原生交通灯和
  系统亮暗色。支持参数筛选、标签页、复制引用 JSON、滚动条及方向/Page/Home/End。
- 控制线程从已接受图的 registry 复制权威 descriptor、动态库路径与实际 SHA-256。
  显示 source/default 参数、范围/单位/平滑/rate/mapping、自动化绑定、host mix/bypass、
  资源与 structured state、插件能力和通道上下文；数值明确为初始配置，不冒充 live 参数。
  窗口不持有 DSP/动态库指针，不创建第二个音频实例，不改变音频 ABI 或处理路径。
- 有效 watch 更新所有详情；编译失败保留上次合法数据。效果器没有独立实例 ID，窗口
  按 owner + slot index 寻址；重排跟随槽位，删除显示未挂载，再出现恢复。详情关闭释放
  自己的订阅，主窗口关闭退出整个配对 session。
- 431 项 Rust 工作区测试（含 14 项 viewer）、lint/typecheck、rustfmt 均通过，无失败/忽略。
  新测试覆盖 source/default、自动化作用域、同插件多槽位/Master、重排/删除/返回及拒绝换图。
- 真实 GPUI 深/浅色截图检查了动态音源、gain 效果器/库信息与 27 参数 Wavetable；
  键盘滚动、重复打开、关闭重开均通过。截图模式按 AppKit 生命周期分步操作，避免创建同一
  dispatch 立即销毁造成旧窗口的初始原生绘制残留；不修改 GPUI 依赖或隐藏错误日志。
- `scripts/smoke/smoke-preview-details.mjs` 在真实鼓机/gain dylib 详情均打开后修改临时 TS 入口，
  两窗口跟随 revision 2，volume 从 0.85 变为 0.42。Release unsigned `.app` 重建及 plist
  检查通过，最终 bundle 再执行 watch 冒烟；主窗口的 AppKit close 路径可在详情仍打开时退出。
- [专项基准](../../benchmarks/results/2026-09-07-plugin-details.json)：Apple M4 / 48 kHz /
  128 frames / 4 Channels，baseline 30.999 µs、telemetry 32.359 µs。相对历史记录 Criterion
  报告 +4.74%/+3.21%；基准代码/二进制未变，且不链接 viewer，不能归因于 UI 变更或据此
  宣称帧率表现。没有测多窗口并发音频负载、真实 callback p95/p99/xrun 或物理桌面交互。
- `11-plugin-ui.md` 明确当前仅交付通用详情 P0；后续 P1 声明式 GPUI 布局、P2 独立版本
  native companion UI C ABI、P3 有界实时反馈分别列出契约/所有权/主题/watch/fallback 与出口。
  自定义 UI 注册、schema、symbol、第三方 UI 进程隔离与签名分发仍是规划，未声称已实现。

## Mixer 路由呈现与整体视觉优化（2026-09-07）

- Mixer 通道条统一为 92 px，重新绘制 pan、推子和 peak/RMS 表，改善名称、读数、
  选中态、边框及留白。固定 Master，底部显示输出/send 数，关联通道标为 IN/OUT。
  右侧详情按宽度适配，Chain 卡片展示音源/效果器、mix/bypass，Routing 优先展示 sends。
- 路由来自已接受快照：直接输出、独立 Master 比例（含 0）、aux/sidechain、输入来源、
  比例/dB、pre/post tap 与自动化标识。Channel 下游发送注明所属 bus，侧链正确显示
  post-insert/pre-fader detector tap。点击连接跳转并显示目标；反向输入可回到来源。
  路由模型随快照缓存，watch 接受时更新、拒绝时保留，测试覆盖旧快照与反向输入稳定性。
- Expand/Split 切换整个编辑区的 Mixer/钢琴窗，保留浏览状态；宽屏空余区展示最多三条
  连接的 signal-flow 图，完整列表在 Routing。右侧独立滚动条及键盘导航不修改音乐。
  钢琴窗窄布局使用两行工具栏，分隔线考虑自身宽度并保留 Piano ≥420 px、Mixer ≥520 px。
- 统一更轻的控件边框、圆角、线条图标与标签页；压缩 Transport/Playlist/Scope 的占用。
  插件参数改为双列数值卡片，保留来源、范围和默认值；Specs 展开完整技术元数据及自动化绑定。
- 新增可运行 `examples/drum-machine/src/mixer-preview.ts`，复用真实鼓机/gain dylib，包含
  Drum/Music bus、混响/延迟返回、pre/post send、自动化与侧链；原歌曲导出入口独立保留。
- lint/typecheck、rustfmt、433 项 Rust 工作区测试（含 16 项 viewer）通过，无失败/忽略；
  最后布局调整后再次通过全部 viewer 测试。未修改音频回调、DSP、协议或 authoring API。
- Release unsigned `.app` 重建及 plist 校验通过；真实 GPUI 深色展开、浅色最小窗口截图
  与发送跳转/反向输入/右侧独立滚动冒烟通过。最小窗口钢琴缩放/滚动与 Mixer 导航通过；
  最终 bundle 的多窗口 watch 冒烟验证两个 dylib 详情跟随 revision 2、volume 更新到 0.42。
- [专项基准](../../benchmarks/results/2026-09-07-mixer-design.json)：Apple M4 / 48 kHz /
  128 frames / 4 Channels，baseline 31.459 µs、telemetry 33.119 µs。Criterion 报告历史变化
  +2.43%（噪声阈值内）/+1.73%（回退）；基准二进制未变且不链接 viewer，不能归因于 UI
  或据此宣称界面帧率。仍未测真实设备 callback p95/p99/xrun、并发窗口有声长测。
  桌面锁定，物理鼠标/触控板、原生窗口操作与运行中系统主题切换仍待未锁屏验收。

## Preview 任意位置播放与鼠标/键盘快捷键（2026-09-07）

- Playlist 标尺从按刻度起点定位改为按鼠标坐标精确定位，扩展到 clip/空白轨道；
  钢琴窗标尺、音符区和 velocity 区均支持单击定位，双击/Option 点击直接播放。
  定位按当前有效 tempo map 与 Track tempo 换算，考虑 clip 当前重复轮次与截断边界。
- 新增 viewer cue：单击/Go 记录起点，Space 播放/暂停，Enter 从 cue 重播，Stop/Shift+Space
  停止并回到 cue。定位到循环区外关闭循环；区外启用循环则定位其起点，避免跳回旧区域。
  Option 方向键逐拍、加 Shift 逐小节；Command/Control+Home/End 到首尾，[/] 跳 Marker，L 切换循环。
- G 聚焦 Go，支持 bar.beat.tick（960 ticks）、秒数及 mm:ss；Enter 定位、Shift+Enter 播放，
  输入屏蔽全局快捷键，完成/取消恢复工作区焦点。播放切换忽略键盘自动重复，定位键可连续重复。
  音源/效果器窗口通过弱引用共享 transport 快捷键，原有无修饰滚动键保持可用。
- 传输栏的 ? 按钮和 ? 快捷键打开内置操作说明，深/浅色与最小窗口布局通过实际 GPUI 截图检查。
  Native 暂停/停止游标不再减去输出延迟；首次 play 前的 watch 换图保留 frame cursor/state/loop。
  所有改动位于 viewer/UI/控制线程，不改 authoring snapshot、TS 协议或音频 callback/DSP。
- 436 项 Rust 工作区测试（含 19 项 viewer）、lint/typecheck、rustfmt 通过，无失败/忽略。
  新测试覆盖小数定位、拍号/tempo 变化、重复/截断 clip、Marker 顺序、原生 seek→watch→play→pause。
  最后循环和焦点调整后再次通过 viewer 测试，Release unsigned bundle 已重建、plist 校验通过。
- 新 `OXITONE_PREVIEW_CAPTURE_TRANSPORT=1` 使用 GPUI 键盘分发、实测布局的鼠标控制器及真实
  Rust engine + simulated sink，验证定位、play/cue/stop、held-key、输入隔离、循环和多窗口控制，
  并断言 snapshot 不变；最终 release 在最小窗口通过，旧 piano/Mixer 导航与独立 inspector 冒烟通过。
  Debug 并行负载下曾报告 simulated underrun，Release 单独运行截图为 0；不据此推断设备长测。
  GPUI 首次复杂画面有自动扩大 instance buffer 后重绘的日志，最终截图正常；不隐藏该日志。
- 最终 bundle 的多窗口 watch 冒烟通过：鼓机与 gain 详情均跟随 revision 2，volume 更新到 0.42。
- [专项基准](../../benchmarks/results/2026-09-07-preview-transport.json)：Apple M4 / 48 kHz /
  128 frames / 4 Channels，baseline 30.809 µs、telemetry 34.489 µs。Criterion 历史变化
  -3.45%/+6.88%，telemetry 含 4 个 high-severe outliers；基准二进制未改且不链接 viewer，
  不用于归因 UI 性能或判断输入延迟。物理鼠标命中、真实设备播放/callback p95/p99/xrun 仍未验收。

## 紧凑插件面板、自定义布局与 watch 恢复（2026-09-07）

- `Project.registerPluginUi` / PluginUiManifest / 生成 JSON schema 已交付；布局独立于音乐
  快照和 DSP 注册，支持精确 plugin ID/version、分页、自动换行分组、旋钮、水平推子、
  enum 选项/开关、读数及 source ADSR 示意。范围/默认值/mapping 仍由权威 descriptor 提供。
- 效果器固定显示 host Mix/bypass、dry/wet 与自动化标识；Inspect 改为紧凑行表，
  移除重复大标题和常驻说明。Wavetable 覆盖全部参数；真实鼓机/gain dylib 示例注册自定义面板。
- UI-only 变化在控制线程比较音乐源摘要，复用 graph、telemetry、音频实例和 transport；
  不重置 DSP、不清空分析历史。布局失败保留同身份的兼容旧布局，否则局部回退；合法音乐仍可更新。
  修改代码时窗口显示 Building/Last good，直到 native 接受才显示 Synced；语法、runtime、
  超时、缺失插件和 native 拒绝都保留上份合法数据。页面 ID、用户滚动/尺寸按兼容规则保留。
- 442 项 Rust 工作区测试通过；另有 1 项默认忽略的 release 布局 benchmark 已显式运行通过。
  Protocol/Core/CLI 共 181 项 TS 测试、lint/typecheck、rustfmt 通过；schema 已生成。
  Release `.app` 与 plist 校验通过；实际亮暗主题、440 px 窄窗口/包络分页、键盘滚动、
  多窗口关闭重开及 source→语法错误→runtime 错误→native 拒绝→坏布局→恢复冒烟通过。
  冒烟期间发现并修复窗口创建时重复读取父 Entity 的 panic，以及效果器默认高度遮住数值的问题。
- [专项基准](../../benchmarks/results/2026-09-07-plugin-panels.json)：布局 8 / 256 controls 的
  median 为 4.666 / 95.125 µs，p95 为 5.084 / 134.417 µs；只测控制线程解析/校验，
  不代表 GPUI 绘制或 callback。音频 microbench 的历史 baseline 报告回退，telemetry 无显著变化；
  该二进制没有修改且不链接 viewer，原样归档，不将噪声数字解释为 UI 性能结论。
- P1 本次交付原生向量组件范围；独立 AppKit/Metal UI companion、图片资源、effective 参数
  遥测、物理桌面操作与真实设备长测仍单独追踪，未声称 VST hosting 或第三方 native UI 隔离。

## Wasm runtime、Web Audio 与静音测试（2026-09-07）

- 新增 `oxitone-wasm` / `@oxitone/web`，同一 Rust graph、调度、合成器、采样、效果链、
  Mixer、WAV/MIDI 编码运行于 import-free Wasm；自带鼓机静态集成原 C ABI 实现。
  支持内存资产、transport、参数事件与失败保留旧图；契约、内存上限和生命周期见
  [Wasm/Web Audio 规格](12-wasm-web-audio.md)，使用方式见 [Web 指南](../../docs/web.md)。
- Web Audio 使用 Worker 渲染 Rust PCM，AudioWorklet 只消费有界共享 ring；epoch/ACK
  清理 pause/seek/换图旧 PCM，展示游标跟随实际消费位置。浏览器复用现有 authoring SDK，
  示例支持系统亮暗色、波形、定位、下载及代码 watch；语法/runtime/graph 失败保留已接受工程。
- 原生测试明确使用 `audioBackend: 'simulated'`；facade 要求 addon 确认该后端，旧 addon
  不支持时在播放前拒绝。浏览器测试在页面代码执行前强制 `sinkId: {type: 'none'}` 并校验，
  不可用即失败，另加 Chromium `--mute-audio`；检查真实 PCM，而不是把渲染器替换为静音。
  CI 已移除 BlackHole 配置，删除旧设备切换脚本；仓库规则和 guard skill 固化此约束。
- `pnpm build/lint/typecheck/test/schemas`、`cargo fmt --all --check`、`cargo test --workspace`
  与 actionlint 通过：230 项 TS 测试（含 8 项真实 Wasm 测试）、456 项 Rust 测试通过，
  1 项既有 GPUI 布局 benchmark 默认忽略。鼓机测试编译改为异步，避免冷构建阻塞测试 RPC。
- Wasmtime 48.0.0 验证零 imports、1,000 blocks 非零 PCM、process allocations/frees/
  memory growth 均为 0，并生成 WAV。Chromium 152.0.7977.76 静音冒烟覆盖浏览器歌曲与
  两首完整工程、transport、seek、暂停静音、有效/无效换图、dispose；独立 watch 冒烟覆盖
  合法更新→语法失败→runtime 失败→恢复。两份报告均确认 sink.type=none、抽测 0 underrun。
- 两首完整 Wasm 导出为 183.000 / 181.286 秒，各导入 39 个钢琴源样本并导出 WAV/MIDI；
  每段非静音，逐样本对比原生 PCM24 最大误差均为 3.5763e-7。Apple M4 / 48 kHz /
  128 frames 下各测 4,000 blocks：lofi p95/p99 为 0.485/0.506 ms，dubstep 为
  0.702/0.970 ms，均无 process 分配/释放/内存增长。完整渲染速度 6.38x / 4.53x realtime，
  导出前 Wasm 内存约 454 / 446 MiB；音频和截图保留在 `target/examples/wasm`，不提交二进制。
- [验证与专项基准](../../benchmarks/results/2026-09-07-wasm-web-audio.json) 同时归档原生
  `render_offline` Criterion：8-track/20s WAV 平均约 4.282 s，未达到 20x 离线目标；
  最新 8-track block slope 约 654.50 µs。历史基线报告回退，原因尚未确定，不能关闭性能门禁。
- 本次完成共享引擎和浏览器宿主。GPUI、CoreAudio 与任意 Mach-O dylib 仍属原生宿主，
  没有动态 Wasm 插件链接器。大工程编译占用 producer Worker，可能耗尽 ring；代码 watch
  不抢占无限循环。当前浏览器证据仅覆盖桌面 Chromium，Safari/Firefox、移动端、后台调度、
  长时间稳定性及既有原生发布/硬件验收仍待完成。
