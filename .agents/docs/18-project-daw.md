# Project Document、GPUI 编辑和插件目录

本增量在 [17](17-project-source-session.md) 之上交付完整工程 `Code <=> DAW` 编辑、Plugin ABI 1.0、OXP 1.0 项目内/全局插件目录与实时预演闭环。
Engine snapshot 支持 1.7，插件统一迁移至 **C ABI 1.0**（`oxitone_plugin_entry_v1`）与 **OXP 1.0**（见 [27-oxp-plugin-standard.md](27-oxp-plugin-standard.md)），Document control 独立协商 2.0。

## 启动与所有权

[独立应用和单文件工程](29-oxi-desktop.md) 共用相同的会话。Document 2.0 新增可选
`archivePath` 和 `saveCopy {path}`。Save a Copy 需要 ready revision，只生成新文件，
不改变当前保存目标或已保存的修订号。撤销栈、未保存提示和关闭保护继续针对原工程。

`oxitone daw <project-dir|oxitone.json|song.ts|song.oxi> [--no-watch] [--viewer path]` 打开真实工程，Node `ProjectDocument`
拥有全部登记 TS 缓冲区、revision、accepted revision、跨文件 Undo/Redo、Save 和冲突。
当入口为目录、`oxitone.json` 或其 `sourceRoots` 内未被 `exclude` 排除的 `.ts` 文件时，自动解析
`oxitone.json`（`formatVersion: 1`、`entry`、可选 `sourceRoots`、可选 `exclude`、可选 `plugins`），固定
`projectRoot` 为 manifest 所在目录（项目内 `plugins/`、Generator、`assets/samples/` 与 `.oxitone-source-save`
均落在项目根），并将 `oxitone.json` 一并纳入 Document Service 缓冲与原子 Undo/Redo/Save（保护其不可被误删除或重命名），源码发现与写所有权仍限定在 `sourceRoots` 内并拒绝 `exclude` 目录；无 manifest 时
退回默认 root 为入口目录。不支持的 `formatVersion` 直接拒绝且不改写磁盘。API 的 `sourceRoots` 显式登记其他本地源码根。跳过 node_modules、
生成目录、符号链接目录、未登记的嵌套 package。现有文件上限 4096，每份文本 8 MiB、
全部文本 32 MiB，Undo 最多 128 个版本且总文本 32 MiB。源码发现和磁盘同步在读取阶段
按 byte budget 分块读取，不先用无界 `readFile`/`Promise.all` 分配超限文件。超预算先拒绝，保持原草稿。

每轮通过 esbuild 内存 overlay 及全新 Node 子进程执行工程 sync/async factory 一次。
`ProjectDocument.open(options, opening?)` 的可选 AbortSignal 只管理首次打开，取消时以
`opening.reason` 拒绝打开请求，交付文档后解除监听。
中断时放弃待处理的打包结果、终止已启动的求值 worker，并按正常关闭规则释放私有归档目录。
打包器由调用进程管理，普通文档取消不停止同进程其他工程使用的服务。
AST 仅在完整值边界临时捕获，保留 directive prologue、callee/receiver/this/await；
已知 Pattern 和已放置 PatternClip 通过对象身份关联。捕获 key/handle 不写用户文件。
捕获函数由临时虚拟模块导入，模块自身的词法作用域读取运行时 hook；作者的 `globalThis`
或同名局部变量不遮蔽 hook。别名避开文件内全部标识符。选定 Pattern adapter 复用此机制。
新增 import 放在完整 directive 之后，保留其同行注释且不越过同行可执行语句；保留 shebang/
前置注释与 CRLF。虚拟模块及导入只存在于求值产物，不进入保存文本。
候选通过 snapshot 验证、原生控制侧 compile、模块/lock/显式资产读集复核后接受。
未保存代码立即出现在 View；语法/执行/compile 失败保留草稿及上一张合法图。
独立临时 engine 验证不表示播放引擎已经采用，GPUI 另核对原生 snapshot revision。
GPUI 的 Code/CreateFile 请求在非 building/saving/closed 状态可提交，使错误草稿仍能修复；
插件安装输入遵循同一操作就绪判定，工程因缺包而 invalid 时也可安装，不要求先得到合法音乐图。
Save 和 Save Copy 等待当前源稿通过控制侧校验且没有尚未同步的文本，无需等待播放引擎换图。
音乐编辑还要求 accepted revision 与原生投影一致。
面板的加号在入口文件旁按顺序创建 `part-N.ts` 并在请求确认后切换到新文件。
源码诊断与 native 诊断隔离，
未保存主窗口关闭保护与交互验收见 [09](09-preview-app.md)。

