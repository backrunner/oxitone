# 单文件源码工程与 macOS 独立 DAW

## 工程与信任

同一首歌可以保存在带 `oxitone.json` 的目录，或一个 `.oxi` 文件。两者以可编辑的 TypeScript
和项目资源为准，沿用 [Document 2.0](18-project-daw.md) 的事务、验证、Undo/Redo 与保存保护。
`oxitone.project.json` 是引擎快照，`.oxp` 是插件包，三种格式各有独立的读取入口和版本。
打包、解包只读取文件和清单。求值、预览、音频观察与导出会运行作者代码。只应运行可信工程。
摘要用于检错，不验证发布者身份。不自动安装依赖、下载插件或降低插件策略。

## OXI1 二进制布局

整数无符号、小端，长度以 byte 计。按以下顺序写入。

| 区域           | 字段                                                                                 |
| -------------- | ------------------------------------------------------------------------------------ |
| 24 byte 文件头 | ASCII `OXI1`、u32 压缩方式 1、u32 条目数、u32 索引长度、u64 解压后总长度             |
| 索引           | 每条 u16 路径长度、u8 类型、u8 保留值 0、u64 数据长度、指定长度的 UTF-8 相对路径     |
| 固实数据       | 索引顺序拼接全部文件内容后写入单个 zlib DEFLATE 流，写入端使用 level 6，目录不占数据 |
| 32 byte 尾部   | 文件头、索引与压缩数据的 SHA-256 原始字节                                            |

类型 0 为普通文件，1 为目录，2 为可执行文件。目录显式存储，先于子项，长度必须为零。
解包使用私有权限 0600/0700。不保存所有者、时间戳、扩展属性或其他模式位。普通打包按各级
UTF-8 文件名字节排序，深度优先。同压缩实现与固定输入可复现，不要求不同 zlib 实现产生相同字节。

- 限制 65,536 项、8 MiB 索引、8 GiB 展开数据、压缩文件总长 8 GiB + 32 MiB。
  相对路径最多 4,096 byte、64 层，每段 1…255 byte。拒绝绝对路径、空段、点段、反斜线、
  冒号、控制字符、无效 UTF-8、缺失父目录、NFC 后转小写重名、链接与特殊文件。
- 排除各层的版本库元数据 `.git/.hg/.svn`、`.DS_Store`、`.cache`、`.env` 和 `.env.*`、
  `.ssh`、`.npmrc`、`.yarnrc`、`.yarnrc.yml`、`node_modules`、`.pnpm`、`.pnpm-store`、
  `.yarn`、`dist`、`build`、`target`、`native-generated`、嵌套 `.oxi`、`.oxitone-save-*`
  和 `.oxitone-archive-*`。拒绝非空或异常的 `.oxitone-source-save`，保留原恢复数据。
  其他普通文件默认随包，包括未引用的素材、源码、锁文件和项目内 OXP。分享前由作者检查目录。
  不根据 .gitignore 丢弃工程素材。源码排除项仅限定编辑权。
- 在 `dist`、`build`、`target` 中只保留清单指向的项目内插件和相应父目录。支持
  `plugins.directories` 直接子项中的所有 `.oxp` 文件或目录包，以及非全局依赖的显式
  `plugins.dependencies.*.path` 指定的 `.oxp`。包内资源仍受其他排除规则、路径和链接检查。
  不递归寻找其他插件，不读取索引、执行插件或补装全局依赖。解包根据实际清单复查这些路径，
  拒绝未声明的构建产物。详见 [27](27-oxp-plugin-standard.md)。
- 根目录必须有受支持的 `oxitone.json`、入口和 sourceRoots。解包先验证总长度、头部与摘要，
  校验索引，再流式解压、核对实际输入输出长度、摘要和文件身份，拒绝压缩流后附加内容。
  未支持的版本和压缩方式返回 `ProtocolVersionUnsupported`，无静默升级或删除。

