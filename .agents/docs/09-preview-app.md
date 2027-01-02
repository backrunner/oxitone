# Oxitone Preview App（GPUI Viewer）

独立 `Oxitone.app` 与 CLI 配对 viewer 共用工作区。启动页、工程选择、文件关联、受信执行、
退出清理和 `.oxi` 保存语义见 [29](29-oxi-desktop.md)。下文只读行为对应 `oxitone preview`，
编辑模式通过 `oxitone daw` 或独立 DAW 打开。

插件管理器显示插件版本、宿主范围和本地 registry 缓存提供的更新状态。不支持的版本与损坏包保留诊断。
审核目录另显示已撤回、未验证和仅手动更新状态。刷新不执行 npm 命令、不移除本地安装、不替用户授权。
按用户设置中的精确插件 ID 读取对应来源的缓存。已绑定的插件即使关闭后台检查或授权失败也不回退到公共源。
各源独立检查、加锁和重试。私有源请求失败时显示检查失败，已安装插件仍可离线使用。UI 不接收凭据、私有源地址或产品授权记录。
开启监视时，Node 每 2.5 秒检查 OXP 文件、目录包清单与更新缓存的元数据变化，并通过 Document
队列提交 `refreshPlugins`。列表刷新不改变工程 revision、dirty 状态或正在播放的图。目录策略见 [27 §5](27-oxp-plugin-standard.md)。

Engine 1.7 MIDI 路由显示为 Channel 间连接，标注源 Instrument 或当前 Insert 位置和目标
Instrument；可双向导航，不显示音频比例/dB。连接来自已接受快照，仍由源码 routeMidi 编辑。

Engine 1.6 insertRoutes 投影为 Mixer 的输入/输出连接，标签包含当前 insert 位置与
物理辅助 bus 索引；重排后从已接受快照刷新。辅助输入在来源 bus 的 sends 和目标 bus
的 inputs 中可导航，辅助输出在 owner 的 outputs 中可导航。路由不属于 PluginConfig，
不以普通 send 比例显示，编辑仍经 authoring/source 事务。

**目标变更**：已批准升级为 [GPUI DAW 与 Node Document Service](../designs/source-daw/README.md)，
包含音符/编排/automation/插件编辑和插件管理器。`oxitone daw` 已接入音符编辑、作用范围、
拆散 review、Automation source 绘制、插件初始配置与串联效果链拆散、Undo/Save、editor bridge、冲突解决及插件目录/验证，见
[18-project-daw.md](18-project-daw.md)。下文描述 `preview` 只读模式；“不提供编辑”
不再约束新增能力。所有编辑必须走文档事务、来源校验与 accepted revision，禁止 GUI
直接写源码或实时图。引擎拒绝候选时保留上一可播放版本。

## 定位与边界

macOS 两个架构的 npm 平台包通过 `publishConfig.executableFiles` 保留
`Oxitone Preview.app/Contents/MacOS/oxitone-preview` 执行权限。打包后解压实际 tarball，
校验签名并运行 `--help`，不修复文件模式，不依赖工作区 viewer 回退。

Debug 构建仅为 `oxitone-dsp` 启用 3 级优化，让变速重采样和过采样内核能跟上播放时钟。
保留调试断言，界面和控制代码继续使用普通开发配置。正式性能数据使用 Release。

原生截图使用 `OXITONE_PREVIEW_CAPTURE` 强制模拟 sink。设 `OXITONE_PREVIEW_CAPTURE_BACKGROUND=1`
可以在应用打包、Launch Services 和 UI 检查时避免主动请求前台。自然刷新测量需要前台窗口。
布局 `readme` 和 `code` 选中第二个
Pattern，后者展开源码。布局 `status` 打开状态卡片。布局 `performance` 从 beat 32 启动模拟
播放并校验实际 audible frame 前进，可用 `OXITONE_PREVIEW_CAPTURE_DEVICE` 打开首个指定的
内置设备。截图不写入歌曲或合成假电平。

`oxitone preview` 是 Oxitone 工程的只读查看模式：**代码是音乐的唯一事实来源，viewer 只读**。用户可以 play/pause/stop/seek/loop，可以调整 viewer 自身的显示偏好（缩放、主题、scope 开关），但任何操作都不会反向修改代码或 authoring 数据。viewer 内不提供任何编辑能力（无拖拽音符、无画 automation、无推子写回）。

与代码的同步是单向数据流：

```text
TS/import 代码变更 -> esbuild 单文件 ESM -> runner 执行产物 -> ProjectSnapshot(revision+1)
            -> IPC -> viewer 编译（控制线程）-> block 边界换图
engine 状态 -> meter/analysis ring -> viewer 呈现
viewer 操作 -> transport command -> engine（仅此一个方向回到引擎）
```

## 进程架构

两个进程，职责严格分离：

- **runner**（Node，`@oxitone/cli` 的 `preview` 子命令）：加载并 watch 用户的 TS 工程入口（含其 import 依赖图），变更时防抖（默认 150 ms）重新执行，产出带单调 `revision` 的 `ProjectSnapshot`，通过本地 IPC（长度前缀二进制帧，复用 `protocolVersion`）发给 viewer。TS 执行错误、schema 校验错误原样转发为诊断帧。
- **viewer**（`oxitone-preview`，GPUI 二进制）：直接链接 `oxitone-graph/render/mixer/io-macos` 等 Rust crate，**不经过 N-API**；自己持有 CoreAudio 输出和 render-ahead ring。snapshot 编译在控制线程，换图复用引擎现有的原子发布机制。

进程分离的理由：runner 崩溃或代码报错时 viewer 继续播放上一张合法图；viewer 重启不要求用户重新组织代码；音频路径上没有任何 JavaScript。

## 同步语义

DAW 原生 VST3 实例控制使用独立 IPC 连接与 vst3Instances/vst3Control 请求，不占用
snapshot/document 的单帧队列。请求从 Node 文档服务校验后发送，绑定 snapshotRevision
和图 generation；后台任务完成时再次核对当前图。GPUI 不直接调用控制句柄或写源码。
状态接受仍通过 Document captureInstance 事务，详见 [24](24-vst3-sdk.md)。
接受后的 VST3 实例详情、自动化名称和录制参数选择使用对应 instanceId 的编译 descriptor；
相同 class/hash 的其他实例仍显示自己的表。副本来自已准备图，不在 UI 线程调用插件。

入口默认导出 Project 或返回 Project 的 sync/async factory，也可返回
`{ project, assetBaseDir? }`；Project.registerPlugin 与 registerVst3 的已校验库配置随 IPC 发送。
VST3 registration 在 Native candidate validation 和 Preview 控制编译时重放；外部处理走
buffered worker，设备回调仍只读取 ring PCM。验证失败保留上一可播放工程。
runner 用 esbuild 合并本地静态 import/export、JSON 和可静态解析的 dynamic import，
每轮生成一个带 inline source map 的临时 `.mjs`，使用启动 CLI 的 Node、Bun 或 Deno 在独立子进程执行，
不再执行原始入口。各模块 import.meta.url/dirname/filename 由 AST 转换保留为原文件
位置。裸包名依据源文件包作用域与宿主条件解析为 external file URLs。Deno 将直接导出
TypeScript 的裸包名入口及其本地源码编入 bundle，并从作者工程解析显式 `npm:` 导入。Node builtins 保持 external。
这些本地开发产物仍依赖已安装的 SDK/native 包、采样、dylib，不能
宣称为可跨机器移动的完整分发包。相对资源目录通过保留的 `__oxitoneSourceDirectory`
导出携带；显式 assetBaseDir 优先。该导出名由 bundler 保留，工程勿自行定义。
`oxitone build <entry.ts> [-o project.mjs] [--watch]` 使用相同打包器输出单文件；
成功后原子发布，失败保持上一个文件，拒绝覆盖入口或依赖源文件。Preview 可直接
加载该 `.mjs`，原始 TS 模块已被合并，不再需要用于执行。每轮执行有 10 秒超时、64 MiB
结果上限；代码日志走 stderr，snapshot 单独走 pipe，不混用 stdout JSON。
运行期动态 import/文件读取依赖可由 `--watch-path <path>` 显式补充。未使用文件扫描
或远程下载来寻找插件。