Save 复用 SourceSaveStore 多文件 fsync journal、恢复、所有权和第三方 hash 检查；完整支持 `createFile`、
`renameFile`、`deleteFile` 与 `createDirectory`（在已登记 `sourceRoots` 内校验边界、拒绝入口删除与逃逸路径，
并在 Save/Undo/Redo 间保持 absent-file 所有权一致）。
模块解析支持 `tsconfig.json` `paths` 别名、本地 TS 内存 overlay 与 AST 插桩结果 LRU 缓存（按 `fileName + sourceHash` 复用未改模块）。
GPUI 内置 Code 面板提供新建/删除非入口模块操作；Mixer 与 Playlist 提供 Track/Channel/Bus 增删改、总线路由/Send 增删改（含 Pre/Sidechain/Master Send）、
Track 局部 tempo 换算、共享 AutomationClip 自动分离、VST3 fallback 捕获、非破坏 `sourceOffsetBeats`/`trimStart`/`split`、
`oxitone-random-v2` 音乐来源随机种子（解除概率音符与 `slice` 窗口编辑限制），以及 Sampler/Slicer/Convolver/ABI 1.0 插件的交互式资源分配向导。
引擎在热换图间复用持久化 `SampleCache`（按文件 metadata + SHA-256 校验跳过重复解码/SRC），通过原子 `active_graph_generation` 确认换图，
并支持携带 generation 标记的无锁实时参数预演（拖拽期间即时听感，Escape/取消恢复原值，陈旧 generation 事件在音频线程 O(1) 丢弃）。
保存使旧监听任务失效，避免异步旧读结果回退已提交的 disk baseline。Save 不改变源码
revision。所有权禁止写 npm 包、pnpm store、未登记链接依赖；没有隐藏音乐主文件。

## 编辑范围和拆散

GPUI Piano 使用 Draw 单击插音并记住上次时值；松手前拖动调整落点和音高，Shift 绘制
拉出时值。Alt 从按下开始即可临时自由吸附，编辑模式不再将 Alt 插音变成播放命令。
Paint（B）连续绘制，按鼠标轨迹穿越的时间/音高网格补全快速横向、纵向和斜向笔画；
用 MIDI tick/音高去重，最多 4096 个新音符/手势。右键拖动擦除。
Select（E）/⌘拖动框选，⌘单击切换选中，⌘A 全选；选择组支持时间/音高拖动、右边缘
时值、velocity、Shift 拖动复制、⌘D 在选择末尾复制、Delete 删除、Q 起点量化。
方向键移动选择，Shift 上下移八度、Shift 左右改时值。吸附菜单直接选择 4/1/½/¼/⅛ beat 或
Free（1/960 beat），默认 ¼；工具栏磁铁按钮控制是否吸附，关闭磁铁或拖动期间按 Alt
使用无级 1/960 beat 偏移。组移动夹紧时间/音域时保留
相对间距。⌘滚轮以指针为中心缩放。Draw/Paint/Erase 的完整手势松手后只提交一条事务，
音符起点保持在显式 Pattern 长度内；复制超出范围时提示扩展源码长度，不偷偷改变其他
placements 的循环长度。音符尾部继续遵循既有截断语义。
GPUI `SourceNote` 完整往返 offVelocity/chance/voice/tags：复制、⌘D、粘贴的 insert 保留原音符属性；
对已有音符的 set 补丁始终包含音高/起点/时值/力度，可选属性仅在改变时写出，`expect` 仍携带完整原值。
中键或 ⌘/Ctrl+Alt 拖动平移，⌘/Ctrl+Shift 滚轮以指针为中心缩放音高行高。
音符移动、时值边缘、velocity 与平移显示对应光标；框选 overlay 限制在音符网格内。
Escape 取消；手势期间只改变本地预览，只有相关 response 结束 pending，接受后重新
关联选择。来源版本变化取消活动手势。界面默认 This clip，可显式选择 Shared definition。

