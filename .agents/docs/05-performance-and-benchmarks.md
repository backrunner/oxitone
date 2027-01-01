# Oxitone 性能与 benchmark 规范

## 性能预算

基线为 macOS Apple Silicon、48 kHz、128 frames、stereo、release build：

| 场景                              | callback p99 |      CPU 总占用 | xruns |
| --------------------------------- | -----------: | --------------: | ----: |
| 空图 + Master                     |     < 0.5 ms |            < 1% |     0 |
| 32 voice synth + 4 inserts        |     < 1.5 ms |           < 10% |     0 |
| 64 voice + 8 mixer buses + reverb |     < 2.0 ms |           < 20% |     0 |
| 10 min offline render             |          n/a | >= 20x realtime |   n/a |

预算不是跨硬件的绝对承诺；每次 benchmark 必须记录 CPU 型号、OS、Rust/LLVM 版本、sample rate、block size、channel/voice 数、插件参数、warmup 和测量时长。

## 编码后文件检查

安装 FFmpeg 与 ffprobe 后，从仓库运行 `pnpm check:delivery a.wav b.mp3`。
逐文件离线读取第一个音频流，每个文件一行 JSON，读失败继续检查其余文件并以非零状态退出。
短 MP3 自动探测失败时，只对 `.mp3` 重新指定解封装器，并继续验证解码结果。
原采样率的 float64 PCM 分支统计帧数、采样峰值、绝对值大于 1 的声道样本数和 EBU R128
综合响度。另一分支首尾补 64 帧零，用 FFmpeg 的 Kaiser 窗 sinc 转成四倍采样率。
真峰值估计取两支峰值的较大者。数字静音的电平标为 null。文件保持原样，不打开播放设备。
默认只标注超过 0 dBTP 的风险。加 `--ceiling -1` 时，超过 −1 dBTP 的文件也会使检查失败。
阈值是交付方的选择，不能将一首工程的余量外推到其他混音。

## 固定采样率与混音精度

先运行 `pnpm build`，安装 FFmpeg 与 ffprobe 后运行 `pnpm test:audio-quality`。
脚本全程离线，临时目录内生成双声道异频测试音和两个定位脉冲，以 44.1/48/
88.2/96/176.4/192 kHz 渲染，检查 WAV、FLAC、MP3、Vorbis 和 macOS M4A、ADTS AAC。
用 Oxitone 导入缓存和 FFmpeg 分别解码，比较位深、帧数、主频电平、另一声道主频
泄漏与脉冲间隔。将 Master 图延迟按目标采样率换算后再检查对齐。无损格式
逐样本比较两条解码路径，ADTS 单列编码延迟与填充。对未转换时钟的整数 WAV/FLAC，
逐样本检查位深网格与默认 TPDF 误差。相对于同次 float32 母带，RMS 须落在
0.5 ± 0.04 LSB 内，峰值不超过 1.5 LSB，均值绝对值小于 0.02 LSB。
数值只描述这些测试信号。

高采样率另测 176.4/192/352.8/384 kHz 及 192001 Hz。输入左右声道分别带 60 和
54 kHz 的测试音。关闭抖动后，16/24 位 FLAC 须保留原采样率、帧数与同位深 WAV
的全部采样值，两个测试音必须仍存在。仅 FLAC 有 `flacStreamableSubset` 报告项，
在这组时钟中只有 192001 Hz 为 `false`。单元测试另核对首帧采样率字段和编码器的
子集判定，包含 65535、65536、65540 Hz 的预检边界。macOS 用 `afconvert` 验证
标准高采样率 FLAC 和 192001 Hz 推荐的 WAV 都能保持原时钟和全部采样值。
开启 Wasm 检查时，以上 20 份输出也要逐份导入并与原生 48 kHz 渲染对比。
只在离线文件上测量。
`cargo bench -p oxitone-bench --bench sample_import -- samples/encode_flac` 测量
48/192/384 kHz、24 位 TPDF 立体声、压缩级别 5 的流式编码与文件发布耗时。

另外在 44.1/48/88.2/96 kHz 生成长度为采样率加 37 帧的外部文件。检查
16/24/32 位 FLAC、ALAC（含 macOS `afconvert` 的 32 位样本）、不同时间基和
元数据位置的 AAC MP4/M4A。要求无损 PCM 与 FFmpeg 转 float32 的结果逐值相同，
AAC 在两个脉冲处都对齐且帧数准确。安装支持 32 位 FLAC 的 FFmpeg 后，运行
`pnpm build:wasm` 和 `OXITONE_TEST_WASM=1 pnpm test:audio-quality`，让同一批源文件及
导出结果也通过 Wasm 实例，逐字段核对原生与 Web 的 `SampleInfo`。常规往返、
外部导入和分声道脉冲文件各自生成一条音轨。原生和 Wasm 均用 48 kHz、
128 帧块长输出立体声 float32 WAV。检查头部、帧数、每个声道的非零能量，
最大绝对差值须小于 2 × 10⁻⁵，差值功率与信号功率之比须小于 10⁻¹⁰。
`cargo bench -p oxitone-bench --bench sample_import -- samples/inspect`
单独测量读文件、散列、解码及释放 PCM，输入包含 48 kHz 立体声 FLAC 三档位深。

另对带 ID3 的 ADTS 单独检查格式和波形。多声道用分时脉冲检查 WAV、AIFF、FLAC、
ALAC，先独立解码确认编码器保留输入平面，再验证每个声道的左右增益。设置
`OXITONE_TEST_LENGTHS=1 OXITONE_TEST_WASM=1 pnpm test:audio-quality` 可增加
16 档时钟、每档 34 种长度的检查。以实际输出时钟换算所需帧数，最少一帧。
MP3 同时测默认和最低 CBR 目标，macOS 在一秒处用 `afconvert` 核验系统解码的帧数。
常规有损双音往返另核对浮点缓存与 FFmpeg 解码的差值功率低于信号的 10⁻¹⁰，
非零采样值中超过 90% 落在 16 位刻度之间、超过 25% 落在 24 位刻度之间。
该检查只排查意外的整数量化，不能据此推算有损编码的有效位数。
检查报告时长、原生和 Wasm 元数据、FFmpeg 的有限解码样本数。裸 ADTS 允许
编码器额外写出至多 4096 帧，报告时长仍是送入编码器的帧数。极短片段中 FFmpeg 9
可能给 MP3 和 H.263 相同的探测分数。长度测试先由原生自动识别，再为短 MP3 指定
`-f mp3` 独立解码。常规输出测试仍使用 FFmpeg 自动识别。

另以每声道 18 个频点（20 Hz 到 20 kHz）、不同初相的立体声信号检查输出频响。
六档时钟各渲染 1 秒，分析中间 0.5 秒。float32 Master 与理论幅度的偏差须小于
0.01 dB，FLAC 24 与 Master 的偏差须小于 0.001 dB。有损编码在 14 kHz 及以下
的测试点须小于 0.75 dB，以上频点记录实际衰减。输出为各频点左右声道相对偏差。
实测数据见[音频精度归档](../../benchmarks/results/2026-12-28-audio-quality.json)。
设备切换、可变回调长度、整曲 PCM、生产者耗时和补零帧数分别见
[播放复测](../reports/2026-12-28-realtime-playback.md)与
[原始计数和摘要](../../benchmarks/results/2026-12-28-realtime-playback.json)。
另见[立体声、效果器和循环复测](../reports/2026-12-28-stereo-and-loops.md)与
[逐组测量数据](../../benchmarks/results/2026-12-28-stereo-and-loops.json)，覆盖分声道精度、
ACE 母带峰值、浏览器和原生整曲对照，以及长间隔回跳的耗时和欠载。

