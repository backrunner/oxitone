# 编辑器未保存缓冲区客户端

在 Document 2.0 Unix bridge 上实现 `@oxitone/cli/editor`；与 GPUI 共用 Document Service，
不是另一份音乐 Model。客户端连接后接受完整当前 View，自动重连同一路径，新 session
丢弃旧 command handles/待确认非文本命令；本地未保存文本保留，绝不把旧语义请求重放。

每个编辑器 buffer 持有实际文本、本地版本和共同 baseline。远端不变时发送本地完整文本；
本地不变时提出带 expected editor version 的更新。由宿主正常 text edit API 应用，确认前
不假装编辑器已经采用。双边都改变同一 buffer 时保留 baseline/local/remote，明确冲突；
同字节回声只推进 baseline。请求中的完整文本与后续按键文本分开，迟来的 ack 不能清除
更新的输入。不同文件互不覆盖，提交串行并带最新 session/revision/requestId。
异步宿主已收到的 apply proposal 在其 editor version 被确认前保持不变；后续远端版本排在
确认之后，不能用新 proposal 替换正在应用的文本。成功的 correlated response 单独确认
该次提交文本作为 baseline，即使同一 socket batch 已含更晚的远端事件；拒绝不确认 baseline。

baseline 同时记录接受它的 sessionId。重启后远端若与 baseline 和 editor 文本均不同，
显示 sessionChanged 冲突并保留实际 editor 文本，即使旧服务已经接受过该文本。接受不等于
保存，不能把旧服务中的已同步未保存文本当作可覆盖的干净缓存。远端与 baseline 相同可
正常提交离线编辑；远端与实际文本相同则收敛。旧 session 的在途 apply 保留旧 session 身份。

选择保留本地/采用远端须针对客户端当前冲突 revision 和本地 buffer version；期间任何一端
再次变化使旧选择失效。Save/Undo/Redo 先等待本地文本提交，冲突、断线、未完成的编辑器
应用或非法草稿显式失败；磁盘持久化仍只由服务器 journal 执行。客户端不写项目磁盘。
每文件 8 MiB、总 buffer 32 MiB、4096 files、网络 frame 64 MiB、有界重连与等待。

## VS Code adapter

`packages/editor-vscode` 是私有 VSIX 工程 `oxitone-vscode`，Vite 将控制客户端打包成 CJS，
只 externalize `vscode`，不加载 native engine。Extension Host 测试也打包 ESM 的 `@oxitone/cli/editor`，
避免 CommonJS 宿主直接 require 仅提供 import 的入口。扩展要求 trusted local workspace。启动命令
通过 ProcessExecution（不用 shell 字符串）运行项目 CLI，传 `--document-socket`；专用临时
目录 0700、socket 0600。也可连接 `oxitone daw` 输出的已有 socket。同机多个 session 共存。
默认从工程目录向上查找已安装的 `node_modules/.bin/oxitone`，止于所属受信任的工作区根。
没有本地 CLI 或项目在工作区外时直接运行 PATH 中的 `oxitone`，不调用包管理器，不触发
自动安装或创建锁文件。`oxitone.executable` 和 `oxitone.arguments` 可显式指定命令及前置参数。
`oxitone.newProject` 从命令面板或项目视图启动，先选单个 .oxi 文件或 TypeScript 目录，
再选名字和位置。取消时不写入。扩展用同一套 CLI 配置直接执行 `init`，创建规则与桌面一致。
创建成功后沿用打开流程，连接 DAW 并打开关联的入口源码。已有项目不能覆盖，
创建后启动失败保留新项目并提示路径。
启动中等待首次连接时显示 connecting，后台任务保留独立终端且不抢焦点。项目树和会话选择器
使用原始 .oxi 文件名、项目目录名或独立入口名。文件列表显示项目相对路径，链接地址保持真实文件路径。
打开命令接受本地工程目录、`oxitone.json`、`.oxi`、`.ts` 与 `.mts`，拒绝类型声明文件。
扩展经 `@oxitone/cli/editor` 复用 `resolveSourceProject`，从登记模块启动时在工程根运行清单，
打开对应的 linked 文件。启动前检查清单和各登记源码目录下的普通 dirty tab，遵循清单的排除路径。
单文件工程从原 .oxi 所在目录启动，连接后读取本次会话的入口。
扩展启动的任务结束且所有 linked 文档关闭后，若服务端没有未保存修改、本地没有保留的
baseline，则释放该临时会话的名额。手动连接的 socket 断线后仍可重连。
会话监听回调可以立即关闭连接，重复关闭只通告一次。关闭后忽略同一批里尚未处理的帧。

linked `oxitone:` URI 的 authority 是 socket 的派生 key，不写 TS。路径保留原文件路径。
SourceFileSystem 完整实现 `readFile` / `writeFile`（支持新建与保存）/ `readDirectory` / `createDirectory` / `rename` / `delete`，
所有变更统一走 Document Service 事务与 journal 持久化；Cmd+S、Save All、auto save 不能绕过 journal。
普通 `file:` tab 仍只有 disk watch，启动前要求保存原始 dirty tabs。
提供 `oxitone.createSourceFile`、`oxitone.renameSourceFile`、`oxitone.deleteSourceFile` 命令；
新建默认推荐入口旁未占用的 `part-N.ts`。单独文件名按入口（重命名时按原文件）所在目录解析，
含目录的相对路径从项目根解析，实际写权限仍由 Document Service 判定。
单文件工程的 `DocumentView.archivePath` 是用户文件，`projectRoot` 为本次会话的临时目录。
编辑器只能在会话内使用工作树路径，重新打开时应使用原 `.oxi`。另存副本不能作为 Save 确认。
详见 [29](29-oxi-desktop.md)。