每次求值仅在该版本内按对象身份、捕获编号和 Pattern ID 建立索引，保持源码锚点、
片段及自动化顺序，不访问用户捕获值的属性。局部匹配要求同文件且源码范围完整包围。
同一组合片段里某个声部出现多次，引用计数只加一次。组合片段不成为该声部的直接编辑目标。
定义、单片段引用和工程级回退使用相同的引用计数与直接片段列表。新候选、撤销重做与重开均重建索引。

定义范围的候选必须精确改变该 Pattern 的全部 placements。当前片段范围须有恰好一次
执行的本地引用、包围该引用的已捕获 placement，以及全工程等价检查；其他 clip、Track、
插件/资源/UI/路由/automation 和未使用 Pattern 不能顺带改变。对于循环或通用 helper 构造、
不存在单次执行 AST 边界的 leaf Pattern、插件配置或 AutomationLane，投影基于运行时最外层
捕获的最终 Project return/default export 提供工程级回退边界，通过 builder 顺序的
`Project.configure`（`patternNotes` / `patternLiteral` / `pluginParameters` / `automationRange`）
写回入口表达式并复用同一全工程等价校验，仍不将执行实体 ID 写入用户源码；有直接 AST 边界时优先原位改写。

对于可追踪到同一私有 Project 的简单构造式，单次 `setTempo` 的数值，以及通道或总线中
已显式给定的音量、声像、静音、独奏可直接替换对应字面量。需要匹配实际捕获的 owner、
当前值和最终工程边界。存在其他读取、同字段覆盖、计算值或无法证明的用法时走最终工程的
`configure`。两条路径都要复核完整快照和 builder 顺序。

稀疏编辑保留 chord/arp/repeat 等生成链；多次操作归约 `.edit`，已拆散 literal 直接更新。
`planMaterialize` 求值和校验具体候选，不改变缓冲区、revision 或磁盘。View 中 review 带
planId、before/after TS、修改文件、片段集合、前后音符数和失去生成关系的说明。
GPUI 显示当前/候选源码；用户确认后 `confirmMaterialize` 检查准确 planId、revision 及
候选读集再提交。Cancel、代码编辑、Undo、Save、外部变化使旧候选失效。事件不等于确认。

bound identifier 直接替换为 `new Pattern({ ...notes })`，import planner 复用可见运行时
import，避开 type-only、别名和遮蔽，保留其他 import/export。工厂调用/getter/await 则输出
`((originalExpression), new Pattern({ ...notes }))`：原表达式仍执行一次以保留副作用，
仅替换音乐返回值。UI 说明此行为；不能声称已经移除依赖执行或可以卸载该包。
后续 literal edit 保留这个前缀，不累积 wrapper。不透明 DSP 不能当音符拆散。
选中模块仅导入 npm helper、没有 SDK import 时，planner 从该文件解析已安装的 `oxitone`
或 `@oxitone/core` 决定新增 import，避免给仅安装 core 的项目引入缺失的 umbrella 包。
完整候选仍须通过真实模块求值与依赖读集复核；这不是完整条件导出/definition resolver。