另测 8/11.025/12/16/22.05/24/32/44.1/48/192 kHz 的 Vorbis 整曲与采样输出。
以同次 float32 WAV 为参考，检查双声道主频电平、串音、脉冲定位和两条解码路径的准确帧数。
8 与 48 kHz 同时验证 1/127/128/129/255/256/257/1025 帧片段。运行
`cargo bench -p oxitone-bench --bench sample_import -- samples/encode_ogg`
测量一秒立体声浮点 WAV 的解码、VBR 编码、摘要与原子写盘用时。

对本地已有录音运行 `node scripts/smoke/check-song-sources.mjs <snapshot.json>`。
快照中的单声道或立体声 WAV / FLAC 必须指向可用的本地文件。按内容哈希去重后核对
位深、通道、帧数和采样率，在原始时钟逐样本比较 FFmpeg 与原生缓存。统计偏离
16 位网格的样本数、每声道均值及整数满幅连续帧数。后两项供复核，不据此更改素材。

- `cargo bench -p oxitone-bench --bench dsp -- dsp/meter/loudness_stereo` 测量 11,025 和
  48,000 Hz 下 4,096 帧双声道的双精度 K 加权、能量累加和 100 ms 分段，保留跨块状态。
  用 `cargo test -p oxitone-dsp -p oxitone-render -p oxitone-preview loudness` 核对
  小数帧边界、完整窗口、采样率切换和导出与预览的读数。
- `cargo bench -p oxitone-bench --bench mixer_routing -- mixer/meter/true_peak_block`
  测量 128 帧立体声的 4× 半带峰值。用 `cargo test -p oxitone-dsp --lib meter::true_peak`
  逐帧对照两次独立的插零与卷积，覆盖超大与微小浮点输入、非有限样本、复位和滤波尾部。
- `cargo bench -p oxitone-bench --bench dsp -- dsp/meter/delivery_peak_4x` 测量
  4,096 帧单声道固定噪声的两种 4× 插值、峰值统计、尾部排空与声道复位。
  `cargo test -p oxitone-dsp --lib meter::delivery` 核对脉冲、分块与两种滤波器各自较高的峰值。
- `cargo bench -p oxitone-bench --bench dsp -- dsp/resampler` 同时测动态步进和
  固定采样率。固定时钟在同一输入块上分别跑离线导出的 64、256、512 抽头三档，
  吞吐按实际输出采样数计算。每次确认完整消费输入。双声道以输出帧为单位，
  对照相同时钟下的两个独立声道与配对读头，覆盖升调、降调和高八度。
- `cargo test -p oxitone-dsp -p oxitone-patina --lib oversample -- --nocapture` 检查
  归一化后的半带系数。以 5 Hz 步长扫过 0–20 kHz 和对应镜像，往返通带绝对偏差小于
  0.01 dB，单级阻带抑制至少 70 dB。另测 5/16 采样率的正弦三次非线性在 1/16 采样率处的
  折叠分量，并对照 float64 直接卷积检查分块计算误差。
- `cargo bench -p oxitone-bench --bench mixer_routing --bench sample_playback`
  记录总线数、insert 数以及播放倍率。变更累加或重采样路径时同时复核相消、延迟、
  旁链和分轨测试。
- `cargo test --release -p oxitone-samples passband_snr -- --nocapture` 验证
  256/512 抽头的通带与阻带。记录频率、输入与输出采样率以及去掉边界后的结果。
- `cargo test --release -p oxitone-samples default_conversion_matches -- --nocapture`
  用 50 Hz 至 20 kHz 的多音信号验证六档常用采样率之间的全部 30 个转换方向。
  降采样时同时注入阻带信号，按输出时钟直接比较波形，误差信噪比必须超过 100 dB。
- `cargo test -p oxitone-render --lib variable_slices` 检查 48 kHz 工程在 44.1、48、
  96、176.4、192 kHz 设备时钟下交替请求 128/129、255/256、512/513 帧。提前渲染两块，
  逐次校验唤醒条件并逐帧比较离线输出。即使最长请求是工程块长的整倍数，前一次短
  拉取也不能导致下一次缺帧。
  `cargo test -p oxitone-io-macos --lib` 在合成内存中检查长度上下限、可选监听、
  变更后的旧回调静音以及分平面复制。两项测试均不打开设备。
- `cargo test -p oxitone-render --lib realtime::wake` 检查生产者唤醒阈值。48 → 192 kHz
  时，满队列先释放 512 帧，再释放 7 帧，直到再读出 1 帧满足转换器余量才通知。
  同采样率下检查分次读取与欠载时的空读取。另测控制命令和切换设备后的通知。
- `cargo test -p oxitone-render --lib fractional_ring_survives` 在 48 → 44.1 kHz、
  128 帧、默认四块缓冲下，每次填满可用空间后连续拉取两块。两个完整相位周期中
  294 次请求必须无欠载，双声道 PCM 与离线转换逐值相同。另用
  `cargo test -p oxitone-render --test realtime` 以真实时间驱动模拟设备，重采样用例
  等待播放游标至少前进 400 ms，保持零欠载要求。失败时检查块耗时、负载及事件位置。
- `cargo test --release -p oxitone-render --lib profile_simulated_callbacks -- --ignored --nocapture`
  在模拟输出上分别计时 direct、buffered 回调和 worker，包含 44.1/48/96/192 kHz
  设备时钟。该测试连续调用 pull，包含可写空间和休眠标志检查。生产者在测试线程
  同步运行，因此没有实际的线程唤醒开销。调度抖动会影响尾部耗时。配合按时钟运行的
  `realtime-soak --simulated` 检查 xruns 和 deadline misses。
- `cargo test -p oxitone-render --lib parallel::` 验证批次大小切换、迟到的 helper、
  嵌套调用、已加入者的写入可见性和异常恢复。另在辅助线程全部进入停泊路径时，
  交替发布需要 1 至 3 个辅助线程的任务，检查工作组通知及停机。空闲测量应单列，
  不能据此推断持续播放的负载。`cargo test -p oxitone-render --test parallel_determinism`
  检查并行图的输出和零分配。使用 `realtime-soak --simulated --seconds 600 --tracks 16 --metronome`
  压测默认四块缓冲，记录单次停顿、连续超时告警和实际欠载。保留失败轮次。
  人工延迟须注明注入点，尚未领取的任务可以由其他线程完成，正在写 PCM 的任务必须等其退出。

## 必备 benchmark

- `vst3-midi`：`node scripts/vst3/smoke-vst3-midi.mjs` 使用真实 VST3 fixture 和 400 次原生
  port 往返，覆盖通道消息、sample offset、reset、溢出和非法输出；工程离线 PCM 对拍
  验证依赖排序、扇出、静音、insert 输出与保存恢复，源码事务验证 Undo/Redo/Save/reopen。
  另包含 400 次 MIDI-only 往返和 400 次满载 SysEx 往返：每包 4 × 4096 bytes，保留
  0/13/63/127 帧位置；验证输出指针失效后的字节所有权、reset 和格式/预算故障。
  SysEx 图覆盖透传到音源、扇出、mute、保存恢复与独立 WAV 输入。
  模拟 sink 验证 loop/seek/stop 与故障计数；记录 IPC p95/p99，设备 callback 指标为 null。
  `OXITONE_VST3_MIDI_REPORT` 指定报告。macOS arm64/x64 CI 均运行，不打开系统音频输出。

- `vst3-installed-instrument`：`node scripts/vst3/smoke-vst3-instrument.mjs` 用显式安装的
  Vesti MIDI Synth + VestiGain，验证音符释放、复音、效果器增益、独立参数、运行中捕获、
  显式接受状态与保存恢复的 PCM。48 kHz/128 frames/stereo、16 块 render-ahead，
  模拟 loop/seek/pause/resume/stop 的诊断与插件故障均检查；设备 callback 指标为 null。
  `OXITONE_VST3_INSTRUMENT_REPORT` 指定报告，不替代任意商业音源资源和长负载验收。

