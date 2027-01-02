# 多格式工程导入器（`oxitone-importers`）与原生 Rust CLI（`oxitone-cli`）

本文定义纯 Rust 多格式工程导入器 `crates/importers` 与原生 Rust CLI `crates/cli` 的契约、模块边界、安全约束及验证要求。

## 1. 架构定位与许可证边界

- **`oxitone-importers`（`crates/importers`，`MPL-2.0`）**：独立的纯 Rust 多格式 DAW 工程导入 crate，提供可扩展的 `ProjectImporter` trait 与 `ImporterRegistry`（支持按格式 ID 显式指定或按扩展名/文件头魔数自动探测），当前内置 FL Studio（`flp`：`.flp` 与 FL Zipped Loop Package `.zip`），后续可无破坏并列接入 `.dawproject`、`.als` 等格式。
- **Clean-Room 合规**：解析器以 `MPL-2.0` 净室自研，不依赖任何 GPL/AGPL 解析库，不向仓库提交任何受版权保护的商业 `.flp` 文件、FL Studio 音频素材或预设。测试一律使用程序生成的合成二进制 fixture。
- **不进入实时路径**：所有文件解析、ZIP 解压、采样发布、TS 代码生成与离线编译校验均发生在控制/CLI 线程，绝不打开系统音频输出设备。

## 2. 数据流与模块边界

```text
.flp / .zip ──► ProjectImporter (container + parser)
            ──► format-agnostic IR (ir::ImportedProject)
            ──► Oxitone Mapper (samples / mixer DAG / Pattern.parts / playlist / automation)
            ──► Emitter (editable TS project 和/或 portable oxitone.project.json + import-report.json)
            ──► Offline Verify (oxitone::Engine::compile_with_options, 无音频设备)
```

### FLP → Oxitone 核心映射规则

- **容器与安全预算**：
  - `.flp` 强制校验 `FLhd`（length = 6，PPQ > 0）与 `FLdt` 边界；最大文件 64 MiB、最大事件 2,000,000、LEB128 varint 上限 5 字节；超限报 `BudgetExceeded`，损坏报 `InvalidProject`。
  - 兼容 FL Studio 9–26：解析 FL 25+ 单字节事件 `EV_FL25_META`（172）、FL 9/12/20/25+ 混音台事件序列（`ev 236` 标志、`ev 201`/`213`/`98` FX 槽位与二进制参数、`ev 235` 路由矩阵、`ev 225` 12B 初始参数含 FL 20 `0x2000` 与 FL 25+ `0x7000` 地址空间）、Playlist 条目（FL 20 及以前 32 字节、FL 21–24 60 字节、FL 25 80 字节、FL 26 88 字节）以及 FL 9 旧版 Pattern Block（`0x6000`）。
  - `.zip` 读取器基于 `flate2` + `crc32fast`（支持 Store / Deflate），校验 CRC-32 与声明解压长度，拒绝绝对路径、`..` 路径穿越、符号链接、自解压 `.exe` 伪装包以及超限解压（单条目 64 MiB、总计 256 MiB、最多 4,096 条目）。