概率音符和 slice 窗口沿用 `oxitone-random-v2` 的音乐来源语义。候选仍需通过整份工程的范围校验。

## 文档 IPC、外部编辑器和冲突

DocumentView 的 `diagnostic` 包含错误码和提示。解析当前草稿时，TypeScript 语法错误还会
携带可选的 `location { file, line, column }`。文件必须是该 revision 的 `files[].path`，
行号和 UTF-16 列号从 1 开始。构建工具包装的错误保留原始源码位置，候选改写失败时
不得把候选位置标注到用户的草稿中。修复后清除诊断，失败期间保留上次接受的图。

DocumentRequest 含 documentProtocolVersion/sessionId/requestId/baseRevision 和语义 operation。
同 requestId、同内容幂等返回；异内容拒绝。保留 256 个结果，内容指纹为 SHA-256，
不额外保留完整 code 请求文本。生产客户端使用 `stream/<client>/<sequence>`：client 为
1..64 个 ASCII 字母、数字、下划线或连字符，sequence 为无前导零的正 safe integer。
每个 Document 最多 64 个 stream，记录各自最大已接收 sequence；结果过期后旧序号拒绝，
新序号可继续，不因累计请求次数耗尽服务。客户端对同一 stream 有序提交，重连保留序号。
只接受该 stream 格式，任意旧式 ID 与非法序号均拒绝，不再维护 retired ID 兼容集合。
服务重启用 sessionId 隔离。
提交队列 64，另保留一个即时 VST3 cancel 槽；单帧 64 MiB，超预算显式失败。
保留 256 个已完成结果及有界队列内的未完成请求，乱序取消应答不能淘汰运行中 render 的幂等记录。
DocumentEvent 与 correlated response 独立。
native 应答外层仍严格校验；其中的反向请求逐条交给 Document Service 校验。含合法 sessionId/requestId
但不符合 schema 的请求不执行，返回 correlated rejection（InvalidProject，版本不符为
ProtocolVersionUnsupported），清除 GPUI pending，不断开 viewer 或丢失未保存草稿；无法关联的请求仍为诊断。

GPUI 反向队列随 Node 每 50 ms query 的 native response 返回；本地 transport/query 不
消耗它。Node 保留所有事务应答，只合并呈现/query。旧 Viewer 没有 Document 2.0 声明时
DAW 连接拒绝。这是有界轮询控制通路，不是新的 native engine duplex 协议。

启动打印独立 Unix editor socket，目录 0700、socket 0600，4-byte BE 长度 + JSON。
连接立即收到当前 View，发送 `code` 同步未保存文本，和 GPUI 共用 dispatcher/Undo/Save。
VS Code 扩展与自动重连客户端见 [21](21-editor-session.md)，未保存同步和 journal Save
仅针对扩展打开的 linked TypeScript buffers；普通文件 tab 仍通过 disk watch 同步。

file watch 使用父目录、文件过滤及 120 ms 防抖。不同文件外部修改可合并；同文件有不同
dirty 文本时保留 baseline/draft/disk，在 View 公开 conflicts。改代码/Undo 不消除冲突。
GPUI Use disk / Keep draft 发送显示版本的 diskHash，磁盘再次变化时拒绝并要求刷新。
解决后清空旧整文件历史；Keep draft 仍需 Save。新增 Merge 选项执行保守逐行三方合并：互不重叠
的 hunk 自动合并，重叠修改继续保留冲突并要求用户选择或手工编辑；语义级合并仍未实现。

## 插件目录和验证