IPC 是仅本机 Unix socket，目录 0700、socket 0600；4-byte big-endian 长度 + UTF-8
JSON，单帧最大 64 MiB。`preview-frame.schema.json` 定义 snapshot（含 revision）、
diagnostic、status、transport、query、shutdown；所有帧含 protocolVersion，当前为 1.2。
`preview-response.schema.json` 定义有序 state/rejected 应答；runner 一帧 in-flight，
队列保留各类型最新状态，避免慢编译积累大快照。native rejected 清除该 revision 的
去重缓存，下次 watch 事件允许重试相同内容。只有 snapshot 能替换 authoring 呈现，transport 仅改变播放状态。viewer 断线仍持有
最后合法图；runner 显式退出才发送 shutdown。`--headless` 使用模拟输出供集成测试。

- revision 单调递增；viewer 忽略乱序或重复 revision。
- snapshot 与独立 pluginUis 内容 hash 不变时不发送新版本（runner 负责 diff）。
  仅 UI 变动时 viewer 复用相同音乐源的 graph/telemetry/音频实例，只发布新呈现；详细校验与回退见 `11-plugin-ui.md`。
- 编译/校验失败：保持当前可播放图（引擎既有语义），viewer 在标题栏下显示一行诊断横幅：按稳定错误码给出可读标题（`ui::notice::diagnostic_title`），后接正文首行与等宽错误码 chip，并可复制完整诊断。多行、过长或带 JSON path 的诊断提供 **Show all**，展开为含完整正文与 path 的卡片。
- 换图在 block 边界完成；正在播放时换图不中断 transport，seek/loop 状态保留。

## 视图

VST3 实例面板可展开 Record automation，选择 Touch/Write 和最多 32 个可自动化参数，
参数每页 16 个。Record/Stop/Cancel 全部提交文档语义请求；取消可穿过正在等待的请求。
DocumentView.vst3Recording 显示 starting/recording/stopping/captured/failed，面板观察
该状态而不持有音频对象。停止仍需播放边界；录制片段及曲线在接受后进入普通 Playlist
和 Source 范围编辑流程。详见 [24](24-vst3-sdk.md)。

Engine 1.4 的乐器辅助输出也进入 Mixer 的 Routing/Signal Flow 和目标 bus 的 INPUTS，
按物理输出索引排列、标出 Output N 与 before inserts。它们与普通 send 分开呈现；
多个输出到同一个 bus 时仍保留各条连接。路由卡片只导航，音乐路由通过源码更新。

普通 `preview` 是只读音乐投影；`daw` 接入 Document Service 后提供 [18](18-project-daw.md)
的语义编辑、撤销和保存。两种入口共用窗口、导航和 transport。

- **Playlist/arrangement**：固定 Track 侧栏与小节标尺，PatternClip 的彩色标题与真实 note 缩略图；标尺与 lane 网格按已编译拍号图逐小节生成（`timeline_grid`），小节号按 1/2/4/8… 步长避免重叠，相邻小节组交替浅色分带，最后一个 Track 下方空白区延续淡化网格，无 Track 时提示添加轨道，歌曲结束之后的标尺与 lane 使用与钢琴窗相同的范围外处理（加暗、斜线纹理与 2 px 结束线）；Marker 以旗标绘制在标尺中并可点击定位，循环区为标尺中的 accent 区段，cue 与播放头为标尺底部的小三角，播放头使用独立 playhead 色；缩略图遵循 Track tempo、clip 重复和截断。首次打开适配工程长度，markers 独立导航。未命名 Pattern 按全局首次出现顺序编号，同一 Pattern 的多个 clip 共用名称，派生标签按 snapshot 缓存。滚动性能：每帧只为视口附近（水平 160 px、垂直一行余量。高度上界从当前窗口扣除本帧不可收缩的停靠区、分析区、分隔条、标题与标尺，不沿用上帧的可视高度）的 Track 行、行头与 clip 创建元素，屏外行用等高占位保持滚动范围；所有 Track 的行边界仍按算术登记，拖放、框选与素材落点不受裁剪影响，拖动或使用笔刷时在完整投影后按行与拍点裁剪。静止时只复制可见行中处于水平范围内的 clip。clip 位置、工程终点、每个 Pattern 的预览（`pattern_preview`）与 automation 曲线采样按已接受的 `ViewProject` 缓存（`playlist_cache`）。Pattern 预览按音高行保存 Pattern 本地拍的有序区间，并预建逐级合并更大间隙（1/64 beat 起倍增）的细节层；同一 Pattern 的所有 clip 共享，移动或改变 clip 长度不重建。绘制（`pattern_thumbnail`）从当前 content mask 求出 clip 的可见部分，跳过竖向被遮挡的音高行，只遍历可见重复轮次。窄于 4 px 的音符用单一矩形，较长音符保留圆角。按缩放选择使闭合间隙小于 0.25 px 的层；单轮重复窄于 1.5 px 时每行画为连续条，加宽后重叠的条合并为一个矩形，因此成本取决于可见像素而非 Pattern 长度或循环次数。单轮重复不窄于 16 px 时，clip 内每个 Pattern 重复边界画一条 1 px、30% 色调的循环标记，位于音符下方。clip 起点滚出视口时标题沿 clip 滑动保持可见（参考 FL Studio 的 Keep labels on screen），始终开启，并在离开 clip 前停住；lane 网格、标尺和每个 clip 各在一个 GPUI paint layer 中绘制，避免逐图元的重叠排序。
- Canonical snapshot 按 ID 升序，而生成 ID 的序号超过一位 base-36 后不再保持创建顺序；DAW 拿到文档
  arrangementOrder 后，Track 行、行间移动/粘贴、Track 颜色以及 Mixer 通道条顺序/编号统一按源码 builder 顺序
  （`display_order`），只读 preview 没有该顺序时仍按 snapshot 顺序。
