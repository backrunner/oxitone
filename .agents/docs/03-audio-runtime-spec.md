# Oxitone 音频运行时规格

Engine 1.7 MIDI 图在隔离后台按 Channel 依赖拓扑执行 instrument → clip → inserts → MIDI 分发，
同段交付，无额外 block 延迟。每个 clip 只推进一次；临时 PCM 与 MIDI 队列控制期预分配。
音频求和仍按 Channel ID，不因拓扑排序改变浮点求和顺序。无路由工程保持原来的批量处理路径。
输入事件上限 256（含去重后的参数、乐谱音符与路由 MIDI），输出每实例上限 256；溢出失败，
不丢最早事件。seek/loop/reset 清空输入输出暂存；失败时整块静音并停止 transport，
同时重置 MIDI 图的处理状态，防止未执行目标保留已排入的事件并在恢复后重放。

Engine 1.6 的 Mixer 辅助输入先做 bus 入口 PDC，再补偿目标 insert 前面的串行延迟；
广播侧链也遵守该规则。辅助输出先补偿其后的串行延迟，再按所属 bus 总延迟参与
下游路由 PDC。直接 Channel 输入补偿目标 Mixer 的入口延迟，不能绕过上游最大路径。
所有缓冲和 delay line 在 compile/prepare 预分配；辅助路径只用于隔离执行图。
Mixer stem 包含所属实例直接送往 Master 的辅助输出，tap 位于 Master inserts/fader 前。

Engine 1.4 的辅助输出在同一乐器处理后复制到预分配的 route buffers；主输出保持插入链，
辅助输出共用轨道增益/门控后各自执行 PDC。Mixer 输入按 Channel ID 再按物理输出索引
稳定求和。辅助输出能力只允许显式 isolated executor；hard realtime graph 在 compile
阶段拒绝，设备 callback 仍仅消费完成的 PCM。协议与验证见 [24](24-vst3-sdk.md)。

共享运行时另有 import-free Wasm host，使用相同 RenderGraph/process 和内存 WAV sink。
Web Audio 的 Rust Worker 产出 PCM，AudioWorklet 只搬运共享 ring 数据；此宿主的边界、
flush/underrun、内存上限和普通编译失败保留旧图语义见 `12-wasm-web-audio.md`。
不把浏览器设备适配、GPUI 或任意 Mach-O dylib 称为 Wasm DSP 能力。

自动测试不能打开系统输出设备。N-API 的 audioBackend=simulated 显式选择现有模拟 sink，
Web Audio 测试强制 sinkId:{type:'none'} 并校验可用性；保留真实 DSP/PCM 验证，不播放扬声器。

## 时间和调度

Rust 将 tempo map 编译成可查询的 beat <-> sample-frame segments。使用 64-bit sample frames 和 64-bit fixed/rational beat，禁止用累计 f32 seconds 作为 transport 游标。每个 audio block 计算 `[frameStart, frameEnd)`，调度该区间内的 note-on、note-off、parameter、transport 事件；事件按 frame、优先级（stop/note-off/param/note-on）、序号排序。

**变速 tempo 的数学定义**：设 segment 起点 beat `x0`、BPM `b0`，下一 segment 起点 `x1`、BPM `b1`，`L = x1 - x0`、`u = (x - x0)/L ∈ [0, 1)`：

- `step`：`bpm(x) = b0`；`seconds(x) = 60·(x - x0)/b0`。
- `linear`：`bpm(x) = b0 + (b1 - b0)·u`；`seconds(x) = 60L/(b1 - b0) · ln(bpm(x)/b0)`（`b1 == b0` 时退化为 step）。
- `exponential`：`bpm(x) = b0 · (b1/b0)^u`；`seconds(x) = 60L/(b0·ln(b1/b0)) · (1 − b0/bpm(x))`。

三种 curve 的 beat→seconds 和 seconds→beat 都是闭式解，两个方向都必须实现且单调可逆。实现规则：编译时预计算每个 segment 边界的累计 f64 seconds；查询时定位 segment、用闭式局部积分加边界累计值，乘 sampleRate 后统一 round-half-up 到 `u64` frame；禁止逐 block 累加秒数。同一 beat 的所有查询路径（事件调度、timecode 显示、offline render、MIDI tick 换算）必须得到同一 frame。校验错误码：`TempoRange`（BPM 越出 20..999 或非有限）、`TempoMapOrder`（startBeat 非严格递增、首段不在 beat 0 或 segment 重叠）。

**Tempo automation 烘焙**：snapshot 含 tempo lane 时，compiler 先求有效 `bpm(t)`（lane 输出 0..1 经 log 映射到 20..999），再烘焙为分段线性 bpm 表：

- 采样网格为固定有理数 1/64 beat，并叠加 lane 的全部不连续点（curve 控制点、gate/square 边界、loop 边界）作为额外汇段边界，保证跳变落在精确 frame。对值发生实质跳变（|Δ| > 1e-3）的不连续点，烘焙器在其前 ε = 1/65536 beat 处额外插入一个左极限探针边界：探针段以 `step` 保持跳前值，跳变本身成为边界上的精确阶跃；连续控制点（斜率连续）不插入探针，避免虚增段数。
- 每段用前述 `linear` 闭式积分；分段线性逼近的计时误差随网格密度二次收敛，golden 测试声明容差并覆盖 1/64 网格的最坏情况。
- 恰好位于烘焙终点的阶跃仍是阶跃，不会把终点前的最后一格变成 ramp。
- 烘焙范围覆盖 Project timeline 全长加 `tailSeconds`；分段总数上限 65_536，超出报 `TempoMapComplexity`。
- source transport-invariant 意味着该表与 seek/loop/pause 无关，播放期间不重建。

在 tempo change、pattern loop、automation loop 的边界，事件必须落在精确的 sample frame。跨 block 的事件存入预分配 event ring；不得因为 block 边界重新分配或丢失事件。

Channel 的 `swing` 在 beat 域作用于 note 事件调度：以 1/16（0.25 beat）为网格，落在弱位（网格奇数位）的 note 后移 `swing × 0.125 beat`；swing 可自动化（control-rate，逐事件读取当前值），只影响 note 事件，不影响 sample clip 和 automation 求值，也不参与 PDC。

Automation source AST 在 compile 阶段转换为固定 evaluator。`gate`、waveforms 和 polyline 不分配；`chance` 使用 versioned `pcg32` 和预分配状态，不能调用系统随机源。对 control-rate target，每 block 最多求值一次；对 audio-rate target，evaluator 在既定 SIMD/scalar 路径中逐 sample 求值。source 深度、节点数、chance rate 和 audio-rate source 数量超过预算时，validator 必须返回稳定错误码。

