# Oxitone 格式、资源和导出

离线导出与 AI 观察共用渲染图。区间图像和独立的 `analysis.json` 来自同一遍测量。总混、音源端口、分组试听、A/B 和数字频谱的语义见[离线音频观察](26-audio-inspection.md)。

DAW Save 通过 [Document Service](18-project-daw.md) 保存 TypeScript 目录或
[OXI1 单文件工程](29-oxi-desktop.md)。两者保留源码及其生成结构。GPUI 导出从已接受的
快照读取资源，另选目标写入音频；单文件工程默认输出在原文件旁，禁止写入临时工作树或覆盖
`.oxi` 文件。下文是 `Project.save` 的 JSON 快照契约，不包含 Pattern source DAG。
源码表达和 journal 事务见 [15](15-source-authoring.md) 与 [17](17-project-source-session.md)。

## 默认渲染

普通工程的 `render` 是离线导出，默认只生成 WAV。生成 ES 模块或 WebAssembly 播放环境需要单独显式构建，
不作为创建、保存或音频导出的副作用。未指定结束时间且内容长度为零时提示先放置 Pattern 或音频片段。
CLI 省略输出路径时在源码工程根目录、独立入口或 `.oxi`、快照文件旁使用输入主名，便携工程使用
`song`。格式默认 `.wav`，显式 `--format` 决定扩展名，分轨使用 `-stems` 目录。
CLI 和桌面默认文件名使用 `ifExists: "number"`。编码在同卷临时目录完成，发布时跳过已有文件、
目录与符号链接，依次试用 `song-2.wav`、`song-3.wav`，分轨使用 `song-2-stems`。
macOS 与 Linux 使用排他重命名发布完整文件或目录。并发导出不得相互覆盖，报告列出最终路径，
编码失败时释放本次暂存。编号模式只接受单个主文件或一组分轨目录，多主文件或自带独立
路径的格式目标返回 `InvalidProject`。SDK 与 CLI 显式指定的目标默认沿用 `replace`。
带扩展名的单文件音频目标必须使用受支持的音频扩展名。
桌面端仅导出最新有效草稿。编辑仍在提交或求值时显示等待状态，错误或冲突不得回退到旧图。
路径栏省略单文件扩展名时按所选格式补齐，已有扩展名必须与格式匹配。切换主混音和分轨时保留歌名中的点号。
明确替换文件时拒绝符号链接和 Unix 硬链接。自动编号模式遇到同名链接时跳到下一个候选。保存面板明确确认替换的单个文件只对本次
相同路径有效；修改路径、切换格式或切换分轨恢复编号模式。完成后可在 Finder 定位到实际导出。

## 快照目录

可移植 JSON 快照使用以下布局。

```text
my-track/
  oxitone.project.json       # ProjectSnapshot（canonical JSON）
  assets/
    <content-hash>.wav       # 原始或导入后缓存的媒体
  locks/                      # 可选工具生成，不属于语义模型
```

`oxitone.project.json` 必须包含 `formatVersion`、`protocolVersion`、`projectId`、`revision`、`seed` 和规范化数组。数组按 stable ID 排序，浮点使用有限十进制，bigint frame 使用十进制字符串。资源用相对 URI + SHA-256；绝对路径不得进入可移植项目文件。

Canonical JSON 的字节级规则（`@oxitone/protocol` 与 `oxitone-core` 的编码器必须逐字节一致，实现对拍 fixture 在 `schemas/fixtures/`）：

- 对象 key 按字典序排序（协议 key 均为 ASCII）。
- 元素全部带字符串 `id` 的数组按 `id` 升序排序；其他数组保持 authoring 顺序。
- 数值必须有限；整数值写在 JSON safe-integer 范围内、不带小数部分，其余浮点用 ECMAScript 最短 round-trip 十进制（与 `JSON.stringify` 一致）。
- `u64` frame/revision 一律无符号十进制字符串（无前置零）；Beat 为约分后的 `{ "numerator": <safe integer>, "denominator": <u32> }`。
- 2 空格缩进、LF 换行、文件末尾一个 LF。

未知字段读取时忽略但保留在 round-trip metadata（若实现支持）；未知 major version 拒绝。写入采用 temp file + fsync + rename，避免中断产生半个项目。

已实现 `project.save(directory, { assetBaseDir? })` 与 `@oxitone/core` 的
`saveProject(snapshot, directory, options?)` / `loadProject(directory)`。manifest 使用
上述快照字段，并附加 `formatVersion: '1.0'`、`projectId`（必须与 snapshot.id 相同）。
加载返回 `{ snapshot, assetBaseDir }`；snapshot 保留相对 URI，可直接传给 native
`compile(engine, snapshot, { assetBaseDir })` 或 renderWav。`Project.fromSnapshot` 与
`Project.load` 可进一步恢复可编辑 builders，并保留 stable ID、note ID/顺序、rational
beat 和显式 clip defaults；未知字段目前丢弃，未实现扩展 metadata 回写。
`Project.load(directory)` 直接返回 Project，其 assetBaseDir 默认用于后续保存、编译与
WAV 导出；仅解析 snapshot 时用 `Project.fromSnapshot(snapshot, {assetBaseDir?})`。
恢复会校验 clip 与 Track 列表的一对一归属；不会丢弃未放置的 Pattern 或重排其 notes。

