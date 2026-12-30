# 源码工程求值、监听与保存恢复

工程还可以由 `ArchiveSession` 从 `.oxi` 恢复到私有工作树。源码 journal 的所有权和读集检查
在工作树内继续生效，第二阶段的包替换、失败重试与清理见 [29](29-oxi-desktop.md)。
目录与单文件的持久化都由 `DocumentStorage` 执行。另存单文件副本按已接受的清单草稿选择
本地 `.oxp`，包括声明在构建目录内的插件，原清单和原会话保持不变。

源码编辑只使用 `@oxitone/cli/source` 的 ProjectDocument；单 Pattern 文档、选定边界
evaluator 和其私有 worker 已删除。完整 GPUI 事务协议见 [18](18-project-daw.md)，
编辑器未保存同步见 [21](21-editor-session.md)。

## 打开与求值

```ts
import { ProjectDocument } from "@oxitone/cli/source";

const document = await ProjectDocument.open({
  entry: "/music/song.ts",
  projectRoot: "/music",
  readPaths: ["/music/assets/voice.wav"],
});
const site = document.view.sites.find((site) => site.label === "verse" && site.scope === "definition");
if (site) {
  await document.edit(document.view.revision, site.handle, [{ select: { degree: 2 }, set: { pitch: 65 } }]);
  await document.save(document.view.revision);
}
document.close();
```

entry 必须导出 Project、包含 Project 的结果，或返回它的 sync/async factory。
projectRoot 默认为 entry 目录；sourceRoots 显式登记 monorepo 源码包，projectRoot 也须登记。
打开先恢复 Save journal，再发现并读取源文件，禁止执行恢复前的半发布状态。
本地原生模块重建时，构建脚本在包目录暂存新文件并逐个原子替换，避免原地覆盖 DAW 进程已映射的
macOS 签名代码页。运行中的会话继续使用原映射，新进程加载新版本。
打开和草稿求值共用 `oxitone.json` 的版本、结构和 1 MiB 限额检查，以及 `oxitone.json` 可选 `oxitone`（SemVer 范围，如 `"^0.1.0"`）与工程本地 `node_modules/{oxitone,@oxitone/core}` 相对当前 CLI 的前置兼容性预检（不兼容时在 worker 执行前直接报 `ProtocolVersionUnsupported` 并给出 `upgrade-oxitone` 或 `upgrade-project` 修复动作）。会话固定入口和文件所有权。
SDK 预检按包名查找工程目录及祖先目录最近的 node_modules，支持工作区提升和符号链接。
不查询 Bun 全局缓存和 NODE_PATH。未安装本地 SDK 的新工程使用 CLI 自带的 SDK。
如果草稿改变解析后的 `entry`、`sourceRoots` 或 `exclude`，保留上次接受的工程并拒绝保存，
可以撤销。需要改变目录布局时在磁盘上修改后重新打开。插件依赖等非布局字段仍可在会话内修改。

esbuild 对所有已登记模块使用内存 overlay；临时捕获 import 不写入作者源码。
捕获保留 this、await、调用次数与原始 import.meta.url。与 CLI 同运行时的独立 worker 执行工程一次，
来源通过运行值映射；语义编辑要求选定边界唯一执行，不猜测重复调用中的某次输出。
无需 npm 源码或 sourcemap，也不会在用户源码加入 UUID、显式 ID 或绑定装饰器。

Node 的编译版 worker 在加载宿主 JS 后启用 tsx，源码 worker 在启动时预载 tsx。
Bun 自行加载用户 TypeScript。Deno 将裸包名解析到的 TS/TSX 入口交给 esbuild 编译，
显式 `npm:` 导入由作者工程的 Deno 工作区解析。子进程参数显式指定 Deno 权限，避免 Node 兼容层默认授予全部权限。
不复用执行过工程的进程或模块实例，不缓存 factory 返回值；超时和取消仍覆盖 loader 启动。

Node 的同步 load hook 和 Deno 的 resolve hook 记录实际文件。Bun 用自己的解析器预读静态
模块依赖，在执行后核对新增模块的缓存条目。无法验证的动态依赖使候选失败。
本地源码和 worker 模块都记录祖先 package/lock 和 Deno 配置（含 bun.lock、bun.lockb、deno.lock、deno.json[c]），每次求值按目录去重，
同时记录 package/lock 不存在的证据（临时 bundle 目录除外）。目录缓存不跨求值共享；
扫描后出现的新文件使候选失效。父进程记录
本地 TS/JS/JSON、已有解析配置和 readPaths。未保存模块另记录不存在的负读证据。
候选完成后复核文件路径/realPath/hash，并执行整个工程音乐等价与 native graph 校验。
读集 capture/check 分批最多并行 16 个文件，不用 mtime/size 替代内容散列；失败也等待当前批
全部结束，按原读集顺序报告首个错误，不再启动后续批次。各事务阶段的复核均保留。
总读集上限 4096，单源 8 MiB、工程 32 MiB、最多 4096 源文件。
任意 fs/网络/环境/时钟副作用、完整条件导出与其他新增解析配置（如 tsconfig）负证据仍未全部追踪。