## Realtime callback 不变量

Track 静态 tempo 由 Rust `TrackClock` 在控制线程解析：局部拍位转换为绝对秒，
音频 round-half-up 到 frame，MIDI 经有效 Project clock 逆变换到 beat/tick。
loop/last 先在局部拍域裁剪；图的 content end 转换到 Project beat。tempo lane 与
Playlist tempo clips 的烘焙范围通过增量积分估计秒域时间跨度，避免长时长低 BPM 场景受 999 BPM 固定乘数虚增段数。
`CompiledTempoMap` 预计算 `TempoCurve::Step` 跳变帧，渲染循环自动在 `step_frames` 切分处理段，确保跨块/块中 tempo 跳变精确生效。
beat-locked 效果器（`AutoPan`、`Compressor`、`Limiter`）在变速或非零 seek 时由宿主供给带 lookahead 补偿的传输 beat 窗口以同步相位；在 beat 0 起的单段恒定 tempo 连续渲染沿用 `rateSeconds` 路径以保证逐样本一致。`Delay` 支持最高 24 s（适配低 BPM 节拍同步）并在初始化/`reset` 后瞬时对齐首段延迟。`swing` 调度保持同块 `NoteOn`/`NoteOff` 顺序并夹紧重叠延音。

`process_block` 及其所有直接调用必须：

- 不分配/释放 heap，不获取 mutex/RwLock，不等待条件变量，不进行文件、网络、系统调用或 N-API。
- 不解析 JSON、不格式化日志、不读取环境变量/时钟、不使用不可预测的 lazy initialization。
- 只使用 prepare 阶段创建的缓冲区、DSP 状态和插件指针。参数通过 lock-free queue 或 atomic snapshot 传入。
- 处理固定 channel count/block size；不支持时由 adapter 在 callback 外做转换。
- 在检测到内部异常时输出静音并设置 atomic fault flag；callback 不 panic/throw。

Rust 可用 `#[deny(unsafe_op_in_unsafe_fn)]` 和 clippy lint 约束；任何 `unsafe` 必须局部、注释不变量并有测试。

## RenderGraph 生命周期

VST3 的常驻宿主通过独立 helper 与有界原生队列接入乐器、轨道 insert 和 bus insert，
见 `24-vst3-sdk.md`。执行入口明确区分：`process_block` 保持上述 hard-realtime 不变量；
`process_isolated_block` 仅供 buffered render worker 使用；`process_offline_block` 仅供
离线导出使用。后两者通过 sealed execution dispatch 复用事件、DSP、路由和 PDC 顺序，
允许后台等待 helper 的有界结果。HAL callback 始终只拷贝 ring PCM；任何执行域都不调用 JS。

图中有隔离插件时初次 direct 请求回落 buffered，并报告 ModeFallback；已经在 direct
session 中更新为隔离图时拒绝候选，调用方须以 buffered 模式重新 compile。直接对隔离图
调用 `process_block` 会静音并锁存 fault，不启动进程、不阻塞。离线处理失败返回稳定错误；
后台处理失败清空整个当前输出块、停止 transport 并发出诊断，避免重放旧 PCM。

每段以真实 project frame/beat、连续帧、当前 tempo 和原始拍号（如 6/8）设置 ProcessContext。
seek/loop 的 `reset` 只设置标志；下次隔离执行把 reset 与目标位置、事件和 PCM 放入同一
请求，helper 先执行 VST3 标准 setProcessing(false/true)，再处理该段。保留参数、component
激活状态与资源，不重新加载模块或启动进程。合规插件应清空 voices/delay；非合规插件的
内部重置行为不由宿主保证。只有显式故障恢复或执行模式变化才重建 helper，恢复最初
configuration 与最新参数。latency 改变要求重新编译图，不能沿用错误的 PDC。

图内 PDC 只使用插件固有 latency；IPC 等待的墙钟时间计入后台 block 耗时，ring 延迟通过
OutputLatency 单独报告。独立 SDK 的 ScheduledPort/Controller/AudioSlot 保留原来的显式
固定帧缓冲语义；它们不是此后台图执行器使用的调度器，不额外叠加两块音频延迟。

1. TS 提交 snapshot/revision。
2. Rust validator 检查 IDs、类型、路由 DAG、参数、资源引用和能力。
3. compiler 在控制线程加载/解码 sample、prepare 插件、建立拓扑和预分配池。
4. 新图在 block boundary 原子发布；旧图进入 deferred reclamation，直到没有 callback 使用。
5. compile error 不替换当前可播放图；返回稳定 error code/path。

当前实现：换图和设备链替换使用预分配的回收队列；只有控制线程销毁旧实例、
缓冲和库。回收队列满时实时端延后消费命令，控制命令队列满报 RealtimeFault。
shutdown 使用独立 atomic 标志，不依赖队列空位。实时 session 内禁止改变
sampleRate/blockSize；新图通过 seek 对齐游标并保留 automation origin/loop iteration。
旧图的尾音不会跨换图延续。

N-API compile 在首次 play 前也保留旧图的 frame cursor、state 和 loop；Session 已开始
实时播放时沿用 worker 换图路径。timecode seconds 在控制线程按实际编译采样率转换，
必须先检查有限、非负和 u64 frame 可表示范围，再进行 round-half-up；无效输入不取走
engine 持有的图、不启动设备。新查询不增加 callback 工作。

Graph 节点包括 instrument、sample player、effect、mixer bus、meter 和 output sink。节点不通过全局单例互相查找，依赖在编译时以索引/句柄解析。

实时参数队列在控制线程预分配，每次提交先为该图预留一个事件位置。等待 worker
接收的命令和已按帧排序的未来事件共用容量。发送失败、事件失效或执行后返还位置。
切图命令和生产者切换在控制线程串行发布。回调只读取有界消息并操作原子计数，
禁止在回调内扩容、销毁旧图或等待生产者。Direct 和 buffered 两种执行模式都要
激活当前图的插件控制对象，并在替换时撤销旧对象。

## DSP 处理顺序