## 文件操作

`oxitone create song.oxi` 或 `oxitone init song.oxi` 在私有目录生成独立 TypeScript starter，再发布新文件。
桌面新建和 CLI 共用同一模板。默认项目名来自文件夹名或去掉 `.oxi` 后的文件名，按字符串
字面量写入。模板保留四个演示音符，在 `src/song.ts` 中显式给出 Melody、速度、音量、
声像、静音和独奏。新工程切换通道 M/S 直接更新对应布尔值，关回去也不会留下一层覆盖。
欢迎页默认选中 Four notes，可切换至 Empty。后者与 CLI 的 `--template empty` 相同，
保留工程与速度声明，不创建轨道或片段。模板选择同时作用于新建单文件与目录，
取消选址或创建失败保留选择，连接成功后恢复默认，不影响打开已有文件和示例副本。
欢迎页说明单文件与 TypeScript 目录的保存形式。直接打开源码时不接受类型声明文件。
`oxitone pack ./song [-o song.oxi]`、`oxitone unpack song.oxi [-o ./song]` 支持位置参数和
`--out`。省略输出时在输入旁添加或移去后缀。仅发布到不存在的目标，目录不合并。
写入时校验源文件身份及二次清点结果；同目录临时文件落盘后独占链接到新文件，或在同一文件系统
将私有暂存目录重命名为新目录。失败时只清理本次暂存内容。

`pnpm test:runtimes` 在 Node、Bun、Deno 逐个打包、跨运行时解包，核对源码并比较单文件工程
与目录工程的离线 WAV 字节。归档自身无需跨 zlib 版本保持逐字节相同。

`daw`、`preview`、`render`、`export-midi`、`inspect` 和 `project check` 支持 `.oxi`。
只读预览加载一次，不监听包。源码构建和工程升级先解包。CLI 和 GPUI 音频或 MIDI 输出均保留
`.oxi` 扩展名给工程使用。GPUI 默认导出到原文件旁，采样读取仍基于解包目录。

## 编辑与保存

- `ArchiveSession` 持有原路径、SHA-256 和私有工作树。DocumentView 的 `archivePath`
  仅在单文件模式提供，`projectRoot` 和缓冲区路径指向本次工作树。一次会话仅对应一个目标。
  在编辑前允许先解包再安装项目依赖。外部 VST3、全局插件、系统资源及安装目录不具备可移植保证。
- 常规 Save 先通过源码 journal 提交有效 revision，再压缩工作树。每个目标按文件名串行替换，
  比较打开或上次保存的摘要，复核读取集、事务有效性和原文件身份，最后 rename 并同步父目录。
  失败保留未保存状态和重试基线，只有归档成功才更新 savedRevision。外部替换或删除返回
  `SourceChanged`。关闭清理工作树时保留未恢复的 journal。
- `saveCopy { path }` 只导出有效 revision，把尚未写回的增删改覆盖在源文件清单上。
  不切换目标、不清空修改标记、不改写原文件。禁止在本工程的临时工作树中存副本。
  多入口工程复制时以当前歌曲为清单入口。无清单的单个 TS 入口只收集本地依赖、草稿与采样，
  自动生成清单，避免打包同级无关文件。失效或冲突的源码仍须先处理。
- GPUI 的 Save、Save a Copy 和 Save & close 都先同步本地代码缓冲区，使用同一个 Document
  Service 请求队列和应答。文件菜单与 ⇧⌘S 使用系统路径选择器，保存副本后可在 Finder 定位。

## macOS 宿主