- `vst3-daw-recording`：`node scripts/vst3/smoke-vst3-recording-daw.mjs` 使用已经构建的
  Recording Gain fixture/helper 与真实 headless Preview，验证可编辑曲线、原生包时钟的
  独立 PCM、Undo/Redo/Save、完整 take 重试、取消及源码失效；不测 callback 时延。
  `OXITONE_VST3_RECORDING_DAW_REPORT` 指定结果，`OXITONE_VST3_VIEWER` 可选 release
  Preview。该脚本必须在 workspace/Preview/fixture 构建之后运行。

- `vst3-recording`：`node scripts/vst3/smoke-vst3-edits.mjs --benchmark` 使用源构建 Recording Gain
  实际 helper，48 kHz/128 frames/stereo，Write 覆盖一个参数，入站自动化每包交替变化。
  100 包预热、1000 包测量、每 32 包确认一次日志，复核每个 PCM 样本与 1100 个 sample
  事件。记录 submit→receive IPC 往返原始样本和 p95/p99，poll 使用 yield_now，收页在
  计时区外。还包含 SDK 模拟 sink 的录制/seek/Source/WAV/save-reopen conformance。
  OXITONE_VST3_EDITS_REPORT 指定报告；不是设备 callback、高参数密度或厂商 GUI 负载验收。

- `vst3-live-instance`：`node scripts/vst3/smoke-vst3-instance.mjs` 使用本地 VestiGain 与真实
  Project/N-API 图实例，48 kHz/128 帧、3 个 insert、模拟 sink、16 块 render-ahead。
  3 次预热、30 次 setParameter + capture，记录 SDK Promise 往返 p95/p99 与同段模拟
  render worker diagnostics，测试首块值保持、独立实例、捕获写入工程后的 PCM、旧图
  Promise 拒绝及失败编译保留目标。OXITONE_VST3_INSTANCE_REPORT 指定报告；无厂商
  GUI 交互、设备 callback 或 CPU utilization 验证，不代替长负载与性能基线回归。

- `vst3-multibus`：`node scripts/vst3/smoke-vst3-buses.mjs` 编译真实 VST3 fixture，验证
  1600 块、48 kHz、最大 128 帧，主输入/mono 侧链、多输出、中间 inactive slot、显式激活、
  短段和 reset。报告各场景 IPC p95/p99；设备/callback/xrun 为 null，不代表设备期限保证。
  同时通过 native Project 验证侧链发送量、静音 detector、旁路和保存恢复的 PCM；
  三输出乐器覆盖独立路由、共用 fader/mute、关闭/切换路由、mixer/Track stems、逐样本
  保存恢复及模拟 sink 的 loop/换图/seek。IPC 数据与模拟 sink diagnostics 分开记录。
  `OXITONE_VST3_BUS_REPORT` 指定报告；两个 macOS 架构 CI 均运行无设备测试。

- `vst3-project-integration`：`node scripts/vst3/smoke-vst3-project.mjs` 用实际 VestiGain 验证
  stereo 工程 PCM、两级 insert、Master、干湿/bypass、非块对齐自动化、配置保存恢复，以及
  模拟 sink 的 direct→buffered 回退、pause/seek/短循环/stop。48 kHz、128 帧，明确记录
  background render block 直方图、xruns/deadlineMisses 和插件 faults；这不是设备 callback
  或听音。2026-09-20 的 stream 5 轻量 reset 后记录与原始数据见
  [集成记录](../reports/2026-09-20-vst3-engine-editor-integration.md)。

- `vst3-managed-lifecycle`：release 构建 `oxitone-vst3-host --features host,stream` 与
  `vst3-managed-probe`，显式 fixture 下执行 `node scripts/vst3/smoke-vst3.mjs --managed`。
  48 kHz/128 帧/stereo，manager capacity=2、queueDepth=4、latencyBlocks=2；32 次实例
  激活，每 epoch 40 块、每周期 17+111 帧，前 2 个 epoch 预热。记录 prepare、activate、
  process、reclaim、shutdown 和实际 caller interval，逐帧验证旧 epoch PCM 隔离并复核
  32 个 helper 全部退出。`OXITONE_VST3_MANAGED_REPORT` 指定 JSON。控制准备在每个新
  epoch 之前完成；可用 `OXITONE_VST3_MANAGED_LATENCY_BLOCKS` 显式改变延迟 2…16 块，
  queueDepth 随之取 max(4,latencyBlocks)，保留各配置的通过与失败数据。
  每 epoch 记录 IO 空闲等待/发送/响应等待与 helper 处理的最大墙钟耗时、完成块数和两条
  线程的 time-constraint 申请结果。`OXITONE_VST3_LOAD_THREADS=0…64` 可附加普通 CPU
  忙线程（默认 0）；记录实际线程数，结束或异常时 join，最长 45 秒自停。压力前后使用
  相同延迟，不能靠扩大缓冲隐藏迟到。普通调用线程可能也被延迟，须一起检查 caller interval。
  无设备，不能将结果当作并发工程编译/设备 callback/PDC 验收。

- `vst3-fixed-schedule`：release 构建 `oxitone-vst3-host --features host,stream` 和
  `vst3-schedule-probe` example，显式 fixture 下执行 `node scripts/vst3/smoke-vst3.mjs --schedule`。
  48 kHz/128 帧、每周期拆成 17+111 帧，显式 latencyBlocks=2（256 帧）、queueDepth=4。
  100 周期预热、1000 周期测量，记录每段 process p95/p99、原始耗时、caller interval 和
  deadlineMisses；逐帧校验 stereo 信号与两次全新 epoch 的启动静音。失败也先写报告。
  `OXITONE_VST3_SCHEDULE_REPORT` 指定 JSON 路径。调用方用普通线程尽力按周期唤醒，不
  补拉错过的周期；测量的是调度方法成本和 PCM 对齐，不是 HAL callback、全图 PDC 或
  音频设备 deadline 验收。CPU 占用、device、callback 耗时和 xruns 未测填 null。

- `vst3-transport-context`：`node scripts/vst3/smoke-vst3-transport.mjs` 构建仓库内 VST3 fixture，
  48 kHz、最大 128 帧，400 块交错 1/7/17/111/128 帧；PCM 编码插件实际处理计数及
  ProcessContext，验证初始位置、逐块跳转、暂停续块、tempo/meter、cycle 标志和短块时钟。
  stream 5 另覆盖 79 次段首 DSP reset，processor 内部计数清零而 sequence/连续帧保持。
  `OXITONE_VST3_TRANSPORT_REPORT` 指定 JSON。仅测无设备 IPC 往返；callback p95/p99、
  CPU 占用率与 xruns 不适用，不能替代 Engine/设备验收。
- `vst3-native-stream`：release 构建 `oxitone-vst3-host --features host,stream` 和
  `vst3-stream-probe` example，然后在显式 `OXITONE_VST3_FIXTURE` 下运行
  `node scripts/vst3/smoke-vst3.mjs --stream`。100 次预热、1000 次计时，48 kHz/128 帧、
  stereo 0.25 输入、bypass=1，分别记录实时端 submit/receive 和队列/helper 整体往返。
  probe 另验证短块、4 块并发排队、两次进程重建和 close/reap。调用方忙轮询，不创建设备；
  这些数字不是 callback、deadline 保证、PDC 或真实工程负载验收。
  `OXITONE_VST3_STREAM_REPORT` 指定包含原始样本与环境元数据的 JSON 路径。

