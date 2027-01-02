# MCP 与生成器插件桥接（DAW 生成与编排契约）

本规格定义 Oxitone 的可选 **MCP / 生成器插件桥接层（`@oxitone/mcp`）**、双作用域静态发现、
Document Service 异步执行模型，以及 GPUI DAW Arrangement / Piano Roll 的三类生成资产闭环。

## 定位与核心不变量

1. **创作期可选扩展，零实时侵入**：
   - 生成器插件（包括远程 MCP 服务如官方 Suno MCP `https://api.suno.com/mcp`、本地 `stdio` MCP 服务及自定义 TypeScript 生成模块）仅在 JavaScript 控制侧按需运行。
   - Rust 音频引擎（`crates/*`）、`RenderGraph` 与 CoreAudio 实时回调不感知 MCP、网络、OAuth 或临时缓存，不执行任何插件脚本。
2. **源码与渲染 100% 确定性**：
   - 严禁向用户工程源码（`song.ts`）写入任何运行时 MCP 调用、网络 URL、任务 ID、隐藏注释或环境变量凭证。
   - 所有生成产物只有经过用户（或工作流）显式确认采纳后，才转换为确定性的本地内容寻址音频资产（`assets/samples/<sha256>.wav`）加标准 SDK 调用（`project.importGenerated(...)`），或转换为带完整 AST 捕获边界的 `new Pattern(...)` 表达式。
   - 卸载生成器插件或处于离线环境时，已保存工程的 `oxitone preview`、`oxitone daw` 与 `oxitone render` 输出保持逐样本一致。
3. **按需呈现与单队列解耦**：
   - 异步生成、状态轮询与音频下载运行在独立于 `DocumentDispatcher` 有序源码提交队列之外的 `DocumentGenerators` 任务管理器中；等待生成期间不阻塞音符、Mixer、插件或代码编辑，且支持即时 `cancel` 穿过排队请求。

## 包归属与公开入口

- `@oxitone/mcp`（`packages/mcp`）：内置基础桥接包，使用 `@oxitone/protocol` 与 Node、Bun 和 Deno 共有的标准库接口。提供：
  - **MCP JSON-RPC 2.0 客户端**：支持受控子进程 `stdio`（NDJSON）与远程 **Streamable HTTP**（`application/json` 及 `text/event-stream` SSE、`Mcp-Session-Id` 会话保持、Bearer / OAuth 令牌请求头注入）。
  - **取消任务**：已注册的动作可以在工具清单不可用时按静态参数调用。若在查询
    `tools/list` 期间收到取消信号，立即停止，禁止继续发出 `tools/call`。
    stdio 在初始化、请求中或两次请求之间被取消时统一返回 `PluginHostTimeout`。
    正常关闭后再次请求返回 `PluginHostUnavailable`。
  - **Tool Schema → DAW 声明式表单桥接**：将 MCP `tools/list` 返回的 JSON Schema（或静态 Manifest 声明的动作字段）映射为有界的 `GeneratorAction` 与 `GeneratorField`（`text`、`textarea`、`number`、`toggle`、`select`），自动识别并注入工程音乐上下文（`bpm`、`timeSignature`、`startBeat`、`durationBeats`、`bars`、`durationSeconds`、`referenceAudioPath`、`sourceAudioPath`）。
  - **异步轮询与产出归一化**：支持直接返回结果或「提交任务返回 `taskId` → 轮询状态工具 → 下载音频至临时 Staging 目录」的多步协议（内置 `sunoMcpPreset` 对接 `https://api.suno.com/mcp`），并提供 `defineGeneratorPlugin(...)` 供用户编写自定义 TS 生成插件。
- `oxitone/mcp`（`packages/sdk/src/mcp.ts`）：可选子路径重导出 `@oxitone/mcp`，不影响主入口 `oxitone` 的体积或运行时边界。

## 双作用域静态发现与安全边界

生成器目录同时汇总两类来源，浏览与扫描阶段**只读静态 JSON，绝不 import/执行 JS 或联网**：

1. **本机工作站全局配置（`scope: "user"`）**：
   - 默认路径 `~/.config/oxitone/mcp-generators.json`（可通过 `OXITONE_MCP_CONFIG` 覆盖以供隔离测试）。
   - 用户可在 GPUI `Generators` 面板直接添加/移除远程 HTTP MCP（含一键填入 Suno 官方 MCP 预设）或本地 `stdio` MCP，凭证通过本机环境变量名（如 `SUNO_MCP_TOKEN`）引用，不写入工程文件。
   - 个人账号与常用本地模型配置一次即可跨全部工程使用，不污染单曲 `package.json`。