`pnpm build:daw` 生成当前架构的 `target/release/Oxitone.app`。打包 Rust GPUI、Node 24+
发行版、CLI 与工作区生产依赖、N-API、esbuild、VST3 helper、许可证、图标和 Glass Harbor
示例。以 Mach-O 检查目标架构、动态依赖、最低系统版本，逐层 ad-hoc 签名并深度验证。
替换本地应用后，遇到临时目录非空等瞬时文件系统错误，清理旧构建最多重试三次。若发布失败且
仅有暂存目录里的备份可用，仍须保留备份。
附加 `--zip` 时，通过系统 ditto 保留应用目录，校验 ZIP、重新解压，在临时目录深度验签并逐个
文件与原应用比较。通过后与应用一道发布到本地输出目录，文件名为 `Oxitone-macos-<arch>.zip`。
正式对外分发需要另做 Developer ID 签名与公证。开发用 `Oxitone Preview.app` 仍供 CLI 配对。
独立应用的 release 版本声明 `org.oxitone.project`，处理等级为 Owner。
`--debug` 使用不同的应用标识、导入类型声明和 Alternate 等级，避免两个本地构建争抢 Finder 打开方式。

Finder 通过 `org.oxitone.project` 打开本地 `.oxi`，现有项目先显示运行代码的确认。
欢迎窗口接受单个 `.oxi` 文件、工程目录、`oxitone.json` 或 `.ts`、`.mts` 入口的文件拖放。
拖入已有工程与 Finder 打开共用信任确认。欢迎页主区提供三个工程操作与最近记录，
示例区使用构建期预栅格化的 Glass Harbor 插画，首次绘制无需等待异步资源解码。
上下键和 Tab 切换操作、最近项目和示例，Enter 或空格执行选择。初始时或选中新建操作时，
左右键切换新建模板，保留已选的保存形式。选择已有项目只进入信任确认，
需手动允许执行，Esc 可返回。创建、打开和复制时显示当前项目与阶段，使用共用波形活动指示。
⌘N 新建单文件，⇧⌘N 新建 TS 目录，⌘O 选择文件或目录。欢迎页和文件菜单均提供
Glass Harbor 示例，必须复制到用户选择的新文件。
每个文档独享进程与私有 Unix socket。独立应用由 GPUI 启动同包内的 Document Service，
退出通过管道 EOF 释放子进程。若首次求值仍在等待打包或执行，窗口关闭或断开时取消等待，
停止该进程独占的打包服务并释放临时工作副本，保留已经创建的工程文件和未完成恢复日志。
Rust 继续持有音频引擎，音频线程不解包、不求值、不做磁盘操作。
SDK 优先从工程解析。未安装依赖时，独立应用按 Node 的导出条件从随附的
`Contents/Resources/cli/node_modules` 解析 Oxitone 包。只对应用内依赖，manifest 与锁文件
的逐级取证到随附 CLI 根为止，避免访问安装位置所属的其他工作区。作者工程的读集规则不变。
`pnpm smoke:daw-app` 在临时目录验证搬移后的应用、文件关联、保存与解包，模拟 sink 并截图。
另通过 Launch Services 从构建位置和搬移位置启动，逐项验证示例副本、新建单文件及目录，
等待文档就绪且音频图版本一致。此分支从进程日志读取结果，无需屏幕录制权限。
新建目录和单文件各走一次实际的 Code 与钢琴窗交互、关联模块、错误恢复和第二段 Pattern 放置。
保存关闭后先在未安装依赖的工程中独立导出 MIDI，校验 148 BPM 和两个片段的音高。
随后临时链接包内 SDK，使用包内 TypeScript 编译器按工程 tsconfig 检查修改后的源码，结束时移除链接。
借由实际文档桥接验证副本和后续保存的 MIDI 速度，核验工作树清理、12 pt 片段的
左右裁切与主体移动命中、总览定位与平移、
设备入口、窄窗口及导出路径。播放截图输出模拟音频的实际播放帧、欠载和故障记录。
搭配 `OXITONE_PREVIEW_CAPTURE_LAYOUT=performance` 及截图输出路径时，
`OXITONE_PREVIEW_CAPTURE_BEATS=32..35` 从第 32 拍（从 0 计）开始，按实际 tempo map 判断
播放到第 35 拍后再截取窗口。此分支以更短的间隔请求 NSView 重绘，便于外部工具录制。
它不采集其他窗口或声音。未指定拍数的普通截图仍使用原来的重绘间隔。
`pnpm demo:daw` 复用 release 冒烟，检查起止拍对应的帧，所有播放截图必须零欠载、零故障、无活动诊断。
演示截图等待源码文档与播放图均就绪，按工程顺序定位音源或插槽，支持通道与总线。
在私有副本上生成 `Glass Harbor - Meters.oxi`，依次向 Master 插入 Spectrum、Spectrogram、
Oscilloscope、Vectorscope 和 Loudness。保留无仪表的原版。每张分析器图均须通过对应插槽的
实际信号检查，声谱图和响度计取较长的播放区间以完整覆盖历史窗口。
包内运行时离线渲染两个工程，WAV 和 MIDI 分别逐字节比对。通过后收集两个单文件工程、
一份 WAV、一份 MIDI、八张原版截图和五张总线分析器窗口。
压缩包校验完成后再替换 `target/daw-review/release/Glass Harbor Demo.zip`。