- `vst3-offline-helper`：release 编译 `oxitone-vst3-host --features host` 并 build `@oxitone/vst3`，
  设置 `OXITONE_VST3_FIXTURE=/path/VestiGain.vst3`，执行 `node scripts/vst3/smoke-vst3.mjs --benchmark`。
  3 次预热、20 次完整 helper inspection 和一秒 WAV 渲染，48 kHz、128 帧、mono 0.25 输入、
  stereo 输出、bypass=1。包含两次 bundle hash、加载、状态恢复、DSP、WAV 发布与销毁；warm
  filesystem cache。另记录同次数预设 create-only 保存（含 fsync）与加载校验耗时；不启动
  helper，测试实际 opaque state 和归一化参数。`OXITONE_VST3_BENCH_OUTPUT` 指定 JSON 归档。设备、callback、CPU 占用、
  xrun 未测记 null；不能推导实时适配成本或 GUI 帧率。

- `preview/chain`：`cargo test --release -p oxitone-preview benchmark_chain_navigation -- --ignored --nocapture`。
  32 和 1024 个效果器分别预热 100 次、采样 1000 次，记录名称匹配、结果导航与可见设备范围计算的合计
  p50/p95/p99。仅计 CPU 耗时，不衡量 GPU 绘制、交互帧率或音频回调。

- `preview/editing`：`cargo test --release -p oxitone-preview benchmark_editing_gestures -- --ignored --nocapture`。
  UI/control 线程测 128/10000 音符组变换与内容投影、128/4096 片段跨轨拖拽投影、
  128/4096 点原生曲线编译及 1024 点预览求值，
  100 次预热、1000 次采样，记录 p50/p95/p99。GPU 帧率、设备、sample rate、block size、
  callback、CPU utilization、xrun 未测记 null；不能用此基准宣称达到 FL Studio 完整交互/实时性能。

- `preview/files` 用 `cargo test --release -p oxitone-preview benchmark_project_file_search -- --ignored --nocapture`
  测量 64、1024 和 4096 个模块的索引重建和路径筛选。10 轮预热后测 100 轮，记录微秒 p50、p95 和 p99。
  索引只处理文档中的路径，不含文件系统、界面绘制或引擎开销。
- `cargo test --release -p oxitone-preview benchmark_dense_resolution -- --ignored --nocapture --test-threads=1`
  使用 4096 个同名参数的本地描述，分别配置 0 或 2048 条实例自动化。预热 3 次，计时 40 次解析
  已接受的参数、状态和 lane ID。按最近秩记录微秒 p50、p95、p99。每次结束均校验结果行数及
  自动化参数个数，不计销毁。测试仅涉及控制侧数据，不加载厂商库，也不测窗口绘制或音频。
- 开发构建保留断言和应用层调试信息。DSP 使用 `opt-level = 3`，GPUI、macOS 后端及 Taffy
  使用 `opt-level = 2`，降低调试模式下采样处理、排版和绘制对交互的影响。
  调试构建须以 `--viewer` 显式传入，在同一组设备中与另一调试构建交替测量，独立记录结果。
- `cargo test --release -p oxitone-preview benchmark_dial_tracks -- --ignored --nocapture`
  单独测混音台双极、普通和大号插件旋钮的 GPUI 圆弧路径构造。每组 32 个旋钮均匀覆盖全程，
  预热 50 轮后测 1,000 轮。每轮包括底轨和非空的数值弧，给出 p50、p95、p99 纳秒。
  不含刻度线、指针、文字、窗口布局、提交或屏幕呈现。
- `node benchmarks/plugin-panels.mjs` 在 macOS 上依次打开 52 个临时 `.oxi` 工程。
  先构建 Release 应用，可用 `--only=wavetable,tape` 选设备，`--gallery` 使用已校验的图册工程。
  `--gallery --pages` 针对带连续参数的七个乐器副页，按页固定参数 ID。
  重排控件后，任一版本找不到相同 ID 或不接受手势时该轮失败。结果不写入半对数据，保留失败日志，
  继续测其余页面，最终退出非零。空路由矩阵没有连续控件，
  使用 `smoke-builtin-panels.mjs --release --edit-panel` 验证选源和编辑。
  `--oxp` 另测四个独立包的八个页面，可用 `--only=oxitone.bitwave,oxitone.patina` 过滤。
  工程内置当前架构和摘要锁定的本地乐器及效果器，关闭内嵌插件与全局查找。每次记录页 ID、
  工程采样率与块大小。普通设备和独立包分别运行。
  `--reference=/path/to/Oxitone.app` 对比具备相同计时探针的旧版。两个应用分别用独立临时目录，
  输入字节和操作参数必须相同。按设备和轮次交替先后顺序，`--rounds=N` 重复配对。
  `failedAttempts` 记录失败的设备、页面、轮次、阶段和可用音频计数。配对未完成时双方都不计入结果。
  显示同步消失或窗口焦点条件不成立就中止后续窗口，保留已经完成的配对。出现任何失败都以非零状态退出。
  模拟输出。每个窗口先静置 500 ms，记录 750 ms 静止状态。开始播放后至少预热 500 ms，
  等分析器收到有效信号，记录 1 s 播放，再用原生事件连续拖动可见参数 80 次，发送后等待 12 ms。
  按 Escape 后检查投影已取消、工程版本和文件字节未变、播放继续、xrun 和 fault 为零。
  在播放预热后、拖动前和结束时保存控制线程已采集的 worker 快照。累计块数、超期次数、
  p95 / p99 / 最长耗时所在的 log₂ 直方图区间上界（ns）与当时的缓冲区帧数分列，欠载失败时也把快照留在日志中。
  界面取到的累计值可能滞后一轮轮询。块超期和消费端欠载分别计数。
  分别记录工作区开始组合到最后一层画布的 CPU 时间、相邻绘制间隔、动作派发耗时、
  最早未绘制输入到新参数版本的时间，以及运动标记或卷盘发生移动的间隔。保留 p50、p95、p99、
  最大值和超过 50 ms 的间隔明细。停止时统计面板实际重建次数。计时不包含 GPU 呈现。
  默认只观察可见窗口的自然刷新，无帧或未激活则失败。独立的 `--forced` 适用于锁屏测试，
  以名义 60 Hz 请求原生图层绘制，保留 GPUI 的后台限速。单独的 `--stress` 以名义 120 Hz 请求重绘，
  在此模拟测试内取消非活动窗口间隔，保留系统电源和热保护。这两种手动刷新模式在未显示的
  原生窗口中驱动图层，不激活应用。普通截图可设 `OXITONE_PREVIEW_CAPTURE_BACKGROUND=1`
  保留可截图窗口并避免主动抢占焦点。前台计时仍要求自然刷新。
  `--passive` 观察未聚焦窗口的系统显示同步。仅移除 GPUI 的后台间隔，不主动调用图层。
  窗口必须露出可见区域，完全遮挡无帧或获得焦点均失败。记录实际间隔、`forcedRedraw`、
  `requestedHz`、`inactiveLimitRemovedForProbe`、`passive` 和有效运动次数。四类结果分开报告。
  手动刷新另记预定时刻和上次调用返回后到下一次调用的超时时间 `requestWakeDelayMs`，
  以及同步请求原生图层使用的 `layerCallMs`。分别记录 `displayLayerMs` 和截屏驱动的
  `captureFlushMs`。唤醒延迟或同步调用超过 16 ms 时，`slowRequests` 保留与绘制间隔
  相同的相对时间原点，便于核对长帧。各项都可能包含调度等待。报告按下到确认开始
  拖动的探测等待预算 `pointerWarmupMs`，只发送一次按下事件，500 ms 后仍未命中则失败。
  `--gallery --forced --transitions` 在预热后额外进行四次后方窗口增减和插件聚焦，
  验证前景面板在切换复用层级时仍能命中参数。每轮结束恢复 Mixer 和钢琴卷帘，
  继续检查播放、拖动与取消。计时后再往返拖动，回到起点松开鼠标，验证实际移动过、参数值按位还原、
  无待提交操作、手势投影已清除、源码版本不变。这个附加场景与默认性能样本分开报告。
  `--narrow` 固定单个插件的内部窗口为 440 × 540 pt，验证实际窗口尺寸，保留相同的工作区大小。
  若初始分组只有菜单或不含指定参数，计时前依次点击分组栏，记录首个可拖动目标所在的分组下标 `section`。
  `--stack --forced` 使用一个临时工程，同时打开同一通道的 Wavetable、EQ、Tape 与 Spectrum。
  四个窗口分别贴靠工作区四角，部分重叠。按轮次指定前景设备，检查四个视图均有控件边界、
  频谱信号、EQ 通道数据、最前窗口与实际指针命中，再运行相同的播放和拖动序列。
  此模式的重建数是四个面板的总次数，耗时仍是整个工作区的一帧。可与 `--stress` 或
  `--transitions` 组合，单列报告。组合 `--transitions` 时再暂停和恢复，验证分析仪暂停后数据稳定，恢复后重新采集。