GPUI Plugins 用紧凑列表提供全部 52 个内置插件（7 音源 + 40 效果器 + 5 DAW 可视化分析插件）以及已发现的外部插件（包括项目内 `oxp-project`、全局 `oxp-global`、传统 npm `package` 与本地 `vst3`）；主视图只有名称、
音源/效果器/可视化类型、All/Instruments/Effects/Visualizers 筛选和搜索，不显示参数参考表、统计徽章或卡片。
OXP 插件通过 O(1) 读取 `oxp.json` 完成目录发现（不执行 `dlopen`），仅在 Verify/Assign 时在隔离 `plugin-worker` 子进程验证签名/SHA-256/ABI 1.0 descriptor；分配 OXP 插件时在同一事务中原子更新 `oxitone.json` 的 `plugins.dependencies`（带 `scope` 与 `sha256` 锁，同一插件的其他版本保持不变），`song.ts` 仅写入纯声明式配置而不污染二进制路径或 inline manifest，且包内 `ui/panel.json` 自动进入 `pluginUis`。
5 个可视化插件（`kind: "visualizer"`）仅能在 DAW（Channel/Bus insert）通过 `Project.configure` 添加与存储源码调用，不进入 `@oxitone/core` 的 `effect(...)` 或 `effectPluginIds`，并在引擎中以零延迟零修改音频透传。
Used in project 按需显示已接受工程的使用位置与编辑/面板入口；Details 按需显示包版本、
插件版本、许可、平台诊断、验证结果及包管理操作。重复名称附 vendor/version 以区分。
未使用插件也可见；浏览不创建 DSP，不执行 npm JS 入口，不加载外部库。

目录条目的 `hostRange` 表示当前清单的宿主范围。`registryStatus` 只传递状态、可选版本和缓存标记。
Node 使用用户设置决定检查与更新策略，GPUI 只显示结果。运行中新增、移除 OXP，或更改更新设置时，
Document Service 自动刷新目录，保持原工程 revision 与正在运行的图。详见 [27 §5](27-oxp-plugin-standard.md)。

项目 package.json 的直接 dependencies/devDependencies/optionalDependencies 按正常
node_modules 祖先路径查找。已安装包的 `oxitone.plugins` 指向包内静态 JSON，遵循
plugin-install-manifest.schema.json：formatVersion 1、plugins 数组；每项包含 displayName、
vendor、可选 license、完整现行 PluginManifest、按 `darwin-arm64` 等键索引的 platforms，
平台项包含相对 library 路径和 sha256。包版本与插件版本独立，同包可声明多个插件。

metadata format 和 ABI major 分别验证，现行 manifest 统一使用 Plugin ABI 1.0（`abiMajor: 1`）字段。路径限制在
所选包真实目录；跨包平台入口待实现。单 metadata 1 MiB、单包最多 256 插件、目录最多
4096 条。坏 metadata、缺库、不支持平台单独显示，不自动换内置插件。

Verify library 仅在独立可终止 Node helper 加载所选库，10 秒超时、输出预算及原生
hash/manifest/ABI/工程签名策略验证，无 DSP 实例/设备。未指定策略时 signed-only，
不会自动降级 any。校验前后复核 metadata 和库字节，refresh 保守重置验证状态。
验证不是 DSP prepare/实时行为认证，helper 也不是恶意原生代码沙箱。

metadata format 1 可用 `vst3` 数组声明可选本地 VST3：pluginId、pluginVersion、displayName、
vendor、可选 license、kind、包内相对 bundle、32-hex classId、可选 sha256。`plugins` 可省略，
但两组总计至少一项；各组最多 256，仍受目录 4096 和 metadata 1 MiB 总预算约束。
发现只检查静态文件和路径，不执行包入口；bundle 根 symbolic link、越界或不支持平台均拒绝。
GPUI Add VST3 也可显式添加会话本地路径/class。VST3 条目提供 Inspect 与 Offline tools，
参数/测试音符/离线 WAV 经 Document Service 调用独立 native helper；Files / project 显式
保存/加载带 hash 的独立预设，或把最近 WAV 复制到工程内容寻址资产并通过源码事务导入新
Playlist 音轨，支持 Undo/Redo/Save/重开。VST3 processor 不可 Assign 到 C ABI 插槽。
刷新失效、取消队列、签名/hash/state、UI 参数和准确能力边界见
[24-vst3-sdk.md](24-vst3-sdk.md)。