- 编排区按 Track 展示；Track 是乐曲时间线容器，可以叠放多个 PatternClip、SampleClip 和 Automation 片段。Channel 负责乐器与 Mixer 绑定，Pattern 声部选择各自的 Channel。资源浏览器以紧凑行提供可拖入 Playlist 的 Pattern、Sample 与 Automation；拖放、移动和删除通过 Node Document Service 的单一语义事务写回源码。Browser 只保留资源名称与长度，不常驻显示 placements 详情或操作教程。Automation 片段显示参数归属和原生求值的本地曲线缩略图。
- **Piano roll**：完整 128 MIDI 音高范围，固定琴键、局部 Pattern bar.beat 标尺和 velocity lane；琴键按真实钢琴比例绘制（白键跨相邻黑键半行、短黑键、C 键标注八度），悬停行与发声键高亮；网格按小节分带并区分小节/拍/细分线，超出 Pattern 长度的网格、标尺与 velocity 区加暗并叠加斜线纹理、标出 2 px 结束线（仍可编辑并延长）；空 Pattern 在网格中央显示可编辑/只读对应的提示；音符与力度柄使用所在 Track 颜色，选中色向文本色提升；自动适配选中音符，播放头及 native note-on/off 高亮。音符与琴键可滚动、缩放；DAW 的音符手势通过 Document Service 回写。网格与 velocity lane 各在一个 GPUI paint layer 中绘制（均为矩形，保持绘制顺序），每个可见音符一个 layer（主体、标记与标签顺序不变，后绘音符仍在上方）；每帧的源音符只构造一次并移入绘制列表，16k 音符 Pattern 的滚动成本与 4k 音符相当。
- **Mixer**：固定 Master，选中通道以自身颜色轻度染色。通道条从上到下为编号与常驻 FX 数量、名称、
  按剩余高度适配的 rack（Source、insert 与 SENDS）、带中央定位刻度和左右读数的 pan、长推子与
  共用 dB 标尺的 PK/RMS 双表、M／电平／S 和输出目标。各通道按相同高度预留推子行程，随窗口增高。
  rack 共用一套高度。按最长链所需的双行名称、添加按钮和发送摘要限制高度，多出的空间留给推子。
  增高时连续分配空间，新一行完整放得下才出现，推子行程不会因多显示一行而缩短。
  rack 中的发送摘要显示目标、比例条与 PRE/SC 标记，单击跟随连接。
  Master 和 Bus 的输入数与各通道乐器行同高。选中发送源 Bus 时，其他目标的这一行改为发送电平或
  “+ Send”。Master 行独立调节直达比例。详情保留完整的输入列表与发送点选择。
  通道区放不下全部通道时，可在发送卡片上定位接收条。此操作保留当前发送源，仍可直接拖动
  接收条上的发送电平。单击名称则跟随连接并切换选择。
  DAW 详情通过 Change output 和 Add send 展开完整候选列表。已连接的目标、自身与发送到
  Master 的专用路径不重复列出。发送候选排除会导致反馈的上游总线（包括侧链与 insert 路径）。
  Esc 或切换通道收起列表，展开或收起不修改工程。
- **Chain**：点击通道条 FX 数量或 Mixer 标题栏 Chain 打开底部横向设备面板，随所选 Channel、Bus 或 Master 切换。“+N more”直接定位首个未显示的效果器。音源与编号效果器按信号顺序连接，可按名称、槽号或旁通状态定位。插件菜单、旋钮、添加、替换与拖动重排通过 [23](23-daw-controls.md) 写回，preview 保持只读。
- **Routing**：右侧面板独立开关，可与 Chain 同时打开。路由卡片显示直接输出、独立 Master 比例、aux/sidechain sends 和输入来源，含比例/dB、实际 pre/post tap 和自动化标识。Channel 只拥有直达 bus 的输出；其下游 send 标为 “Sends via …”，不冒充 Channel 自己的 send。侧链遵循引擎固定 post-insert/pre-fader detector tap，不进入目标音频求和。
- 通道条显示输出目标与 send 数；选择连接跳转并显示目标通道，关联输入/输出标为 IN/OUT。Inspector 按宽度适配，Mixer 可展开到整个编辑区并恢复 Split。所有导航仅改变视图；路由模型随已接受快照缓存，换图更新，拒绝换图保持上次合法连接。
- **插件详情窗口**：Mixer 的音源入口、Channel/Mixer/Master 的每个效果器实例均可独立打开。窗口按稳定实例身份复用；不同实例可并排查看。插件参数绑定使用 EffectRef.instanceId；重排后详情仍跟随原实例，替换或删除后显示未挂载状态，不自动控制新占位插件。无实例身份的只读投影保留槽位寻址。
- 详情来自已接受快照与控制线程复制的权威 descriptor，包含参数显式值/默认值、物理范围/单位、平滑/rate/mapping、自动化绑定、效果器 mix/bypass、音源资源/structured state、布局/复音/capabilities、内置或动态库来源及已验证 hash。参数是 source 初始配置，不能冒充自动化/平滑后的实时有效值；不创建第二个 DSP 实例、不调用插件 process/getter、不持有动态库或 DSP 指针。
- **Scopes**：波形（各 bus 峰值 ring）、频谱（FFT）、相位空间 XY/vectorscope（M/S 分解）。
- **Transport**：标题栏传输组提供 play/pause/stop 与循环开关（同 Playback 菜单与 L 快捷键），凹陷显示框给出当前 bar.beat.tick，窗口宽度 ≥ 1240 px 时追加 m:ss.mmm 时间；tempo 显示框含 BPM（含 tempo lane 烘焙结果）与当前拍号；seek 使用时间轴和快捷键。

## 分析数据路径（实时纪律）

- audio 线程只写预分配 ring/atomic：meter 值、降采样峰值、analysis 帧、transport 游标及 DAW 可视化插件插槽的 8192-frame 立体声 `AudioTap`（仅 `enable_preview()` 时挂载）。**FFT、加窗、M/S 分解、相关性、BS.1770 K 加权与热图均在 viewer UI 线程的 `VisualizerStore` 执行**，音频插槽保持 0 分配、0 修改透传。
- 修改 visualizer 的显示参数或 bypass 时，`preview_source::audio_key` 对其归一化并通过 UI-only refresh 与 `sync_visualizer_taps` 原子更新，不重启音频图或丢失历史状态。
- UI 以约 30 fps 节流消费；满 ring 丢新 analysis 帧并计数，transport ack 不允许丢（沿用引擎规则）。
- 播放头显示必须补偿 `getOutputLatency()`：画面位置 = engine 游标 − 输出延迟，使视觉与听觉对齐。
- viewer 显示 `engineLoad`、underrun 计数和插件 fault 归因，与 `05` 的诊断指标一致。
- `Underrun` 和 `PerformanceWarning` 在通知栏和状态栏使用音频警告色与明确标题，保留诊断与计数。
  引擎故障、源码和项目错误仍按错误显示。播放截图记录实际帧、负载、欠载、故障和当前诊断。

## 交互与延迟

- 窗口内容延伸到顶部，系统标题文字/独立标题栏隐藏；44 px 标题区放工程名、播放/停止、时间码与编辑器导航，
  标题只使用真实工程名（未命名为 Untitled）及修改标记，不放 slogan 或重复品牌。
  不另占传输栏。Undo/Redo/Save 收入原生 Edit/File 菜单并保留快捷键，循环保留 Playback 菜单和 L。
  菜单命令遵守弹窗与输入框隔离、文档 ready/pending 校验，仍通过原有文档事务和 transport 命令执行。
  保留原生 macOS 交通灯按钮，窄窗口优先截断工程名，播放和时间码保持可见。
  非交互标题区可拖动，双击遵循系统标题栏偏好；全屏时收回交通灯预留空间。
- 标题栏包含 Pattern 选择器与前后切换、静态 BPM 编辑、运行时节拍器开关，以及
  Master 波形和 Peak/RMS 电平。Master 固定读取最终 limiter 后的原生遥测，复用 UI
  分析缓存而不增加 ring 消费者；电平两行明确标为 PK/RMS，不冒充左右声道。
  节拍器默认关闭，控制线程经有界原生命令队列在 block boundary 生效，不修改工程源码；
  曲速沿用文档事务，支持 Undo/Save，复杂 tempo map/automation 仍只读。