- `node benchmarks/tape-motion.mjs` 在已解锁的桌面上运行打包后的 Release 应用，模拟输出
  Glass Harbor 第 32 至 44 拍。预热一轮，测量六轮。每轮去掉首 500 ms，分列全部绘制间隔、
  卷盘角度改变间隔、重复绘制次数、绘制指令耗时、窗口活跃状态、热状态和电源模式。
  最大间隔包括测量开始至首次绘制和末次角度改变至结束。缺少动画样本时失败。
  默认 `OXITONE_PREVIEW_CAPTURE_TAPE_FRAMES=1` 在播放过程中仅观察窗口自己的刷新，
  不用截图驱动的 `displayLayer:` 重启显示同步。`--forced` 单独测截图驱动的强制刷新，
  `--uncapped` 仅取消模拟截图时的非活跃窗口间隔，保留低电量和热保护。
  `--passive` 使用相同限速设置，观察未聚焦但可见的窗口，不请求图层重绘，窗口获取焦点则失败。
  各模式分开报告。可追加 `--sustained` 在一次 32 至 44 拍预热后，连续播放第 16 至 88 拍两轮，
  每轮约 40 秒，跨越编配与音频活动变化。单列超过 50 ms 的相邻姿态间隔，重复姿态不重置时钟。
  `poseGaps` 保存相对于预热结束的 [结束时间，间隔] 毫秒数。`uiPoll` 分列主线程定时唤醒迟到、
  就绪检查与刷新准备、原生图层调用和采集事务提交；自然刷新组没有后两项请求。汇总时保留总耗时
  超过 16 ms 的轮询记录，与卷盘使用同一时间原点。用 108 BPM 示例的起始帧、实际到达的音频帧和
  包含首 500 ms 的墙钟时间计算 `playbackRate`。模拟时钟偏差超过 10%、缺帧、未取到 Metal drawable
  或其他校验失败时退出非零，保留此前通过的轮次并单列 `failure` 及本轮可用的测量数据。
  未完成的整组不报告 `maxGapMs`。锁屏期间定时器可能被降频，不能将这些样本当作正常播放。
  此处不测屏幕呈现帧率、GPU 耗时、设备回调或扬声器声音。

- `source-archive` 用 `node packages/cli/bench/source-archive.mjs` 测量 OXI1。
  使用 Glass Harbor 源文件和附加 8 MiB 确定性噪声两组输入，各预热一次、测量 20 次。
  分别报告打包与解包的端到端 p50、p95、p99 及存储大小，计时外逐文件校验 SHA-256。
  无音频设备或 callback，不把存储延迟计为音频期限。
- `source-daw`：`pnpm --filter @oxitone/cli build && node packages/cli/bench/source-daw.mjs`。
  测完整工程 edit/原生校验/接受、实际 dirty journal Save、投影和重开。报告源码控制延迟，
  不代替 GPUI 帧率或 callback/xrun 实测。每次 Save 测量前先在计时区外修改文档。
  传 `--starter` 额外测目录与 `.oxi` 的新建、首次打开、从新建到首次接受、代码改音高、
  钢琴窗语义编辑回写、保存与重开。每种格式预热 1 次，样本 10 次，逐次检查音高与源码。
  计时范围是进程内文档服务，不含应用启动、输入防抖与界面绘制。两种格式都使用实际工程路径。
  `packages/core/test/project/package-entries.test.ts` 在全新 Node 进程中分别检查默认与 browser 条件，
  确认公开导出、文件操作与恢复行为，并将 Core 自身的 JS 加载数限制在 16 个以内。
  这只约束构建产物的加载量，实际编辑耗时仍由 `source-daw` 测量。
  [新建工程往返验证](../reports/2026-12-29-starter-roundtrip.md)记录同机交替对照、
  [分项耗时](../../benchmarks/results/2026-12-29-starter-roundtrip.json)和应用包复测范围。
  `@oxitone/protocol` 的运行入口独立打包，`generate` 和 `gen/output` 保持原相对位置。
  验证公开导出、运行时加载数、生成器定位及重新生成的 schema 内容。
  单 Pattern 文档及其 source-session 基准已删除。

- `source-placements` 用 `node packages/cli/bench/source-placements.mjs` 复测目录工程。
  分别把同一个四音符乐句放置 384 次、独立定义 384 份再各放置一次。预热一次，测量五次。
  单列文档首次接受、再次读取可编辑视图、末尾片段改音高到接受的时间。逐个核对所有片段，
  最后保存并重新打开，前 383 个片段不得改变。小样本的 p95 和 p99 都是样本最大值。

- `daw-startup` 在 macOS 上先构建 `pnpm build:daw`，再运行 `node benchmarks/daw-startup.mjs`。
  通过 Launch Services 轮换新建目录、单文件和示例副本。每种预热一次后测六次，计时从启动
  `open` 到 GPUI 确认文档可编辑且原生图版本匹配，同时记录文档桥接和应用退出时间。
  程序每 50 ms 检查状态，测量端每 20 ms 读取日志。采用模拟输出，不播放、不采集屏幕。
  [本轮工作流验证](../reports/2026-12-29-studio-ux.md)和[测量数据](../../benchmarks/results/2026-12-29-studio-ux.json)
  包含启动、编辑、文件树、Tape 卷盘和模拟回调的独立结果。

- `source-writing`：`pnpm --filter @oxitone/cli build && node packages/cli/bench/source-writing.mjs`。
  100/1000 音符的 sparse edit 文本补丁、含 import 的拆散和 literal 回写；3 次预热、20 次
  测量。包含 TS 解析/局部符号绑定/打印与 Pattern 校验，不包含文件发布、用户 TS 执行或音频。

- `effect-order`：先 build CLI，运行 `node packages/cli/bench/effect-order.mjs`。
  100 notes/2 placements/2 delays，5 次预热、40 次排序事务；报告 p50/p95/p99 和全部样本。
  内部 `oxitone.source.timing` diagnostics channel 仅在订阅时测量，发布 phase/耗时，
  不含源码、路径或插件值。分段涵盖 AST writing、所有 read validation 的累计耗时、bundle、
  disposable worker、native validation 与总事务；嵌套阶段不可重复相加。此基准验证控制延迟，
  不打开设备，不测 DSP/callback/xrun。记录 Node compile-cache 是否启用；采样期间禁止 build、
  包管理器或并行测试改变读集、占用 CPU。需同时跑 source-daw，覆盖累计编辑后的排序。

- `source-authoring`：`pnpm --filter @oxitone/core build && node packages/core/bench/source-authoring.mjs`。
  1k/100k 音符的单音与 128 音集合 edit、JSON DAG 重建；3 次预热、20 次测量，报告
  authoring p50/p95/p99 和包含 GC 的 heap net delta（非峰值）。没有设备、DSP 或 callback。