独立实例配置窗口提供初始参数数值输入（Enter 时按控件范围夹紧，与增减按钮一致）、增减/默认值、效果器 mix/bypass 和局部/共享配置范围，
以及串联 chain 拆散 review；源码派生、真实 C 插件与 npm 边界见
[19](19-plugin-configuration-source.md)。普通参数编辑与本地化都走 Document 事务。
实例与 typed automation、GPUI 重排及源码保存见 [20](20-plugin-instances.md)。
Document control 已增加无 shell 的 install/upgrade/uninstall/repair package tasks：包名和版本在 Node
侧校验，任务使用受控 package-manager argv、120 秒 timeout，完成后重新求值并刷新目录；失败时恢复
package.json 与 lockfile 快照，避免声明半升级；
失败返回 PluginInstallFailed/PluginTaskConflict，不能绕过 Document Service。GPUI manager
在 Details 对已发现 package 显示 Repair、Install、Update、Uninstall 操作。该任务会修改项目 manifest/
lock/node_modules，这是显式插件生命周期操作；音乐拆散仍不会调用它或改 node_modules。
VS Code 另提供 Install Plugin Package 命令，可输入尚未安装的 npm 包和版本；请求仍经过
Document Service 的包名校验、任务串行化和 manifest/lockfile 失败恢复。
GPUI Plugins 顶部提供 Add package，进入包名输入模式；Enter 安装、Escape 取消，支持 scoped
包与显式版本。包名输入和目录搜索分别保留；无效格式、工程未 ready 或请求忙碌时保留输入
并显示诊断，提交仍经过 `installPlugin`，不会直接执行命令行。
插件实例添加/替换/删除、外部注册与 OXP `oxitone.json` 回写、Mixer/tempo 和片段基础编辑已在 [23](23-daw-controls.md) 与 [27](27-oxp-plugin-standard.md)
补齐。安装/升级/卸载的完整失败回滚、可靠的逐包修复、typed runtime commands、资源创建向导、
并行 rack/宏绑定迁移、原生 AppKit/Metal UI companion 尚未交付。目录与验证入口不能
作为“完整插件管理器已完成”的证据。

## Automation source 编辑

### Pattern 声部与 Playlist Automation

Engine 1.2 新增 `PatternSpec.parts: { channelId, patternId }[]`。一个 composite Pattern
包含 1–256 个不同 Channel 的声部，每个声部引用独立的 leaf Pattern，root 的 notes 为空，
声部长度不超过 root，不允许嵌套 composite。构造时 root 长度采用 lengthBeats 与全部
leaf 长度的最大值；延长一个声部自动延长容器，其他声部对象／音符不变。snapshot 恢复
不修正非法短 root，而是拒绝。构造时登记全部 leaf 并验证跨工程 Channel、
重复 ID、重复 Channel、缺失引用和长度。leaf 的原有生成链、notes、排序与来源保持独立。
例如 `new Pattern({ lengthBeats: 4, parts: [{ channelId: keys.id, pattern: melody },
{ channelId: bass.id, pattern: bassline }] })`。leaf 的 edit/transpose 等操作继续适用；
对 composite 直接调用音符变换会拒绝，要求明确选择声部，避免丢失路由。

Track 接受重叠的 Pattern/Sample/Automation placements。带 parts 的 Pattern 根据自身声部
路由到 Channel，与 Track.channelIds 无关；无 parts 的旧 Pattern 保留 Track 路由。
循环使用 root 周期，较短声部在剩余时间不触发新音符，原有 duration 长尾仍遵循 clip
结束边界；音符起点必须在所属 leaf 长度内。截断、transpose、velocity、Track tempo
同时作用于各个独立声部；Channel 继续绑定
Mixer。MIDI 按 Track 合并各声部的音符，保留既有 Track MIDI channel 语义。
钢琴窗增加 Channel 声部选择；编辑选中的 leaf 定义会更新全部引用该 leaf 的 Pattern placements，
界面标明 Pattern part。候选等价比较递归解析 parts，拒绝改变其他声部或编排位置。