- **时间与拍号**：PPQ tick 转为约分有理数 `Beat`；TS 输出对循环小数（如三连音）保留精确分数表达式（如 `1 / 3`），BPM 夹紧至 `20..=999` 并记录 `FLP_TEMPO_CLAMPED`，非合法拍号退回 `4/4` 并记录 `FLP_TIME_SIG_UNSUPPORTED`。
- **Channel Rack、Layer 与 Pattern**：
  - 单通道 FL Pattern 映射为 leaf `Pattern`；多通道 FL Pattern 映射为 Oxitone Composite `Pattern`（`PatternSpec.parts`，1–256 声部）。同一 Playlist Track 上若混放不同 Channel 的单通道 leaf Pattern 或 AudioClip 载体通道，自动提升为单声部 Composite Pattern 以保证精确逐片段路由。
  - FL Layer 通道（`EV_LAYER_CHILD` = 94）在归一化阶段递归展开其音符到各子通道（带环检测），不丢弃演奏音符。
  - Piano Roll 24-byte 记录与旧版 Step Sequencer 均参与解码；FL Slide/Porta 与每音符 ModX/ModY/Pan/FinePitch 写入诊断告警/信息，不静默丢弃。
  - 通道根音为 `ev 135`（`u32`，仅在不是默认 C5 = 60 时写入），对所有音源生效：根音越高，同一琴键越低。有采样的 Sampler 通道写入 `rootKey`，音符保持原样；合成器与 VST3 没有根音参数，音符按 `60 − 根音` 移调并记录 `IMPORT_ROOT_NOTE_TRANSPOSED`（3x Osc 通道自带的采样是单周期波形，同样移调）。录音的根音是录音自身的音高，因此缺失采样的 Sampler 与 Fruity Granulizer 的占位音源按原音符演奏。超出 `0..=127` 的音符按八度折回并记录 `IMPORT_NOTE_RANGE_FOLDED`。Layer 的音符使用各子通道的根音；Layer 自身的根音作用未知，不应用并记录 `IMPORT_LAYER_ROOT_NOTE_IGNORED`。
  - Sampler 与 AudioClip 通道按优先级（ZIP 内嵌 → 本地路径 → `--samples-dir` → 源目录）查找采样并经 `oxitone_samples::cache_sample` 内容寻址发布到 `assets/<sha256>.wav`，无绝对路径泄漏。解析成功的 `AudioClip` 自动创建零延迟载体 `Channel` 并绑定到对应 `Track.channel_ids`，使 Playlist `SampleClip` 经其目标 Mixer Bus 正常出声；缺失采样回退为占位 `wavetable()` 并记录诊断。
  - 若工程 Playlist 为空但包含非空 Pattern，自动在默认 Track 放置首个非空 Pattern（`IMPORT_PATTERN_MODE_FALLBACK`），保证产物可立即试听/离线渲染。
- **双轨插件转换（FL 原生内置插件 → OXP + 第三方 `Fruity Wrapper` → `oxitone/vst3` 直通）**：
  - **轨 A（第三方 VST3 直通，默认 `--plugins auto`）**：净室解析 `Fruity Wrapper`（`ev 213`）TLV 块（`id=50/52/53/54/55/56`），将 Windows COM 字节序 16B GUID 转为标准 32 位十六进制 Steinberg FUID，并把子块 `3`（`IComponent`）与 `4`（`IEditController`）封装为 Oxitone `VST3HOST_STATE\0\0`（上限对齐协议 `VST3_MAX_STATE_BYTES = 4 MiB`），在产出 TS 工程时原子写入 `assets/vst3/<slug>.state.bin`。若本地系统 VST3 目录或 `--vst3-dir` 找到对应 `.vst3` bundle，则在 TS 工程中按原始槽位顺序原位替换为异步 `oxitone/vst3`（按 `(bundlePath, classId)` 去重注册 `registerVst3Plugin` 并通过 `readFileSync` 加载状态文件构造 `vst3Config`），不与便携 OXP 回退重复叠加；便携快照及 `--plugins portable-oxp` 模式始终回退到便携 OXP 并记录 `IMPORT_VST3_FALLBACK`。
  - **轨 B（FL Studio 原生内置插件 → Oxitone OXP）**：FL 内置插件（`3x Osc`、`BooBass`、`Fruit Kick`、`Plucked!`、`FL Keys`、`Fruity DX10`、`Sytrus`/`Harmor`/`Sawer`、`Fruity Parametric EQ 2`、`Fruity Balance`、`Fruity Soft Clipper`、`Fruity Fast Dist`、`Fruity Stereo Enhancer`、`Soundgoodizer`、`Fruity Reeverb 2`、`Fruity Delay 2/3`、`Fruity Limiter`、`Fruity Compressor`、`Fruity Multiband Compressor`、`Maximus`、`Fruity Filter`/`Love Philter`、`Chorus`/`Flanger`/`Phaser` 等）采用 Image-Line 私有原生格式（非 VST），经净室二进制参数解码器与特性映射器转换为对应 OXP 乐器/效果器（`wavetable`/`additive`/`noise`/`eq`/`reverb`/`delay`/`compressor`/`limiter`/`multibandDynamics`/`distortion`/`chorus`/`flanger`/`phaser`/`filter`/`stereoImager`/`balance` 等）；`Wave Candy` / `Fruity dB Meter` 映射到内置 `oxitone.spectrum`，非音频辅助控制插件（如 `Fruity Notebook`、`Fruity Peak Controller`、`Fruity Formula Controller`）跳过，其余无法映射插件以注释和 `IMPORT_EFFECT_UNMAPPED` 告警保留。
