# DAW 工程控件与编排事务

本增量延续 Document 2.0、Engine 1.7 与统一 Plugin ABI 1.0 / OXP 1.0（见 [27](27-oxp-plugin-standard.md)），补齐日常编排的操作入口。
它不代表 source/DAW 设计矩阵全部完成。未实现的运行时与资产能力仍见 [18](18-project-daw.md)。

## 工作区与导航

启动时上方为编排，下方并排显示钢琴和 Mixer。优先选择源码顺序的首个可用 Pattern。
从轨头的设备图标直达对应音源。左上角可直接打开文件、Patterns、Automation 和插件库。
编排总览基于已接受 revision 的放置数据缓存，至多 8 行、256 个时间格。单击定位，
拖动则平移视口并保留播放位置。滚轮变焦锚定指针，加减按钮锚定中心。横向空间不足时
工具栏可滚动。Mixer 按实际可见高度计算电平推子与拖动范围，窄布局保持整条通道可操作。
各区域是深色底上的圆角面板，间距 8 pt。拖动面板之间的把手可调整大小。
小于 620 pt 的编排工具栏缩小按钮间距和水平内边距。源码重新求值期间保留新建按钮的位置。
用户刚编辑代码便请求新增轨道或 Pattern 时，先提交文本，等文档与原生快照一致后再创建。
无效草稿或冲突会取消排队的创建命令，修复后不会自动重放。

标题栏的放大镜或 ⌘/Ctrl+K 打开命令面板（`app/palette/`）。它统一搜索播放、保存与新建命令、视图、
各通道的音源和 insert、Marker，以及可添加到当前所选通道的效果器。排序优先词首和连续匹配。
条目调用与按钮相同的命令和文档事务，没有独立的编辑路径。↑/↓ 选择，Enter 执行，Escape 或点击外部关闭。
匹配按字符顺序进行，后面的词首不能遮掉前面可完成的匹配。没有结果时 Enter 保留输入。
面板打开时接管输入按键，输入不会触发播放或编辑。有其他弹窗时不能打开。

保存、另存为单文件副本、工程创建与原生导出对话框见 [29](29-oxi-desktop.md)。

## 工程事务

`Project.configure(edit)` 支持 Channel/Bus level、pan/balance、mute、solo，Track enabled/mute/solo、
静态 Project tempo、instrument 替换、串联 insert 添加/替换/删除/重排，以及面向无单次执行 AST
边界的工程级回退操作：`pluginParameters`（原位修改参数/host mix/bypass 并保留 `instanceId` 与自动化绑定）、
`patternNotes` / `patternLiteral`（按 builder 顺序编辑或拆散 leaf Pattern 及单 clip 脱离）与
`automationRange`（按 builder 顺序对 lane 执行 `replaceRange`）。
工程编辑、自动化录制和生成器写回共用最终 Project 表达式的选择规则。优先使用入口模块的
default export 或最后一次捕获到的外层 return，包含表达式体箭头函数。对返回的对象字面量
只改写能确定的 `project` 值，必要时展开简写属性，保留 `assetBaseDir` 等其他字段。
直接导出的 `export const project` 或本地绑定的导出列表在模块初始化完成后追加调用，
不能将轨道编辑提前到构造式。末尾已有返回该 Project 的语句时可在该语句上继续编辑。
索引对应 builder 创建顺序，不对应 canonical snapshot 的 ID 排序；投影包含 channels 和
mixerChannels 的顺序。GPUI 使用稳定执行引用查找当前索引，不将执行 ID 写入 TS。
候选重求值后逐项核对 builder 顺序。新建实体按创建顺序配对，等价比较只转换有类型的身份与引用字段，
不能改写恰好等于某个 ID 的名称、标签或插件自定义文本。