`DocumentView.projectRoot` 为必填字段。Undo/Redo 可移除/恢复文件，新文件在 Save 前即可被其他 linked 模块 import/re-export。
扩展内置 `OxitoneLanguageSupport`：实时将 Document Service 编译/图校验诊断映射到 `vscode.DiagnosticCollection` 对应文件与行列，
并为 `oxitone:` 虚拟缓冲区提供上下文感知的 Oxitone SDK 补全（`Project` / `Track` / `Channel` / `MixerChannel` / `Automation` 及内置乐器/效果器）。
语法诊断按当前文档 `diagnostic.location` 转换成从 0 开始的行列，只在出错文件标注一次。
内置 TypeScript 服务已在同一位置报告相同错误时，隐藏扩展的重复项。内置诊断关闭或清除后，
若当前版本仍然无效，恢复 Document Service 的标注。
没有结构化位置且不能唯一识别来源时，项目诊断只挂到入口。草稿修复后移除标注。

新建文件、插件任务与 Save/Undo/Redo 共用客户端命令互斥；先提交已有文本，命令在途时保留
后续键入，响应后用最新 revision 继续提交，第二个语义命令明确拒绝。普通请求等待 15 秒，
插件任务等待 150 秒以覆盖服务器的 120 秒执行上限及重建；断线仍不重放命令。

onDidChangeTextDocument 提交实际文本和 version；远端用 WorkspaceEdit 应用最小连续文本
差异，保持公共前后文且不切开 UTF-16 surrogate/CRLF。构建并提交 edit 同一同步调用，VS Code
内置 bulk edit 的文档版本前置条件在主线程应用时校验，竞争编辑拒绝。每项 edit 带普通 UI
label metadata，跳过 VS Code 1.96 的异步 minimal-edit pass（该 pass 丢弃 versionId，真实
并发测试已复现）；扩展已自行计算最小差异。打开时使用 readFile 实际提供的 baseline，
避免 read/open 之间的 DAW 更新被旧加载文本回退。成功 change event
推进共同 baseline，未成功不承认远端已应用。Open buffer 不依赖 filesystem reload 事件。
Save 串行、先 flush，保存前后核对 buffer 文本/version；期间新按键不能被标记为已保存。

项目树、同步状态、accepted/source revision 与项目 diagnostic 显示真实服务状态。冲突命令
展示只读 remote/base 与实际 editor diff，再提供保留 editor/采用 DAW；选择带原版本校验。
项目 Undo/Redo 命令与快捷键走 Document history；VS Code 普通文本 Undo 是新的 code 事务，
不是回放服务历史。断线自动重连，旧语义命令不重放，local baseline 和 socket 保存在本地
workspace state。无效草稿保留，当前 journal Save 仍要求 ready；没有假装实现“保存无效草稿”。
workspace state 还保存每个 baseline 的服务身份；恢复 dirty buffer 时使用它，旧缓存缺身份
时保守要求冲突检查。关闭 dirty/未同步文档仍保留 baseline，支持宿主语言切换时的 close/open。
这不是 server-only 未保存修改的 crash journal，也不代表完整 hot-exit/window reload 已验收。

真实 Extension Host 测试覆盖 buffer 版本竞争、未保存代码求值、DAW 音符编辑到文本、
FileSystemProvider Save/auto save、共享 Undo/Redo、后台 tab、同 socket 新服务重连与禁止
依赖写入，以及旧服务接受但未 Save 的文本在重启后保留并阻止静默 Save；也执行真实
launch command → CLI → headless simulated GPUI；不打开音频。
跨 npm 的完整 TS language service、编辑器侧自动行级 merge、新目录/资产 Save 与大工程增量性能
仍是独立门禁。基于 schema 的语法着色不等于完整 IDE。

## GPUI 内嵌编辑器

DAW 内的代码面板是同一 Document Service 的第三个编辑器客户端，不经 Unix editor bridge：它读取 DocumentView
`files`（以及可选的 `entry`），把本地缓冲区作为 `code` 操作提交，并与上文相同地维护共同 baseline。规则由
`code_sync` 的纯函数实现并有单元测试：远端等于本地即收敛；远端等于已提交文本表示该次提交被接受（之后的
按键继续排队）；仅远端改变时采用远端；双方改变时冲突，用户选择保留本地（下一次提交覆盖）或采用 DAW 版本。
被拒绝的提交在下一次 flush 重试；冲突期间不提交。远端写回缓冲区使用最小 UTF-16 区间替换，不拆分代理对或
CRLF，因而保留滚动位置；该替换产生的 Change 事件按 baseline 比较，不误判为本地修改。Save 与关闭先等待本地
文本被接受。编辑器内的普通文本 Undo 是新的 code 事务，项目 Undo/Redo 仍走 Document history。

只保留当前文件的实时编辑缓冲。焦点离开时立即发送本地输入。若同一帧内进入又离开编辑器，
文本变化事件送达时也要核对焦点，即使没有独立的失焦事件也不能再等防抖。
隐藏面板继续接收视图和对应请求的回执。用户在请求在途时
继续键入或退回旧 baseline，须以该次提交的实际结果为准，再发送更新的本地文本。切换文件、
创建模块、Save、Save a Copy、项目 Undo/Redo 都先读取当前事件中的真实文本，等待同步，
连续的待处理 Save 合并。无效草稿或冲突不可让旧的保存请求延迟到修复后执行。
远端删除正在输入的文件时保留本地文本，用户可重建该模块或接受删除。会话更换时清除旧请求
与待执行的命令，未保存文本同新会话不一致时须由用户选择。远端编辑按 UTF-8 字节范围映射
光标与多选区，由编辑器转换为平台的 UTF-16 位置，并恢复滚动偏移。