用户执行上限 10 秒、返回上限 64 MiB、诊断尾部 16 KiB。工程日志与结果独立；
Node 和 Deno 使用独立管道，Bun 使用 IPC 消息，父进程确认收到结果后子进程再断开。
超时或取消 SIGKILL，待退出
清理 bundle；执行限时不包含 esbuild 总耗时。进程隔离不是任意 JS 的安全沙箱。
Rust 校验使用无设备控制侧路径，accepted 不表示播放引擎已采用该图。

## 监听与外部冲突

DAW runner 使用 watchProjectDocument 监听登记的源码目录和已知读集的父目录，按文件过滤，
支持编辑器 temp+rename 保存。120 ms 防抖，求值/保存完成后再处理事件，关闭释放 watcher。
本地操作使正在进行的磁盘扫描失效时，监听器保留待处理标记，空闲后重新读取。
仅内部代次失效可触发此重试；实际文件读取错误仍上报，草稿冲突仍按磁盘散列解决。
Bun 在 macOS 上有时只上报临时文件名。此时比较该目录已登记文件的身份和变更时间，
文件发生变化后仍用原来的路径和内容散列核验。源码目录另对比新增的目录和 TypeScript 文件名。
磁盘同步沿用打开工程时的目录、排除、包边界、真实路径与文本预算检查。新发现的 `.ts`、`.mts`
在整批读取成功且代次仍有效后加入 Document，能恢复先写 import 后补文件的草稿。
空子目录也接入监听，单独创建空目录不应导致有效工程产生新的代码 revision。
增减目录监听时，macOS 可能丢失其他目录已排队的通知。订阅变动后对仍在监听的目录做一次
文件身份和新增条目复查，覆盖在接入子目录期间发生的父目录保存。无需定时轮询。

- 干净文件遇到外部保存时更新 baseline、递增 revision 并重新构建。
- dirty 文件遇到不同外部文本时保留草稿，记录 conflicts 并拒绝语义编辑/Save。
- resolveDiskConflict 核对所显示 diskHash；use-disk、keep-draft 或保守非重叠行级 merge
  建立新 baseline，清空过期历史；keep-draft 仍须 Save 才发布。
- 已知依赖变更以当前草稿重新求值；外部创建与尚未落盘的同路径草稿产生显式冲突。
- 外部删除与空文件分开处理。删除冲突带 `deleted: true`，`diskHash` 为 64 个零，解决前复核路径仍不存在。
  此时不提供行合并。use-disk 接受删除，keep-draft 在下次 Save 时重建文件。已删除路径继续监听外部重建。
  同批次无冲突的文件也更新 baseline，最后一个冲突解决后按整批最新内容求值。
- 本地 Save 回声按 baseline/read hash 去重；不会生成自身的外部代码事务。

代码 changeCode、图形编辑和 Undo/Redo 共用 ProjectDocument 代次检查。更晚代码可取消
旧求值；close 后的候选不能采用。普通 file: 编辑器 tab 只有磁盘监听，linked buffer
通过 editor bridge 同步未保存文本。替换整个源码根或新增登记范围外的依赖时仍可能需要重开。

## Save journal

Save 只持久化 accepted 且无冲突的工程；保存期间编辑拒绝 SourceChanged。
Save 不递增源码 revision，成功后更新 disk baseline/read set。无效草稿另存尚未支持。

SourceSaveStore 发布 1..64 个已登记 UTF-8 TS 文件，前后镜像预算 32 MiB，已有文件保留
mode，新文件 mode 为 0600。支持创建、修改和历史撤销删除；null 表示不存在，空串表示
已存在空文件。完整工程是正常 TS 与显式依赖，journal 不承载独有音乐语义。

只接受 journal version 2。其他版本拒绝并保留原文件和日志供检查，既不兼容转换，也不
自动删除未完成恢复数据。`.oxitone-source-save` 位于登记 root，不可为 symlink/依赖目录。

1. 获取协作写锁并恢复残留日志，固定 write/read set，核对 baseline、所有权与文档代次。
2. prepared journal 经 temp+fsync+rename+目录 fsync 发布，再复核读集。
3. 已有文件通过同目录独占临时文件和 rename 发布；创建以 no-clobber hard-link 发布，
   随后移除临时名；删除执行 unlink。各项均 fsync 并逐项核对 baseline。
4. 复查全部 postimage 和未写依赖，持久化 committed journal，再删除日志并 fsync。

prepared 恢复整套 preimage；committed 完成 postimage。第三种外部镜像不覆盖，保留日志
并返回 SourceChanged。journal 记录创建 staging identity，恢复校验 inode 后清理
link/unlink 间强杀留下的双链接。损坏镜像、路径重定向或未知链接一律拒绝。

锁保存 PID，活动 owner 排斥第二 writer；确定死亡后原锁内独占 recovery claim。
未知 owner/PID 复用/残留 recovery claim 保守拒绝，不以超时偷锁。
多文件发布可恢复但不跨文件原子；非协作编辑器仍可在核对和发布之间竞争，不承诺系统 CAS。

## 验证

project-session 测试覆盖真实 async factory、this/模块 URL、重复执行边界、过期求值/
语义候选、close 取消、超时和文件 watcher。source-creation/source-save 覆盖创建、Undo/Redo、
空文件冲突、SIGKILL、staging link、旧格式拒绝、第三方镜像、所有权和非 UTF-8 拒绝。
完整工程基准统一使用 `node packages/cli/bench/source-daw.mjs`（先 build CLI）；
不再维护单 Pattern 文档基准。测试与基准不打开音频设备。