- 标题区右上角使用单个 Views 图标下拉入口，不常驻帮助按钮。菜单提供
  Arrange / Piano / Mixer / Patterns、Browser、DAW 的 Automation / Plugins / Code editor 和 About Oxitone，勾选当前视图；
  点击恢复或聚焦已有视图，Arrange 隐藏内部窗口。方向键选择、Enter 确认，Escape、Tab
  或点击菜单外关闭；菜单打开时隔离底层编辑与播放操作，F5/F7/F9 保留原有快捷键语义。
  Pattern 下拉及前后按钮仅切换选中资源、对应 placement 和编辑视图，不启动播放或改写源码。
  独立 Patterns 浮窗显示选中 Pattern 的声部、Channel、音符预览及音源/钢琴入口；
  Browser 继续管理 Pattern/Sample/Automation 资源，支持独立浮动、左侧停靠和宽度调整。
  About 使用内嵌品牌 SVG、实际构建版本、项目/许可证链接和原生应用菜单入口；
  快捷键帮助保留在 Help 菜单和 ?，About/帮助/关闭确认隔离底层键盘与指针。
  插件面板只显示一条固定的声音分页导航，参数检查、资源及插件信息收于 Inspect 入口。
- 外观始终跟随当前窗口的系统 Light/Dark（含 Vibrant）appearance，启动时读取并
  订阅运行中的变化，无须重启。界面使用系统 UI 字体（macOS 为 SF Pro），计数/读数使用等宽数字
  （`tnum`），源码视图保留 Menlo。表面分 bg/panel/raised/inset 四层；文本分 text/muted/faint 三级
  （faint 为刻度、序号等三级标注，≥3:1 且弱于 muted）；Track 调色板 8 色，Mute 蓝、
  Solo 黄，彩色填充上的文字由 `on_color` 在纯黑/白中按对比度选择（任意填充都 ≥4.5:1），音符标签按
  力度混合后的实际填充选色；`theme_tests` 校验 4.5:1 文本与 3:1 信号对比度。
  非颜色设计令牌位于 `ui_tokens`：字号阶梯 8/9/10/11/12/13/15/21/34 px（NANO→HERO）、圆角 2/4/6/8/10 px、
  间距 2–24 px、控件高度（Chip 18、紧凑行 22、控件 26、显示框 32、面板标题 34、工具行 38、标题栏 44、
  状态栏 28）与 Floating/Window/Modal 三级阴影；新界面选用最近的令牌而非一次性数值。Arrangement、
  Piano roll、Mixer 共用 `ui_panel` 面板标题（中性图标、粗体标题、分隔线后的上下文与 Track 色块），
  对话框共用 Modal 外壳与标题字号，空编辑器使用统一空状态，“范围外”统一为加暗 + 斜线纹理。轨道、钢琴窗、Mixer、Scopes、诊断、按钮 hover/active
  和编辑控件 focus 共用语义配色；主题不进入 ProjectSnapshot，不触发编译或音频命令。
- 编排标尺分行放置 Marker、小节数和播放指针。标记名优先保留首部，按照相邻可见标记的距离
  截断。轨头、片段、钢琴音符和调音台用一致的轨道色，工具组取消多层底板。
  钢琴键、标尺和音名仅在可见范围内完整绘制。力度区在真实 0、64、127 标尺旁显示音符力度。
  插件库按设备族、名称、来源和 ID 搜索，仅为已识别的内置版本提供专有类别和简称。
- viewer 的 transport 操作走引擎同一 command queue；生效延迟 = ring horizon（见 `03`），UI 据此做预期反馈（按钮立即响应，播放头按 horizon 对齐）。
- seek 目标支持 bar/beat/marker/timecode 与时间轴点击；点击位置按当前有效 tempo map（含烘焙的 tempo lane）换算。
- Playlist 标尺、clip/空白轨道与钢琴窗标尺/音符区/velocity 区单击精确定位（不吸附刻度），双击或 Option/Alt 单击从该位置播放；播放中单击保持播放。钢琴位置按 Track tempo 转为全局时间，并跟随当前 clip 的重复轮次，截断部分夹紧到 clip 边界。定位到循环区外会关闭循环，避免播放跳回旧区域。
- 鼠标点击时间线、钢琴标尺或 Marker 设置播放起点（cue）；双击／Option 点击从该处播放。Space 播放/暂停，Enter 从 cue 重播，Shift+Space/Stop 停止并回到 cue。Option/Alt+←/→ 逐拍定位，加 Shift 按当前拍号移动一小节；⌘/Ctrl+Home/End 到工程首尾，[/] 到前/后 Marker，L 切换循环，? 打开快捷键说明。
- 音源/效果器详情窗口共享播放、停止、逐拍/小节和 Marker/循环快捷键，不抢占原有无修饰滚动键。播放类切换忽略键盘自动重复，连续定位键可重复；所有交互只发送 transport 命令。播放按钮/定位标记先显示请求状态，native 状态到达后校正，播放头仍来自引擎。
- 启用循环时若当前位置在区外，先定位到循环起点。暂停/停止后的定位不减输出延迟；只有播放中采用 audible frame。首次 play 前的有效 watch 换图同样保留 frame cursor/state/loop。
- 循环区以 beat 定义。播放中修改 tempo 使其 frame 边界移动时，换图后按新边界重新下发循环；若当前位置落在区外则从循环起点继续，cue 不变。
- Playlist 以 beat 绘制。未同步的采样和自带 tempo 的 Track 上的采样按时间推进，波形列经有效 tempo 映射；同步采样按 beat 推进。拖动预览使用落点处的有效长度，左边缘裁切保持右边缘不动。
- Playlist 支持双轴滚动与拖动滚动条，Shift 滚轮横向、⌘/Ctrl 滚轮缩放，Fit 恢复全工程范围；长时间轴按可见范围创建标尺刻度。
- Piano 支持双轴滚动与拖动滚动条，Shift 滚轮横向、⌘/Ctrl 滚轮缩放时间、加 Shift 缩放音高行高；两轴缩放均以指针为锚点。中键或 ⌘/Ctrl+Alt 拖动平移，Fit 恢复适配。点击后方向键、Page Up/Down、Home/End 移动视口，± 缩放、F 适配；点击局部拍标尺 seek，Loop clip 使用全局 clip 边界。
- Mixer 滚轮/触控板与 ‹/› 按钮横向浏览；面板过矮时 Alt 滚轮或纵向滚动条浏览下部；Master 同步纵向位置。点击后左右/Home/End 选择并显示通道，上下/Page Up/Down 纵向浏览；inspector 独立纵向滚动。选择只改变分析 scope。
- Playlist/编辑区、Piano/Mixer、Mixer inspector、钢琴 velocity、分析区使用 8 px 命中分隔线。
  手势在窗口 capture 阶段跟踪，跨 sibling hitbox 后继续，尺寸按实测工作区计算，不扣固定标题高度。
  Velocity 分隔线在 prepaint 使用本帧实际画布高度计算命中区与拖动上限，切换独占/停靠时
  不沿用上一帧的小面板坐标或上限；绘制与手势使用相同的力度区夹紧规则。
  初次打开默认 Arrange + Piano/Mixer 并排停靠，Patterns、Browser 和内部浮窗初始关闭。watch 更新不
  重置用户关闭、停靠、尺寸及选择。编排栏的停靠工具可切换整宽 Piano/Mixer、并排
  或再次点击收起。缩放控件位于各自编辑器。
  编排栏右侧停靠与缩放按钮不设整组底色，按钮为 24 px、组内间隔 4 px，
  在 34 px 工具栏内垂直居中；hover 和选中底色仅覆盖单个按钮，与上下边框留出至少 4 px。
  F5/F7/F9 或最大化图标切换编排/钢琴独占/Mixer 独占；
  恢复保留停靠配置、尺寸与独立滚动/缩放。独占指完整编辑工作区，可配合原生窗口全屏；
  不是新建第二个文档或 DSP 实例。Analysis 默认折叠，不占工作区行，通过底栏波形图标展开；Mixer 详情默认收起。
  Space 播放/暂停，位置输入框独立处理文字。所有视口状态仅在 viewer 内持有，watch 换图保留仍有效的选择并按新边界夹紧视口。