保存对所有 Sample 源字节验证 SHA-256 后，以 `assets/<sha256>.<format>` 发布不可变
资源；文件先写临时路径并 fsync，通过 link 发布且不覆盖已存在内容，已有文件必须
hash 相符。资产目录 fsync 完成后，manifest 才 temp+fsync+rename，再 fsync 项目目录。
rename 前失败保留旧 manifest；rename 后目录 fsync 失败仍会报告文件系统错误。
已发布但未引用的资产可能在失败保存后留下，不自动删除。原始文件、内存 snapshot 和
revision 不变。压缩格式此步骤复制原字节，不是导入阶段的标准化 WAV 转码。

加载校验 format/protocol 版本、manifest 字段、资源引用和所有 asset hash；拒绝绝对
URI、`..`、反斜杠和经 symlink 逃出项目目录的资源。资源缺失/hash 错误和 I/O 失败报
`AssetUnavailable`，结构/路径错误报 `InvalidProject`，版本错误报
`ProtocolVersionUnsupported`。DSP 图完整性与插件参数仍由 Rust compile 校验。

CLI render/export-midi 同时接受这个工程目录或标准文件名 `oxitone.project.json`，
复用 loadProject 的全部校验；直接 snapshot JSON 的资产按该 JSON 所在目录解析。

## Sample 导入策略

导入阶段识别 WAV、AIFF/AIFC（含 8/12/16/20/24/32-bit int 与 IEEE float32/float64）、FLAC、MP3/MP4/M4A 音频轨、ADTS AAC（解析 ADTS 帧头并向 AAC 解码器注入 MPEG-4 AudioSpecificConfig）和 Ogg Vorbis。样本解码后统一转换到有限 `f32`，并与源采样率差异通过可配置 windowed-sinc（`64-sinc` / `256-sinc` / `512-sinc`，默认 `256-sinc`）高质量重采样对齐。大于 2 声道采用 Oxitone 矩阵下混为立体声（中置 C 按 `1/√2` 等功率混入 L/R，5.1 LFE 按 `0.5` 等量混入 L/R，Ls/Rs 各按 `1/√2` 分别混入 L/R）。不能静默覆盖用户原文件；失败时给出 asset path、format 和稳定错误码：容器/编码/位深/声道布局无法表示时报 `SampleFormatUnsupported`，content hash 不匹配或资产不可读时报 `AssetUnavailable`。

原生与 Web 离线渲染可通过 `resampleQuality` 选择 `64-sinc`、`256-sinc`（默认）或
`512-sinc`。该档位控制录音转到渲染时钟、采样播放和变速插值，以及原生编码前的时钟转换。
同次导出的所有格式和分轨共用该设置。整数位置的同速播放可逐样本直通。切换档位必须重新
准备依赖该设置的样本。位深、抖动、码率、编码器的 `quality` 和 FLAC 压缩等级分别设置。
以 44.1 与 48 kHz 互转为例，`64-sinc` 在 20 kHz 已有明显衰减，
`256-sinc` 和 `512-sinc` 在此处接近单位增益，后者的通带更接近奈奎斯特频率。
`pnpm test:audio-quality` 用公开接口切换这三个档位，检查实际写出文件的高频响应与混叠残留。