- `song-profile`：离线处理实际导出的 demo snapshot 与 hash-pinned 本地鼓机注册，
  不创建音频设备。命令 `cargo run --release -p oxitone-bench --bin song-profile --
target/examples/after-the-horizon/after-the-horizon.snapshot.json
target/examples/after-the-horizon/drums.json 24 80`。每个零基 bar seek 后预热 128 blocks，
  测 4000 blocks 的整图 process p95/p99/max、deadline exceedances 和插件 faults。
  使用工程自身 sample rate/block size，包含 DSP/automation/PDC，排除文件写入与
  compile；callback、CPU utilization、xrun 未测，不代替设备或 render-ahead 验收。

- `effects/electronic`: 40 种内置中的电子制作/动态/母带效果，48 kHz/stereo/128 frames，
  continuous tone 与反复衰减语料；Criterion 测平均 DSP 成本。
  `cargo run --release -p oxitone-bench --bin effects-profile` 另测全部 40 种效果及
  262144-frame stereo IR：128 blocks 预热、3000 blocks 计时，包含 256-frame FFT
  分区的计算峰值，报告 process p95/p99/max。它是离线逐插件耗时，callback/设备/
  CPU utilization/xrun 未测记 null；不能替代整图或实时 callback 验收。

- `instruments/synth_motion`: 48 kHz/stereo/128 frames、8/32 个持续声部；default patch
  对比 full patch（A 7/B 3 unison、morph、sub/noise、五条 LFO 路由）。波表/声部起音
  在计时外准备，测试持续有声 process。`cargo bench -p oxitone-bench --bench synth_motion`。
  `layers` 为 7/3/3 unison、FM/warp、双滤波器和两条节拍曲线，分别测 1×、2×、4×。
  `hybrid` 在 1× 叠加单声粒子、频谱重合成与波表三路，使用双总线和键位相关 LFO。
  波表读取的固定工作量对照见 [八点读取与修圆 warp](../../benchmarks/results/2027-01-01-oscillator-reads.json)：
  高负载机器上墙钟 Criterion 不可用，改为同一和弦 2500 块，取每块退休指令数与最快单块耗时，前后版本交替运行。
  控制值过渡、全频段波表库与导入音频读取的精度和耗时见 [合成器精度](../../benchmarks/results/2027-01-01-synth-accuracy.json)。
  非线性滤波与 Warmth 从 2x 升至 4x 的混叠与耗时见 [效果器过采样](../../benchmarks/results/2027-01-01-effect-oversampling.json)。
  `node examples/offline/src/instruments/performance-bank.ts` 与 `node scripts/smoke/instruments/genre-parity.mjs --performance`
  逐帧比较五个演奏预设。另记录 [两轮耗时和模拟播放](../../benchmarks/results/2026-12-15-performance-bank.json)。
  另以 `node examples/offline/src/instruments/genre-bank.ts` 与 `node scripts/smoke/instruments/genre-parity.mjs`
  检查 154 个风格音色的文件往返、真峰值、响度、单声道折叠与完整浮点 PCM 跨端差异。
  原始 16 个音色用参数 `essentials` 渲染，`--essentials` 验证。独立的 VST3 对照与
  [复测方法](../../examples/offline/docs/VITAL-AB.md) 记录同谱、固定增益响度匹配、频谱与包络差异。
  [九包测量](../../benchmarks/results/2026-12-15-club.json) 覆盖 170 个预设。
  [Club 试听](../../examples/offline/docs/CLUB-BANK.md) 对比 34 段外部预览及同谱的四组改版和弦。
  早期的[工厂包审计](../../benchmarks/results/2026-12-15-factory.json) 记录全库结果及有并发负载时
  32 音符 4× layers 超出 128 帧预算的两轮数据。8 轨模拟结果单列。
  Criterion 记录平均处理时间；不是设备 callback，callback p95/p99、CPU 占用与 xrun 记 null。

- `compile/validate`: snapshot 大小、节点数、compile latency、峰值内存。
- `transport/schedule`: tempo changes、loop boundaries、automation density 下每 block event 数和调度时间。
- `automation/evaluate`: gate、polyline、sine/cos、triangle/saw、chance 在 control-rate/audio-rate 下的 evaluator 成本；记录 source 节点数、chance rate、每 block 求值次数和 PRNG 状态开销。
- `dsp/*`: oscillator、envelope、biquad、FFT/EQ、reverb、resampler 的 samples/sec。
- `mixer/routing`: bus 数、send 数、sidechain detector 和 meter 成本。
- `render/realtime`: callback wall time 分布（p50/p95/p99/max）、miss count、xrun count。
- `render/worker`: render worker 单 block 耗时分布、ring 深度扫描（2/4/8 blocks）、注入人工调度抖动（模拟抢占）时平均负载 < 70% 预算下 underrun 必须为 0。
- `render/offline`: render ratio、WAV writer throughput、peak memory。
  `loop_boundary_16tracks` 每次渲染 128 帧，随后在同一次调用中跳回起点。
  固定 16 轨波表、每轨 EQ、8 条自动化及共享混响和延迟返回，单独核对回绕成本。
  再用 `realtime-soak --simulated-rate 44100 --tracks 16 --metronome` 检查完整
  16 秒循环，区分高频重置和实际循环间隔下的欠载。
- `plugin/c_abi_gain`: 真实 C 动态库在 48 kHz、64/128/256 frames 的实例适配成本，包含参数事件转换和非有限输出检查；不代替 realtime soak。
- `plugin/drums_native_entry`: 自带 drum cdylib 的同一 C 函数表静态链接测量，48 kHz、
  stereo、64/128/256 frames、四声部，每 8 blocks 重触发，decay=1、velocity=0.8。
  包括参数/note dispatch 与原生合成；不包含动态宿主适配器、整图或设备。
  `cargo bench -p oxitone-example-drums --bench process`；callback/xrun 记 null。
- `napi/command`: compile/transport command 往返延迟，不能用于 callback。
- `preview/plugin_layout`: release viewer 测试 harness，8 / 256 controls；100 次预热、1000 次
  控制线程解析/校验，记录 median/p95/p99。命令：`cargo test --release -p oxitone-preview
benchmark_layout_validation -- --ignored --nocapture`；包括 JSON 克隆/预算检查/descriptor
  绑定，不包含 GPUI 排版/绘制、设备、callback 或 DSP，未测指标记 null。
- `samples/inspect`: 控制线程的文件读取、SHA-256、解码、降混和 PCM 释放耗时；使用
  48 kHz stereo 的 1 秒 PCM16 / 10 秒 float32 WAV，固定 440 Hz 正弦。Criterion
  重复读取同一文件，代表 warm filesystem cache；不含 N-API、TS 或 prepare 的 SRC/编辑。
  此场景不使用音频设备、voice 或 callback，p95/p99 callback 与 xruns 记 null。
- `samples/playback`: 48 kHz/stereo/128 frames，单个 clip reset 后输出首个 block。
  `repitch_reset_128` 使用 rate 2，`stretch_reset_128` 使用 WSOLA ratio 0.5；样本为
  440 Hz、幅度 0.5 的一秒正弦，素材与 player 在测量外创建。覆盖启动和 reset 的
  RT 路径成本，仍不代替真实 callback/worker soak。
  `track_repitch_reset_128` / `track_stretch_reset_128` 在相同素材上测完整 ClipNode
  reset + 首块，Track BPM 120、全局 BPM 240、局部 duration 1 beat；包含窗口门控、
  局部 tempo 因子计算和 player 输出。未测真实设备 callback、CPU 利用率或 xrun。
- `instruments/slicer_tempo`: 48 kHz/128 frames、mono 440 Hz 一秒素材、单 slice/voice、
  Project BPM 90→153 的 linear ramp。完整 Channel/Master 路径（关闭保护 limiter）；
  测 reset + 首块，以及每 180 blocks 重触发的持续有声处理；不包含资产加载。
  此处是内存渲染 microbench，callback、设备、CPU 利用率与 xrun 记 null。