- 详情由 GPUI Entity 嵌入主窗口的统一内部窗口框架，使用公共标题栏和宿主 appearance；支持参数筛选、滚动、参数/资源/插件信息切换和复制该引用的 JSON。重复打开聚焦已有窗口；独立关闭不影响播放或其他窗口，关闭主窗口退出整个配对 session。有效 watch revision 才更新详情，失败编译保持上次合法数据。声明式自定义 GPUI 面板通过 Project.registerPluginUi 注册，详见 `11-plugin-ui.md`；不执行插件 UI 代码。
- DAW 有未保存修改或在途操作时，原生关闭与 ⌘Q 打开保存确认。Cancel 返回编辑。
  Close without saving 在操作结束后可用。最后一次 Code 提交在途时可直接选 Save & close，
  等待同一 session 和请求的应答，仅保存与该应答 revision 一致且校验通过的草稿。
  若关闭时上一笔仍在处理且已有后续输入，最后一次提交必须从上一笔应答的 revision 发出，
  以其自身回执为准。期间插入其他版本、出现冲突或取消关闭时不得自动退出。
  Save & close 必须收到自身 Save 成功应答，且
  同一 session/revision 已保存、无在途操作才退出。保存失败或期间代码发生变化保留窗口与草稿；
  Cancel 仅取消自动关闭意图，不撤销已经提交的 Save。进程强制终止不属于窗口关闭保护。
- 快捷键帮助和关闭确认在根捕获阶段隔离键盘及指针，阻止底层音符、Undo、播放和内部窗口快捷键，
  并取消活动手势。源码错误与 native 图诊断分别持有，迟到的 native Accepted 不清除源码失败；
  底栏区分 Saved、Modified、Syncing、Updating audio、Saving、Invalid code、Conflict、Error 与 Disconnected。
- Patterns、浮动 Browser、Piano、Mixer、Automation、Plugin Library、实例配置和插件面板共用一个内部窗口管理器。
  在 Code 或工作区按 ⇧⌘R 打开音频导出。先提交尚未发出的编辑，等待草稿、接受版本与可播放图一致；
  使用这次接受后的工程名和采样率。导出开始前再次检查，编译失败或冲突时可返回 Code 修复。
  目标路径支持选区、粘贴、输入法和撤销，单击默认选中主名，回车确认路径、Esc 撤销本次改名。
  音频导出初始采用工程的实际采样率，保留自定义值，选项包含 176.4 kHz。WAV
  和 FLAC 的位深选择独立保存，首次分别为 float32 与 PCM24。Resampling 显示引擎默认档
  `256-sinc`。初始及切回默认档时省略重采样覆盖值，选 `64-sinc` 或 `512-sinc` 时才传入。
  切换文件格式保留重采样档位，调整重采样档位保留位深、抖动和编码选项。VST3 离线工作台
  用同一工程时钟换算内容、尾音和音符的帧位置，范围约束见 [24](24-vst3-sdk.md)。
  Plugin Library 的 Add VST3 / Offline tools 提供本地检查、参数和 WAV 渲染；Files / project
  保存/加载独立预设，并把最近渲染冻结为可 Undo/Save 的 Playlist 音轨。所有操作经过
  Document Service；能力与测试边界见 [24-vst3-sdk.md](24-vst3-sdk.md)。
  点击置前、标题拖动/双击最大化、八方向缩放、恢复/关闭和 Piano/Mixer 停靠均在同一 GPUI
  主窗口内处理，浮层占用实测 desktop，保持标题栏播放控件可用。Arrange 隐藏浮层，再次打开
  编辑器恢复其状态；⌘/Ctrl+W 关闭当前内部窗口。手势命中不穿透窗口；Playlist 拖放还验证
  滚动视口边界，并在释放时重新计算目标。`OXITONE_PREVIEW_CAPTURE_WINDOWS=1` 配合
  `scripts/smoke/smoke-daw.mjs` 验证六个内部视图共存、真实标题/边角/最大化按钮与 Browser 拖放保存，
  同时断言系统窗口数量为 1。完整音频及来源契约见 [18](18-project-daw.md)。
  Add VST3 的 Scan installed VST3 列出用户与系统目录中的 bundle；选择路径后显式 Discover
  plugins 枚举 factory，不在浏览时加载。Native editor 则在隔离 helper 的主线程开独立静音
  配置窗口，工作台 Apply 保留会话状态，实例面板 Apply 通过单实例源码事务更新并参与
  Undo/Redo/Save。窗口内尚未 Apply 的调整不影响当前播放，取消/崩溃/超时保留旧状态。
  配置会话已支持多总线零样本处理和有界 I/O/latency/controller 重查；工作台重新 Inspect
  已导入/已 Apply 的预设时先恢复实际配置，再发布参数表和当前值，原始恢复数据继续保留。
- 全部 40 个内置效果器与 7 个音源的 Panel 页提供专用分组和原生参数响应图，窄窗口重新排列图形与控制组。
  DAW 可拖动旋钮/fader、选择模式及切换 host Mix/bypass；Shift 精调、双击恢复默认、Escape 取消。
  手势即时投影参数/图形，释放后经 Document Service 提交一次实例配置，支持 Undo/Redo 和源码保存。
  图形基于 source/default，缓存在 UI 侧，不访问 DSP 实例；具体图形语义和第三方覆盖见 [11](11-plugin-ui.md)。
  Inspect 的紧凑行表显示全部参数，Specs 展开 ID、mapping/rate/smoothing 和完整自动化绑定。
  DAW 钢琴标题/编辑工具分两行，窄面板工具可横向滚动；只读 preview 无编辑工具时缩放组并入标题行；正常宽度分屏保留 Piano ≥360 px、Mixer ≥340 px，
  极窄窗口按比例夹紧。界面使用中性色分层、克制边界与选中状态。
  插件库统一为设备卡片：图标、名称、一句用途说明和工程内的使用次数，直接 All/Instruments/Effects/Visualizers
  筛选及搜索。列数随窗口宽度取 1…5，每张至少 230 px。同名条目补充 vendor/version 以区分；
  不可用插件保留异常提示。单击只选择，↑/↓ 按行、←/→ 逐张移动，Home/End 到首尾，双击或 Enter 展开使用位置。
  Used in project 与 Details 按需展开；不常驻参数或技术元数据。
  包安装入口保留于顶部，验证/修复/升级/卸载与来源信息位于 Details。
  实例配置通过使用位置 Edit 或插件面板 Configure 打开独立窗口，标题标明归属和槽位；
  浏览插件库不改变正在编辑的实例。配置保留初始值输入、作用范围、Mix/bypass、重排和拆散 review。
  配置窗口初始高度随参数数量夹紧，重开同插件保留用户尺寸；库详情随窗口高度缩小，保留列表空间。
  库详情与使用位置列表提供可拖动的垂直滚动条；内容不压缩，窄窗仍可访问全部详情和操作。
  控件分普通、主操作、无背景和图标按钮，工具用分组容器。图标有原生悬停名称/快捷键；
  钢琴/曲线底部仅显示音乐数据，不常驻操作教程，所有快捷操作集中于 ? 面板。
  Pattern 作用范围和 Detach 位于钢琴工具栏，全局文档操作位于菜单和快捷键。
  编排/钢琴标题不重复统计数量；插件面板仅在非同步状态显示诊断标签，Copy JSON 归入 Info。
  Mixer 不再以“N FX”文字概括效果器，改由 rack 槽位直接呈现，并隐藏静止的负无穷 peak；Automation 移除内嵌卡片边框和重复插值标签。
  28 px 底栏显示保存状态、CPU 和必要引擎告警；点击后在右下角弹出只读会话卡片，分 Document（source/accepted/saved/graph revision）
  与 Audio engine（采样率、输出延迟、负载条、xrun、插件 fault 及故障节点）两组。
  布局参考 FL Studio 的编辑器工具栏、Live 的上下编排/详情层级与 REAPER 的停靠 Mixer；
  不增加未实现的录音或资源导入入口；已接入的 Mixer 控件见 [23](23-daw-controls.md)。