WAVEFORMATEXTENSIBLE 按有效位数读取左对齐整数并屏蔽低位填充，包括 24-in-32。
AIFF/AIFC 接受协议能表达的正整数 Hz，拒绝非整数采样率。IEEE 浮点输入保留有限
`f32` 可表示的微弱和超满幅电平。不得跳过坏包、忽略截断帧、错误步长或流中途的
采样率及声道布局变化。多通道优先用声明的 speaker mask，未标注时沿用约定通道
顺序。下混在 `f64` 中补偿累加，拒绝无法识别的方位及超出有限 `f32` 的结果。
为保留独立的低频素材，Oxitone 给 LFE 两路各 0.5 增益。此处与
[ITU-R BS.775-3 图 7](https://www.itu.int/dms_pubrec/itu-r/rec/bs/R-REC-BS.775-3-201208-P%21%21PDF-E.pdf#page=18)
中的典型下混有别。下混后不归一化，有限的超满幅电平可以保留到浮点总线。

AIFF/AIFC 在原始 80 位字段上验证整数 Hz，并读取 `CHAN` 中的
[Core Audio 声道布局](https://developer.apple.com/documentation/coreaudiotypes/audiochannellayout)。
按布局标签、声道位图或逐声道描述解析扬声器顺序，区分中置、后中置、侧置与 LFE。
拒绝矛盾的声道数、未知位置和无法以扬声器矩阵表示的编码。未标注的素材沿用
声道数约定。七声道 ALAC 在 Symphonia 0.6 中解码后的排列为 L、R、C、LFE、Cs、Ls、Rs。

## 多格式离线音频导出（`renderAudio` / `renderWav`）

`renderAudio`（及兼容单/多格式选项的 `renderWav`）在单次图渲染 Pass 中流式编码并原子落盘多种目标格式，共享统一的 TPDF dither（`f64` 精度）、4x oversampled true-peak 与 EBU R128 loudness（`BiquadF64`）计量：

- **WAV**：16-bit PCM、24-bit PCM 或 32-bit float little-endian，默认 32-bit float；超 4 GB 限制报 `WavTooLarge`。
- **FLAC**：原生端以 `rusty_flac` 按每声道 4096 帧流式编码，保留渲染采样率与帧数。
  支持 16/24-bit 整数和 `compressionLevel: 0..=8`（默认 5）。默认或 `float32` 目标
  使用 24-bit PCM，默认开启 TPDF。末包保留实际帧数，关闭文件前回填 STREAMINFO 的
  帧数、包大小范围和 PCM MD5。超出 20 位采样率或 36 位帧数时拒绝写出。
- **MP3** 支持 CBR（`bitrateKbps`，默认 192 kbps，取当前采样率下最接近的可用值）
  和 MTRH VBR（`quality: 0..=9`）。`FlushGap` 刷出编码尾后回写 Xing/Info 和 LAME
  延迟、填充。CBR 音频帧太短放不下标签时，仅首个元数据帧使用较高码率，
  按实际音频包数和输入帧数求出尾填充，保留音频帧码率。CBR 另写 ID3v2.3
  `iTunSMPB` 注释以便 Core Audio 按原长读取。标签缺失或 CBR 长度校验失败时终止导出。
- **OGG Vorbis**：非 Wasm 原生宿主与采样编码共用 `oxivorbis` 的 Quality VBR 写入器（`quality: -0.2..=1.0`，默认 0.5）。
- **M4A / AAC（macOS）** 通过 AudioToolbox 编码 AAC-LC（MP4 `.m4a` 与 ADTS `.aac`）。
  先指定长期平均码率模式，再从当前输出采样率的可用范围中选择最接近目标的值
  （默认目标 192 kbps）。重新同步转换器后核对模式、码率和质量档位（至少 medium），
  查询、设置或验证失败时返回错误，保留目的地的原文件。
- **时钟适配**：WAV 与 FLAC 保留图时钟。FLAC 常用高采样率可直接写入帧头，
  包括 176.4/192 kHz。自定义整数 Hz 若不能在帧头中单独表示，则保留在 STREAMINFO，
  这类文件不在[可流式解码子集](https://www.rfc-editor.org/rfc/rfc9639.html#section-7)内。
  根据 [FLAC 帧头采样率字段](https://www.rfc-editor.org/rfc/rfc9639.html#section-9.1.2)，
  在工程允许范围内，超过 65535 Hz 且不能被 10 整除的采样率会触发此情况。
  此时 macOS 系统解码器可能读不到音频帧。需要保留原时钟并在 Mac 上播放时建议使用 WAV。
  MP3 / M4A / AAC 的输出上限为 48/44.1 kHz，Ogg 为 192/176.4 kHz。MP3 和 AAC
  的低端非标准时钟向上匹配可用档位。时钟改变时，编码器前的 `RateAdapter` 使用本次
  导出的 `resampleQuality`。转换后对幅度大于 0.985 的样本施加连续可微且低于满幅的软限制，
  其余样本保持原值。

`RenderFileReport` 按文件报告实际格式和输出采样率。WAV 和 FLAC 返回最终
`bitDepth` 和 `dither`，浮点 WAV 的抖动固定为 `"none"`。仅 FLAC 返回编码器实际
配置的 `flacStreamableSubset`，此标志不保证播放器支持该采样率。MP3 CBR、M4A 和 AAC
返回编码器采用的 `targetBitrateKbps`，该目标值不计封装和元数据开销，成品平均
码率可能不同。MP3 VBR 和 Vorbis 省略此字段。各文件的电平在编码前测量。

裸 ADTS AAC 按完整编码包写出，无法从文件准确得知原始音频的起止位置。解码保留
编码延迟及尾填充。需要与其他轨道精确对齐时优先使用 WAV、FLAC 或包含时间信息
的 M4A。导出报告的图延迟以工程渲染帧计，独立于编码器填充。

编辑只写 `SampleEditSpec`，保持原始资源不可变。`trim → removeDc → declip → level → normalize → fadeIn/fadeOut → SRC` 在 prepare/offline cache 阶段顺序应用；实时播放引用已经准备好的 PCM segment。

`@oxitone/samples#importSample` 默认调用 Rust `inspectSample` 进行只读导入，
按文件签名识别 WAV/AIFF/FLAC/MP3/MP4/M4A/ADTS AAC/Ogg（`OggS`），完整解码后报告源文件 SHA-256、解码维度、
decoder 名称及声道转换。PCM 的采样率保持原值，SRC/trim 在 prepare 应用；大于 2 个
声道按 Oxitone 矩阵下混为 stereo，帧数表示解码结果（压缩格式启用 gapless 裁剪：Ogg
按 granule position、MP3 按 Xing/LAME Info tag，MP4/M4A 规则见下文）。
WAV/AIFF decoder 标识为 `oxitone-wav-v1`/`oxitone-aiff-v1`，FLAC 为
`rusty_flac 0.7`，其他压缩格式为 `symphonia 0.6/<codec>`。文件系统路径支持 Unicode 和空格。

识别音频前按照 [ID3v2 头部长度](https://id3.org/id3v2.4.0-structure)跳过前置标签，
原始哈希仍覆盖完整文件。压缩文件声明与解析所得容器必须一致，M4A/MP4 共用
ISO 容器。两种标签可同时引用相同内容，其他容器不能替代。Ogg 按[页面长度和流序号](https://www.rfc-editor.org/rfc/rfc3533)定位
所选音轨的完整 EOS 页，避免载荷内容和其他流影响帧数。缺失结束页时拒绝导入。
压缩解码直接追加各声道平面，不额外保留整段交错 PCM。

FLAC 校验帧 CRC、序号、总帧数和存在的 PCM 校验和，先以整数恢复立体声差值
（32 位原音的差值可达 33 位），再一次性转为 float32。下混按
[RFC 9639 的声道次序](https://www.rfc-editor.org/rfc/rfc9639.html#section-9.1.3)，
也识别 [WAVEFORMATEXTENSIBLE_CHANNEL_MASK](https://www.rfc-editor.org/rfc/rfc9639.html#section-8.6.2)。
ALAC 有效位深读取解码配置，避免将解码缓冲位宽当作原始位深。

MP4/M4A 按所选音轨 ID 读取 [edit list](https://developer.apple.com/documentation/quicktime-file-format/edit_list_atom)。
对 v0/v1 中单段正常倍速的媒体剪辑，分别按媒体时钟换算起点、按影片时钟换算时长，
再限制在实际解码帧数和媒体声明结束位置内。前置空剪辑只改变影片中的位置，不生成
PCM。Apple `iTunSMPB` 的延迟、填充和实际长度须与解码帧数相符，不二次扣除
[编码延迟](https://developer.apple.com/documentation/quicktime-file-format/the_timing_and_synchronization_problem)。
导入不拼接多段剪辑，也不猜测无时间信息的编码延迟。历史缓存保持只读，受旧解码
影响的资源需从原始文件重新导入并更新采样引用。

指定 `importSample(path, { cacheDir, assetBaseDir? })` 时，Rust 控制线程把任意支持的
源格式解码为 `wav-f32-v1`：原采样率、mono/stereo、little-endian float32，无增益归一化、
裁剪、dither、SRC 或 edits；保留解码后的精确 PCM 与有效 WAV forward loop。WAV `smpl`
的 inclusive end 在读取时转成内部半开区间，写缓存时反向转换。非有限 PCM 拒绝，
RIFF 超过 u32 长度报 `WavTooLarge`。文件名为 `<WAV字节SHA-256>.wav`。
缓存使用同目录 create-new 临时文件、flush/fsync、hard-link 原子发布和目录 fsync；
不覆盖原文件或已有资产。并发相同导入收敛到同一文件；已有损坏文件、symlink 或非普通
文件以 `AssetUnavailable` 拒绝，不静默修复。失败可能留下已发布但未引用的完整资源，
正常错误返回会清理临时文件，进程被强杀时可能留下临时文件；无自动垃圾回收。

两种导入都返回并持久化可选 `SampleRef.provenance`：sourceSha256/sourceFormat/
sourceSampleRate/sourceChannels/sourceBitDepth?、decoder、channelLayoutAction，缓存导入
另带 `cacheEncoding: 'wav-f32-v1'`。不保存机器路径；旧项目省略此字段仍有效。
SampleRef 的顶层 hash/format 始终描述实际播放资产，provenance 只是来源记录，不用于
prepare 资源查找。缓存导入后可删除源文件，保存/移动/恢复工程仍只依赖缓存 WAV。
缓存目录相对 assetBaseDir（或 cwd）解析；指定 base 时输出必须在其内部，源文件可在
外部。默认只读导入仍要求源文件位于 base 内。每次导入重新读取并解码源文件以发现变化；
缓存文件复用避免重复发布，prepare 使用 WAV。PCM 始终留在 Rust，显式 assetBaseDir
可用于 compile、Session.update 和 render。

### Soundpack 缓存与溯源

`@oxitone/soundpacks` 与 `oxitone soundpacks <list|install|verify>` 管理本地音源缓存（默认
`~/.cache/oxitone/soundpacks/<assetPackId>/`，可通过 `$OXITONE_SOUNDPACK_DIR` 或 `--cache-dir` 覆盖）：

- 音源仅使用 `CC0-1.0`、`Unlicense`（`modern-edm-kit`，同属公有领域）、`CC-BY-3.0`（`salamander-grand`、`cp80-electric-grand`、`wurlitzer-ep200`、`pianet-t`）与 `CC-BY-4.0`（`pop-grand`、`concert-hall-grand`、`rhodes-stage`、`soprano-saxophone`、`alto-saxophone`、`baritone-saxophone`、`modern-rock-kit`）；所有上游文件均固定 commit SHA、
  字节长度、格式/采样率/声道/帧数与 lowercase SHA-256。
- 下载写入同目录 `.partial` 临时文件，按声明字节上限流式校验长度与 SHA-256 后原子重命名；支持 `seedDirs`
  在校验 hash 后离线复用本地缓存。
- 安装后在 `<cacheDir>/<assetPackId>/CREDITS.txt` 与 `<cacheDir>/CREDITS.txt` 写出完整 SPDX 许可与署名清单。
- 运行 `project.save(dir)` 时，被音轨引用的 soundpack 采样按常规 `SampleRef` 复制并校验 SHA-256 进入可移植工程的
  `assets/` 目录，脱离机器缓存路径仍可独立渲染。

## WAV 导出

`renderWav` 默认 32-bit float little-endian WAV，支持 16-bit PCM 和 24-bit PCM。写入 RIFF/WAVE header、fmt、data；文件大小超过 RIFF 限制时返回 `WavTooLarge`，Phase 1 不隐式切 RF64。render options 中的 start/end 用 bar/beat/timecode/marker 之一，不能混用；`tailSeconds` 明确是否渲染效果尾音。

- **Dither**：bit depth 降低只在导出边界发生。16/24-bit 导出默认加 1 LSB TPDF dither（`dither: 'none'` 可关闭）；32-bit float 不加 dither。dither 使用项目 seed 驱动的 versioned PRNG，保证相同快照导出字节一致。
- **Stem 导出**：`stems: 'mixer-channels'|'tracks'` 时 `path` 是输出目录，master 文件始终附带。Mixer stems 使用同一 RenderGraph、seed 和 transport 区间，在各 bus 送入 Master 前、完成 PDC 后 tap；包含该 bus 实例直接送往 Master 的辅助输出，其余输出计入最终送入 Master 的目标 bus。求和重建的是这些 bus 对 Master 入口的贡献，不包含 Master inserts/fader 和最终 limiter；不能与经过非线性 Master 处理的文件直接逐样本相加比较。Track stems 分别关闭其他 Track 的 Pattern 与音频片段后通过完整图导出，保留辅助输入输出、侧链、效果路由，以及放在其他 Track 上的自动化片段；目标 Track 不使用的 Channel 不参与该轨渲染；非线性/跨 Track 处理不承诺分轨求和等于总混音。
- **单轨混缩**：见下方 [单轨混缩](#单轨混缩)。
- 单目标和多目标分轨同样继承每个目标的位深、压缩与 dither 选项。各轨以稳定 ID
  区分噪声序列，重复导出可复现。Master 与全部分轨路径在一次导出内统一分配，
  文件名大小写、清洗后重名、同格式多目标及已有编号之间的冲突按序消解。
  RIFF 长度检查包括 36 字节的 chunk 开销。编码前拒绝非有限 PCM 与长度不同的平面。
- **Render report**：每次导出返回每个文件的 `durationSeconds`、`peakDbfs`、4x oversampled `truePeakDbfs`（结束时 `flushed_true_peak` 排空多相 FIR 尾帧）、EBU R128 `integratedLufs`，以及图内部总延迟 `graphLatencyFrames`。电平取自目标采样率转换之后、量化和编码之前的 PCM。loudness 计算与导出共用同一遍渲染，不允许二次渲染引入差异。
  DAW 明示编码前电平，多文件显示母带，真峰值使用 dBTP。整数饱和、抖动和有损编码均可能改变成品，交付前应解码文件复测。
- 导出和预览都调用 `oxitone_dsp::meter` 的 K 加权和综合响度计算。48 kHz 的两级滤波分别对照 [ITU-R BS.1770-5](https://www.itu.int/rec/R-REC-BS.1770/en) 附件 1 的表 1、表 2，其他采样率按工作频率双线性预畸变并归一化 Stage-2 RLB 高频通带增益（44.1–192 kHz 下 1 kHz 偏差 `< 0.01 dB`）。两级之间保留双精度，直到加权、平方与能量累加完成。
- 计量从当前信号的第 0 帧起每 100 ms 统计一次双声道能量。第 n 个区间的结束位置按
  `floor((n × sampleRate + 5) / 10)` 帧计算，等于半帧时向上取整。11,025 Hz 下交替
  消费 1,103 和 1,102 帧，不能用固定间隔截断。窗口均方按所含区间的能量之和除以实际
  帧数，瞬时响度使用 4 个完整区间，短期响度使用 30 个。
- 综合响度对完整的 400 ms 窗口做两轮筛选，先排除不高于 −70 LUFS 的窗口，再同时应用
  绝对门限和相对门限（第一轮均值减 10 LU）。不对末尾不足 100 ms 的部分补零。预览按
  保留历史计算，切换采样率时清空计量状态。导出和检查按完整文件计算。计量不改变送给编码器的 PCM。
- Metronome 默认不进导出，`includeMetronome: true` 时混入 master 与所有 stem。

### 单轨混缩

`track: { id, tap }` 把一个 Track 渲染成一个文件，用于在大型工程中以音频替换已完成的轨道。

- `tap: "mixer-input"`（默认）：取 Channel inserts、fader、pan 之后、进入任何 bus 之前的信号，扣除 Channel
  延迟，`graphLatencyFrames` 为 0。Track 送往多个 bus（含辅助输出）时求和为一个文件。把文件放在同一 bus 的
  Channel 上从第 1 小节播放，再关闭原 Track，总混音在浮点误差内保持不变。多 bus 路由无法用单个文件还原。
- `tap: "master"`：经过 bus、send、Master inserts/fader 和 limiter。延迟照常报告，不裁剪。
- 区间默认覆盖整个工程，不只是该 Track 的内容，使文件与工程对齐。`start`/`end`/`tailSeconds` 与普通导出相同。
- 显式点名的 Track 忽略自身的 enabled/mute/solo，以及 `respectSolo` 下其他 Track 的 solo。Channel 与 bus 的
  静音照常生效。其他 Track 上的自动化片段继续作用，其 Pattern 与音频片段不发声。侧链和 Master 处理只听到该 Track，
  因此依赖其他轨触发的 ducking 不会写入文件。
- 文件报告的 `stem` 是 Track ID。位深默认 32-bit float。`mixer-input` 位于 limiter 之前，峰值可能超过 0 dBFS，
  整数或有损格式会削波，DAW 在导出后提示改用 32-bit float WAV。
- 与 `stems` 同时使用、未知 ID、`mixer-input` 加节拍器分别在 `$.stems`、`$.track.id`、`$.includeMetronome` 返回
  `InvalidProject`，不写文件。
- CLI：`oxitone render … --track <名称|ID> [--tap mixer-input|master]`。ID 优先，名称必须唯一，重名时列出候选 ID。
  省略输出时文件名为 `<工程>-<轨道>.wav`，沿用编号规则。

### 原地混缩

DAW 的 `bounceTrack` 请求把一个 Track 换成它自己的混缩，是一次 Document 事务，对应一步 Undo。

- Document Service 用已接受的 revision 离线渲染 `mixer-input`、32-bit float 的全工程文件，冻结为
  `assets/samples/<hash>.wav`，再追加一条 `.bounceTrack({ track, sample })`。临时文件在成功或失败后都删除；
  Undo 保留不可变缓存文件。渲染期间文档服务不处理其他请求。
- 新建名为 `<轨道> (bounced)` 的 Channel 和 Track，追加在末尾，接到原 Track 的 bus。音频从第 1 小节开始，
  `tempoSync: "off"`。原 Track 的 mute/solo 复制到新 Track，发声 Channel 有 solo 时新 Channel 也设为 solo。
  最后关闭原 Track，其内容保留，可随时重新打开。
- 关闭的 Track 不再播放自己的自动化片段。控制 bus、tempo、其他 Track 或共用 Channel 的片段移到新 Track 的同一位置。
  只控制该 Track 自己的 Channel、插件或采样片段的自动化已写入音频，留在原 Track。
- 下列情况在渲染前拒绝，返回 `EditNotRepresentable`：发声 Channel 到达多个 bus（含辅助输出）、没有 Channel、
  Track 已关闭。渲染结果为静音时同样拒绝。未知 index 返回 `EditTargetMissing`。失败不改变草稿。
- 侧链只进入 Mixer inserts，位于取样点之后，因此替换前后的 ducking 不变，新 Track 也继续触发原 bus 的侧链。
- 之后修改 tempo 不移动已写入的音频；工程末尾之后的 Channel 效果尾音不包含在内。
  原 Channel 仍被其他启用的 Track 使用时继续运行，不节省该 Channel 的 CPU。

## Ogg Vorbis 导出

`encodeOggVorbis({ path, output, quality?, startFrame?, frames? })`（`@oxitone/native`，
由 `oxitone` 与 `@oxitone/samples` 重新导出）在控制线程把任意可导入文件或其帧区间
`[startFrame, startFrame + frames)` 通过 [oxivorbis](https://docs.rs/oxivorbis/0.1.0/oxivorbis/) 编码为 Ogg Vorbis。
采样转换保留原时钟，超过 200 kHz 时拒绝编码。quality VBR 范围 -0.2..1，采样默认 0.4、
整曲默认 0.5。非负值乘以 10，负值乘以 5，连续映射到 oggenc 的 -1..10。
输入经与导入相同的解码器读取。PCM 不进入 JavaScript。两条路径在编码边界将非有限值
替换为零，有限值夹到 [-1, 1] 后直接以 f32 分块送入编码器。已有非结尾音频页时直接流式输出。
短流单独把首个仅用于重叠的音频包写到粒度位置为 0 的页上，保留结尾页的实际帧数，
使 FFmpeg 与原生导入器都可正确裁剪。长流不缓存整个文件。

采样转换在同目录独立临时文件内边写边计算 SHA-256，flush、fsync 后原子覆盖目标，
失败不留下半写文件。Ogg stream serial 由输入 SHA-256 与区间派生。相同编码器版本、
输入和设置产生相同字节，升级编码器可能改变哈希。`encoder` 为 `oxivorbis`。返回 `{ path, sha256, format: 'ogg', sampleRate, channels, frames, encoder }`；
`startFrame` 和 `frames` 只接受非负安全整数或 `u64` 范围的 bigint，调用原生接口前校验并定位错误字段。
区间越界、空区间或 quality 越界报 `InvalidProject`，编码或写入失败报 `AssetUnavailable`。
导出后由导入器读回得到相同帧数。渲染与编码分开：典型用法是 `renderWav` 写 float32
WAV，再从其中截取所需帧编码。编码器仅在原生宿主（`oxitone-samples` 的 `ogg-encode`
feature，由原生 render 与 napi 开启）；Wasm 与浏览器入口不提供该函数（browser 入口抛 unavailable）。

## MIDI 导出

Track mute 排除该轨音符；Solo 为试听状态，MIDI 导出忽略它。WAV 的现有 respectSolo
选项同时适用于 Track、Channel 与 Bus，默认 false。M/S 的调度与时间线行为见 [23](23-daw-controls.md)。

输出标准 MIDI File Type 1，PPQ 默认 960（可配置但必须记录）。Conductor track 写 tempo/time-signature/name；markers 以 marker meta event 写入 conductor track。每个 Oxitone Track 写 note-on/off 和声明的 CC automation。Note 时间由 beat 按 `round-half-up(beat * PPQ)` 转 tick（与 transport 的 frame 换算同一确定性四舍五入规则，以精确有理数计算），并修正同 tick 的 event ordering：同 tick 上 note-off 先于 note-on；tick 舍入产生的零时长 note 保证其 note-on 先于自身 note-off。Note velocity 0..1 映射为 `1 + round-half-up(v * 126)`（即 1..127，0 不映射为 0 以避免被部分接收端当作 note-off）。MIDI export 不读取外部 MIDI，也不导出不可映射的 synth/effect 参数；报告 skipped automation diagnostics。

展开规则与 transport scheduler 一致（`loopCount`、exclusive `lastBeat` 裁剪、`transpose`、`velocityScale`、`enabled`、`probability` 使用同一 `hash64(project seed, clip id, loop iteration, note ordinal)` 派生，导出结果与渲染一致），但 swing 不进入 MIDI 导出：swing 是调度层行为，导出的是编排数据，使用未加 swing 的 beat 位置。含 note 的 Track 定义为 enabled 且展开后至少含一个 note 的 Track；只有这类 Track 分配 channel 并生成 SMF track（SMF track 顺序按稳定 track ID 排序）。

MIDI 只有 16 个 channel，分配规则如下：

这是 MIDI 导出格式的约束，不限制正常工程的 Track 数量、音频编译、播放、WAV 或 GPUI
预览。未设置 midiChannel 的工程可以有超过 16 条音符轨；只有调用 MIDI exporter 才
执行以下分配。可在导出专用快照副本设置映射，不应为了 MIDI 改写用于播放的工程。

独立 Track tempo 不写成第二条 conductor 时钟：每个局部 note-on/off 先按静态 BPM
换算为秒，再经全局有效 tempo map/lane 逆变换成 Project beat，最后转 tick。
未指定 override 的 Track 仍直接用原有有理 beat。两者共用 conductor；连续 tempo
的 MIDI 重放仍受 PPQ 和 tempoEventResolutionTicks 的阶梯近似误差影响。

- 含 note 的 Track 数不超过 16 时，按稳定 ID 顺序自动分配 channel 1..16；Track 显式 `midiChannel`（1..16，可共享）优先，自动分配取未被显式占用的最小编号。
- 超过 16 个时导出失败，错误码 `MidiChannelLimit`，错误详情列出全部未分配的 track ID。用户必须在 Track 上显式设置 `midiChannel`（1..16，允许多个 Track 显式共享同一 channel）后重试；只要存在未分配的 note Track 或 distinct channel 数超过 16，导出同样以 `MidiChannelLimit` 失败。
- channel 10 仅按 GM 惯例建议用于打击乐，engine 不强制，也不在自动分配中特殊处理。
- 自动分配结果必须写入导出诊断，保证用户能知道每个 Track 落在哪个 channel。

变速 tempo 的导出：SMF 只支持离散的 tempo event。导出使用有效 tempo——tempoMap，或存在 tempo lane 时的烘焙结果（`03-audio-runtime-spec.md`）。`step` 变化精确写入；连续变化（tempoMap 的 `linear`/`exponential` 段和 tempo lane）按 `tempoEventResolutionTicks`（默认 PPQ/8，即 32 分音符一个 event）重采样为离散 tempo event 序列，tick 换算与音频使用同一有效 tempo map 和同一确定性舍入规则。resolution 可在 export options 覆盖并记入导出诊断；文档必须说明接收端重放时是阶梯近似，这是 MIDI 格式的固有边界而非实现缺陷。

## npm 与原生包

公共入口 `oxitone` 提供 TS API 和按平台解析原生包。平台包命名：`@oxitone/native-darwin-arm64`、`@oxitone/native-darwin-x64`；包内带 ABI/protocol manifest 和校验 hash。安装失败需说明平台、架构和可用 fallback；禁止运行时从网络下载未知二进制。macOS notarization/signing 作为发布门禁，开发构建可明确标记 unsigned。

## 兼容与迁移

任何 format/protocol major bump 都提供迁移器和 changelog；minor 字段必须有默认值。`formatVersion` 与 `protocolVersion` 统一按 `major.minor` 校验：遇到更高 `major` 或更高 `minor` 时返回 `ProtocolVersionUnsupported` 并附带 `action: "upgrade-oxitone"` 提示升级宿主工具链，遇到更低不兼容 `major` 时附带 `action: "migrate-project"`。旧项目导入时先验证，再迁移到内存中的最新 snapshot，写回由用户显式触发（`oxitone project check` 只读检查，`oxitone project upgrade` 显式升级源码工程依赖与 `oxitone.json` 版本约束并离线自检，不覆盖未恢复的 `.oxitone-source-save` 日志）。项目文件不包含 native cache、设备路径、临时 meter 或 playback position。

## 预设（Preset）

预设是命名的参数包，文件为 `*.oxitonepreset.json`，canonical JSON 编码：

- 插件预设：`{ formatVersion, pluginId, pluginVersion, parameters, resources? }`；加载时校验 pluginId 与 ABI 版本，未知参数报错而非忽略。
- Channel 预设：在插件预设外加 `effectChain`、`level`、`pan`、`swing`，用于整条 channel 的保存/复用。
- 引用的 Sample 资源用相对 URI + hash，不内嵌文件。Wavetable 的有界波形点见下文。
- 预设应用先修改 authoring；连续参数更新走普通参数队列/平滑，结构或资源改变由
  显式 Session.update 通过 block 边界换图采用，不承诺保留已有 voice。

具体 v1 编码新增 `kind: instrument|effect|channel`、`abiMajor: 1` 与可选 `name`。
插件预设展开 InstrumentRef/EffectRef；Channel 预设含 instrument/effectChain、level、
pan、swing。`samples` 保存引用 SampleRef 的描述（相对 URI/hash），资源参数仍使用
Sample ID，文件不嵌入或复制所引用的 Sample。save 要求资源位于目标预设目录内，load 校验路径与
hash；未知参数、插件版本/种类和范围由 Rust descriptor 校验，Slicer state 由 native
compile 校验。提供 createPluginPreset/createChannelPreset、savePreset/loadPreset。
这三个校验入口（`validatePreset`、`savePreset`、`loadPreset`）接受
`PresetRuntimeOptions.loadBuiltins`，默认启用内置插件。纯 OXP 宿主传入
`false` 及所需的插件注册项和策略。`applyPreset` 的预检和候选快照编译均沿用工程的
`loadBuiltins` 设置，避免注册同名内置插件。

`applyPreset(project, channel, preset, {assetBaseDir?})` 先在脱离原工程的候选快照上
解析资源、重映射 Sample ID 并 native compile，成功后一次应用 Channel 设置；失败
保留原 authoring revision。已有 Session 显式 update 后通过 block 边界换图采用新预设，
结构/资源预设会重建声音状态；连续实时调参继续使用 Session.setParameter 的队列与平滑。
预设应用本身不隐式启动设备或更新正在播放的图。

Wavetable 的 `oxitone.wavetable.frames@1` 保存单周期、过采样、layers 与 performance。
每个 OSC 可保存 256…65536 个归一化的单声道源点及原采样率。这些点会进入分享文件，
使用者应选择有权分享的素材。文件不接受源文件路径、容器或其他厂商的预设数据。参数
随 InstrumentRef.state 保存，独立于外部 SampleRef。缺省 state 使用内置表和 1×。
原生校验拒绝未知字段、未知版本和越界数据，失败不得覆盖 preset 或当前工程。
风格与宏标签属于工厂目录。交换格式仅为 Oxitone preset 1.0。排除专有预设的读取、转换或代写。
工厂 ZIP 将每个包放在同名目录，内有 manifest.json（version 1、用途计数、sounds 列表、
相对文件名与示例测量）及独立预设。解压后通过 loadPreset 读取各文件。包索引不参与工程恢复。
主滤波器旁路保存为 filter.type 3，可选 wideUnison 随 performance 保存，缺省关闭。
