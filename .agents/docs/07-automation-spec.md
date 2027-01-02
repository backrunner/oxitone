# Oxitone Automation 执行规格

Wavetable 的 insertMacros 在初始化及宏事件所在的 render segment 将归一化值线性映射
到 insert 的物理区间。宏写入经过预分配的 ParameterQueue，同段同目标最后一次写入生效，
宏事件覆盖该段已暂存的直接参数值。仅有直接控制的后续段仍按原规则生效。该映射不增加
Automation source，不改变 source evaluator、golden vectors 或静态 MIDI 导出。

Engine 1.2 的 Playlist automation 使用独立 AutomationClip placements，lane.playback
显式区分 global 与 playlist；最后一个 clip 删除后仍为 playlist。全曲 `tempo`（`target = { entityId: project.id, parameterId: "tempo" }`）除支持 global 自动化外，也支持 Playlist `AutomationClip`，遵循 FL Studio Hold 语义（首个有效 clip 前沿用 `tempoMap`、clip 内按本地曲线求值、空隙与末尾保持前一 clip 终值），并拒绝音频轨上的有效重叠区间（`TempoAutomationConflict`）。片段本地时间、半开边界、
重叠优先级、无 active lane 时的静态参数恢复、预算与版本门禁见
[18-project-daw.md](18-project-daw.md#pattern-声部与-playlist-automation)。
Playlist tempo 片段以 `sourceOffsetBeats + (beat - startBeat)` 进入 lane 的 loop/hold 映射。
烘焙时将窗口内的跳变平移到工程时间，窗口前的跳变不生成分段。片段结束后保持
`sourceOffsetBeats + durationBeats` 处的 BPM。裁切后的阶跃与终值见 `crates/transport/tests/tempo_playlist.rs`。
此外，`saw` / `ramp` 周期边界及 `quantize` 阶梯边界均注册为精确跳变不连续点，`TempoCurve::Step` 在运行时按边界帧自动分块执行。
控制线程预编译不重叠区间；音频端二分查找、块内边界检测，无分配、锁或 JS 调用。
Playlist placement 同时受所属 Track 的 enabled/mute/solo 过滤；全局 lane 不受 Track M/S
影响。无有效 placement 时恢复 target 静态值，solo 策略与音频编译选项一致。M/S 不改变
全局 tempo 烘焙和 source 求值规则，现有 source golden vectors 保持不变。

下文定义当前 v1 执行。Engine 1.1 的 plugin/effectHost scope 与实例绑定见 [20](20-plugin-instances.md)，
同一物理参数的 legacy/typed aliases 在控制侧合并验证与编译，不能绕过多 lane combine 规则。
发布前迁移目标为 [共享 DAG、原生 range edit 与新随机域](../designs/source-daw/04-runtime.md)，
24 个 authoring 入口均保留；迁移时须同步 Rust、schema 与 golden vectors。新增 source
`replaceRange` 原生节点及 TypeScript builder，定义见下文；lane range/共享 DAG/random-v2
仍未迁移，已有 chance 节点保留旧算法。

本文是 Automation source 的规范性定义。TypeScript builder、wire schema、Rust validator、Rust evaluator、离线渲染和 MIDI export 必须遵循同一语义。

VST3 厂商手势的有界日志见 [24-vst3-sdk.md](24-vst3-sdk.md)：使用实际下一播放块的
Project beat/frame，不能由 UI 墙钟推算。日志本身不改变同帧 automation 优先级，也不
自动成为 source.replaceRange。显式 Touch/Write 录制由隔离 helper 抑制所选参数的
入站自动化并应用记录值，详见 24；非录制路径优先级和既有 golden 不变。录制的 sample
区间转为 step replaceRange，可用原 source evaluator 离线回放，源码事务继续由 Document 管理。
每条记录只带块起点的 tempo，其终点是估计值；下一条 frame 连续的记录以真实 beat 校正前一区间
终点，tempo ramp 中相邻块因此无缝合并。beat 差超过一个块长视为时钟被替换，另起区间。

Engine 1.5 增加 lane.priority（可选 u32，缺省 0）。同 target 按 priority 升序，再按
既有 lane ID 顺序组合；同一 priority 内有多条 lane 时仍要求每条显式声明 combine。
不同 priority 允许单条 lane 缺省 replace。新增字段不能标记为旧 minor，否则拒绝。
这是用于录制覆盖的显式优先级，不宣称完成 Engine 2 的 authoring-order/random-v2 迁移。

DAW 录制接受时为每个有数据的参数建立独立自动化 Track。后录入的重叠区间优先归约，
每个连续区间生成本地零点 step source、一个 Playlist lane 与一个 [start,end) clip，
priority 高于工程现有 lanes。原来所有 global/playlist/loop/combine 源码与时间映射保持。
只在新 clip 有效时覆盖；空隙和 clip 结束恢复原合成结果。录制 Track 的 M/S 沿用既有
Playlist 规则。Project beat 转为 clip 本地 beat 只减该区间起点，不套用旧 lane 的 loop。
若工程已有 enabled 的 solo Track，新录制 Track 同样设为 solo，保证接受后仍可听见该层，
同时保持原有 Track 控制不变；之后由正常 M/S 编辑控制。
没有数据的 Touch 不创建实体或历史；容量/优先级耗尽时整次接受失败，不能部分写入。

## 1. 坐标与输出

- 输入时间 `t` 使用 Project beat，beat 0 是 Project 时间轴起点。
- 所有周期函数使用 `u = euclid_mod(t - phase, periodBeats) / periodBeats`，所以 `u` 始终在 `[0, 1)`。负 seek 位置无效，但负 phase 合法。
- lane 最终输出必须是有限数且在 `[0, 1]`。中间组合值可以短暂越界，必须在绑定 target 前经 `clamp` 或最终 lane clamp。
- 恰好落在不连续边界的值采用右侧区间，即所有时间区间均为左闭右开。
- target parameter spec 最后把 normalized value 映射为物理值。Automation source 本身不知道 Hz、dB 或枚举值。

## 2. 基本函数

### constant、line 和 curve

- `constant(v)` 在任意 t 输出 v。
- `line(from, to, duration)` 等价于 `curve([{beat: 0, value: from}, {beat: duration, value: to}], 'linear')`；t 小于首点时保持首值，大于等于末点时保持末值。
- `curve` 的 points 必须至少有 1 个，按 beat 严格递增，不允许重复 beat。每个点的 `curve` 描述从该点到下一个点的 interpolation；末点的 curve 被忽略。
- `polyline(points)` 等价于所有 segment 使用 linear 的 curve。
- `step` 保持左点值直到右点；`linear` 为线性插值；`smooth` 使用 `x*x*(3-2*x)`；`exponential` 要求两端值都大于 0，使用 `a * (b/a)^x`；`bezier` 使用单调时间轴 cubic Bezier，并用有界迭代求对应 x 的 y。

### gate

给定 normalized phase `u`：

```text
gate(u) = on,  if u < duty
          off, otherwise
```

`duty=0` 永远 off，`duty=1` 永远 on。默认 `on=1`、`off=0`。`periodBeats > 0`，`duty/on/off` 均在 0..1。

### wave

波形先得到 `raw`（0..1），再输出 `min + raw * (max - min)`：

```text
sine:     raw = 0.5 + 0.5 * sin(2*pi*u)
cos:      raw = 0.5 + 0.5 * cos(2*pi*u)
triangle: raw = 1 - abs(2*u - 1)
saw:      raw = u
ramp:     raw = 1 - u
square:   raw = u < pulseWidth ? 1 : 0
```

因此 phase=0 时 sine=0.5 且上升，cos=1，triangle=0，saw=0，ramp=1。`min/max` 默认 0/1，要求 `0 <= min <= max <= 1`；square 的 `pulseWidth` 默认 0.5 且在 0..1。

## 3. Chance

`chance` 是按 beat 网格计算的 deterministic sample-and-hold。公开 API 的 `frequency` 和 `rate` 都表示每 beat 的决策次数，二者是别名；wire snapshot 统一保存为 `rate`。决策间隔 `interval` 为：

```text
interval = intervalBeats           // 使用 intervalBeats 时
interval = 1 / rate                // 使用 rate 或 frequency 时
decisionIndex = floor((t - origin) / interval)
```

`frequency`、`rate` 与 `intervalBeats` 必须且只能提供一个，且所选值有限并大于 0。`probability` 在 0..1，每个 decisionIndex 通过 versioned `pcg32-v1` 得到 `r in [0,1)`，`r < probability` 时值为 1，否则为 0。不得依赖之前按顺序求值才能算出当前 index，否则 seek 后结果可能不同；实现应使用 `(effectiveSeed, decisionIndex)` 的可跳转/hash-seeded 求值，或等价的 O(1) deterministic 方法。

`effectiveSeed = hash64(projectSeed, laneSeed, canonicalSourcePath, loopIteration?)`。canonicalSourcePath 是 AST 中稳定的 child index 路径，不能使用内存地址或 traversal cache index。

- `randomPhase: 'absolute'`：origin 为 Project beat 0，loopIteration 不参与 seed；seek 到同一 beat 始终得到同一值。
- `randomPhase: 'restart'`：origin 为当前 play/automation-loop 起点，loopIteration 参与 seed；每次 loop 得到新的确定性序列，stop 后重新 play 会从 iteration 0 开始。
- `smoothBeats=0` 使用 sample-and-hold。大于 0 时，从决策点的旧值线性过渡到新值，过渡长度为 `min(smoothBeats, interval)`，然后保持。
- `probability=0` 永远 0，`probability=1` 永远 1，无需消耗 PRNG。

`pcg32-v1` 的 multiplier、increment、seed mixing、整数到 `[0,1)` 的转换和测试向量必须在 Rust/TS protocol fixture 中固定；算法改变需要 protocol major bump 或新的 `randomAlgorithm` ID。

Phase 1 定值（实现见 `packages/protocol/src/base/pcg32.ts` 与 `crates/core/src/pcg32.rs`，二者必须逐位一致）：

- multiplier = 6364136223846793005，increment = 1442695040888963407（经典 PCG32 固定流），state 为 u64。
- seeding：`state = 0; advance; state = (state + seed) mod 2^64; advance`。
- step：`state = state * multiplier + increment (mod 2^64)`；输出取自 step 前状态 `s`：`x = u32(((s >> 18) ^ s) >> 27)`，`rot = s >> 59`，`out = rotr32(x, rot)`。
- `[0,1)` 转换：`out * 2^-32`。
- `hash64-v1`：各部分编码为 `n:<u64 十进制>` 或 `s:<utf8>`，以 `|` 连接后取 SHA-256 前 8 字节大端为 u64 seed。
- 测试向量：`schemas/fixtures/pcg32-v1.json`（seed 0/42 的前 32 个 u32 输出与前 8 个 float）和 `schemas/fixtures/hash64.json`，TS/Rust 测试都必须逐字节对拍。

## 4. 组合器

```text
map(x,min,max) = min + x*(max-min)
clamp(x,min,max) = max(min, min(x,max))
invert(x) = 1-x
scale(x,k) = x*k
offset(x,a) = x+a
mix(a,b,t) = (1-t)*a+t*b
add(a,b) = a+b
multiply(a,b) = a*b
min(a,b), max(a,b) = ordinary finite comparison
quantize(x,n) = round(x*(n-1))/(n-1)
```

`map` 要求 0 <= min <= max <= 1；`clamp` 默认 min=0/max=1；`mix` 的 t 默认 0.5 且在 0..1；`quantize` 的 n 是大于 1 的整数。除 clamp 外的组合器不隐式截断中间值，最终 lane 输出执行一次 0..1 clamp。

AST 最大深度 64、最大节点数 256。共享 source 在 wire 中默认展开并分别计数；未来如加入引用节点，必须禁止 cycle。

### Source 区间覆盖

所有 24 个 builder 的 `AutomationSource` 值支持
`source.replaceRange({start, end, fadeBeats?}, replacement)`，返回不可变派生 source。
replacement 也可直接写 `{beat,value,curve?}[]` 本地控制点，等价于 linear curve source，
DAW 回写普通点数组无需引入 namespace/import。GPUI 与 Document 的 source 编辑见 [18](18-project-daw.md)。
点数组的 `curve` 必须保留到原生 replacement curve；省略才采用 linear，不能在 TS
replaceRange 转换时丢弃。`automation-range.json` 增加 Bézier/step 混合点的跨层 golden。
wire 新增 `kind: replaceRange`，包含 base/replacement 子树、startBeat/endBeat 和可选 fadeBeats。
此新增 tagged variant 保留 engine wire 1.0 其他结构；不声称完整 engine protocol 2 已迁移。
旧引擎遇到未知 variant 必须拒绝，不能忽略字段后播放原曲。

范围在 source 本地 beat 域，严格 [start,end)，end > start >= 0。区间外原样求 base；
区间内 replacement beat 0 对应 start。replacement 的 restart context 同时平移 originBeat，
transport iteration 保留。这是 source 覆盖，现有 lane loop 映射后每轮重复；不冒充单轮
lane/timeline 范围编辑。base 的编译 seed path 透传，添加/叠加范围不会重置区间外 chance。
这仅保证 range wrapper，不改变现有 map/unary/binary 的旧 seed path 规则。

默认 hard；fadeBeats > 0 在区间两端以线性权重混合 base/replacement，每端 fade 不超过
范围一半。未要求 crossfade 时不改变边界。后加的覆盖作用于前一个 source，遵循显式顺序；
相同范围的 hard replacement 可归约为一个节点（start/end 按规范化 BeatWire rational 比较，不比较 JS
浮点商），含 fade 的叠加不能套用此归约。
原生 value_at/has_edge 不分配，区间/渐变边界参与离线分段和 sample-accurate edge 检查。
两棵子树都计入 depth/node 预算；tempo validator 递归检查二者，不能借覆盖隐藏 chance。

## 5. 求值速率

- target `rate='control'`：每个 block 起点求值；Rust parameter smoother 负责跨 block 平滑。
- target `rate='audio'`：每个 sample 求值。curve/wave phase 必须由绝对 sample frame 映射到 beat，不能反复累加 f32 phase。
- 特例：全局 tempo target（project 的 `tempo` 参数）不逐 block 求值，而是在 compile 期烘焙成分段线性 bpm 表（见 `03-audio-runtime-spec.md`）；其 source 必须 transport-invariant。
- gate、step、square、chance 的不连续点若落在 block 内，compiler 必须生成 segment 边界，使变化落在正确 sample frame。
- tempo change 只改变 beat/sample 映射，不改变 source 在 beat 域的定义。

Insert targets 使用 04 中的统一路径；初始值 → host event → automation 的同帧
优先级对 Channel/Mixer/Master 一致。beat-unit effect 参数在物理映射后按
`seconds = beats * 60 / effectiveBpm` 转换，未显式设置的拍数参数只有在收到
beats automation/host event 后才启用同步。源 evaluator 与既有 golden 不变。

Tempo lane 烘焙必须应用 lane 自身的 loop/lastBeat。loop 内按其 region 周期映射
source beat，结束后保持最终 phase；恰好结束在整周期边界时保持 region 末端值。
每次循环的 source 跳变和 wrap 都加入烘焙边界，hold 端点同样加入；combine 只能 replace。
仅因 f64 舍入而分开、有理拍相同的边界合并为一个，取最后一个边界之后的 tempo，首尾相接的片段因此保持跳变。
时间网格及循环边界数量在分配前检查预算，不以越界分配来检测 `TempoMapComplexity`。

## 6. 校验错误码

至少提供以下稳定 code，并附带 source JSON path：

| Code                         | 条件                                                        |
| ---------------------------- | ----------------------------------------------------------- |
| `AutomationNonFinite`        | 任意数值为 NaN/Infinity                                     |
| `AutomationRange`            | probability/duty/value/min/max/pulseWidth 越界              |
| `AutomationPeriod`           | period/duration/rate/interval 非正                          |
| `AutomationChanceFrequency`  | frequency/rate/intervalBeats 中不是恰好一个，或所选值非正   |
| `AutomationPoints`           | points 为空、beat 不递增或重复                              |
| `AutomationExponentialZero`  | exponential 端点不大于 0                                    |
| `AutomationDepthLimit`       | AST 深度超过 64                                             |
| `AutomationNodeLimit`        | AST 节点超过 256                                            |
| `AutomationRateBudget`       | audio-rate evaluator 超出 graph 性能预算                    |
| `AutomationTempoRestriction` | tempo lane 使用 `chance`/`restart` 语义，或烘焙超出分段预算 |
| `TempoAutomationConflict`    | 存在多条 tempo lane 或其 combine 冲突                       |

## 7. 必测向量

- gate：duty 0/0.5/1，在 u=0、边界前、边界、周期末和下周期起点。
- wave：六种 waveform 在 u=0、0.25、0.5、0.75、接近 1；验证 sine/cos phase 约定。
- curve：before/at/after points，所有 interpolation，block 和 tempo boundary 连续性。
- chance：probability 0/1、固定 seed 的前 16 个 decision、absolute seek 往返一致、restart loop iteration 不同但可复现。
- composition：嵌套 map/invert/multiply、最终 clamp、depth/node limits。
- source range：`schemas/fixtures/automation-range.json` TS/Rust 对拍；hard/fade、重叠、
  chance absolute/restart/seek、两端零权重溢出、64/128/256 sample parity 与零分配/释放。
- parity：相同 serialized source 在 realtime/offline、不同 block size（64/128/256）下，在同一 sample frame 输出一致。
- tempo loop golden（`crates/transport/tests/tempo_lane_loop.rs`）：source 在 beat 0/0.5/1
  为 120/240/60 BPM，loop 长度 1、count 2。beat 0.5/1/1.5/2/3 的累计秒数应为
  0.25/0.375/0.625/0.75/1.75（烘焙容差 1e-5 s），beat 2 以后保持 60 BPM；
  另测 lastBeat、非整周期结束与巨大 horizon 的提前拒绝。