- **Code editor**（仅 DAW）：标题栏 `</>` 按钮、⌘E 或 Views → Code editor 在工作区右侧打开可调宽度的代码面板，
  与编排/钢琴/Mixer 并排；默认打开选中 Pattern 所在文件，否则打开 DocumentView `entry`，文件页签按入口、当前文件、
  其余模块和清单排列。短文件名重名时显示相对路径，悬停可看完整相对路径。加号保持在页签滚动区外。
  文件树由 Document Service 已声明的文件构建，按相对路径组织目录，不递归访问用户磁盘。
  入口、草稿、错误和冲突以行标记呈现，单文件工程显示归档名。目录可折叠，行按可见范围绘制。
  打开 Code 后用 ⇧⌘E 聚焦文件树，方向键选择与展开，回车打开，Esc 返回编辑器。
  ⌘P 或树顶放大镜按相对路径搜索所有已声明文件，包括折叠目录；空格分词、忽略大小写、各词均须匹配。
  搜索时上下键移动，回车打开，Esc 退出，输入中的空格与回车不触发传输。
  关闭搜索后保留之前的目录展开状态和文件树可见偏好。外部增加文件时，键盘焦点按路径跟随。
  文件树展开时只保留入口和当前页签；收起且工程超过 12 个文件时，使用 All files… 打开搜索。
  树宽可拖动。面板不足 480 px 时文件树以可收起的抽屉显示。**+** 在当前源模块所在目录
  新建文件，查看配置时使用入口目录。切换文件或新建前先提交尚未同步的本地输入。
  打开非入口模块时，**+** 旁显示删除按钮，在标题栏下方确认后删除，可撤销。编辑器底部不设状态条：
  文件名见页签，构建错误见窗口标题栏下的诊断横幅。错误带源码位置时横幅提供 **Show error**，
  Code 已关闭时先打开，再切换到对应文件并定位光标。
  同时停靠 Browser 和 Code 时，按可用空间收窄两侧，保留至少 516 px 的编排及底部工作区。
  分隔条拖动和命中测试使用本帧显示宽度，窗口变宽后恢复偏好。没有合法图时允许编辑器占满剩余空间修复源码。
  钢琴卷帘编辑工具可用宽度小于 616 px 时使用 Clip / Shared / Part 短标签，保留范围提示、网格和独立副本操作。
  小于 448 px 时将 Fit、时间缩放和琴键高度五个按钮收进 Zoom 菜单，小于 336 px 的停靠面板把 Zoom 放到标题栏。
  弹层与宽屏复用同一组控件，按 Esc 或点击外部可收起。网格菜单和缩放菜单互斥。
  页签只切换文件。底栏标明当前路径，非入口源码提供 Delete file… 和二次确认，
  只允许删同一 revision 的当前模块。输入、切换文件、收起面板或换会话时取消确认。
  当前草稿有语法错误时，底栏显示相对文件名、行列和错误信息。点击 **Show error** 才切换到
  出错的文件并定位光标。切换前复核当前 revision、文件归属和编辑状态，不能跳过尚未同步的输入。
  编辑器为 tree-sitter TypeScript 高亮、行号、搜索与软换行，配色来自当前主题。
  输入暂停 350 ms 后作为 Document `code` 操作提交（GUI 不写文件）。焦点离开编辑器时立即提交待发文本，
  无需等完整防抖周期，已有请求在途时继续保留最新文本。DocumentView 回传草稿；以共同 baseline 区分本地输入、
  DAW 修改与冲突：仅 DAW 改变时以最小 UTF-16 差异写回缓冲区（保留滚动），双方都改变时显示 Keep mine / Use DAW version。
  编辑器获得焦点时其按键不触发播放/编排快捷键，⌘S 先提交未同步文本再保存，⌘E 关闭；关闭窗口与 Save & close
  把未同步文本视为未完成操作。收起面板仍同步，切换页签保留选择和滚动位置，远端删除与本地输入冲突时可重建或接受删除。
  文档消息批次在 UI 线程收到后立即对齐编辑器状态并推进待执行的操作。窗口被遮挡或最小化，
  即使没有下一次绘制，也必须提交最后一次输入并等待同一版本的保存回执。
  `OXITONE_PREVIEW_CAPTURE_CODE=1` 以真实 GPUI 按键验证输入隔离、code→Document、
  DAW tempo→编辑器、嵌套目录同名文件切换、折叠、键盘导航、同目录新建及 ⌘S 保存，
  `OXITONE_PREVIEW_CAPTURE_LAYOUT=code` 只打开该视图偏好。
  `pnpm smoke:daw-app` 在模拟输出和匹配的临时新工程上启用 `OXITONE_PREVIEW_CAPTURE_STARTER`，
  验证连续输入、收起保存、Piano Roll 回写、实际点击加号、模块切换、无效草稿、冲突分支、输入后立即保存关闭与重载导出。

首个合法快照到达前，等待区域显示工程名、当前阶段和按 UI 时钟变化的波形。
启用减少动态效果时保持静态。解析失败或连接中断时显示错误和可用的修复操作，
后续编辑出错仍保留上一次有效投影。合法的空项目显示可操作的编排、钢琴窗和混音台空状态。

## 打包与启动

合成器面板分为 Oscillators、Tone、Modulation、Curves 和 Routing。
振荡器 A/B/C、Sub、bank/warp 周期图、FM/ring、曲线包络、LFO、矩阵和 macros 详见
`11-plugin-ui.md`。源图形与实际输出分开，EQ 族的实时曲线来自通道或总线输出。
内置模块使用统一的标题带和细边界，枚举能放下时进入标题行，连续旋钮按列排列。
插件窗口标题显示插件名称、Channel/Bus 与插槽编号。检查器和源配置收在固定工具栏，
异常同步状态才占用额外诊断行。保留 host Mix/bypass 的固定入口。
Automation 编辑器按目标分组后选择参数；同一目标只显示一次归属，不把 `level` 等代码路径
直接当作按钮标题。Browser 使用参数名称与归属两行，Playlist 使用参数优先的简短标签，
Channel Volume、Bus Balance、send 目的地、插件 descriptor 名称和 host Dry / wet 分别解析。