`AutomationLane.playback` 为 global（省略时兼容旧数据）或 playlist。
首次 `Project.arrange({ kind: "automation", action: "place", ... })` 将 lane 转为 playlist，
以后即使删除最后一个 clip 也保持 playlist。AutomationClip 保存稳定 id、laneId、trackId、
非负 startBeat、正 durationBeats 和 enabled；authoring 省略时长时采用 lane.lastBeat、
loop.lengthBeats 或 4 beats，snapshot 中总有显式时长。移动/启停走 revisioned builder。
项目 `tempo` lane 同样支持放入 Playlist（以 `PlaylistTempoEval` 遵循 FL Studio Hold 语义并禁止音频轨上有效 clip 重叠）；其余项目级自动化与含局部 `Track.tempo` 轨道上的 clip 仍被拒绝。

Runtime 在控制线程将 enabled clips 和 enabled Tracks 的范围解析成有序、不重叠区间。
每条 lane 最多 1024 placements，工程最多 65536。区间为 [start,end)，source 在片段本地
beat 加 `sourceOffsetBeats`（缺省 0）后应用 lane.loop/lastBeat 并求值。同 lane 重叠时较晚起点优先，同起点取字典序较大 ID。
覆盖结束后底层片段按自己的本地时间继续。区间外该 lane 不参与 combine；所有 lane 都
不生效时恢复 snapshot 中的静态参数（未配置则 descriptor default）。播放、seek、离线渲染
使用同一查表路径；片段起止及 source 跳变检查覆盖块内边界。restart chance 的本地 origin
固定为 0，沿用 transport loop iteration，不因 seek 改变片段相位。
带 parts/playback/automationClips 的数据必须声明协议 1.2，TS 和 Rust 均拒绝低版本标记。

Browser 用紧凑行列出根 Pattern、独立放置的 leaf、Sample、非 tempo Automation；拖动产生
落点预览。坐标取实测行 bounds，检查滚动视口和内部窗口遮挡，释放时重新解析目标，
按 accepted builder order 的稳定 ID 查找提交，不猜测过期索引。保存、Undo/Redo 和重开
验证真实源码中的 `.arrange(...)`，不另存隐藏工程。
Automation 资源及片段标签显示所属 Channel/Mixer 名称与参数；片段缩略图在 UI 线程
复用原生 source 求值和 loop/hold 映射，编译缓存跟随 accepted snapshot。缩略图仅代表
片段本地 source，不表示多 lane combine 或当前 transport iteration 的实时输出。

### GPUI 内部窗口

Browser、Piano roll、Mixer、Automation、Plugin Library、实例配置和每个插件 UI 都由同一个
WindowManager 管理，只有一个系统窗口。内部窗口提供层级、点击置前、28 px 公共标题栏、
标题拖动、双击最大化、八方向缩放、最大化/恢复、关闭；Piano/Mixer 可回到停靠区。
窗口限制在标题/传输栏下方实测 desktop 内，宿主缩小时夹紧显示，恢复后保留用户原尺寸。
Arrange 隐藏浮层以回到编排，再点编辑器入口恢复。Escape 取消移动/缩放或未提交的音乐手势，
⌘/Ctrl+W 关闭当前内部窗口。关闭插件视图不创建/销毁 DSP，也不停止播放。

插件声明式面板仍由 GPUI 渲染，初次尺寸采用 manifest，后续刷新保留用户窗口尺寸；
主题跟随宿主。插件库统一使用设备卡片和按需展开的底部详情，类型筛选无需二级菜单；
Automation 使用可横向滚动的紧凑 lane 选择，Piano 工具栏也可滚动。独立窗口不重复显示
大标题或常驻教程。几何/窗口框架/内容组合、Playlist 片段/手势、Pattern 声部选择和
Project automation store 分模块实现；工程规范见 [22](22-engineering.md)。