从编排或命令面板新建的 Pattern 显式写出 `createPattern` 的 `notes` 数组。
无轨道的可编辑工程在编排区提供 **+ Instrument track** 和 **Open code**。前者提交
`createPattern`，指定 `placeOnNewTrack: "Keys"`、长度四拍，第一小节产生一个已放置的空乐句。
选中该片段即可在钢琴窗绘制。一次撤销恢复原编排，重做恢复完整通道、轨道和片段。
浮层按钮拦截时间线按下事件，打开源码、建轨与撤销重做均保持停止时的播放位置。
普通 **+ Pattern** 仍只注册独立定义。没有 Pattern 或可混音轨道时，
钢琴窗和混音台提供各自的创建入口，只读预览不发送编辑请求。
只在本窗口的创建请求获准、文档与原生快照到达同一 revision 且 builder 顺序末尾新增一个
Pattern 时切换到它。切换时清除旧片段的笔刷与选择。未放置的独立定义直接在钢琴卷帘编辑，
标为 Unplaced，不显示片段循环、范围切换和脱离操作。放入轨道前不加入播放或 MIDI 导出。
放置后沿用普通片段的循环、音高映射与选择逻辑。
对完整定义的编辑可直接修改该数组。只在最终 Project 上沿静态 `configure` / `arrange`
链按创建顺序回溯，核对整个字面量与求值后的 Pattern。遇到动态参数、无法确定的接收者操作、
可能单独脱离的片段、已有的音符覆盖或依赖概率来源时，保留原表达式和独立的编辑操作。
已有全局 `patternLiteral` 同样可以直接改写。候选必须通过全工程范围校验。

对于能确认私有 Project 绑定与运行时目标的简单构建代码，标题栏速度直接替换唯一
`setTempo` 的数字，Mixer 直接替换 `addChannel` 或 `addMixerChannel` 中已有的静态字段。
Bus 的 pan 对应 `balance`。只修改字段值，保留其他源码和注释。目标、用途或有效值无法
确定，有动态字段或后续覆盖时，沿用最终 Project 边界上的 `configure`。两条路径都须重新
求值并核对整个工程及 builder 顺序，重复提交相同值不增加 revision。

```ts
export default project.configure({
  kind: "channel",
  index: 0,
  values: { level: 0.7, pan: -0.2 },
});
```

原表达式只执行一次，原有 import、export 与局部变量保持。相邻同一目标的纯 JSON scalar
configure 合并字段，不增加多层括号；含注释、动态值或未知调用的源码保持原表达式。
不合并插件替换、移动到其他 Track 等会改变后续身份／索引含义的结构操作。
同一 owner 的相邻纯 JSON `effectOrder` 合成为一次排列；实例和 automation 绑定保持。
GPUI 重排通过当前 builder 顺序调用工程事务，也覆盖在最终 Project 表达式中新增的效果器。
无状态变化不产生源码补丁或新文档 revision。所有参数范围在首个 builder mutation 前验证。

候选在创建顺序中从 accepted snapshot 恢复并计算完整 expected snapshot；真实代码重新求值、
原生 compile、全工程等价比较和依赖读集复核全部通过后接受。只有新分配的 clip/plugin instance
身份可建立别名；已有身份、自动化绑定、其他轨道和工程设置必须一致。新身份按两侧 builder 创建顺序
（arrangementOrder）逐一对应，不按 canonical ID 排序猜测，批量刷子/复制跨越生成 ID 位数时仍可接受。Save、Undo/Redo、外部
编辑器未保存同步沿用同一文档，不直接设置音频线程或另存工程状态。

## Mixer 与标题栏