- **音量**：FL 的 Channel 音量与 Mixer 推子共用同一指数曲线 `gain = (11^p − 1) / 10`，`p = raw / 12800`（推子上限 `p = 1.25`，+5.6 dB；Channel 默认 `10000` 为 −5.2 dB）。静态电平与音量自动化使用同一函数（`FL_FADER`），停在旋钮位置的片段不改变电平。Mixer 发送量也用这条曲线：`raw` 为 `0..16000`，`12800`（100%）为 0 dB，`9600`（75%）为 −6 dB；没有记录时取 100%。
- **Mixer 与 Sidechain**：
  - 默认裁剪未被引用的空 Insert（可用 `--keep-empty-mixer` 保留）；仅由 FL 默认模板零增益侧链连向空闲 Send 轨（100..103）的边不会使空轨滞留。
  - 到 Master 的路由写入 `masterSendRatio`（显式空路由写入 `0`）；到其他 Insert 且发送量为 0 的 FL Sidechain 路由映射为 `{ sidechain: true, ratio: 1 }`（Oxitone `sidechain: true` 已隔离音频求和，`ratio` 为检测器增益）。
  - 发送量记录的地址在 FL 24 及以前为 `0x1F40 + 目标 Insert`，FL 25+ 为 `0x2000 + 目标 Insert`；FL 25 默认模板中通往 100..103 的零电平连线因此也识别为空闲侧链。
  - 发送量为 0 但有已放置的自动化片段控制时按音频 Send 导入。Oxitone Send 上限为 0 dB，超出部分（静态值或自动化，FL 最高 +5.6 dB）停在 0 dB 并记录 `IMPORT_SEND_CLAMPED`。
  - 对非 Master Send/Sidechain 边执行 3 色 DFS 环检测，确定性断开回边并记录 `IMPORT_MIXER_CYCLE_BROKEN`。
- **Playlist Automation**：
  - 解码真实 21 字节头 `ev 234` 包络（含 112B 尾部）及 20 字节 `ev 227` 参数链接（支持 Tempo、Master 音量、Channel 音量/声像/静音、Mixer 推子/平衡/发送量）。
  - `ev 234` 每点 24 字节：`f64` 拍增量、`f64` 值、`f32` tension、曲线模式（字节 20）、两个零字节、tension 符号（字节 23：首点 `0`，其后正/零/负为 `1`/`2`/`0xFF`，不是曲线模式）。模式与 tension 描述**以该点结束**的段；正 tension 先快后慢，负 tension 先慢后快。
  - 自动化通道的 `ev 219` 前两个值是片段 MIN/MAX（各 `0..=12800`，缺省为全量程，MIN 可大于 MAX）。点值 `v` 输出目标量程的 `MIN + v × (MAX − MIN)`，适用于全部目标。
  - 裁切过的自动化片段在 Playlist 条目偏移 24 处以 `f32` **拍**记录起点；音频片段同一字段为**毫秒**。毫秒按录音自身的时间计，与拉伸无关；在 tempo lane 建好后经 `oxitone::project_clock` 按有效时钟换算为 `sourceOffsetBeats`，与引擎从片段起点向前取拍的定义一致。
  - Channel/Mixer 音量与发送量自动化的输出是推子位置而非增益（`ImportedAutomationLane::fader`）；`mapper/lane_scale.rs` 把每段细分为 Bezier 以贴合 `level` lane，误差低于 0.01 dB。
  - 全部映射为 Playlist `AutomationLane` + `AutomationClip`；FL Hold/Linear/Smooth/Tension 映射为 `step`/`linear`/`smooth`/单调 `bezier`（控制点 y 为绝对值）。同拍的两个点是垂直跳变：前值保持到跳变前 1/1024 拍。