Wavetable 的 A/B/C 各支持六种 source cycle（sine/saw/square/triangle/organ/glass，均由解析谐波级数零直流合成；默认 `spectral_warp` 八帧库同样逐谐波带限），
prepare 在控制线程构造并共享同采样率 mip tables。mip 每八度三级（共 31 级），每级保留的谐波数为
上一级的 2^(−1/3)，谐波数相同的相邻级共用一张表，奇偶周期降采样保持精确周期长度并在相邻 mip 边界做分数交叉淡化；读取时综合调制后的有效音高比与 `warp`/`warp2`/FM 深度选取最高谐波仍低于 Nyquist 的第一级。生成偶数长度波表时，Nyquist 频点只计一次。
每个周期带 3+4 个保护样本，读取不回绕。谐波靠近表分辨率的周期（两点插值镜像能量高于 −90 dB，主要是低音区的明亮波形）
改用 8 点 7 阶 Lagrange 读取：512 个分数位置的权重表在控制线程生成并全局共享（16 KB），固定四路求和顺序；
其余周期保留两点读取。按周期在 prepare 时选定，C2 锯齿的总误差由 −53 dB 降至 −93 dB。
Wavetable、Additive、Noise、`SampleVoice` 与 `example.drums` 在复音声部抢占或重触发活动声部时应用 1.5 ms 线性交叉淡化防爆音（空闲槽位起音零淡入损耗）。
Wavetable 与 Noise 使用双精度梯形积分状态变量滤波器，更新截止频率和 Q 时保留积分状态。
`resonance` 0…1 经 `oxitone_dsp::biquad::resonance_q` 映射为 Q 0.707…10，0 对应 Butterworth。position 在相同 phase/mip 读取
source 与 morph target 后线性插值，只前进一次 f64 phase；position=0 走旧读取路径。
unison start phase/spread 在新声部起音时应用，不在 callback 构造波表。
确定性 xorshift32 noise 进入滤波器，可选六种波形的 Sub 位于滤波器后、amp/velocity 前；
noise seed 随 note pitch 重置，seek/reset 重建固定声部状态而不分配。
Wavetable 的声部池按分配记录区分使用过和仍在初始状态的槽位。每次跳转都要重置已分配过的
声部，包括音符释放后回收的声部，清除分配顺序并保留启动前准备的读头存储。
未分配过的槽位保持 prepare 时的状态。
带 PCM 的振荡器在编译阶段完成周期分析、短时频谱或粒子带限表准备。每个 unison
独占预分配的相位与游标，seek 时保留容器并在下一次起音前重置。琶音器在宿主帧计时，
只将渲染区间按内部过采样倍数扩展。MIDI 暂存、声部通道路由和 insert 宏事件复用固定容量。

波表由 `oxitone_dsp::fft` 的双精度 FFT 逐级合成：每级在 `f64` 中求和，归一化后只舍入一次。
八帧库与 pulse/rounded Sub 定义到表长允许的第 1024 次谐波，低音区的频谱因此延伸到 Nyquist，
不再停在第 128 次（C1 时约 4.2 kHz）。归一化仍取前 128 次谐波的峰值，增加高次谐波不改变其余谐波的电平。
末尾合计能量低于 −120 dB 的谐波不写入，天然暗淡的帧继续共用高带宽级的周期。
主 SVF 旁路保持输入样本，清空积分器，第二级仍可工作。wideUnison 在起音时使用
音符顺序、音高与振荡器相关种子，不读取全局随机源。reset 重置顺序，legato 保持相位。

电子合成扩展详见 `13-electronic-production.md`：A/B octave 与 pitch 合并到 unison ratio，
Sub octave 独立；两路 level 只控制进入 A/B mix 的幅度，B 为 A 的 FM/ring 提供者时仍运行。
额外 bank/非正弦 Sub 的 mip 在控制线程共享创建。Warp/phase modulation 使用保守带宽 mip，
不等于完整抗混叠 FM 算法。`asymmetric` 的相位折线在 pivot 和回绕点各用四点 BLAMP 按当前相位步进修圆，
并按周期前半段均值扣除偏斜引入的直流：无状态，随 warp 调制即时生效，起音没有隔直滤波器的瞬态。
与 `sync` 串联时扣除量精确，与 `bend` 或另一级 `asymmetric` 串联时为近似值；基频超过 0.49×sampleRate 的 oscillator/Sub 静音。

可选结构化 state 在控制线程校验并将单周期 PCM 去直流、投影至 2048 点谐波表。
全音源 2×/4× 模式按宿主帧分发事件，音源内部使用倍频采样率、32 内部帧控制周期和
相应的带宽上限；只对合成结果做级联 97-tap 半带 FIR 降采样，报告 24/36 个宿主帧延迟，
跟踪滤波器尾音。默认 1× 为零延迟。prepare 预分配，reset 原位清空声部和 FIR。
LFO 3/4 按当前 transport BPM 积分相位，缺失时为 120 BPM。第二 SVF 串联、并联或按振荡器分组，
两组滤波器均在 Sub 与总音量包络之前。定义见 [电子合成](13-electronic-production.md)。

合成器内部 LFO 1/2 为逐声部 note-triggered Hz source（独立于工程 AutomationSource）。
四种双极形状，固定路由到 pitch/cutoff/两路 position/amp。position 与 tremolo 逐样本求值；
pitch/cutoff/resonance 以 32-frame 声部控制周期求值，并在周期内逐样本线性过渡，不保持阶梯值。
Wavetable、Additive 与 Noise 的 32 帧控制周期按声部计时，跨 process 和事件切片延续。
每个周期在开始时求出周期末的包络、LFO、曲线与滑音值（`Adsr::level_after` 为解析预测），从当前值直线到达，
因此调制不滞后。平滑参数只能读取周期起点的值。滤波器在归一化截止频率 `g` 与阻尼上插值后逐样本重算系数；
音高以相位步进的公共比例插值，mip 与静音判断取周期内的最高音高。参数事件提前结束周期，从当时的中间值转向新目标。
新声部和无滑音的换音直接取起点值，滤波器类型切换立即生效。数值不变时比例恒为 1，输出与保持值逐位相同。
Noise 的 LFO/漂移电平与声像增益使用同一过渡。
Noise 将可选低切置于主滤波器前。扫频通过 ABI 1.0 transport 取得工程拍位，
恒速时使用 BPM，变速时按当前宿主分段起止拍位线性插值，缺失时使用 120 BPM。
音符从自身的 sample offset 起推进，扫频增益逐帧求值。短扫频及 Wavetable/Noise 滤波器包络 Attack 阶段将控制周期缩短到
1…8/32 帧以提高快速瞬态更新密度；Noise 的 Pink/Blue/Violet 色彩按采样率归一化斜率与增益，在 44.1–192 kHz 保持一致频谱能量。随机漂移使用独立于音频噪声的固定容量状态。
seek/reset 同时清零包络电平、触发序号与全部复音声部槽位，避免从上次播放的包络或残留分音起音。
平滑控制曲线预分配，`LinearSmoother` 在最后一步精确收敛到目标值以消除微残余电平；声部读取当前帧的值，声像和总增益逐采样平滑应用。Additive 按实际经过的帧数对全部 `1..count` 分音（含暂时越过 Nyquist 的分音）连续衰减。
Wavetable 在起音、切换音高和参数更新时重新计算控制值，包括关闭 warp 或 FM 后恢复原带宽。
仅矩阵使用 LFO 时也要推进相位，针对音频速率目标逐采样求值。FM 路由在控制周期内预留带宽。
legato 延续相位和包络。复用活动单音声部时重触发 LFO 和包络，保留 Sub 相位，力度增益按 0.75 ms 时间常数过渡。
level 使用 `1 − depth * (1 − lfo) / 2`，position 夹紧到 0…1，cutoff 在叠加
filter envelope 与 LFO 半音值后夹紧到 10 Hz…Nyquist−1，滤波器系数计算上限为 0.49×sampleRate。工程 automation 仍遵守既有 control-rate 语义。
跨 64/128/256 frames、非控制周期对齐起音、mono/legato glide 与零分配 seek/抢占有集成测试。