- `instruments/multisampler_39_regions_32_voices`: 48 kHz/stereo/128 frames，13 key zones × 3 dynamics，
  32 个不同音高声部使用 mono 440 Hz 一秒素材，力度 0.3/0.6/0.9。测 reset + 32 note-on + 首块，以及
  每 120 blocks 重触发的持续有声处理。资产/查表在计时前准备；不含 mixer、N-API、I/O 或设备。
  命令 `cargo bench -p oxitone-bench --bench multisampler`；callback p95/p99、CPU 利用率与 xrun 记 null。
- `instruments/additive_8_voices_64_partials`: 48 kHz/stereo/128 frames，8 个音高声部 × 64 分音、formant 塑形、shimmer/spread 与 `harmonicDecay=0.4`。测 `reset_first_128` 与 `sounding_128`（每 120 blocks 重触发）；
  命令 `cargo bench -p oxitone-bench --bench additive`（2026-12-02 于 Apple M5 Max / macOS 27.2.1 / `rustc 1.100.0` release bench，
  warmup 1 s、30 Criterion samples：`reset_first_128` `[122.28 µs, 122.44 µs, 122.63 µs]`，`sounding_128` `[143.67 µs, 143.86 µs, 144.08 µs]`）；
  callback p95/p99、CPU 利用率与 xrun 记 null。
- `instruments/noise_8_voices_filtered`: 48 kHz/stereo/128 frames，8 个滤波粉红 stereo 噪声声部（`color=1` pink、`density=0.9`、`width=1.0`、`lfo.cutoff=12`）。测 `reset_first_128` 与 `sounding_128`（每 120 blocks 重触发）；
  命令 `cargo bench -p oxitone-bench --bench noise`（2026-12-02 于 Apple M5 Max / macOS 27.2.1 / `rustc 1.100.0` release bench，
  warmup 1 s、30 Criterion samples：`reset_first_128` `[12.014 µs, 12.038 µs, 12.083 µs]`，`sounding_128` `[12.180 µs, 12.192 µs, 12.207 µs]`）；
  callback p95/p99、CPU 利用率与 xrun 记 null。
- `instruments/noise_8_voices_motion` 在上述粉红噪声场景叠加 150 Hz 低切、1 拍降到 380 Hz 的扫频
  和三路随机漂移。2026-12-15 在 Apple M5 Max、macOS 27.2.1、rustc 1.100.0、LLVM 23.1.6
  运行 `cargo bench -p oxitone-bench --bench noise -- --warm-up-time 1 --measurement-time 3 --sample-size 30`。
  同轮 filtered 起音/持续估计 16.489/14.713 µs，motion 为 23.146/20.393 µs。
  另运行 `node scripts/smoke/instruments/noise-bank.mjs --simulated`，模拟立体声输出 48 kHz、128 帧、4 块预渲染，
  8 声部白噪声扫频及漂移，128→100 BPM 循环。10 秒共 3738 块，渲染线程 p95/p99 均为
  65.536 µs（直方图），engineLoad EMA 1.92%，0 xrun、0 deadline miss。硬件回调时间和系统 CPU 占用未测。
- `instruments/drumkit_16_pads_16_voices`: 48 kHz/stereo/128 frames，16 个 pad 区域（含 choke group 与单 pad 声像）、
  16 个同时发声声部使用 mono 180 Hz 一秒素材，力度 0.85、`tone=0.2`、`decay=0.7`。测 `reset_first_128`（reset + 16 note-on + 首块）与
  `sounding_128`（每 120 blocks 重触发的持续有声处理）；资产/查表在计时前准备，不含 mixer、N-API、I/O 或设备。
  命令 `cargo bench -p oxitone-bench --bench drumkit`（2026-12-02 于 Apple M5 Max / macOS 27.2.1 / `rustc 1.100.0` release bench，
  warmup 3 s、100 Criterion samples：`reset_first_128` 中位 `561.29 µs` `[560.81 µs, 562.12 µs]`，`sounding_128` 中位 `482.34 µs` `[479.17 µs, 485.08 µs]`）；
  callback p95/p99、CPU 利用率与 xrun 记 null。

`dsp/*` benchmark 必须包含 denormal 语料（衰减中的滤波器/混响尾部），验证 FTZ/DAZ 与 denormal-safe 实现没有性能悬崖。
`dsp/biquad` 的 4,096 帧输入前半段从 1 衰减至最小正的 float32 正规数，后半段按位构造
2,048 个非零次正规数，末尾位模式为 1。用实时线程的 FTZ/DAZ 设置测两种滤波器状态，
并按位核对输入和清零数量。`dsp/denormal` 中混响的持续噪声、脉冲后静音和全次正规输入
分开测量，静音时内部状态可能已经归零。旧衰减信号只到约 −600 dBFS，尚未越过
float32 次正规数边界。更换语料的项目使用新基准名，避免沿用旧结果做性能对比。

模拟 worker 的 `JitterConfig` 注入隔离的调度暂停：仅在 ring 已恢复完整可用
horizon 后按 probability 决定是否暂停，并避免连续 block 暂停。恢复阶段不继续
注入，否则会把“可由 horizon 吸收的单次暂停”变为多个暂停累积的持续过载。
长于 horizon 的单次暂停仍由 extreme-jitter 测试验证 underrun 和 transport 连续性。

使用 Criterion 或等价 Rust harness；microbench 固定 seed 与输入 buffer，并包含 warmup。Realtime benchmark 采用独立高优先级线程、真实 block size 和预热后的 graph，禁止用仅测函数调用的 microbench 代替。realtime-soak 会循环完整 timeline，避免长测试在内容结束后只测静音；可用 `--plugin PATH --plugin-manifest PATH` 给每个 channel 添加已信任的动态效果器，并记录 hash 与 fault 数。

`realtime-soak --simulated` 模拟与工程相同的设备采样率。`--simulated-rate 44100`
直接选择模拟输出并指定设备 Hz，单独使用或与 `--simulated` 组合均不枚举或打开设备。
允许 8000 至 384000 Hz 的有限数值，保留小数部分。工程仍按 48000 Hz 运行。
JSON 的 `config.sampleRate` 是工程时钟，`config.simulatedSampleRate` 是模拟设备时钟。
同时从运行中的会话读取 `latency.projectSampleRate` 与 `latency.deviceSampleRate`。
前者始终为工程采样率，后者为协商后的输出采样率，单位为 Hz，保留小数。
延迟分项以工程帧计，ring 占用以设备帧计。跨采样率长测使用
`cargo run -p oxitone-bench --release --bin realtime-soak -- --simulated-rate 44100 --seconds 600 --tracks 16 --metronome`。

`--render-ahead-blocks N` 采用 SDK 的 2 至 16 块范围和默认值 4，JSON 从实际配置读取
`config.renderAheadBlocks`。比较不同深度时同时检查 `latency.breakdown.ring`、欠载
次数和超时块数。`--jitter 0.01:6:31` 在缓冲写满后以给定概率、最大额外周期和
种子模拟生产者停顿，须与 `--simulated` 或 `--simulated-rate` 一起使用。停顿发生在
处理块计时之外，超时块数为零也可能欠载。最后一轮采样不再额外等待完整轮询周期，
事件与计数取自同一次诊断快照。

`realtime-soak --simulated --metronome` 预先合成 click buffer，播放期间每 250 ms
通过有界命令队列切换节拍器，JSON 记录开关次数。blockTimeNs 是 buffered worker 的
对数直方图上界，不是 HAL callback 时间；模拟输出不代表物理设备或发布 soak 验收。

## 回归策略