- **音频片段的拉伸与变调**（`flp/stretch.rs`、`mapper/sample_timing.rs`）：
  - `ev 215` 偏移 96 起依次为 TIME、PITCH（`i32` 音分）、MUL（`i32`）、模式（`i32`，`0` 为 Resample）。TIME 是整段采样拉伸到的长度，单位为半个 tick（每拍 `2 × PPQ`），`0` 表示不拉伸；FL 25 起存 `f32`，更早为整数，按位模式区分。FL 25+ 的 Playlist 条目偏移 64 处另有 `f64` 单片段拉伸倍数。
  - 有 TIME 的采样写入 `musicalLengthBeats`，片段用 `tempoSync: "stretch"`；Resample 且无变调时用 `"repitch"`。片段总是带显式 `sourceOffsetBeats`（可为 0），因此 `durationBeats` 只裁切，不改变速度；裁切位置按 `毫秒 / 采样时长 × 音乐长度` 换算。只有变调或单片段倍数时，音乐长度取该片段起点处的有效时钟。
  - 变调发布一份帧相同、声明采样率乘以 `2^(cents/1200)` 的资源（`oxitone_samples::cache_transposed_sample`），再由保调拉伸恢复时长。只被拉伸版本取代的原始 SampleRef 不写入工程。
  - 导入后的拉伸片段始终跟随 tempo 自动化；FL 的离线拉伸模式不会随 tempo 变化。超出引擎 0.25–4 倍范围的片段回退为 `repitch`（不保调，忽略 PITCH）并记录 `IMPORT_STRETCH_OUT_OF_RANGE`。
  - 已知工程中 MUL 均为 0，其他取值含义未知，记录 `FLP_STRETCH_MULTIPLIER_IGNORED`。Sampler 通道上的拉伸与变调不导入，记录 `FLP_SAMPLER_STRETCH_IGNORED`。
- **Tempo 自动化**（`mapper/tempo_automation.rs`）：
  - FL tempo 控件量程为线性 `10..=522 BPM`；新建片段默认 MIN/MAX 为 `1250`/`4250`，即 60–180 BPM。Oxitone tempo lane 为对数映射，因此每段细分为跨度不超过 1.25 倍的 Bezier 并保持端点斜率，BPM 误差低于 0.01%。低于 20 BPM 的部分夹紧并记录 `IMPORT_TEMPO_CLAMPED`。
  - Oxitone 只允许一条 tempo lane：所有已放置的 FL tempo 通道依次排入同一 lane，片段以 `sourceOffsetBeats` 指向各自曲线。
  - 存在有效 tempo 片段时，工程起始 BPM 取 `ev 216`（首个通道之前的控件初始值）；`ev 156` 只是保存时旋钮停留的位置。没有 tempo 片段时仍使用 `ev 156`。
  - 有效轨道上重叠的 tempo 片段由后开始者接管，裁切前者以满足 `TempoAutomationConflict` 约束并记录 `IMPORT_TEMPO_OVERLAP_TRIMMED`；静音轨或停用片段不参与裁切。
- **可编辑 TS 工程产出（`--format ts`）**：
  - 生成 `oxitone.json`、`import-report.json`、`assets/<sha256>.wav`（及按需 `assets/vst3/*.state.bin`）、`src/song.ts`、`src/mix.ts`、`src/channels.ts`、`src/patterns/*.ts`、`src/arrangement.ts` 与 `src/automation.ts`。
  - 源码不注入任何实体 ID、UUID 注释或绑定装饰器，可直接由 `oxitone daw` 打开编辑或由 `oxitone render` 渲染。

## 3. 原生 Rust CLI（`crates/cli`，二进制 `oxitone`）

`crates/cli` 提供原生 `oxitone` 可执行文件，零 JS 启动开销直跑纯 Rust 命令，同时对依赖 TypeScript AST 双向写回与 `esbuild` 求值的 Source-DAW 命令保持无缝兼容：