每 block：transport event dispatch -> track note/sample events -> voice/instrument render -> channel inserts -> channel fader/pan -> pre sends -> mixer bus inserts -> post sends -> Master inserts -> output limiter/format -> meter enqueue。Effect tail 按节点报告的 tail length 保持；offline render 额外渲染 `tailSeconds`。

compiler 依据各 plugin 上报的 `latencyFrames` 执行全图 PDC（plugin delay compensation）：汇聚到同一 bus 的各路径用补偿 delay 对齐到最长路径，同一 Channel 上共存 `SampleClip` 与带延迟乐器时自动为 `SampleClip` 插入乐器延迟补偿，sidechain detector 路径与混入总线的 `Metronome` 节拍器（按前级总 PDC 偏移对齐）同样精确对齐；补偿节点是普通预分配 delay 节点，参与同一拓扑序。PDC 不改变 automation 的 beat 域定义，只移动音频落点；图内部总延迟列入 render report 和诊断。

## 数值精度与保真

- 插件、声道、效果和最终输出使用 non-interleaved `f32` PCM。总线入口、send、辅助输入、
  侧链与 Master 的多个贡献按固定拓扑顺序用 `f64` 累加，直接输入和补偿延迟的中间和
  保持双精度，到插件、推子或最终输出边界才转为 `f32`。分轨 tap 不改变 Master 求和顺序。
  线性和指数增益平滑的内部状态及步进使用 `f64`，避免高采样率下微小步进停滞。
  Channel、Mixer Bus 和 Master 的 insert 保留 `f64` 的 `mix` 目标、平滑值和旁路淡化系数。
  用 `dry × (1 − mix) + wet × mix` 双精度求和，结果只在写回 PCM 时舍入一次。
  同相同值的干湿信号在部分混合和旁路渐变期间保持原值。反相混合接近 50% 时，
  不得提前把仍可表示的系数差额舍入成零。干声仍走原有插件延迟补偿。
- 滤波器系数用 `f64` 计算；biquad 的 state 用 `f64`（防止低频系数发散），包括 clip tone 与 Drumkit tilt 的 1 kHz 倾斜均衡，其余 DSP state 可用 `f32`。相位累加（oscillator、LFO、automation wave phase）一律用 `f64` 或从绝对整数 sample frame 推导，禁止累加 `f32` phase。
  `BiquadF64` 的两个递归状态只清除双精度次正规数和非有限值。对于仍可表示的
  弱信号，低截止频率的脉冲响应应随输入幅度等比变化。不得用固定电平门限截断中间状态。