`cargo bench -p oxitone-bench --bench synth_motion --bench electronic_effects`
新增电子合成/效果器内存基准：48 kHz、stereo、128 frames。Synth 8/32 个声部，
default/full/electronic 三种配置；electronic 含 A/B octave、非正弦 Sub、bank/warp、
FM、曲线包络及两条矩阵路由。Effects 单独测 distortion/multiband/delay 的连续
1 kHz 输入和反复衰减至 subnormal 的语料，保持相同 buffer/event storage。
此为 DSP microbench，device、CPU utilization、callback p95/p99、xruns 未测记 null；
不能冒充系统输出或 soak 验收。全曲另测 native/Wasm PCM parity、process timings 和内存。
`OXITONE_WASM_PROFILE_BARS=40,48,56 pnpm example:horizon:wasm` 在第一个 Drop 外
增加三个零基小节。每处预热 200 块、记录 4000 块的墙钟时间和可用时的线程 CPU 时间，
检查处理期内存、分配和释放计数稳定。两端都必须是相同长度、相同采样率的双声道 PCM24。
全曲按声道计算误差，最大绝对差值小于 0.0002，信号与差值能量比至少 100 dB。
差值全零时报告比值为 null。

完整工程可另做 SIMD128 与标量版逐样本测试。先以 `pnpm build:wasm` 生成默认产物，
再独立构建标量版，避免覆盖默认文件。两个版本使用相同的输入和预热方法，测试四个
起点的 4000 个块，每块轮换计算顺序。比较 4,096,000 个 float32 数值，要求全部有限且
相等，记录每版 Wasm 线性内存大小、均值、p95、p99 和超预算块数。可追加第三个历史版本路径
仅用于计时。计时优先使用线程 CPU，不支持时使用墙钟，结果包含计时源和各产物哈希。

```sh
OXITONE_WASM_SIMD=0 node scripts/build-wasm.mjs --full --out target/oxitone-scalar.wasm
node benchmarks/wasm-playback.mjs target/oxitone-scalar.wasm
```

[After the Horizon 尾奏与混音效果器基准](../../benchmarks/results/2026-12-12-horizon-exit.json)
记录重编前、仅重编、重编并更换 DSP 的三份渲染。对同一份新编曲快照运行
`song-profile`（零基小节 24、40、72、88、94、96、104），用 `effects-profile`
测量 40 种默认效果和长 IR。每个效果先预热 128 blocks，再计时 3000 blocks。
默认 EQ 为平直响应，实际增益和扫频另由整图覆盖。记录原生与 Wasm 离线
处理时间和 PCM 差异，设备回调、CPU 占用与 xruns 未测。

[After the Horizon 合成器与混音基准](../../benchmarks/results/2026-12-12-horizon-synth.json)
另含 `additive` 和 `noise` 的起音与持续声部对照。用同一份最终 snapshot 运行
两个版本的 `song-profile`，从零基小节 24、72、80、88 各预热 128 blocks，
测量 4000 blocks，分别报告整图处理 p95/p99 和超时次数。独立 OXP 导出负责
音质和混音验收。计时图使用内置 Rust 插件与单独注册的 Circuit。

`cargo bench -p oxitone-bench --bench insert_automation` 覆盖 insert 参数路径：
48 kHz / 128 frames，1 wavetable Track，3 mixer buses（含 Master），4 utility
inserts 和 4 条 polarity gate lanes（period 0.01 beat、duty 0.5、seed 7）。
分别测整图 compile/销毁、Master insert 参数解析、持续循环 [0,96000) frame
的内存 block render（含 Master limiter）。首个归档使用 1 s 预热、每场景 3 s
测量、30 个 Criterion samples。设备、CPU 使用率、callback p95/p99 和 xrun
未测，记 null；此 microbench 不代替 worker/callback soak。

`insert/recording_layers` 在 typed 场景的每个 target 增加 priority=1、constant=0.75
的 Playlist lane，clip 为 [0.01,0.81) beat。原 4 条 gate lanes 保留；另外测 compile
和 render_128。它与原场景负载不同，单独归档，不能拿两者差值当作同代码性能回退。

`node benchmarks/project-files.mjs` 测项目文件保存/加载：native 先生成 48 kHz stereo
一秒 float32 音源素材，测量外完成准备；预热 5 次，测量 30 次已有内容寻址资产的
重复 save 和 load（包含 SHA-256、canonical manifest、fsync）。记录 median/p95/p99
I/O 耗时；不测 callback 或 xrun，不用于实时验收。

`node benchmarks/project-restore.mjs` 测 `Project.fromSnapshot(...).snapshot()`：32 Tracks、
32 Channels/Patterns、每 Pattern 64 notes、32 lanes、3 buses/1 send，固定 seed 42。
预热 20 次、测量 100 次，归档 median/p95/p99 和原始样本。包括 TS schema、归属校验、
builder 恢复与快照生成；不含 native compile、素材 I/O、设备或 DSP，不作为 callback 验收。

`node benchmarks/playlist-scroll.mjs [--debug] [--full]` 测 Preview 编排区滚动帧耗时。默认采用
实际启动布局，`--full` 在两档编排测试中收起下方停靠区以覆盖更多轨道。报告区分这两种状态。
密集短循环场景使用 32 Tracks、
4 Channels、1348 个 PatternClip（28 条 Track 各 48 个两小节循环，4 条各一个 96 小节循环，
每 Pattern 16 notes），1440×920 窗口；`--long` 改为 16 Tracks、76 个 clip：1 小节 Pattern 循环 256 次、
64 小节 2048 notes 的 Pattern 循环 4 次、单个 256 小节 4096 notes 的 Pattern 与 16 小节 clip，覆盖长 Pattern 与长循环。先编译对应 profile 的 viewer bundle 与 CLI；
`OXITONE_PREVIEW_CAPTURE_SCROLL=1` 在适配缩放和 16 px/beat 下各预热 4 帧、测 120 帧，随后在停靠钢琴窗
中以 48 px/beat 横向扫过音符最多的 Pattern 再测 120 帧（`view=piano`），
每帧设置滚动位置后计时一次同步 NSView 重绘（含 render/layout/paint/Metal 提交），帧间等待
12 ms。归档 mean/p50/p95/p99/max；使用 simulated sink，不测 callback 或 xrun。

主分支保存每个场景的 JSON baseline。p95/p99 超过 baseline 10%、peak memory 超过 15%、render ratio 下降超过 10% 或出现任何 xrun 时 CI 失败；硬件噪声较大时允许人工批准并记录原因。golden WAV 使用 SHA-256 加上 peak/RMS/true-peak 摘要，浮点比较需声明容差。

## 诊断

回调和生产者使用原子计数与有界事件队列。render worker 额外维护 `engineLoad`
（block 耗时 / deadline 的 EMA）和 ring occupancy 水位。控制线程定期采样并输出
结构化 JSON。性能日志不能使用每 block 一条日志的方式。

`cargo test -p oxitone-render --lib realtime::session::underrun` 验证欠载时保留
已读 PCM、只补齐缺少的设备帧、多声道计数、事件队列满和换图后的通道提示。
诊断日志按设备时钟换算补零时长。遇到队列丢弃时，已记录的事件可能不全。

worker 的处理时间直方图按纳秒的 2 次幂分桶。百分位和最大值返回所在桶的
上界。相同计时器刻度产生的 0 ns 与 1 ns 同属第一桶，上界 2 ns；没有样本时返回 0。
超出期限次数直接按实测值比较，不从直方图推导。

## Profiling 和验收

开发阶段使用 Instruments Time Profiler、Audio Unit/ CoreAudio diagnostics 和 `cargo flamegraph`（离线）。发布前至少进行 10 分钟实时测试、重复 seek/loop 测试、设备切换测试和 60 分钟 soak；报告必须归档到 `benchmarks/results/<date>-<machine>.json`，不提交大型音频产物。
