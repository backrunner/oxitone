# 离线音频观察

`Project.inspectAudio(options)`、`Session.inspectAudio(options)`、原生 facade 的
`inspectAudio(engine, snapshot, options)` 和 `oxitone inspect` 使用相同的 Rust 离线图。
入口返回 v1 报告和本地文件引用。Project 取当前 authoring 快照和已注册插件，Session 取最后成功编译的快照及宿主参数事件。
此能力面向原生宿主，典型调用见[公开 SDK 与 CLI](../../docs/api.md#offline-audio-inspection)。

## 查询

- `selection.kind = mix` 使用完整工程。默认测量最终 Master 和每条总线直接送入 Master 的信号，在一遍图执行中获取。
- `audition` 的 `trackIds` 可以选一条或多条轨。仅禁用未选轨上的 pattern / sample clip。保留同一乐器实例、效果器、路由和控制轨。工程有速度自动化时，使用原工程的有效速度表。
- `compareWithout` 禁用所选轨的演奏片段。`compareBypass` 按 `instanceId` 强制旁通一个通道或总线插入，包括覆盖该插入的 bypass 自动化和宿主命令。
  比较固定种子、时钟和增益，输出原 Master、变体、两者的有符号逐采样差值，还运行一个独立的原工程基线。`baselineRepeat` 给出两次原工程之间的差异，用于识别插件波动。比较包含共享效果和侧链产生的间接变化。
- `probe` 保留指定通道乐器的插件、预设状态、参数、资源和已启用的辅助端口，在 120 BPM、4/4、无插入的隔离工程上每小节触发一个音，持键 900 ms。
  省略 `notes` 时按原工程有效调度选择最多八个最常使用的键，采用各键的首次力度。无调度音符时需提供明确的 MIDI 音高与力度。报告保存实际试奏配方。

## 取样与时间

| 位置                       | 实际测量的信号                                                                           |
| -------------------------- | ---------------------------------------------------------------------------------------- |
| `master`                   | 整个图的最终浮点立体声输出，含 Master 限幅                                               |
| `instrument`               | 乐器处理完成后的主端口或已启用辅助端口，位于宿主叠加采样之前。共享乐器的上游轨列在目录中 |
| `clip`                     | 指定采样片段经解码、时间处理和 tone 后，片段 level/gain/pan 之前的 PCM                   |
| `postInserts`、`postFader` | 通道主端口与宿主采样的混合，在通道插入后和推子后的两个位置                               |
| `bus`                      | 总线插入和推子之后。直接分析 Master 总线时，位于主保护限幅器之前                         |
| `masterSend`               | 指定总线直接送入 Master 的已补偿信号。间接路由和侧链可以在这一路数字静默时继续影响总混   |

时间窗采用绝对半开帧区间，选区支持小节、拍、秒、帧和 marker。渲染从帧零推进，使用完整工程的 block 边界，再裁出选区。`tailSeconds` 沿同一工程时间轴延长终点，曲中后续实际演奏会进入延长段。图上音符使用宿主 swing 后的调度时间，测量使用实际发声时间。每个端口记录自己的已知图延迟。插件内部生成的音符和录音内的音高没有宿主调度身份。引擎沿用普通离线导出的 solo 策略和 256-sinc 采样准备。

## 输出与证据

- `inspection.json` 索引记录快照 SHA-256、revision、种子、采样率、范围、小节拍速拍号、marker 和端口。每条信号带一个 SHA-256，输入是窗口内交错排列的小端 float32 左右声道 PCM。
- 每次检查都同时发布独立的 `analysis.json` 和 PNG。`oxitone inspect … --json` 将此文件原样写到标准输出，工程日志走标准错误。SDK 的 `readAudioAnalysis(report)` 或 `readAudioAnalysis(path)` 返回同一份有类型的结果，独立复制的 JSON 也可以读取。格式标识为 `oxitone.audio-analysis`，`formatVersion` 为 1。已有 v1 索引仍可解析。旧索引缺少 `analysis` 时，重新渲染即可取得完整频谱矩阵。[JSON Schema](../../schemas/audio-analysis.schema.json)
- `overview.png` 按共享时间轴排列定标频谱、段落标记、工程音符、活跃轨以及实测输出。总览最多展示八条编排轨和十四路输出。`observations.md` 提供可引用的帧、首个演奏音、路由和实测电平。对足够短的选区，乐器还列出首个在窗内按下的音在持键中几个时点的整端口电平及实际列区间。
- `events.ndjson` 流式给出音符开关和跨越选区起点的持键。`catalog.json` 保存对象、共享通道、片段、有效端口映射、发送、自动化和参数变更。`measurements.json` 保存各小节组、各时间列的量值及各轨演奏/采样活动。PNG 最多 512 列，分段最多 64 组。精细查询可缩小范围。
- 概览频谱默认聚焦 Master。显式请求的每条信号具有详细图，传 `includeAudio` 增加选区内逐信号的 float32 WAV。STFT 使用居中周期 Hann、4096/1024 帧双窗、650 Hz 分界和 256 帧步长，两侧边界零填充。每列取时间和频率格点峰值，立体声先按功率合并，对数频率显示 20 Hz 至 Nyquist 或 20 kHz 中的较小值，固定色阶 −84 至 0 dBFS。RMS、中侧 RMS、sample peak、true peak 和 integrated LUFS 独立计算。零能量和不满足响度门限的指标使用 JSON null，`digitalSilence` 专门标记逐采样静默。
- 结果在输出父目录内的一次性子目录中写完后原子发布；失败时清理本次临时输出。每次生成新的测量。仅凭相同的快照哈希无法判定外部插件执行结果可复用。

原生回归覆盖多端口时序、拍号和变速边界、跨音符裁切、采样与通道区分、纯侧链的间接影响、反相频谱和普通 WAV 的逐采样一致性。

### 结构化读取

`analysis.json` 内嵌 `catalog`、按绝对帧排序的 `events` 和实测的 `signals`。先用 `catalog.tracks`、`catalog.channels` 和 `events[].trackId/channelId` 定位演奏者，再用 `signals[].tap` 选择乐器端口、处理位置或 Master。采样片段可以通过 `catalog.sampleClips[].trackId/sampleId` 定位。导出保留跨选区的 `heldAtStart` 和原始起音帧。

- `regions[i]` 给出小节组的帧区间、拍速和拍号，`signals[s].regions[i]` 是相同区间内的电平。`trackActivity[].columns` 表示演奏与采样活动，力度以 1 至 255 表示，0 表示无活动，采样片段占用列记为 255。
- `columnEdgesFrames[c]` 和下一项是时间列的绝对起止帧，左闭右开。帧以十进制字符串传输，除以 `sampleRate` 可换算为秒。各路信号的 `columnRmsDbfs[c]` 与 `columnBandPeaksDbfs[c]` 共享该列。六段宽频带按 80、250、1000、4000、8000 Hz 分界，各项为带内最强 FFT 格点的 dBFS。
- `signals[s].spectrogramDbfs[c][b]` 是绘图使用的同一份 STFT 功率格点，换算为 dBFS 并四舍五入到 0.1 dB。`spectrum.bandCentersHz[b]` 给出第 b 个频带的中心。矩阵内 `null` 表示该格点功率为零。有限值保留图片色阶以外的微弱或过载信号。整个矩阵为 `null` 表示该端口只采集了电平。默认首个端口有频谱，可通过 `taps` 明确选择每个需要频谱的音源。

一次常规 SDK 调用只把索引传回 JS。离线写入器逐个写入事件、逐列写入频谱。CLI 可将完整 JSON 流式重定向到文件。文本模型可先读取 `regions`、单个端口的电平与六段频带，再选择需要的频谱矩阵区间。

## 本地模型阅读实验

八个双音源编排穷举晚进、持键时衰减和间接送入 Master 三种性质在 A/B 之间的分配。前四个用于开发摘要，后四个用于检查未参与调试的组合。冻结每个工程的答案后再渲染。提供给模型的图片只包含总混频谱。各条件共享原图、问题、模型和 token 上限，附加信息按条件增加。音频条件提供两个端口各自首次按键后的 1.25 秒原声。

从已构建的仓库运行 `node benchmarks/audio-inspection.mjs target/inspection-reading`。安装 MLX-VLM、Pillow 和 SoundFile 的 Apple Silicon Python 环境可运行以下命令，模型路径指向已下载的权重。

```sh
python benchmarks/audio-inspection-read.py target/inspection-reading /path/to/vision-model --model-id name@revision
python benchmarks/audio-inspection-read.py target/inspection-reading /path/to/audio-vision-model --model-id name@revision --audio --constrained
```

实验保留输入、原始回答、模型权重哈希和耗用的 token。`--constrained` 仅约束输出格式，允许全部 27 种答案组合。样本来自同一个合成编排族，覆盖身份归属与定位。实际作品的听感与创作偏好仍需独立评审。[首轮实测结果](../../benchmarks/results/2026-12-05-audio-inspection.json)