2. **工程依赖包静态声明（`scope: "package"`）**：
   - 扫描工程 `package.json` 直接声明的 `dependencies` / `devDependencies` / `optionalDependencies` 中带 `"oxitone": { "generators": "./oxitone-generators.json" }` 的包。
   - 校验与 `plugin-discovery.ts` 一致：文件大小 ≤ 1 MiB，路径严格限制在包真实目录内，拒绝符号链接越界；包安装、升级、修复与卸载复用既有 `PluginLifecycle`。
   - `module` 型插件在用户发起任务时由同运行时的独立子进程执行，带 `AbortSignal` 与超时保护。Deno 通过 esbuild 编译 npm 包内的 TypeScript 入口与其相对依赖。

## 三类生成能力与原子源码事务

协议统一支持全部三类创作域（`GeneratorAction.kind`）：

### 1. `generateAudio`（选区/灵感音频生成 → `audioTake`）

- **输入上下文**：目标轨道（可选）、选区 `[startBeat, startBeat + durationBeats]`、选区的有效工程 BPM 与拍号（tempo 变化时 `bpm` 为选区按实际时长的平均值，使 `durationBeats * 60 / bpm == durationSeconds`）；当动作声明 `acceptsReferenceAudio` 且用户勾选参考混音时，Document Service 调用原生离线 `renderWav` 将当前工程该区间的编排渲染为临时参考 WAV 传入插件（绝不打开系统音频设备）。
- **暂存与试听（Take Bin）**：生成的 1..N 个候选音频先写入会话私有 Staging 目录并通过 `DocumentView.generatorTakes` 投影到 GPUI Take Bin。
  - 用户可直接按住候选条目拖出（复用 `SampleSource::File`），拖入任意 Arrangement 轨道、空白区建轨，或拖入 `Sampler` / `Slicer` / `Convolver` 插件采样槽；
  - 也可选择对齐策略一键提交（`commit`）：
    - `stretch`：若 `[0.25, 4.0]` WSOLA 拉伸比容许，记录 `musicalLengthBeats` 并设置 `SampleClip` `tempoSync: "stretch"` + `durationBeats`，严丝合缝铺满选区并跟随后续全局 BPM 变化；当完整长曲与短选区冲突而超出 `SampleStretchRange`（`0.25..=4.0`）时，宿主自动按有效 tempo（含 tempo lane）积分出的自然长度对齐整小节或安全退回 `tempoSync: "off"`，避免上轨报错；
    - `repitch`：设置 `tempoSync: "repitch"` + `durationBeats`；
    - `off`：设置 `tempoSync: "off"`，保留原始时长。
- **源码写回**：经 Rust `cacheSample` 校验解码并冻结为 `assets/samples/<sha256>.wav`（单文件 ≤ 256 MiB，禁止符号链接），写出 `project.importGenerated({ kind: "audioTake", ... })`。

### 2. `transformAudio`（片段续写 / 改编 / 多轨 Stems 拆解 → `audioTake` | `audioStems`）

- **输入上下文**：从 Arrangement 已选中的 `SampleClip` 解析其底层本地采样资产路径（或使用选区离线参考 WAV）作为输入音频，附带片段拍长与工程 BPM。
- 内置 ACE 的 CLI 和 MCP 在接收生成结果时检查 48 kHz、非空、有限的交错立体声 PCM
  与声明帧数。默认母带以 −16 LUFS 为目标。上游软拐点限幅后，Oxitone 取两种
  [4× 真峰值估计](03-audio-runtime-spec.md)中的较高值。只有超过 −1 dBTP 时才以同一
  双精度增益衰减左右声道，保存为 float32。真峰值优先于目标响度。
  `metrics.mastering.applied_gain_db` 含这次衰减，`peak_after_dbfs` 为最终采样峰值。
  自动分轨接收与生成混音相同的 PCM。未启用母带处理时保留输入增益。
- 生成混音和分轨都写 stereo float32 WAV。写入器不调整电平，各分轨不单独归一化。
  分离器使用共享样本解码器，按约分的精确比例转换至 44.1 kHz，再回到原采样率与帧数。Metal 使用
  256 抽头 Kaiser 原型，降采样按倍率延展。最多 512 个表相位与一个插值端点，
  时钟比例保持完整。相位表由 CPU 在双精度下插值和归一化，保留原型末端的分数区间。
  Metal 使用 float32 表和 float32 融合乘加，模型计算可使用半精度与量化权重。返回时校验模型通道与帧数，
  保存残差时对最终保留的分轨在原时钟上以双精度求和，结果舍入为 float32。