Mixer 音量推子和声像可拖动，Shift 精调，双击恢复 0 dB 或中央。M/S 为可操作按钮。
声像和总线平衡旋钮都可横拖或竖拖。起始位移在任一方向达到 2 pt 后锁定主轴，
直到松开，避免斜向微调时突然反转。更短的手势在松开时结算，Shift 保持十分之一灵敏度。
推子按实际可用高度换算增量，0 dB 位于全行程的 80%，顶部约 +6 dB，−60 dB 以下线性收至静音。
PK、RMS 和推子共用标尺。选中 Bus 后可在目标通道直接添加 post-fader send，初始比例为 0.5。
目标条与 Routing 卡片共用横向拖动手势和电平曲线，发送量占满 0 到 1 的行程。
双击普通发送恢复 0.5，Master 直达恢复 1。自动化覆盖的发送量只读。
Routing 中点标题跳转。选中发送源 Bus 且通道区可滚动时，发送标题旁的定位按钮将接收条移至
视野内并回到顶部，保留源 Bus 选择、当前 Chain 和工程版本。乐器的下游发送不显示此按钮。
Post、Pre、SC 和移除操作与滑杆分开。插入和侧链连接也参与反馈检查。
拖动通过 PreviewParam 试听，释放后提交一条 Document 事务。Escape、外部 revision 变化或提交被拒
均结束试听并恢复原值。pending 由对应 response 清除。自动化仍遵循引擎的 combine 语义。

Track 编号与名称单独一行，第二行提供 M/S 快捷按钮（激活时 Mute 蓝、Solo 黄，与 Mixer 一致）及
与 Track 名称不同的 Channel 名称，满高色条切换 enabled。Track mute/solo 是
Engine 1.2 的可选 boolean，默认 false；只过滤本 Track 的 Pattern、Sample 和 Playlist
automation placements，不改写共享 Channel。Mute 优先于 Solo；多个 enabled Solo Track
共同播放。disabled Solo 不压制其他 Track；只剩被 mute 的 Solo Track 时播放静音。
M/S 不缩短时间线或改变 tempo 烘焙范围。GPUI/N-API 播放尊重 Track/Channel/Bus Solo；
WAV 导出通过现有 respectSolo 决定是否尊重，默认忽略；MIDI 忽略 Solo、排除 muted Track。
修改仍经 Document 事务接受、撤销和保存，连续 Track configure 合并各字段，不互相覆盖。