- `oxitone preview <entry.ts>` / `oxitone daw <entry.ts>`：CLI 启动 runner，并拉起/连接 viewer（非 headless 均优先 release `Oxitone Preview.app`，缺省回退 debug，并校验 bundle 内可执行文件）。
- `pnpm install:cli` 构建 `@oxitone/cli`、`oxitone` SDK 及 workspace 依赖，将命令链接到 `~/.local/bin/oxitone`（`vite-lib` 在每次构建后保持 `bin` 入口 `0755`），并报告本地 DAW viewer 状态；
  可通过 `node scripts/install-cli.mjs <bin-directory>` 选择目录。不覆盖其他安装；
  bin 目录不在 PATH 时提示用户添加，而不是修改无关 shell 配置。外部独立工程未本地安装 `oxitone`/`@oxitone/*` 时，bundler 在工程自身解析失败后回退到该 checkout 的构建产物（工程自身依赖始终优先）。
- viewer 以平台二进制分发：`@oxitone/preview-darwin-arm64`（x64 同规则），npm 安装，规则同 native 包；不允许运行时下载。
- GPUI 与平台后端固定到相同的精确版本，升级必须过 viewer 的 smoke test；GPUI 的 UI 线程模型不得反向约束音频线程。
  内嵌代码编辑器使用 `gpui-component =0.13.0`（Apache-2.0，Editor 与 EditorState），
  与应用共享 `gpui-pre =0.3.16`，通过 `gpui-pre-platform =0.3.16` 创建应用；
  不启用其全部语法特性，只在 `code_theme` 注册 TypeScript（tree-sitter-typescript + javascript 高亮查询）。
  窗口根为 `gpui_component::Root`（输入焦点跟踪所需），并把 Root 上下文的 Tab/Shift-Tab 绑定为 NoAction，
  保留菜单与 transport 的既有 Tab 语义；编辑器在更深的 Input 上下文保留自己的 Tab 缩进。

当前源码入口和 unsigned 开发 app bundle 已提供，`pnpm build:preview` 构建后
`pnpm preview <entry.ts>` 默认 watch；`--viewer` 可指定二进制或 `.app`，`--no-watch`
只构建一次。GPUI 平台后端必须启用 `font-kit` 原生文字后端；关闭默认 features 时仅启用 runtime_shaders 会落入 dummy 文字系统，导致文字消失。启动 GUI 检查系统字体列表非空；headless 不初始化文字后端。runtime_shaders
不依赖单独的 Metal compiler。正式 npm 平台包与签名分发仍是发布门禁，不能把本地
bundle 视为已发布包。详细入口/controls 示例见 `docs/preview.md`。
开发 bundle 重建使用临时副本 + rename 原子替换 executable，保证新 inode；禁止原地覆盖已运行过的 Mach-O，避免 macOS 沿用旧代码签名缓存并以 SIGKILL 拒绝启动。

首版 piano roll 呈现选中 Pattern 的原始音符，按 native dispatch 回显 note gate；
scope true-peak 为 UI 消费音频的 4× 估计，丢帧时不能代替 export report。轨道和
mixer 状态来自 source，动态 meter 来自引擎。Loop selection 选择 clip 区间；时间线点击设置 cue。
Locate 输入与 G 快捷键已移除，cue 使用时间轴、marker 和导航快捷键。当前换图保留 transport 并重建
voice；启动 realtime session 后改变 sampleRate/blockSize 需重启。大工程虚拟列表、
手动主题覆盖/偏好持久化、未锁屏桌面的原生交互验收及真实设备 endurance 继续单独追踪。

## 测试

`pnpm smoke:daw-empty` 默认使用 Debug Preview，`--release` 使用 Release。
默认从 CLI 创建目录和 `.oxi` 空工程，`--desktop` 切到同一构建类型的独立应用。
独立应用测试在欢迎页用 Tab 与方向键选定操作和空白模板，用临时路径代替系统保存面板。
通过模拟输出的真实窗口打开 Code、建轨、撤销重做、
绘制音符、改源码、保存，检查播放位置与事务次数。独立重新求值保存的两个工程，
默认导出的立体声 WAV 必须有信号、逐字节相同，且工程内无 Wasm 产物。

原生窗口截图由本次专属的临时目录接收。进程写完 PNG 尾块后若未自行退出，
等待三秒再回收该子进程。后台线程完整解码并校验 PNG 后才原子替换目标，
缺失、不完整、解码失败或截图命令报错均不能复用上次截图。

`node scripts/smoke/smoke-builtin-panels.mjs` 在临时工程逐个打开全部 52 个内置插件（7 音源 + 40 效果器 + 5 可视化插槽），使用 simulated sink。
`--light`/`--narrow` 检查主题和窄窗；`--only=wavetable|additive|noise|drumkit --page=...` 检查多页插件分页；
`--edit` 通过真实 NSEvent 验证旋钮命中、拖动投影、
共享 preset 的实例隔离、撤销/重做、Escape、Mix/bypass 与保存重开。
`--edit-synth` 验证波形选项命中、模式条件显示、波形拖动投影、撤销/重做、Escape、实例隔离与保存重开。截图与日志位于
`target/builtin-panels/`。`--live` 在独立 release 应用中检查五种分析器的可见实例和模拟输出，
并等待实际信号填满所需的历史窗口，见[图册验证](11-plugin-ui.md)。
release `benchmark_builtin_plots` 仅测 UI source 图形模型构建，
不代表 GPU 绘制、音频 callback 或 effective 遥测。

Mixer、Track/BPM、片段复制/长度/启停/删除和插件实例选择的当前交互与源码事务见
[23](23-daw-controls.md)。`OXITONE_PREVIEW_CAPTURE_CONTROLS=1` 验证控件的真实命中和
键盘通路，Save 后从全新工程进程校验结果；测试仍仅使用 simulated sink。
`OXITONE_PREVIEW_CAPTURE_EDITING=1` 的钢琴分支增加原生力度绘制、跨越末尾插入、
长度的 Undo/Redo、保存重开和力度区右键隔离。多声部的播放指针使用外层 Pattern 周期。

- `node scripts/smoke/smoke-ui.mjs` 串行运行两套主题、1440×920 与 1060×720 的真实窗口场景，
  PNG、日志及结果写入 `target/ui-review/`。包括钢琴/曲线编辑、内部窗口、插件配置及关闭保存，
  每次在临时工程编辑后重新打开验证源码。DAW 始终使用 simulated sink。
  Studio 场景还检查标题栏播放/暂停/停止的真实命中、停止回 cue、最小窗口的控件边界、
  循环菜单与 About/输入框隔离；DAW 基线通过 native action 分发验证菜单 Save/Undo/Redo，
  Views 场景包含 Code editor 入口。菜单分发不替代物理鼠标操作系统菜单的验收。
  Inserts 场景（`OXITONE_PREVIEW_CAPTURE_INSERTS=1`，Keys 预置三个 insert）以真实指针在 Chain 中
  拖动重排、右键菜单旁通、从 Library 行拖到通道条追加及拖到 Chain 设备替换、旋钮纵向拖动和
  Create automation clip（编辑器打开新 lane），首个 insert 为长名称以检查换行，并保留打开的槽位菜单供截图审查。
  `OXITONE_PREVIEW_CAPTURE_INSERTS=long` 预置 24 个效果器，通过 FX 数量打开 Chain，键盘搜索并定位第二个同名
  Delay，检查菜单旁通、设备旋钮、拖到边缘自动滚动、跨屏重排、切换 Master 和保存重开后的实例数据。
  在浮动 Mixer 中检查展开与恢复窗口、旁通结果导航和紧凑布局，用户手动调整的尺寸应保留。
  Controls 场景覆盖通道条 rack 的拖动、右键删除与单击打开。