| 命令                                                                                                                                                                                                     | 执行层                          | 说明                                                                                                                                                                                          |
| -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `--version` / `--help`                                                                                                                                                                                   | 原生 Rust                       | 版本与帮助输出（交互式终端非阻塞读取 `~/.cache/oxitone/update-check.json` 提示可用更新）                                                                                                      |
| `import [flp\|auto] <in> -o <dir> [--plugins auto\|portable-oxp] [--vst3-dir <dir>]` / `import --list-formats`                                                                                           | 原生 Rust (`oxitone-importers`) | 多格式导入（支持本地 VST3 直通与便携 OXP 双轨映射）+ 离线 `compile` 自检                                                                                                                      |
| `render [snapshot\|dir] [output] [...]`                                                                                                                                                                  | 原生 Rust (`oxitone`)           | 离线多格式音频导出（WAV/FLAC/MP3/OGG/M4A/AAC）                                                                                                                                                |
| `export-midi <snapshot\|dir> <mid>`                                                                                                                                                                      | 原生 Rust (`oxitone`)           | 确定性 SMF Type 1 导出                                                                                                                                                                        |
| `doctor [--project <path>]`                                                                                                                                                                              | 原生 Rust (`oxitone`)           | 协议版本、安装渠道、全组件（CLI/Document Service/Preview.app/VST3 Host）版本漂移、工程兼容与输出设备查询                                                                                      |
| `oxp <inspect\|verify\|convert\|list\|typegen>`                                                                                                                                                          | 原生 Rust (`oxitone-oxp`)       | OXP 1.0 查验、转换、发现与 `.d.ts` 生成                                                                                                                                                       |
| `create` / `init` / `pack` / `unpack` / `upgrade` / `project <check\|upgrade>` / `daw` / `preview` / `build` / `inspect` / `soundpacks` / `oxp <init\|pack\|install\|registry\|scan\|configure\|update>` | 委托 `@oxitone/cli`             | 按安装渠道（`homebrew`/`npm`/`standalone`）升级与回滚、工程显式升级，以及 Source-DAW Document Service（支持包内 `cli/dist/index.js` 自动定位与 `OXITONE_TS_CLI` / `OXITONE_JS_RUNTIME` 覆盖） |

- `crates/napi` 同步暴露 `importProject` / `listImportFormats`，使 Node/Bun/Deno 下的 `@oxitone/cli` 同样直接调用同一套 Rust `oxitone-importers` 实现。
- `pnpm build:cli` 构建 Release 原生二进制；`pnpm install:cli` 优先链接已构建的原生 Rust `oxitone` 二进制（`--js` 可强制回退 JS 入口）。

## 4. 新工程与离线导出

`render --resample-quality` 接受 `64-sinc`、`256-sinc`（默认）和 `512-sinc`。
Rust 与 npm 命令行都将所选档位传至整个离线渲染过程。`--quality` 单独控制 MP3 或 Ogg 的 VBR 质量。

- Rust 与 npm 入口的无参数调用及 `-h` / `--help` 显示分组帮助与首个导出示例，成功退出。
- `init song.oxi`、`pack` 和 `unpack` 委托 TS CLI，单文件工程的输入范围和持久化契约见 [29](29-oxi-desktop.md)。两种 CLI 均拒绝将音频或 MIDI 写到 `.oxi`。
- `oxitone create` 在交互终端引导输入项目路径、保存形式、模板与速度。上下键和回车选择。少于 48 列或 `TERM=dumb` 时使用数字输入，按列宽收短选项说明，括号只展示一次默认值。Ctrl+C 以 130 退出。所有问题完成前不创建文件。显式路径或 `-y` / `--yes` 直接创建，默认目录 `my-song`。支持 `--template starter|empty` 和 `--bpm 20…999`，默认 starter、120 BPM。非交互或 `--json` 需要路径或 `--yes`，JSON 输出 path、kind、entry、template 和 bpm。两种入口都使用下面的写入保护。
- `oxitone init [directory]` 委托 TS CLI，默认当前目录。仅创建新目录或使用空目录（允许已有 `.git` 和普通 `.DS_Store`），拒绝目标符号链接和覆盖，保留已有文件和恢复日志。写入前检查依赖或生成目录及工作区 SDK 兼容性。生成 `oxitone.json`、`src/song.ts`、`package.json`、`tsconfig.json` 与 `.gitignore`。不联网安装。CLI 内置 SDK 可直接打开工程或渲染，安装包后可用本地脚本和类型。
- 独立工程另生成 `pnpm-workspace.yaml`，显式禁用 esbuild 安装脚本，使用随平台包安装的二进制。上级目录已有 pnpm 工作区时沿用其策略，不生成嵌套工作区，也不写入父级文件。
- `oxitone render` 无输入时先检查当前便携工程，其次解析当前可信工作目录的 `oxitone.json`，仅此情况可省略源码入口。省略目标时离线生成 WAV，扩展名、分轨和重名规则见 [06](06-format-and-export.md)。
- `render` / `export-midi` 接受显式 .ts、.mts、.tsx、.js、.mjs 入口和 .oxi 工程。只运行可信源码。Rust 将这些输入委托给 TS CLI，沿用 Preview 独立进程、SDK 兼容性检查与插件注册，使用 Rust 离线导出，用户日志与 stdout 的 JSON 结果分离。目录和 JSON 继续走原来的便携工程或快照加载路径，不隐式执行目录内的脚本。