- Headroom 依赖 `f32` 动态范围；`flush_denormal` / `flush_denormal_f64` 同时将次正规数与非有限值（`NaN`/`±Inf`）冲刷为 `0.0`。Master 出口前有默认启用的最终 `oxitone.limiter`（4x lookahead，`ceilingDb: 0` dB 配 `0.985` 线性重建余量，约 `-0.13 dB`）保护节点（仅诊断场景可显式关闭），实时设备输出与 WAV export 共用该保护。
- 立体声平衡法则：Channel、Mixer Bus、SampleClip 与 Sampler/Drumkit/Slicer 居中平衡（`pan/balance = 0`）保持 `(1.0, 1.0)`（`0.00 dB` 单位增益），向左右偏移时保持等功率声道比（`stereo_balance_gains`），避免多级总线串联产生 `-3.01 dB/级` 级联衰减。
- Mixer 的 `oxitone.filter` 和 `oxitone.eq` 使用双精度 TPT 状态变量滤波器，静态响应与 RBJ 一致，移动时逐样本更新。按相同帧位置传入参数事件时，输出不依赖宿主切块。延迟反馈和混响返回使用预畸变的一阶滤波，混响预延迟用固定双读点交叉淡化。Channel 与 Mixer Bus 的 insert `bypass` 首块直达初始状态，运行期切换采用 2 ms 线性交叉淡化避免爆音；Channel `mute` 保持逐样本精确门控。时间常数和验证见 [效果器规范](14-effects-production.md#motion-and-wet-returns)。
- 非线性处理器（4x Clipper、4x Nonlinear Filter、4x Warmth、waveshaper 类、含反馈的 Phaser、4x Limiter/Maximizer）必须 2x/4x oversample 抑制 aliasing；oversampling 引入的 latency 经 `latencyFrames` 上报并参与 PDC。每级 2x 使用奇偶多相分支严格平衡归一化的 97-tap Kaiser（β 7.03）half-band FIR：消除 2× Nyquist 纹波，44.1 kHz 与 48 kHz 下 20 kHz 以内偏差 < 0.01 dB，阻带抑制 ≥ 70 dB，每级延迟 48 帧（4x 级联延迟 72 帧）。
  设计原型的中心系数固定为 0.5，只把奇数分支归一化至 0.5。4x 真峰值表、颗粒采样的
  多级降采样和过采样器共享该原型。过采样器在控制线程准备 float32 系数，奇偶输入分开
  存放，四路 float32 累加顺序固定。实际归一化后的系数须通过通带和镜像频带检查。
- Limiter/Maximizer 的增益不允许阶跃：peak-hold 求得的目标增益经两级整数滑动平均（总跨度等于 lookahead）后再作用于延迟信号，下降沿在峰值离开延迟线的同一采样到位，且任何时刻不高于该采样所需的增益。平滑器在 prepare 分配，回调内无分配。
- Reverb 为 8 线 feedback delay network：每声道 4 级 allpass 扩散，Hadamard 反馈矩阵，线长互质并以 0.31–0.97 Hz 作 ±0.2 ms 漂移（三阶 Lagrange 读取，任何频率增益不超过 1）；每条线按自身长度换算 RT60 增益与 4 kHz 处的阻尼损耗，使整条尾音在每个频率只有一个衰减时间。左输出只读取左输入馈入的四条线，右输出读取另外四条。Delay 与 Chorus 的分数延迟读取同样采用三阶 Lagrange 插值以避免高频滚降。
- `oxitone.delay` 跳转和循环回绕时只重置写位置和有效长度，不逐帧清空最长 24 秒的缓冲。
  读头仍按整个环的容量折返，每个插值点分别判断是否已写入。未写入的位置按零处理，
  写满一圈后才允许读取整个环。输出应与清零整个缓冲后的逐样本结果一致。
- 所有重采样（sample decode、device rate 适配、rate/pitch 播放）默认档位为 `Sinc256`（`256-sinc`，44.1→48 kHz 通带平坦至 20 kHz，目标质量 ≥ 100 dB SNR）；`step == 1.0 && frac == 0.0` 时走逐样本直通路径避免单位倍速冗余低通；质量和成本都进 benchmark。
- 固定采样率转换在控制线程准备滤波器。常用整数比按约分后分子建立共享双精度系数表，
  单通道以整数商和余数推进相位。固定相位表逐行按四路 float64 乘加，
  不足四个的尾部系数顺序累加到第 0 路，按 `(0+1)+(2+3)` 合并后才转回 float32。
  上限 512 相位、2 MiB 系数。超过预算、非整数设备
  时钟以及动态变速使用带舍入补偿的双精度相位和卷积累加。降采样按倍率增加 taps。
  流式降采样、固定时钟和 Metal 相位表共用同一套 sinc 原型插值。最后一个表项
  是窗函数的零点，倒数第二项到零点之间的所有分数位置都参与线性插值与归一化。
  负时间半窗补零，首个输出与输入第 0 帧对齐，离线末尾补零至按最近整数取整的目标
  帧数，非空片段至少保留 1 帧。设备延迟计右半窗所需的前瞻。
- 变速读头仅在声道的滤波器、读写时钟、速率和平滑状态一致且输入输出块长各自相等时
  合并计算。两个声道复用相位相邻的系数行或按倍率展开的插值权重，各自以 float64 累加。
  不对齐时各自推进。每个声道的结果、位置及帧数须与独立单声道读头一致。
  相邻相位行各用四路双精度累加，按 (0+1)+(2+3) 合并后再处理余下的样本。
  Wasm SIMD128 将相邻两点提升为一组 float64，保持与标量版本相同的乘法和加法顺序。
- 16/24 位 WAV 和 FLAC 在导出边界共用整数 PCM 量化。以 float64 缩放、加可选的
  TPDF（默认开启）、四舍五入并钳制到目标整数范围。半步向远离零的方向取整。
  相同种子和输出序号使用相同噪声流，多目标按序号区分。关闭抖动时，同一信号
  和位深的两种格式解码到相同 PCM。浮点导出与实时设备输出不加抖动。
  显式 Bitcrush 效果的量化和降采样不改变引擎的浮点通路。
- Master、预览、文件和 ACE 的半带真峰值检测共用 `TruePeakChannel`。控制线程先合成
  两级 97 抽头半带上采样滤波器并预分配各声道的历史缓冲。4× 插值的整数相位是纯延迟，
  另三个相位用双精度计算。四分之一和四分之三相位互为镜像，复用成对输入的和与差。
  保存线性峰值时保持双精度，不能在转 dB 之前把超过 float32 上限的重建峰值转为无穷大。
  分块不改变滤波历史。实时查询不补零，文件结算时额外计入完整的滤波尾部。
- ACE 的离线母带检查使用 `DeliveryPeakMeter`。对每个声道取两条 4× 插值路径的
  较高峰值。第一条复用混音器的半带检测器，第二条与 `check:delivery` 使用相同的
  48 抽头 Kaiser 窗、截止比 1、β 12。两条路径复用对称相位计算，各自用双精度系数
  和累加器保留三处分数相位的最大绝对值与原始采样点。切换声道前排空两条滤波尾部并清空历史。
  这项检查只作用于启用母带的生成混音。常规文件导出仍按用户选择的电平编码。
- Meter：每个 MixerChannel 提供 peak/RMS，Master 额外提供 4x oversampled true-peak 估计（`reset` 清空多相历史，离线结算时 `flushed_true_peak` 排空 FIR 尾帧）；离线 EBU R128 `FileMeter` 的 K-weighting 预滤波与 Stage-2 RLB 高通使用采样率高频增益归一化的 `BiquadF64`，保证 44.1–192 kHz 下 1 kHz 参考偏差 `< 0.01 dB`；meter 在音频线程只写 atomic/ring，展示层自行节流。

默认内部格式为 non-interleaved `f32`，headroom 至少 6 dB。动态 C 插件边界逐样本检查 NaN/Inf，故障只静音该实例并累计插件 fault；该额外开销必须由插件适配层 benchmark 验证。其余数值检查的开销同样需要符合 block 预算。

Sample player 的运行时可自动化参数按 DSP 实现：`tone` 是每 clip 预分配的 tilt filter（经 5 ms 一阶平滑并按 16 帧子块 `set_coeffs` 原位更新，不重置状态或产生阶跃），`level`/`gain`/`pan` 是平滑增益级，`rate` 是 varispeed（resampler 质量默认 `Sinc256` 并遵循 ≥100 dB SNR 规范，rate 变化按 `2 / base_taps` 质量自适应斜率平滑，播放位置用 f64 逐 sample 积分）。`startFrame`/`endFrame`/`removeDc`/`declip`/`normalize`/fade 在 prepare 阶段烘焙，运行时不可变；对它们发起 automation 绑定在 validation 阶段拒绝。

`SampleVoice` 启动采用 $O(\text{ring})$ `prime_zeros` 零卷积预置并在首帧对齐初始倍速，消除高倍升调首块音高偏移与冗余启动卷积；非循环尾端应用 2 ms 防爆音微淡出，循环边界优先使用循环点前导样本做 4 ms 无缝交叉淡化（`start < xfade` 满采样循环时回退 C1 升余弦边界微淡化，避免末帧冻结产生直流台阶），并跟踪高共振 SVF 滤波器尾音（`filter_tail_frames`）。

`tempoSync` 的运行时规则：

- `stretch`：使用固定合成步进 `hop_s = W/4`、`window_for_sample_rate`（随采样率缩放）及 grain-0 平直 unity 前缀的联合立体声相位锁定 `StereoWsola`，搜索窗口 `±W/8` 兼顾 `ratio` 下界 `0.25` 的 FIFO 留存与 `ratio = 4.0` 无凹口重叠；拉伸比由 beat 域推导，tempo 变化时按 grain 积分并平滑。
- `repitch` 与 `varispeed`：复用 `VarispeedStereo`，以 `prime_zeros` 直接预置零历史并对齐初始倍速，消除启播零值拼缝；`Off` 模式截断出口应用 1.5 ms 线性微淡出；`ClipFeeder` 支持前导无缝循环交叉淡化与 `0..len` 满采样 C1 升余弦微淡化；低采样率（如 8–22.05 kHz）与低位深样本在 decode/prepare 提升至 `f32` 并经 `64-sinc`/`256-sinc`/`512-sinc` 升采样，`NoiseGenerator`/`Convolver`（跨采样率脉冲响应按 `source_sample_rate / sample_rate` 归一化卷积增益）/`Slicer` 参数系数按采样率自适应缩放。
- WSOLA 的 seek/loop reset 清空流状态和已有缓冲，不重建 stretcher 或释放内存。
  reset 后继续 render 必须与新实例逐样本一致，分配/释放计数均为 0。
- 默认 tempo 因子来自有效 Project tempo 表。独立 Track 的 SampleClip plan 保存静态
  BPM 和局部 duration；repitch 的每 block beat 增量为 `frames * BPM / (60 * sampleRate)`，
  stretch 使用该 BPM。所有窗口和 loop 截止点在编译期转换为绝对 frame；callback
  只做标量运算，不创建第二份 tempo map，不分配/释放。

`Slicer` 的每个 slice 是一个预分配的 varispeed player voice：compile 期把显式 marker/grid/onset 统一解析成 frame 区间的不可变 slice 表（onset 检测在 compile/prepare 执行，不得在 callback 中运行），note-on 按 `triggerNote` 偏移索引 slice；oneshot 忽略 note-off，gate 用 note-off 触发 release。slice 播放的全部参数路径与 Sampler 相同，PDC、平滑和确定性规则不变。

裁切过起点的 stretch/repitch clip 以 clip 相对 frame 映射到 project clock：裁掉的内容按其
所在 beat 的 tempo 快进；若裁掉部分早于 beat 0，则借用项目起点的同等 beat 数。播放窗口内
始终使用窗口自身位置的 tempo，seek 与连续播放落在同一内容位置。

Wavetable 的 LFO 3/4 与 arpeggiator、Noise sweep 在变速块内使用该块 beat 跨度的平均 BPM
（`TransportInfo::mean_bpm`），结果不随 block size 漂移；恒定 tempo 仍逐位使用 `bpm`。

Slicer repitch 在 compile 解析原生 BPM 与参数索引并校验完整有效 tempo map 的
0.25..4 因子范围。处理段起点在 note dispatch 前暂存 tempoFactor，更新活跃 voice
与随后触发的 voice；所有数据预分配，不读取 JSON、资产或 descriptor 字符串表。
seek/loop 后重新使用目标 frame 的有效 BPM，复用 SampleVoice 的 rate smoother。
Sampler/Slicer 共享 voice pool 在 seek/loop 清零 ADSR 状态，保留参数，避免旧 sustain
让重放跳过 attack。音源事件暂存按 descriptor 大小预分配，同段同参数后写覆盖前写，
初始值 → host → automation，不再依赖 64 事件上限；seek 清除待处理事件，不释放缓冲。

Wavetable、Additive、Noise 的固定容量声部池在构建或重新准备采样率时按槽初始化，
一次分配连续堆存储。构造过程不在宿主线程栈上生成完整声部数组。触发、抢占、
播放、seek 和 loop 复用现有内存，保持按槽顺序求和及最安静、再最旧的抢占规则。

## 低延迟和设备

**输出路径选型**：macOS adapter 直接使用 CoreAudio HAL 输出（AudioUnit v2 `HALOutput` 或 `AudioDeviceCreateIOProcID`），输入 scope 显式禁用；不使用 AudioQueue 或 AVAudioEngine——二者会引入不可控的中间缓冲和 graph 开销。adapter 启动时：

1. 解析目标设备（默认系统输出或显式 `deviceId`），查询其支持的 nominal sample rates、buffer frame size 范围、`kAudioDevicePropertyLatency` 和 safety offset。
2. 把 buffer frame size 设为允许范围内最接近 `blockSize` 的受支持值（目标 128，不低于 64）；设置失败则回落到设备当前值并产生诊断。
3. 监听默认设备、设备存活状态、nominal sample rate、buffer size、[输出流列表](https://developer.apple.com/documentation/coreaudio/kaudiodevicepropertystreams)、各输出流的 [virtual format](https://developer.apple.com/documentation/coreaudio/kaudiostreampropertyvirtualformat) 及设备支持的[首选立体声通道](https://developer.apple.com/documentation/coreaudio/kaudiodevicepropertypreferredchannelsforstereo)。只监听输出侧和全局属性。

公开 API：`listOutputDevices()`、`getDefaultOutputDevice()`、`setOutputDevice(deviceId)`（Phase 1 可返回 unsupported/requiresRestart）。无 input stream、无 input permission 请求。

**项目规格与设备规格不匹配的处理**（render graph 以 `Project.sampleRate`/`blockSize` 编译）：

- **Sample rate**：由 `deviceRatePolicy: 'adapt-device'|'resample'` 控制，默认 `adapt-device`。adapt-device 在设备支持时将其 nominal rate 设为项目采样率（该修改对全系统生效，必须在文档明示）；设备不支持或设置失败时自动回落到 resample。resample 模式在 render worker 内放置实时安全的 polyphase resampler，把项目 rate 的 block 转成设备 rate 后写入 ring；HAL callback 仍是纯拷贝，resampler 的群延迟计入 `getOutputLatency()`。
- **Buffer size**：worker 按固定 `blockSize` 渲染，HAL 按设备本次实际请求的帧数拉取。
  [标称缓冲帧数](https://developer.apple.com/documentation/coreaudio/kaudiodevicepropertybufferframesize)
  对于支持[可变回调长度](https://developer.apple.com/documentation/coreaudio/kaudiodevicepropertyusesvariablebufferframesizes)
  的设备是下限，可选属性的值给出本次配置的上限。设备可设置的帧数范围另计。
  只在设备时钟和工程一致、回调长度固定且等于工程块长、插件可在回调中运行时使用
  `direct`。首次协商和设备变更都做这项检查，不满足时回落到 `buffered` 并报告原因。
  缓冲模式用工程块长折算的设备帧数向上取整，记为 B。队列至少容纳
  `renderAheadBlocks × B`，也至少容纳最大回调长度加上设备延迟与对齐余量中的较大者。
  同速固定且按块对齐时余量为 0，同速可变长度或不对齐时为 B−1，重采样时为 B−1 加转换器余量。
  首次预填覆盖最大请求。检测到最大长度变更时让旧回调失效并重新协商。
- **声道与格式**：图内部为 stereo non-interleaved f32；worker 写 ring 前转成设备原生布局（interleaved f32，按 `PreferredChannelsForStereo` 映射；mono 设备输出 `(L+R)*0.5`；声道数大于 2 的设备其余声道写 0）。HAL callback 不做格式转换。
- **设备热切换**由 `deviceChangePolicy: 'follow-default'|'pause'` 控制。在默认的 `follow-default` 策略下，默认设备变化或被拔出时，在控制线程重建输出链路，transport 保持播放并产生诊断事件。无法打开任何设备时 transport 置为 paused，报 `DeviceUnavailable`。

`pause` 收到默认输出变化通知时暂停并保留原路由。当前设备原地变更时钟、缓冲、
输出流、虚拟格式或立体声映射时，暂停后按原设备 ID 只读复核实际配置和延迟。
不写回系统采样率、缓冲大小或交错格式。重新准备环形缓冲与转换器，保留已编译图和
游标。若不再满足 direct 条件，自动切换为 buffered 并报告 `ModeFallback`。恢复播放需
显式发出 `play`。设备移除或新配置不可用时关闭失效的输出，已经停止的 direct 回调
由控制线程收回图并暂停。无活动输出时 `play` 与延迟查询均返回 `DeviceUnavailable`。
只合并重新读取设备属性前的旧通知，新 stream 安装监听器后的变化要继续处理。

注册[属性监听器](https://developer.apple.com/documentation/coreaudio/audioobjectaddpropertylistener%28_%3A_%3A_%3A_%3A%29)
后、启用 IOProc 前，再核对设备时钟、缓冲、声道、首选通道对、输出流 ID 顺序和逐流格式。
设备自身的变更通知先将旧回调标为失效，再通知控制线程重建。IOProc 读到失效标志后
将可写字节清零并停止拉取，即使整数和浮点 PCM 的字节跨度相同。仅默认设备变化时
原设备仍可用。属性通知按不复用的注册号查找接收者，注销后的迟到通知无效。
查表和重建均在非音频线程上完成，实时回调仅为此增加一次原子读取。

**延迟口径**：对外报告的输出延迟 = ring horizon + resampler 群延迟 + 设备 buffer + safety offset + `kAudioDevicePropertyLatency`，以 frame 和秒双表示；`doctor` CLI 必须能逐项解释该构成。

`outputLatency()` 同时给出项目采样率 `projectSampleRate` 和当前输出的
`deviceSampleRate`，单位 Hz。设备采样率读取自当前输出的协商结果，保留小数。
总帧数和各延迟分项均以项目帧表示。`deviceBuffer` 按当前配置的最大回调长度折算，
不随单次拉取长度波动。图内延迟由渲染报告的 `graphLatencyFrames`
另列。诊断的 `ringOccupancyFrames` 是上一次写入后按设备时钟计的剩余音频帧数，
在采样率不同时须先换算到相同单位再与 ring horizon 比较。

目标默认配置为 48 kHz / 128 frames / stereo；允许 44.1/96 kHz 和 64/256 frames。实时 deadline 是 `blockSize / sampleRate`，它约束 render worker 的单 block 耗时：目标 p99 < 70% deadline；HAL callback 的 copy 路径开销必须远低于此。Hard failure 是任何 ring underrun，或 worker 连续 3 次超过 deadline（预示即将 underrun，必须先产生 `PerformanceWarning` 诊断）。

只接受完整的固定长度属性和声道配置，拒绝截断或合计溢出的缓冲列表。
设备协商后逐个检查实际输出 stream 的 virtual format，要求同一采样率、每包一帧、
packed little-endian float32 及一致的通道和字节跨度。支持分组输出。首选立体声
通道对按 HAL 的 1-based 编号换算，无效时按前两个输出通道。单声道下混以双精度
相加后取均值。遇空指针、异常 buffer 长度或超长回调时将可写输出清零，不推进图。
设备与项目时钟有任何差异（包括不足 0.5 Hz）都需转换。

## 线程模型与平滑播放

Phase 1 没有音频输入，延迟敏感点只有 transport 响应和参数变化，因此默认采用 render-ahead 架构吸收短时调度抖动：

- 专用 realtime render worker 线程把 graph 渲染进预分配的 SPSC ring buffer。读写游标按
  缓存行填充，逻辑帧容量单独限深，避免非 2 的幂 `renderAheadBlocks` 隐式增加延迟。
  CoreAudio HAL callback 在交错输出对齐时直接拉取到 HAL buffer，不做 DSP。拉取后，
  仅在队列能容纳下一个完整块且 worker 已停泊时，通过无锁 `WorkerWake` 通知生产者。
  两端按同一规则计设备帧，涉及采样率转换时计入转换器余量。较短的拉取可以累计释放
  空间。切换设备时重新确定阈值。命令和停机通知始终立即唤醒 worker。
- worker 与并行 DSP helper 线程使用 time-constraint 策略，并在 macOS 上加入目标设备的
  CoreAudio `AudioWorkgroup`（`kAudioDevicePropertyIOThreadOSWorkgroup`）。
  音频处理期间不与控制线程共享任何锁。
- DSP 辅助线程在短暂自旋后停泊，由任务邀请、工作组变更或退出通知唤醒。停泊前
  先登记再复查，发布方先发布再读停泊标志。操作系统提前唤醒时重新检查条件。
  这一规则只适用于辅助线程。缓冲模式下的生产者仍保留按工程块周期的超时保护。
- `renderAheadBlocks` 默认 4（48 kHz/128 frames 下约 10.7 ms 安全垫），可配 2..16。生产者暂停超过已排队 PCM 的时长仍会欠载，平均 CPU 占用不能说明最长停顿。
- 控制延迟语义：transport/parameter 命令在 ring horizon 生效，`controlLatency ≈ renderAheadBlocks * blockSize / sampleRate + 设备输出延迟`；facade 暴露当前 horizon frame 供调用方对齐 UI。
- Preview 在控制线程预生成 metronome click，默认禁用；标题栏开关经同一有界 worker
  队列传递 boolean，direct/buffered 均在 block boundary 更新已准备的 click 状态。
  启用时按当前 frame 重新定位下一拍，禁用时清除尾部，不 seek transport、不分配/释放。
  watch 换图保留当前开关设置并重新使用新图 tempo/time-signature；源快照与 WAV 导出默认不变。
- Underrun 时 callback 保留已读出的完整设备帧，只给缺少的尾部补零。每次拉取不足时
  `xruns` 加一，transport 继续，不追帧。回调只把请求帧数、补零帧数、工程游标、
  图代次和最近活跃音符最多的通道索引写到有界队列。控制线程格式化事件。没有活跃音符、
  换图时采样不一致、通道列表已过期或索引无效时，名称显示为 `unknown`。
  该通道仅供排查，不能据此定位 CPU 尖峰的来源。
- 诊断计数与事件队列是独立采样：单次 snapshot 不保证新增 xrun 和对应事件同时可见；消费者/测试必须持续消费有界队列，不能在首次读到计数后停止等待事件。
- `latencyMode: 'direct'` 作为 engine option 回到在 HAL callback 内直接渲染，供未来 input 或超低延迟场景使用；同一 graph 在两种模式下输出必须 sample-accurate 一致（golden parity 测试）。
- Offline render 不经过 ring，直接驱动 block renderer。

模拟设备线程用于测试时，按名义 period 拉取 ring。线程调度落后时从当前时刻等待
一个完整 period 再拉取，禁止连续补拉旧 period；测试机器的 consumer 延迟不能被
转换成人造的 producer underrun。真实 HAL callback 仍由设备时钟驱动。

Ring 至少能容纳一个设备 slice。重采样或 slice 不是 blockSize 整倍数时，须额外
容纳读满一个 slice 前最后一块的余量。仅 SRC 需要额外的输出安全帧。等速、整倍数
时完整使用配置的 ring horizon。启动及重连预填目标至少覆盖一个设备 slice。

## CPU 尖峰防线

- 音频线程启动时设置 FTZ/DAZ；所有滤波器、混响和 delay 必须 denormal-safe，denormal 语料进入 DSP benchmark。
- Voice pool 在 prepare 阶段预分配并有编译期上限；超限按 quietest-then-oldest 策略 steal，steal 过程不分配内存。
- 每 block 更新一次 atomic `engineLoad`（block 渲染耗时 / deadline 的 EMA）；控制线程采样上抛，接近预算时先产生 `PerformanceWarning` 诊断，让调用方有机会降级（减 voice/效果），而不是等到 xrun。
- 休眠 Channel：构图时，若引用某 Channel 的所有 Track 均为 `enabled: false` 且没有 MIDI 路由进出，该 Channel 标记为休眠，跳过乐器与 inserts，输出静音。第一个到达的音符在该 block 开始时永久唤醒它，不分配内存。延迟补偿仍计入其 latency，启停 Track 不改变其余轨道的对齐。
- 并行图执行（`RtPool`）：在无跨轨 MIDI 路由且轨道数 `>= 4`（或含隔离插件且 `>= 2`）、或 Mixer 存在同层多 bus 的 DAG 层时，使用预热的无锁、零分配 fork-join 线程池并行执行彼此独立的 Channel instrument/chain 与同层 Mixer bus 本地处理，所有汇总（bus 输入累加、send/aux 路由、Master 求和）仍按编译期固定 ID 顺序串行完成，确保与单线程逐 bit 一致。工作线程数按性能核上限配置（macOS `hw.perflevel0.physicalcpu - 1`，避免 E-core 尾延迟），启动时开启 FTZ/DAZ 并加入设备 Audio Workgroup；若池已被并发图占用或处于 `wasm32` 目标，无锁退回串行执行。
- 每批在同一个原子字中记录获邀和已加入的 helper。只有领取成功后才能读取本批任务和借用指针。调用线程做完可领取的工作后原子撤销剩余邀请，等待所有已加入者退出，确保汇总时可以看见其 PCM 写入。迟到的 helper 可以加入后续批次，不能继续使用上一批的指针。异常展开也要等待已加入者并清理借用。每个 helper 每批至多报告一次错误，使用启动阶段预分配的有界队列。

## 错误与恢复

- `InvalidProject`：不建立图，附带 JSON path 和稳定 code。
- `AssetUnavailable`：保留图但相关 node 输出静音，meter/diagnostic 标记；用户可修复后重新 compile。
- `DeviceUnavailable`：transport 可保持 paused，offline render 不受影响。
- `RealtimeFault`：当前 block 静音、置 fault flag，控制线程收到后停止 transport 并提供可读上下文。
- 任何用户可修复错误都不能导致 Rust panic 或 Node 进程崩溃。

## Offline parity

Preview telemetry 为显式 opt-in：graph prepare 时按 Channel/Mixer bus 数创建固定容量
PCM ring、note echo queue 和 atomic meter。每段只复制音频、累加 peak/RMS、写 note
事件；满 ring 丢帧计数，不阻塞音频。UI 消费后执行加窗/FFT/XY 和 Master true-peak
分析；telemetry 不调用 JS。seek 增加 epoch 并清空 pending note queue，viewer 清除
旧高亮；换图获得新的独立 telemetry。默认关闭时不分配这些缓冲。

Offline renderer 使用同一 `RenderGraph`、event scheduler、automation evaluators 和 DSP implementations，只替换 output sink 和 clock。golden tests 比较固定 seed、sample rate、block size、transport 起点和 loop 策略下的 WAV hash/peak/RMS，并允许在不同 CPU 上配置极小浮点容差。必须单独测试 sine/cos phase、gate duty、chance seed/restart/absolute、tempo change 和 block-boundary continuity。为保证 block size 无关性，voice 在**非 legato 的（重）触发**（含 steal）时重置 oscillator 相位与滤波器 state——release 尾音结束后 voice slot 的释放发生在 segment（block）边界，残留的相位/滤波器记忆会随 block size 变化；包络电平保留（retrigger 从当前电平起音，避免爆音），legato/glide 路径不重置。