定位使用时间轴点击、marker、Home、方向键设置 cue，不设 Locate 输入及 G 快捷键。
标题栏 BPM 数字可直接输入，Enter 提交，Escape 或点其他区域取消；
存在 tempo map 多段或 tempo automation 时保持读数，必须编辑已有 tempo 定义，不能静默覆盖；右键点击标题栏 BPM 读数可通过 `automateParameter({ target: { kind: "project" }, scope: "project", parameter: "tempo" })` 创建平坦 Playlist tempo clip 并在自动化编辑器中以 `20–999 BPM` 纵轴刻度打开编辑。顶部工具栏 `Export audio`（`⇧⌘R` / `File -> Export Audio…`）提供多格式（WAV/FLAC/MP3/OGG/M4A/AAC）、采样率、位深/码率、重采样质量与分轨导出弹窗，在后台线程执行渲染并报告峰值与 LUFS。
`Render rate (kHz)` 选择渲染时钟。若编码器使用不同的采样率，弹窗在导出前显示文件的
实际输出 Hz，保留用户选择。`Last export` 单独列出主文件的实际格式、采样率，以及适用的位深、
TPDF、目标码率或 VBR。若 FLAC 帧头无法单独表示当前时钟，导出前建议 Mac 播放使用 WAV。
当导出报告的 `flacStreamableSubset` 为 `false`，在 `Last export` 提示播放器支持有限。
多文件导出同时列出文件总数。`Before encoding` 显示送入
编码器的主文件峰值、真峰值和综合响度。检查成品电平时用 `pnpm check:delivery` 解码复测。
Playlist 轨道头悬停时显示 `Mix down track to a file` 按钮，打开同一弹窗的单轨模式：用 Track 与
`Signal`（`Before mixer` / `Through master`）替代主混音/分轨选择，默认文件名为 `<工程>-<轨道>`。单轨选择不改变
下一次工程导出的设置。信号语义见 [06](06-format-and-export.md#单轨混缩)。
同处的 `Bounce in place` 把 Track 换成它的混缩音频并关闭原 Track，不打开弹窗，一步 Undo 还原。仅在 Track 启用且
文档可编辑时显示。渲染期间状态栏显示 `Bouncing track`，完成后滚动到新 Track；无法替换时显示原因，不改变工程。
规则见 [06](06-format-and-export.md#原地混缩)。
输入期间数字／Space／字母不会触发播放或编排快捷键。独立 Preview 没有文档连接时保持只读。

原生导出回归先执行 `pnpm build:preview --debug`。设置
`OXITONE_PREVIEW_SIMULATED=1 OXITONE_PREVIEW_CAPTURE_EXPORT=mp3` 运行
`node scripts/smoke/smoke-daw.mjs`，也可以依次换成 wav、flac、ogg、m4a、aac。
使用临时工程、模拟设备和临时输出目录，走 Export Audio 动作与后台渲染。
对 96 kHz 请求核对主文件、报告中的目标格式与实际采样率，保存弹窗截图。
另设 `OXITONE_PREVIEW_CAPTURE_EXPORT=flac-custom` 在 96001 Hz 临时工程核对原时钟和兼容提示。
设为 `track` 时从轨道头按钮打开单轨混缩，核对单文件报告和弹窗截图。
原地混缩改用 `OXITONE_PREVIEW_CAPTURE_BOUNCE=1`：点击轨道头按钮，核对新 Track 与已关闭的原 Track，保存并重新打开工程。

标题栏 Pattern 切换、独立 Patterns 管理浮窗及 Browser 左侧停靠只改变当前视图。
Browser 资源拖入 Playlist 仍走原有源码事务。节拍器使用独立的本机运行时命令，
不调用 Project.configure，不写入快照或源码，也不改变 WAV 导出默认排除 click 的行为。

## Playlist

Pattern、Sample、Automation placements 共用选择、Shift 拖动复制、⌘D 在选择末尾复制、
Delete/Backspace 删除、M 启停。拖动按当前 viewport/lane bounds 查找落点，Alt 使用 1/960 beat，
默认 1/4 beat；复制保留完整 placement 配置，共享原音乐定义，创建独立 placement 身份。
同 Track 移动不改变 builder 顺序；Pattern lastBeat 随起点平移，保持 exclusive end 与长度。
拖动使用片段本身的名称和内容缩略图，不保留空框占位。跨轨移动只显示一个片段，Shift
复制保留原片段；资源拖入也使用相同 renderer。缩放边缘实时更新内容的可见长度。
片段宽度低于 40 pt 时以 5 pt 色条替代省略号，内容占用其余高度。宽度低于 108 pt 时
悬停可读完整标题与音频同步模式，模式徽标仅在较宽时常驻。去掉边框后宽度小于 20 pt 时，
左右裁切手柄只占顶部 11 pt，宽度各不超过内部的一半，主体仍可点选、移动或按住 Shift 复制。
无效落点保留原片段，取消不写代码。松手后在旧 accepted snapshot 上保留最终位置，
直到匹配的 accepted snapshot 接替；失败恢复旧状态，不在确认过程中跳回原位或重复显示。
钢琴窗绘制和命中检测均使用 SourceSite outputs 的相同顺序，重复音符按输出索引区分；
移动、复制、时长和力度编辑直接显示音符本体，鼠标释放位置参与最终计算。pending 音符
保留提交时的输出列表，只投影到对应 pattern 和旧 snapshot，接受后恢复选择。

右边缘调整 Pattern／Automation 时长。Pattern 已有 lastBeat 时更新结束位置，否则更新 duration。
Sample 边缘使用独立 `fitSample` operation，沿用当前 tempoSync：off 是播放窗口，stretch／repitch
按既有引擎规则适配 beat 时长；标签明确显示 AUDIO／STRETCH／REPITCH，不修改 sample 原文件。
Pattern 和 Sample 的落点及时长按目标 Track 的局部 tempo 换算。Automation 限定在跟随工程速度的 Track。
相邻同片段的 resize/fit/enable 调用合并，无变化不落事务。全局显示留有尾部编排空间。

P/B/E 对应绘制、连续刷子、选择工具；⌘ click 切换多选，E 或 ⌘ drag 框选，⌘A 全选。
刷子使用当前片段的长度作重复间距，快速横向移动补齐中间位置，一笔最多 512 个片段；
右键拖动擦除经过的片段。整个笔划、成组拖动、复制、删除均是一条 `arrange({action:'batch', edits})`
源码事务，所有 clip index 指向操作前的 builder 顺序；后续移动或移除不会改变剩余目标。
任一子操作失败时整批不变。方向键横移 1/4 beat、纵移轨道；Shift 左右改时长，Alt 临时使用细网格。
⌘D 按选择整体末尾复制，Shift 拖动保留成组相对轨道和时间。⌘C/X/V 使用应用内剪贴板，
粘贴到最后点击的编辑光标，⌘ShiftV 保留原位置。剪贴板保存完整 placement 设置和 Channel 归属，
通过 `paste` 操作生成新身份，即使原片段已剪切也可粘贴；资源不存在时拒绝。
快捷键只作用于实际获得点击焦点的编辑区域，其他位置存在浮窗不阻挡编排操作。

`trimStart` 与 `split` 产生的源偏移在复制时保留。Pattern 音符与循环线、Automation 曲线和
Sample 波形均投影当前源窗口，钢琴窗播放位置与定位使用相同的源起点。跨 clip automation 绘制仍未提供。
波形缩略图按编译计划的循环起止与释放位置合并每列峰值，跨边界的列包含循环两侧。它是静态预览，
不包含实时参数调制、效果器或时间拉伸后逐样本波形。

## Sample Browser

左侧 Browser 标题栏采用 36 px 高度、24 px 右侧按钮、4 px 间隔；浮动/关闭与内容分离。
Sample Folders 添加按钮与标题栏右侧按钮对齐。目录树使用 28 px 行高、16 px 层级缩进，
展开箭头和资源图标各占固定 16 px 列，间隔 4 px；文件保留空箭头列，同层名称对齐，
空目录和错误提示对齐子项名称列。
Sample Folders 是惰性目录树，默认列出工程根目录，可用 + 添加本机文件夹。目录扫描在后台完成，
不跟随符号链接，排除隐藏目录、node_modules、target 和 dist。Sample Browser 展示 Rust 支持的 WAV/AIFF/FLAC/MP3/MP4/M4A/OGG/AAC。Playlist `SampleClip` 渲染基于解码准备样本的 min/max 峰值包络波形，并在跨越变速区间拖动 `tempoSync: "off"` 片段时按目标起点的有效 tempo map 实时重算拍域显示长度。
每目录扫描最多 8192 项、可见树最多 4096 项、深度最多 24 层；读取失败直接显示错误。
上下/Home/End 选择，左右展开/收起，⌘R 刷新选择的目录。外部目录仅在本次窗口会话保存。

文件及工程内 sample 均可拖到 Arrangement lane 或插件面板的明确采样槽；空白轨道区域新建音频轨及其 Channel。
Node Document 以 `sampleDrop` 接受文件地址，Rust 负责解码，资源复制为 `assets/samples/<hash>.wav`，
源码只写 `.useSample({sample, destination})`，不写原文件绝对路径、执行 ID 或 GUI 请求信息。
导入文件上限 256 MiB，拒绝文件/资源目录符号链接，文件变化、无效目标或 compile 失败不提交草稿。
Undo 保留不可变缓存文件，保证恢复和共享引用。项目内拖放复用原 sample，不重复复制。
Sampler 的 sample、Convolver 的 impulse、Slicer 的 state.sampleId 及其他插件已有命名资源槽可替换；
保持原插件实例、参数和自动化。Slicer 显式切片标记需要在源码更新，不能默默套用旧音频边界。
VST3 当前没有通用 host sample resource 契约，因此不显示采样槽，也不宣称可以注入任意第三方采样器。

## 钢琴窗与内部窗口

Automation 目标导航与 Browser/Playlist 共用展示模型。Channel 的 `level` 显示 Volume，
插件参数使用已接受 descriptor 的 label；typed instance 与 owner insert path 解析到同一实际
插件分组，重排更新插槽名而不改绑定。Host mix 显示 Dry / wet，区别于插件自己的参数。
重复目标名称与同目标重复参数在选择器中补充序号，内部 key 始终来自实际身份，不能按显示名绑定。
单目标时直接显示归属和参数按钮，多目标增加一行目标切换；Browser 中归属为较弱的第二行。
仅调整显示，不写入实体 ID、不更改 automation AST、范围或 source/DAW 事务。

钢琴窗以独立的 beat 像素尺度显示，默认 96 px/beat；网格不受 Pattern 当前长度裁切。
横向虚拟范围随滚轮、平移、键盘、滚动条与音符移动继续增长，只绘制视口内的行与刻度。
接受新的 Pattern 长度不改变缩放或偏移；F 适配内容并留出至少 8 beats 的绘制空间，
End 到达 Pattern 尾部。全部 128 个 MIDI 音高通过纵向滚动到达。
滚动、平移或用鼠标编辑音符后，保留该视图使用的适配音域，变更最高音或最低音也不改变
琴键行高和释放位置。调整窗口或力度区高度时保留视口中心的音高。按 F 或切换片段重新适配。
音符右边缘按 `start + duration` 使用网格的同一坐标映射，不额外扣除尾部间隙；
缩放后仍与命中范围一致，极短音符保持 7 px 的最小可见宽度。显示不量化或改写源音符时长。

插入、绘制、拖动、复制、量化和时长调整可超出原长度；Document 将新增／时间发生变化
的音符末尾向上取整到整数 beat，必要时用 `.edit([...], { lengthBeats })` 延长，或更新
本地 literal。没有强制四拍小节假设。自然长度／loopCount placements 使用新周期；显式
duration／lastBeat 仍裁切在用户设置的片段边界。共享和单引用编辑沿用当前选择范围；
npm 输出改动仍在当前项目，materialize 同时保存长度，不修改依赖文件。

钢琴窗的 ⌘C/X/V 应用内音符剪贴板跨 Pattern 保留；普通粘贴以最后点击的音符区网格位置
为起点，⌘ShiftV 保持原位置。每次剪切/粘贴也是一次 Notes 事务，接受后选中新插入音符。
⌘D、Shift 拖动、P/B/E、Q、方向键及 Shift 方向键与既有绘制、时长和力度逻辑共用。

Velocity 区左键直接按绝对高度设值（绘制与 `note_velocity::velocity_at` 共用基线和行程）；横向拖动在鼠标事件间插值，扫过的同起点音符
一起改变。有选择时只绘制选中的音符，接受后保持选择；无选择时后续笔画仍可覆盖全部。
每组同起点竖线共享 24 px 的横向目标，随相邻起点缩窄，不受组内音符时长差异影响。全程投影实际音符／力度柄，释放
只提交一次，Escape 取消，外部 revision 取消活动手势，等待接受时保留最终图形。
力度从底部 0 到顶部 1，音符填充不透明度为 0.22 + velocity × 0.73（`note_opacity`），零力度仍可识别和
选中，选中颜色同样使用该透明度。音符与力度柄使用所在 Track 颜色，并保留完整不透明边框；起点处有
2 px 不透明起音标记，暗色主题加 1 px 顶部高光；音名标签按与琴行底色混合后的实际填充选择黑/白。
选中音符混向文本色并加 1.5 px 文本色边框，因此在任何 Track 颜色上都可区分。右键力度区不会删除音符。

全部内部浮窗共用 8 px 圆角壳体、7 px 标题栏内圆角。GPUI 当前仅支持矩形内容 mask，
因此内容在底部保留 7 px 壳体边距，避免 Canvas 或滚动背景覆盖圆角；八方向缩放保持。

## 插件选择与实例

通道条（100 px）顶部常驻 FX 数量按钮，下方 rack 按可用空间展示音源、insert 与 SENDS。点击 FX 数量
选中并展开该通道的 Chain，“+N more”定位首个未显示的 insert。Mixer 标题栏 Chain 按钮切换底部设备面板，
Routing 侧栏保持独立。面板跟随所选 Channel、Bus 或 Master；切换时清空搜索并回到链头，同一通道打开菜单
或编辑参数时保留位置。浮动 Mixer 在桌面可用范围内增高，若用户没有移动或调整尺寸，收起后恢复原窗口。

- Chain 自左向右显示 Channel 乐器（如有）和编号效果器。仅构建视口及左右各一个相邻设备，支持滚轮、
  横向滚动条和左右按钮。低高度时默认紧凑布局，可手动切换。工具栏固定显示归属、搜索和 DAW 的
  “+ Add FX”。没有搜索条件时新增效果器后滚动到链尾。
- Mixer 聚焦且已展开 Chain 时 ⌘/Ctrl+F 搜索效果器名称或序号（如 #07）。Bypassed 可单独使用或与查询
  组合，Enter/Shift+Enter 和左右按钮循环定位并高亮结果；保留完整的信号顺序、编号和落点。
  同名插件重排后按实例跟踪当前结果。输入时隔离播放与编辑快捷键。
- 常规设备显示最多三个乐器参数或两个效果器参数，优先已显式配置的连续参数，沿用实例配置手势。
  紧凑设备保留标题、旁通、菜单与 Dry/Wet；可视化设备显示类型。preview 模式仅查看。
- 按下设备标题或 rack 槽位后移动超过 4 px 进入重排，插入线指示落点，靠近 Chain 左右边缘时连续滚动。
  释放提交一次 `effectOrder`，实例和 automation 绑定保持；未移动的单击打开实例面板。
  拖动限于同一 owner 与同一表面，不跨通道移动实例。含无实例引用的旧链不提供重排。
- 右键或 ⌄ 打开槽位菜单：Open editor、Replace…、Bypass（勾选表示已旁通）、Move earlier/later、Remove；
  Channel 乐器只提供 Open／Replace。首尾槽位禁用对应移动；菜单和拖动按索引寻址，新 revision、会话变化
  或 Escape 均关闭它们。
- wet/dry 旋钮纵向拖动为一次 host mix 配置事务（向上增大），Shift 精调，双击恢复 100%；拖动与 pending
  期间显示本地值。电源灯、Bypass 和旋钮与插件面板 host 行写回同一配置。旋钮右键菜单提供
  Reset to 100%、Create automation clip 和 Edit automation；已有 typed（实例 `mix`/effectHost）或旧
  `insert.N.mix` lane 时旋钮与读数以金色标示。
- Create automation clip（Mixer 湿/干旋钮、插件面板任意控件/host `Bypass`/`Mix` 右键，或 Parameters 列表按钮）
  提交一次 `automateParameter`：以 builder 顺序（`instrument` / `channelInsert` / `busInsert`）与插件 id/version
  守卫目标，新建名为“<插件> <参数>”的 Track（存在 solo 组时一并 solo），添加当前值的平坦 curve
  （二值/多离散枚举参数自动使用 `step` 插值）、playlist/replace、优先级递增的 lane，并在 0 拍放置覆盖内容长度
  （至少 4 拍）的片段。源码以捕获的 `AutomationSource`/`.param(...)` 或 `.host.param(...)` /
  `createAutomationClip` builder 写回，lane 保持可编辑；接受后 Automation 编辑器打开新 lane（离散参数显示状态刻度并自动吸附）。
  被绑定的 insert 须先移除 lane 才能替换或删除。
- Library 行按下即选中（双击展开用法），移动超过 4 px 后可拖到 Mixer：效果器落在通道条或 Chain 空白处
  追加到链尾，落在带实例引用的 insert 上只替换该实例；乐器只能落在 Channel 条并替换其乐器，Bus 拒收。
  目标以强调色框标出，指针标签说明结果（Add effect／Replace …），松开提交一次 `assignPlugin`，
  与 picker 相同的校验与注册；Library 保持打开以便连续添加。只有按下后重新绘制的可见区域可接收，
  其他浮窗（含 Library 自身）遮挡 Mixer 时不落下；Escape、新 revision 或会话变化取消拖动。

未就绪文档时写操作不提交，Open editor 仍可用。Library 仍只展示名称／类型，选择目标时仅显示匹配类型，Enter 或
Add/Replace 提交 `assignPlugin`（新增追加到链尾），成功后返回 Mixer；失败保留选择与诊断。资源依赖或复杂状态
尚未提供完整创建向导，原生 compile 拒绝缺失资源，不能作为成功添加处理。

选择以 owner 和可选旧 instance 引用寻址；回写仅使用 builder index/slot。替换产生新实例，其他
实例身份保持，已有 typed 或 legacy automation 绑定禁止隐式迁移或移除。配置编辑与面板窗口按
instance 身份跟踪，重排仍显示原插件；替换／删除后旧面板显示未附着，不自动控制新占位实例。
`configure` 在验证后保留原输入配置对象的来源关联；新增插件的配置通过捕获的 Project 边界
定位，并以 runtime usage 与完整候选校验确认。内置／npm 插件均可在添加后继续编辑参数。

外部插件使用同一入口：独立 `plugin-worker` 验证 `.oxp` 包（或传统 library/manifest）、hash 和既有签名策略，检查 metadata、
包体/库、模块与 lockfile 读集：

- **OXP 1.0 插件（`oxp-project` / `oxp-global`）**：若工程含 `oxitone.json`，分配时在同一 Document 事务中原子更新 `oxitone.json` 的 `plugins.dependencies`（保留已有 `targets` 锁和其他版本的声明，并在需要时写入项目相对 `path`，多版本规则见 [27](27-oxp-plugin-standard.md)），用户 `.ts` 源码仅写入声明式配置（不污染二进制路径或 inline manifest），且包内 `ui/panel.json` 自动合并进 `pluginUis`；无 `oxitone.json` 的单文件 `.ts` 工程则回退写入 `.withOxpRegistration({ path, expectedOxpHash, expectedBinaryHash })`（项目本地包用 `import.meta.dirname` 相对路径，全局包保留绝对路径）。
- **传统 npm 插件**：新增注册写为项目本地 `.withPluginRegistration(...)`，库路径基于
  `import.meta.dirname` 与正常 node_modules 包路径，不写入 pnpm store 实际路径。
  已有注册保持不变，同 ID/version 不允许不同 hash 冲突。expected frame 只允许增加这份精确注册，
  其他 plugins、oxpPlugins、pluginUis、allowPlugins、assetBaseDir 继续校验。默认 signed-only 不自动降级。
  音乐操作不修改 node_modules；显式 package 生命周期任务保持独立。

安装／修复可在 idle invalid 草稿下运行，失败恢复原 status，成功重新求值，使缺包工程可恢复。
无效草稿不能因此获得音乐编辑权限；完整 package store rollback、并行
rack 与宏迁移仍未完成。