- **多轨 Stems 批量上轨**：当插件产出 `audioStems`（如 Drums / Bass / Vocals / Other）时，单次 `commit` 在 `editPreflight` 预检通过后：
  1. 可选将原混音 `SampleClip` 设为 `enabled = false`（非破坏性静音保留）；
  2. 将全部 Stem 文件经 `cacheSample` 固化至 `assets/samples/<sha256>.wav`；
  3. 写出一条 `project.importGenerated({ kind: "audioStems", ... })`，按顺序创建各分轨 `Track` 并对齐放置 `SampleClip`。
  - 整组多轨导入与原片段静音属于**同一条 Document 事务**，一次 `⌘Z` / `⌘⇧Z` 完整撤销或重做。

### 3. `generatePattern`（AI / 算法音符生成 → `pattern`）

- **输入上下文**：选区拍长、有效 BPM、拍号及声明式提示词/参数。
- **产出校验**：归一化并严格校验 `SourceNote[]`（`pitch` 0..127、`start >= 0`、`duration > 0`、`velocity` 0..1）与正 `lengthBeats`。
- **可编辑源码写回**：为保证生成的 Pattern 在 **Piano Roll** 中立即具备完整的图形音符编辑能力（`PatternSite` AST 捕获边界），写回器复用 `authoringImport(..., "Pattern")` 在最终 `Project` 表达式外层生成显式的局部变量定义 `const generatedPattern = new Pattern({ ... })`，绑定目标 `Track`（新建轨道时若工程尚无音源通道则自动创建默认 `Channel` 并关联）并放置 `PatternClip`。

## GPUI DAW 交互契约

- **视图与窗口**：`WindowId::Generators` 纳入统一 `WindowManager`，可通过顶部 `Views → Generators`、Arrangement 工具栏 `Generate`（及选中采样片段时的 `Transform`）打开。无已配置生成器时，面板提供一键添加 Suno MCP 预设或自定义 HTTP / `stdio` MCP 入口，不在主编排区堆砌无效控件。
- **布局**：没有连接时显示可选入口，不预先填写服务地址。只有用户选择预设后才将设置填入连接表单。
  字标和当前操作位于顶部。参数按清单排列，必填长文本单独一行。窗口宽度不足时单列显示，
  长下拉列表和目标轨道选择器仅在展开时创建可见行。鼠标可按轨道名直接选择，
  上下键、Home 和 End 移动光标，Enter 确认，Esc 取消。常规窗口的操作、目标轨道和时间范围固定在滚动区外。
  窗口太矮或操作过多时，整个表单一起滚动。出现暂存结果后才展示放置设置和 Takes 跳转按钮。
  Take Bin 按新到旧显示，独立滚动，每屏最多四个结果。只构造可见行，不复制音符或分轨缓存。放置时按 ID 读取当前结果。
  仅有分轨结果关联源片段时显示 Mute source。
  任务区优先显示运行中任务，历史记录可独立滚动。操作栏显示运行中数量，可回到首项取消任务。
- **输入隔离**：当前字段使用 GPUI 单行或多行编辑器，保留系统输入法、光标、选区和局部撤销。
  文本输入（Prompt、歌词、MCP URL/命令、数字参数）激活时隔离底层播放与编排快捷键。
  `Escape` 取消草稿，`Enter` 或失焦确认字段，长文本用 `Shift+Enter` 换行。最多 4096 个字符。
  表单按插件和操作分别保留本地输入，确认字段不会提交生成任务。提交前按当前清单过滤旧字段，
  校验必填文本、数值边界、选项和字段类型，缺省值和界面一致。
- **Arrangement Ghost 占位**：运行中的生成任务在目标轨道（或首条轨道）对应 `[startBeat, startBeat + durationBeats]` 绘制半透明主题强调色虚线占位层与状态文字，不改变已接受的 `ViewProject` 几何缓存。

## 生成器窗口回归

`pnpm smoke:daw-generators` 用发布版应用读取本地 ACE 的静态清单副本，覆盖工作区与窄窗。
测试地址改为本机未使用的占位地址。另使用无服务清单以及 32 个字段、每个 64 项的本地测试配置。
另在临时视图中放置 256 条无音频的分轨元数据，用指针拖动滚动条，检查首尾位置、返回最新结果和绘制行数。
另用 64 条本地任务元数据验证较早的运行中任务仍能找到取消按钮。
检查空状态、连接设置、操作切换、选项折叠、末项选择、键盘和鼠标切换目标轨道、文本输入、取消和控制项边界。全程不检查远端工具，
不启动提供方，不提交任务。测试前后比较临时配置和工程的完整字节，禁止打开声音设备。