- `OXITONE_PREVIEW_CAPTURE_UI_REVIEW=1` 配合 `scripts/smoke/smoke-daw.mjs` 验证弹层输入隔离、
  插件 Edit configuration 的真实按钮命中、错误代码恢复、AppKit 关闭拦截、保存锁失败后保留草稿，
  最后保存关闭并重开核对。`OXITONE_PREVIEW_CAPTURE_OUTPUT` 可指定该脚本的 PNG 路径与相邻 `.log`。
  错误草稿中的 Add package/Enter 用捕获的控制队列验证安装请求和失败反馈，不调用 npm 或网络。
  定向 NSEvents 与 GPUI 键盘分发不替代物理鼠标、IME、VoiceOver、交通灯及原生全屏验收。
- runner↔viewer 的 IPC 帧用 protocol fixture 做兼容性测试（含 revision 乱序、诊断帧、大 snapshot）。
- viewer 的状态归约（snapshot → 视图模型）为纯函数，单元测试覆盖；UI 像素级测试不做。
- 两套主题检查正文/控件/诊断/琴键/clip 文字对比度 ≥ 4.5:1、scope/meter 信号 ≥ 3:1；
  原生拖动、交通灯、全屏和运行中外观切换仍需未锁屏桌面交互验收。
- 集成冒烟：示例工程启动 preview，断言 transport 命令生效、换图不中断、诊断 overlay 路径可达。
- viewer 关闭连接时，runner 在 socket end/close 后停止发送队列，并在异步清理前关闭队列；
  不向 writableEnded/readableEnded 的 socket 写最终 shutdown。半关闭回归测试不打开音频设备。
- `OXITONE_PREVIEW_CAPTURE=<PNG>` 启用开发截图：在 UI 线程额外驱动真实 NSView 重绘，工程就绪后调用系统窗口截图并退出；默认不启动播放、不改系统偏好。所有 capture 分支强制使用 simulated sink，包括内置插件面板，避免测试入口遗漏后打开系统音频设备。`OXITONE_PREVIEW_SIMULATED=1` 可供持续的 GUI 人工验收使用，同样不打开音频设备。仅截图模式允许 `OXITONE_PREVIEW_APPEARANCE=light|dark` 覆盖单个窗口，以及 `OXITONE_PREVIEW_CAPTURE_SIZE=1060x720` 指定逻辑窗口尺寸。
- 独立演示窗口使用 `OXITONE_PREVIEW_CAPTURE_LAYOUT=performance` 展示模拟播放，可用
  `OXITONE_PREVIEW_CAPTURE_DEVICE=wavetable` 等选择设备。默认从第 32 拍开始。另给
  `OXITONE_PREVIEW_CAPTURE_BEATS=30..42` 时使用从零计、递增的整数拍范围。
  截图任务以 12 ms 间隔请求 NSView 重绘，直到实际播放帧达到按 tempo map 换算的结束拍，
  再等待界面稳定、记录欠载与故障并截图。该短片采集入口最多执行 5,000 轮，须选择
  工程内可播放的片段。它不启动录屏或访问麦克风，不改变常规 UI 轮询、音频回调和其他截图节奏。
- `OXITONE_PREVIEW_CAPTURE_SCROLL=1` 是 `benchmarks/playlist-scroll.mjs [--long]` 使用的帧耗时基准：工程就绪后关闭 Patterns 窗口，分别在适配缩放与 16 px/beat 下水平、垂直、对角往返平移编排区各 40 步，再把钢琴窗停靠到音符最多的 Pattern、以 48 px/beat 横向往返平移 120 帧，逐帧计时真实 NSView 重绘（render、layout、paint 与提交），输出 mean/p50/p95/p99/max 后关闭窗口；不截图、不播放。
- `OXITONE_PREVIEW_CAPTURE_NAVIGATION=1` 在截图模式加入 GPUI 键盘分发、基于真实布局边界的滚轮/拖动控制器冒烟，验证钢琴缩放/滚动、Mixer 选择及滚动。它不等于物理鼠标/触控板与系统交通灯、拖动、全屏验收；后者仍需未锁屏桌面。
- `OXITONE_PREVIEW_CAPTURE_PLUGIN=instrument|synth|effect|info` 在截图模式打开音源和效果器详情，验证重复打开复用、分步关闭重开和键盘滚动；分别截图第一个音源、第一个 Wavetable、第一个 Channel effect 或其插件信息。关闭主窗口走 AppKit 的正常 should-close 路径，验证详情仍打开时 session 可以退出。`OXITONE_PREVIEW_CAPTURE_REVISION` 指定截图前必须接受的最低 revision（默认 1）。
- `node scripts/smoke/smoke-preview-details.mjs [viewer]` 使用真实鼓机/gain dylib，在详情窗口已打开后修改临时入口的 volume，断言所有窗口跟随 revision 2、音源显示新值并成功截图；不修改示例文件，不启动播放。需要先构建 workspace、鼓机示例动态库与 viewer。
- `node scripts/smoke/smoke-preview-panels.mjs [viewer]` 覆盖多窗口语法/runtime/native 失败、坏布局局部回退、Mix 与源码同步、UI import 更新和恢复。截图开关 `OXITONE_PREVIEW_CAPTURE_WATCH=1` 仅在插件截图模式输出观察状态并延长等待；`OXITONE_PREVIEW_CAPTURE_PAGE` 与 `OXITONE_PREVIEW_CAPTURE_PLUGIN_SIZE=440x400` 检查分页和窄窗口。
  此测试主动注入故障，期间出现的错误 UI 是验收内容；脚本逐阶段标记预期故障，成功后
  总结恢复结果。完整 stdout/stderr 写入 `target/*-panels-watch.log`，`--verbose` 可实时
  输出；真正失败仍输出原始日志并返回非零，不屏蔽产品诊断。
- `OXITONE_PREVIEW_CAPTURE_INSERTS=routing node scripts/smoke/smoke-daw.mjs` 在八条用户总线中
  通过真实指针更改输出、选择第七个发送候选，检查 Escape、撤销、重做、保存和独立重开。
- `OXITONE_PREVIEW_CAPTURE_MIXER=split|expanded|chain` 搭配 `examples/drum-machine/src/preview/mixer.ts` 验证发送比例/自动化、发送目标与输入反向导航、右侧独立键盘滚动；chain 同时展示所选总线的设备和路由。与 navigation/plugin capture 模式分别运行。示例包含 Drum/Music bus、Reverb/Delay return、pre/post send 和 sidechain。路由版从引擎加载包括 Compressor、Reverb 在内的内置插件，外部鼓机和 Gain 仍按哈希注册。原曲预览与导出保持纯 OXP。
- `OXITONE_PREVIEW_CAPTURE_TRANSPORT=1` 必须与其他 capture 冒烟分别运行。它使用真实 GPUI 键盘分发、基于实测布局的鼠标控制器和真实 Rust engine + simulated sink，验证时间线／钢琴点击、双击与 Alt 播放、cue 重播/停止、循环边界、连续定位与多窗口快捷键，断言 snapshot 不变。该模式会播放模拟输出，始终不打开音频设备；普通截图不启动播放。它不证明物理鼠标命中、设备 callback 或 xrun 长测结果。