`pnpm gallery:daw` 在 release 独立应用中分别采集深色宽面板与浅色窄面板。
发行版采集和手势测试使用同一应用内的 Node、CLI、SDK 与原生引擎。工作区重新生成
协议文件或构建 SDK 时不会切换正在采集的应用依赖。每台设备先生成一份单通道 TypeScript
工程，打包后才交给应用。效果器示例使用能展示曲线的参数，保留插件默认值和独立手势测试。
鼓机与切片器按实际键位写入节奏。采样器、多重采样器、鼓机、切片器和卷积器附带合成的
单声道 PCM 音频。离线图册 `target/daw-review/release/Oxitone Panels.zip` 包含完整窗口 PNG、
本地 HTML、CSS、JS 及 `examples/` 下的 52 个单文件工程。图册按当前设备更新本地下载链接，
提示代码执行边界。为兼容 WebKit 对不同本地文件来源的隔离，页面以不可执行的 JSON 内嵌
同一批工程的 Base64，使用带文件名的二进制数据链接。两种主题使用的工程、打包前后的文件
和 `pnpm smoke:gallery` 从离线页面实际下载的文件必须逐字节相同。
图册与欢迎页共用品牌字标，预留截图尺寸，点击图片打开原图。440 × 540 pt 下对 42 款面板的 114 个分组逐组点击，检查对应参数和工程版本，
最后回到第一组。所有尺寸的首页与固定分组均须在实际原生布局后无滚动。
缺失画面、日志、切换失败、控件单行文字超宽或分析器播放检查失败时中止打包。
`pnpm smoke:daw-laptop` 使用同一发行版和工程，在 1060 × 720 pt 下核对 52 个首页和
其中六款设备的 24 个分组。窗口使用正常初始位置和尺寸。每个首页和分组须无需滚动。
此检查的截图单独保留在 `target/builtin-panels/{release,live}-dark-laptop`。
`pnpm smoke:daw-pages` 在三种窗口下补测 Wavetable、Noise、Additive 和 Drumkit 的八个二级页面。
它会检查每组的可见控件、单行读数与默认滚动范围。窄窗口还会实际点过 25 个分组并返回首组。
另用 `pnpm smoke:daw-inspect` 在桌面和窄窗检查 4096 参数的 VST3 测试件与 Wavetable。
它通过实际面板检查输入焦点、滚动、过滤和叠放窗口的恢复。详见 [插件 UI](11-plugin-ui.md)。
仅调整图册页面时可用 `node scripts/smoke/panels/gallery.mjs --from-captures` 复用既有截图。
`pnpm smoke:gallery` 独立解压和核对原图，断网检查全目录、搜索、快捷键、深链接和 320…1440 px 布局。