所有 24 个 source builder 返回不可变 `AutomationSource`，支持 `.replaceRange({start,end,fadeBeats?}, sourceOrPoints)`。
Document 自动捕获已绑定 source 对象，source 范围编辑默认只派生选中 lane 的本地引用，
Shared source 显式改变共享定义。全工程等价比较同时核对其他 lanes、note/插件/路由不变。
Document 的 `automationRange` 不带 clip 时使用 source 坐标。指定 clip 时，范围必须在该片段内，
起止点按 `playlistBeat - clip.startBeat + sourceOffsetBeats` 转回 source 坐标，控制点仍相对范围起点。
直接 AST 写入和 Project 回退使用相同换算。仅编辑一个片段时若有其他引用（包括停用片段），
只分离选中的引用。进入循环重复区或超过保持点的片段范围拒绝写入，仍可直接编辑源曲线。
重复相同 hard range 绘制合并 wrapper，范围按 wire rational 比较（Free 吸附的 k·(1/960) 与 k/960 视为同一边界）；
fade 的叠加保留既有混合语义。

GPUI Automation 面板用原生 CompiledAutomation 绘曲线，按文档 revision/来源缓存。
提供 Points、Draw、Line 工具，可调吸附，指针中心缩放、横向滚动、Linear/Smooth/Step
插值和 Alt 拖动线段生成 Bézier 控制点，Shift 精细定位。顶层 curve 和最外层 hard
replaceRange 的控制点可拖动，不能跨越相邻点；范围内部可插点/右键删点，范围端点不删除。
任意 generator 先画一个 source range 再编辑其中控制点，不把整个生成器采样拆散。
Document 2.0 点数组新增可选 curve，与既有 Curve 合约相同；TS replaceRange 保留并校验
它，省略时继续线性插值。一次抬起一条事务。失效版本/非法范围拒绝，pending 仅由相关
response 清除，Escape 取消未提交手势。源文本立即同步，Save/Undo/Redo 共用工程历史。
图形曲线显示 source 本地域，lane loop 后每轮重复，不是指定 timeline/单次 loop 的编辑。
原生 hard/fade、chance seed-path 透传、边界/分配约束见 [07](07-automation-spec.md)。

## 验证与剩余门禁

CLI 覆盖多文件共享/局部 edit、真实 npm 工厂拆散及副作用、import 遮蔽、确认过期、
依赖 drift、无效草稿、冲突版本、保存重开和 IPC 幂等。
`schemas/fixtures/document-requests.json` 固定 GPUI serde 发出的每种 DocumentOperation 与 Playlist action
形状（f64 保留小数位），协议测试逐条解析且不得丢字段；Rust viewer 应以同一 fixture 做反序列化/序列化往返。
目录测试通过真实 C 动态库 helper 验证成功/坏 hash/缺库/越界路径，并证明发现不执行包入口。
`scripts/smoke/smoke-daw.mjs` 启动真实 GPUI，执行音符控制器、Save/Undo/Redo，随后新进程重开。
默认使用 Debug Preview。运行 `pnpm build:preview` 后可加 `--release` 复测优化版，
例如 `OXITONE_PREVIEW_CAPTURE_CODE=1 node scripts/smoke/smoke-daw.mjs --release`。
两种构建都强制 simulated sink，不打开系统输出。聚焦 source-daw benchmark 测完整工程操作。

完整剩余门禁包括完整 Definition resolver/typed runtime Target、多个 Playlist clip 的 automation 覆盖编辑、
musical origin、原生 UI companion、Playlist/Mixer/Sample 完整编辑、lane/轮次 automation 范围、参数试听/
active generation ack、插件安装管理、完整 IDE language service、资产 Save、增量性能。
按设计矩阵逐项完成，不以 Pattern/目录 smoke 代替这些验收。
