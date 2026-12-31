# Plugin UI：通用详情、声明式界面与原生扩展

## 内置设备的界面语言

- 已识别的内置 1.0 设备在轨头、Mixer、插件库和编辑器复用图标与家族色。通用面板使用带刻度、
  默认值和数字读数的旋钮，按可用宽度排布控件。声部分组、频段和响应曲线使用对应颜色。
  页头固定效果器电源、Mix、Inspect 与源码入口。旋钮下方数字直接对齐，旋钮不再各占一张卡片。
  图形和分组共用平面。单个枚举在最长选项和分组名都放得下时进入标题行。选单悬浮，
  展开时不移动其他控件。保留用户覆盖布局以及内置设备的精确版本判断。
  宽度不足 600 pt 的单页效果器复用窗口标题，缩短混合量滑条。旁路和源码入口须在同一行，
  多页乐器的显示模式、Inspect 和源码入口保持成组。原生面板冒烟按实测控件边界检查行对齐。
  宿主 Mix 拖动按实际轨长连续累计。投影与提交值距整数百分比不超过 0.000001 倍时，
  消除窗口坐标相减引入的尾数。回到起点保留源码原值，插件自有的同名参数保持其原有精度。
  旋钮和混音台声像共用 270° 刻度。用内外两条曲线围成刻度环，双极参数从零位向两侧变化，
  指针、默认值和旋钮帽共用角度映射。
  作者布局与外部插件仍按其声明和 descriptor 展示，不根据相似名称绑定内置手势。
- 每个内置设备有固定的外观身份（`plugin/skin/identity.rs`）：强调色、副色、面板材质、旋钮帽
  样式和一句用途说明。宽度达 720 pt 时显示铭牌、材质面板和玻璃显示区。铭牌使用按设备类型绘制的
  单色矢量标志与一行完整的大写名称，长名称用窄体。52 款设备各有独立轮廓和图集键，
  在插件库、命令面板和编辑器复用。标志按尺寸缓存在 GPUI 图集里，外观变化只改变颜色。
  说明保留在设备浏览器。更窄的窗口在原生内部标题栏将 20 pt 标志与设备名放在一起，
  不占用下方页签或参数区。标志保留标题栏拖动和双击最大化手势。
  深浅外观共用身份，铭牌和显示区内的文字均需满足 4.5:1 对比度，由 `skin/palette` 测试覆盖全部 52 种设备。
  外部插件不套用内置身份。面板底色用轻微的纵向明暗变化，避免为每帧重复绘制材质纹理。
  控件、图上提示、混音器和 Inspect 共用参数读数。内置声像显示 Center 或 L/R 加偏移百分比。
  电平和立体声宽度以 100% 为单位增益，起始相位用度数，频移带 Hz，音程和微调用 st、ct。
  使用实际单位显示不足 1 ms 的起音、以拍为单位的常见分数和带正负号的反馈量。保留源码值和
  归一化映射。外部插件按自己的 descriptor 解释显示单位，不按内置参数的同名 ID 推断。
  Filter、Clipper、Saturator、Slicer 的宽面板把两个主要旋钮分列两侧，中间放模式、倍频或节奏同步设置。
  二选一设置直接点击切换，窄面板用弹出选单。右键自动化、只读约束及文档事务一致。
  Pitch Shifter 固定三种模式和 Output。Pitch 显示半音和音分，Tune Hz 显示原始频率及目标频率，
  Shift Hz 仅显示偏移频率。Tune Hz 映射图按引擎实际的 0.25…4 倍计算有效目标，达到限幅时标上
  limit，保留用户输入值。切换后保留其他模式的参数、自动化与 Inspect 入口。
- 铭牌右侧的输出表与压缩器、限幅器、Utility 的指针表，读取所属通道或总线经过整条处理链后的
  实际输出，并在图内注明。它们不是增益衰减表，也不代表单个插槽。Saturator 与 Warmth 的电子管亮度
  由 Drive 和同一输出电平决定，仅为示意。指针以双精度累积立体声能量，目标范围为 −48…+6 dBFS，
  指针刻度标明正负号，Average 与 Peak hold 独立读数。平均值达到表底时区分低电平与静音，
  过载时峰值读数仍保留实际电平。释放按分析帧间隔计算，重复重绘不会加快衰减。
  暂停后电平回落，不保留上一次读数。
  铭牌小波形把当前 Mid 采样分为 48 列。每列绘制峰谷范围，均值曲线只连接列中心，
  避免单点抽取漏掉瞬态。表头的双声道电平仍按完整分析数据计算。
- 乐器底部的七个八度键盘只显示当前走带位置的工程音符，不接受演奏。Chorus、Flanger、Phaser 和
  Auto Pan 的光点按走带位置和源参数计算名义相位。画面只插值已上报的走带区间，跨周期仍向前，
  速率变化、重定位、回绕或长间隔立即复位。旁路、停止或系统要求减少动态效果时停止动画。
- 键盘占 50 pt，不超过五个旋钮的面板使用大旋钮并多占 38 pt。窗口高度不足时先去掉这两项，
  再压缩图形（`plugin/panel/sizing.rs`）。
- Wavetable 的三振荡器视图按源表抽样绘制 12 层切片，2D/3D 可切换。Bank 选择器复用
  波形区域，每页至多九项。Additive 显示分音，Drumkit 区分打击垫。EQ 使用对数频率刻度、
  频段色和可拖动节点。Stereo 的相位图使用等比坐标。
- Wavetable 振荡器页可用内容宽度达 940 pt 后并排显示三列。单列与多列均按面板实际高度
  在 110…224 pt 间调整绘图区，为音量与 Unison 控件预留位置。440 × 540 pt 时三组各自
  显示上述读数，展开高级参数后可纵向滚动。
  波表选择器复用同一高度，切换时不移动下方控件。选择按钮空间有限时优先保留名称。
  Harmonics 按当前波形单周期的 256 点样本计算前 32 个分音，范围 −60 至 0 dB。
  振荡器来源和参数由工程决定。
  `node scripts/smoke/smoke-builtin-panels.mjs --edit-synth --laptop` 在 1060 × 720 验证
  三个振荡器和读数的真实位置、九个选项与下方控制的边界、选择操作、拖动和保存重开。
- Sampler、Slicer 和 Convolver 的资源槽显示已绑定采样的文件名、时长和全长波形。
  控制线程仅使用已准备好的 PCM，与编排区共用最多 1,024 组左右声道均值峰值，
  按实际准备段身份复用，不从界面读文件、解码或持有 PCM。等分切片按网格标记，
  其他模式不推测切片位置。保留点击选择与拖放目标，未绑定或外部插件显示普通资源槽。
- Drumkit 与 Multisampler 的资源条按页呈现采样。点击已有映射可定位对应资源槽，
  即使多个键区或打击垫共用同一文件，替换时仍只写入所选资源键。
- Tape 使用拉丝金属面板，左侧双卷盘、导轮、磁头和磁带路径占主要区域，右侧上下排列饱和与
  磁头响应图。窄窗口按图分页。拖动两侧卷盘可调 Wow 和 Flutter，固定外圈和指针反映参数。
  卷芯按已播放帧差和源码 15 / 30 ips 计算名义转角，两侧图示的有效半径均取 4.25 英寸。
  可见卷盘在显示帧之间插值，累计转角受实际已播放帧数限制。静止时停止请求下一帧。
  暂停、旁路、切换页面或系统减弱动态效果时保留角度，定位和超过 250 ms 的间隔不补转。
  不增设定时器，不采集 DSP 延迟量。
- Exciter 旋钮使用短标题 Color，描述符和参数列表保留 Harmonic Color。
- Delay 最多显示八次滤波前的回声，区分 L/R 与 Ping-Pong，在含零点的对数纵轴编辑反馈。
  Reverb 以房间示意和时间 × 频率等衰减图显示宽度、预延迟和各频率名义 RT60。
  阻尼取自引擎的八条反馈延迟线，标出 4 kHz 参考点。曲线不代表量测到的房间脉冲响应。
- EQ、Dynamic EQ、Filter 与 Nonlinear Filter 可叠加所属通道或总线的实际输出频谱。
  响应与节点读左轴，输出读右轴（−96…0 dBFS）。仅在需要且播放时，复用已有分析数据，
  由 UI 侧进行 4096 点 Hann FFT，逐频点取双声道较大值，映射为 448 点，
  每 2,048 帧更新，按音频时间以每秒 48 dB 下降。背景频谱采用与 Spectrum 相同的
  加权峰值包络，偏离 1/32 倍频程衰减 6 dB。前景响应和节点不参与平滑。
  开关为显示偏好。此信号经过整条处理链，不代表所选插槽的输入或输出。
  暂停、隐藏或关闭面板时不绘制上一次曲线。
- `scripts/smoke/smoke-builtin-panels.mjs` 在真实窗口覆盖深浅主题、窄面板和编辑回写。
  Release 全量采集之前按设备 ID 和类型核对应用内 CLI 的完整内置目录，漏项、重复或错误分组均失败。
  `--edit-graph` 同时校验图形手势的源码变更、同步及重新打开。重做后须等对应版本的控件可编辑，
  再验证实际按下、拖动、Escape 放弃投影、无位移释放以及双击复位恰好产生一次提交。
- `pnpm gallery:daw` 采集 7 种乐器、40 种效果器和 5 种分析器的双主题原生窗口。
  采集先等工作区完成首次布局再打开面板，避免冷启动时绕过笔记本尺寸限制。
  按原生窗口的点坐标记录面板实际位置和宽高。检查面板在窗口内，窄窗固定为 440 × 540 pt。
  分析器在模拟输出播放中核验可见实例的实际信号，要求零欠载、零故障且无活动诊断。
  声谱图需满 160 列，响度计需填满 5 秒窗口且每个时间点都已有短时和瞬时读数。
  声谱图带有电平色标，底噪和倾斜只影响显示。
  图册只提供浏览和本地工程链接，不运行歌曲。两种尺寸都在原生应用打开实际的 `.oxi`，
  逐字节核对同一设备的两份输入，采集不得改写工程。手势往返使用单独的双实例测试工程。

发布目标已采用 [UI protocol 2、typed instance 与完整插件管理器](../designs/source-daw/05-plugins.md)。
实例参数/host 参数与配置写回须经 Document Service，
重排不得转移绑定，外部插件与内置插件采用同一事务体系。本文原 P0/P1 名称不等于新设计阶段完成。

状态：P0 通用详情、P1 声明式 GPUI 原生面板与 OXP 1.0 内置 `ui/panel.json` 自动加载已实现；P2 独立 NSView companion 和 P3 effective 遥测仍为规划。
本方案补充 `08-plugin-abi.md`、`09-preview-app.md` 与 `27-oxp-plugin-standard.md`，不改变 audio ABI 1.0。

## 已交付的基础层（P0）

- 每个音源和 Channel/Mixer/Master insert 都可打开 GPUI 面板；相同实例聚焦已有窗口，多个实例可同时打开。DAW 可编辑，普通 Preview 只读。
- 控制线程从已校验 registry 复制 descriptor 与动态库路径/实际 SHA-256，详情不创建 DSP 实例，不持有库或音频实例指针。
- 显示源码初始参数、缺省参数、范围/单位/平滑/rate/mapping、自动化绑定、mix/bypass、音源资源和 structured state；用户可以筛选、滚动、切换标签及复制引用 JSON。
- 默认页名为 Source controls，明确读数来自源码初始设置；同步正常时不重复显示 Synced，
  移除占据一整行的 Initial settings。Configure 放在页签栏右侧，Info 页改为 Copy JSON。
  DAW 的 Configure 打开当前准确 owner/kind/slot 对应的独立实例配置窗口，
  默认 This instance，并将表单滚到顶部；不改变插件库搜索或选择。详情面板仍显示
  初始值；DAW 面板的旋钮、选项和 host Mix/bypass 可直接编辑，配置输入通过
  [19](19-plugin-configuration-source.md) 写回。拖动期间投影参数与图形，释放提交一次，
  不提供绕过文档事务的连续音频 setter。
- 有效 watch 快照更新所有窗口；拒绝的构建不改变窗口数据。窗口跟随稳定的实例身份，
  重排更新 owner/slot 显示地址，替换或删除后显示未挂载；不能用 pluginId 作为实例 ID。
- 详情是主 GPUI 窗口中的 Entity，与 Browser、Piano、Mixer 共用内部窗口管理器，支持拖动、八方向缩放、最大化/恢复和关闭。关闭只释放 UI Entity，不改变 DSP；关闭主窗口退出 session。只有宿主标题栏具有原生交通灯，详情跟随宿主 appearance。
  主窗口有未保存文档时遵循 [09](09-preview-app.md) 的保存关闭确认。
- 若上层某一个不透明内部窗口完整包含插件窗口，则该插件暂时不构建画面与命中区域。
  窗口顺序、实体、参数同步和列表滚动位置均保留。只要边缘露出就恢复绘制。
  关闭前景窗口时，焦点交还露出的最前窗口。

## 选择：先提供由 GPUI 渲染的声明式 UI，再提供可选原生 UI

| 形式                    | 提供方                            | 优点                                                      | 代价 / 适用范围                                 |
| ----------------------- | --------------------------------- | --------------------------------------------------------- | ----------------------------------------------- |
| 通用详情（当前）        | 宿主按 descriptor 生成            | 所有内置与 dylib 插件立即可查看                           | 不表达插件自己的视觉结构                        |
| 声明式 UI（P1，已实现） | npm 插件包导出版本化 TS/JSON 布局 | 自定义布局/标题、统一主题和文档事务；不执行第三方 UI 代码 | 受宿主向量组件集合约束                          |
| 原生 UI（P2，可选）     | 插件包附带 UI companion dylib     | 插件可提供自己的 AppKit/Metal 视图                        | 平台专用；同进程原生代码故障可能拖垮整个 viewer |

GPUI 是宿主窗口和声明式组件的渲染层，不把 GPUI/Rust trait 或 Entity 通过 dylib ABI 暴露。
不要求插件作者与宿主使用同一 Rust 编译器或 GPUI git revision，也不要求提供浏览器/JavaScript UI。

生成器的清单表单独立于实时设备面板，详见[生成器交互契约](25-mcp-generators.md)。

## 参数检查与大型设备

- 聚焦插件后按 ⌘F 可在 Parameters 搜索名称或 ID。多个词都必须命中，支持在同一次查找中组合名称与 ID。
  在搜索框输入空格不切换播放。Enter 将焦点交回列表，Esc 退出搜索。编辑中 Esc 优先取消拖动。
  同一版本的名称与 ID 命中结果只在查询改变时重新计算。更换工程快照重新解析实例和参数顺序。
  无过滤的列表只保存连续区间，In source、Automated 与 Armed 从当前可见的候选参数取值。
  目录和窗口共享不可变的设备描述，独立实例可以覆盖。每次解析面板时按实例与作用域一次归集
  自动化 lane ID，保留工程顺序和参数名里的点号。宿主和插件同名参数分别归集，未声明作用域的
  路径仍按通道和插槽解析。绘制和筛选都不访问运行中的插件。
- 所有设备的 Parameters 列表按滚动区域创建可见行。筛选条固定在列表上方，保留 All、In source、
  Automated、Specs、自动化创建和右键入口。切换 Specs 和调整窗口宽度时保持首条可见参数。
  内容宽度达到 720 pt 时，Specs 将名称和技术 ID、范围和行为、来源和当前值分栏，
  窄窗则按行展开。完整信息可以悬停查看。
- 没有专用布局且参数超过 32 个的外部插件，在 Panel 中使用同一列表机制展示可编辑控件。
  ⌘F 直接搜索当前控件，连续参数按横向推子编辑，同名参数通过 ID 区分。宿主 Mix 和电源独立，
  不进入设备参数列表，Inspect 仍可检查宿主参数。VST3 的编辑器、状态写回和录制入口保留在上方。
- `pnpm smoke:daw-inspect` 在 Release DAW 打开 Wavetable 和本地 4096 参数 VST3 宿主测试件，
  用原生事件覆盖首页与末页、筛选、搜索、拖动取消、Inspect 返回和工程未修改检查。
  Home 和 End 只发送一次，逐项确认按键被处理、焦点留在该面板且滚动偏移已到达边界。
  虚拟行需等实际绘制后再检查命中区域。后台采集最多等待四个额外采集周期，仍缺失就失败。
  在末页叠放并最大化 Wavetable，检查底层设备停止绘制，部分露出时恢复，关闭后仍能按 Home 回到首项。
  验证 4096 个同名参数中的首末项能独立布防、筛选及取消，不发出录制请求。
  `--armed` 可查看这两项的已选状态。`--profile` 仅记录刚打开大面板时的绘制耗时与可见控件数，独立于脚本运行总耗时。

## 外部与作者面板的排版

- 以已接受的 `title` 作为字标。窄窗优先保留多页导航。单页不显示只有一个选项的切换条。
  标准宽度下将插槽的开关、混合量和检查入口并入首栏。枚举选单浮在内容上方，打开时不推移控件。
  多组控件沿清单顺序排列，列数不超过各组的 `columns`，不套用内置设备的参数语义。
  宽度允许时相邻组可并列。窄窗中仅当两个选单的所有选项都可容纳时才允许并排。
  含图形的双组面板在小窗中可以切换分组。长标题无法容纳时仍可纵向滚动。
- 单页、单组、单推子的面板有足够高度时显示加大的读数、默认值标记和刻度。
  刻度值使用 descriptor 的线性或对数映射，继续使用原来的拖动和双击复位行为。
  41 根刻度由一块画布绘制，手势命中区域与刻度共享同一轨长。
- `pnpm smoke:oxp-panels` 使用 Release Preview、打包脚本生成的四个本地 OXP 和拖动目标的实际边界，
  检查 Bitwave、Patina、Circuit Drums、Reference Gain 的桌面、笔记本及浅色窄窗。
  逐页比较绑定数量、最长选项、读数与滚动范围。出现分组时真实点击后再核验。
- `pnpm smoke:oxp-edits` 使用隔离的本地 `.oxi` 验证浮层位置、枚举切换、分组、推子、旋钮和撤销。
  保存后重新加载源码，与操作前的独立快照对照，逐项验证目标参数和第二实例的完整设备记录。

## P1：已实现的独立 UI 注册与布局协议

`Project.registerPluginUi(layout: PluginUiManifest): this` 为精确的 pluginId/pluginVersion 注册 GPUI 原生面板，
支持内置与 dylib 插件；同一身份再次注册替换之前的布局。输入和 `registeredPluginUis` getter 均复制，
不修改音乐 revision，不写入 ProjectSnapshot/便携工程/DSP manifest，不创建 DSP 实例。
布局对象可随 npm 包导出，在工程入口显式注册；或直接随 `.oxp` 包内置于 `ui/panel.json`（`oxp.json` `ui.declarative`），由 Document Service 与 Preview 自动提取并合并入 `pluginUis`（用户代码显式 `registerPluginUi` 仍优先覆盖同 ID/版本面板）。静态 TS/JSON import 自动 watch；external npm
包或运行期文件读取需要 `--watch-path`。UI schema 是 `schemas/plugin-ui.schema.json`。

```ts
project.registerPluginUi({
  uiVersion: "1.0",
  pluginId: "oxitone.delay",
  pluginVersion: "1.0.0",
  title: "Echo",
  size: { width: 520, height: 320 },
  pages: [
    {
      id: "main",
      title: "Delay",
      groups: [
        {
          id: "echo",
          title: "Echo",
          columns: 3,
          controls: [
            { kind: "knob", parameter: "timeBeats", label: "Time" },
            { kind: "knob", parameter: "feedback", label: "Feedback" },
          ],
        },
      ],
    },
  ],
});
```

- 固定三层结构 pages → groups → controls；groups 自动换行，columns 指定组内列数，窄窗口减少列数。
  每组使用 6 px 圆角、标题带和细边界，连续旋钮保持等宽列；choice 单独横排，标签在左，
  选项在右并按实际宽度换行，不占一整行旋钮的高度。注册布局保留作者的页面、组与控件标签；
  自动 fallback 使用 descriptor.label，不使用点分 parameter ID 的末段作为控件名称，
  namespace 仅生成可读分组标题。上述均为宿主排版，不变更 UI 1.0 或参数绑定。
  支持 knob、水平 fader、toggle、readout、choice、ADSR envelope 及下述 source 可视化；页面切换/滚动/窗口缩放是显示操作。
  size 指定初次打开时的逻辑尺寸；有效 watch 保留用户调整的窗口尺寸，内容随宽度重新排布。
- 所有控件绑定 **plugin namespace** 中的 descriptor ID；UI 无法覆盖范围/单位/默认值/mapping。
  choice 绑定 enum，值必须有限、整数、唯一且在 descriptor 范围内；未列出的值显示原始值。
  toggle 仅绑定 0/1 enum。ADSR 的 A/D/R 必须是非负 seconds，S 范围在 0…1；
  图为 source 参数的折线示意，固定示意 sustain hold，不宣称复制 DSP 包络曲线。
- 每个 Channel/Bus/Master effect 的 **host namespace** mix/bypass 由宿主固定绘制，不接受布局覆盖，
  在所有标签和滚动位置都可见。Mix 是 0…1 wet 比例，缺省为 1；显示百分比。
  同名插件参数与 host Mix 分开解析。参数从工程代码设置，Preview 无参数 setter。
- 控件为 GPUI 原生向量绘制，跟随 light/dark 语义主题；无 HTML、脚本、下载、图片或任意原生视图入口。
  品牌标题和控件标签可自定义；额外组件、图片资源/字体/自定义着色器留待后续协议扩展。
- 限制：最多 64 registrations / 总计 2 MiB；每布局 256 KiB、8 pages、每页 16 groups、
  每组 32 controls、整布局 256 controls，columns 1…6，标签 64 UTF-16 单位、ID 128。
  禁控制字符、重复 page/group ID、重复注册和未知字段；逻辑 width 440…1200、height 280…900。
  Wire 的可选 `pluginUis` 保留未知 JSON，由 viewer 在控制线程独立校验，避免布局错误拒绝合法音乐。
- 错误码 `PluginUiInvalid` 属于局部 UI 诊断。未知组件/参数、超预算、不兼容版本时，保留相同身份且
  对当前 descriptor 仍合法的最后面板，否则用紧凑自动面板；成功音频图仍可接受。移除合法注册恢复默认面板。
  缺身份/非法注册容器保留兼容旧布局并显示诊断；不同插件身份绝不复用旧布局。
- 控件消费 source/default；自动化用小标记区分，effective/live 读数尚未提供。Inspect 随时访问全部参数，
  包括自定义页面未展示的参数；Assets/Info 保存资源、state、descriptor 和已验证 dylib path/hash。
- Wavetable 默认具备 Oscillators / Tone / Modulation / Curves / Routing 页面，涵盖三振荡器、
  双滤波器、Voice/Output/Sub/Noise、三个 ADSR、四组 LFO 曲线、固定路由深度和 16 槽矩阵。
  曲线只显示当前点数，单周期导入图展示原始源周期，不含变形和带限。Choice 支持 2…32 项。
  振荡器选择器与图标题共享 Pair 和 28 个库的标签。主滤波器 Off 显示平直的 0 dB 响应。
  PCM 图按 position 显示至多 512 个源采样点的窗口，标注提取、粒子或频谱模式。第二相位变形
  与频谱变形显示处理前的波形。矩阵展示 pressure、slide、bend 与三路第二变形深度。
  结构化演奏设置和源点由 TypeScript 或预设提供，预览窗口不写入这些设置。
  example.drums、fixture.gain 在鼓机示例通过公开 TS API 注册自己的面板。全部内置处理器使用下述专用面板；其他插件按 descriptor 紧凑分组。
  Tone 先展示两组滤波与 Sub，再展示混合与输出。Filter 2 关闭时可点击串联、并联或分流路径，
  打开后显示该滤波器的响应和截止频率、共振可拖节点。
  Modulation 把三个包络并排放在上方，下方是 LFO 1/2、四个 Macro 和直连深度。
  Curves 用相同的 DSP 插值绘图。循环把末点接回起点，单次在末点结束。按编号垂直拖动节点，
  或展开 Point values 精调各点。两者写入同一组参数。
  Glide 归入 Voice & output，A/B、FM、Ring 归入 Oscillator mix，避免跨功能混排。
- 面板顶部只保留一层固定声音分页；Inspect 入口展开 Parameters / Assets / Info，返回后保留声音页。
  枚举项默认显示当前值，点击展开可选项，Escape 先收起选项；内置波形/LFO 选择含周期缩略图。
  放大的振荡器图支持横向拖动 Position，下方同名滑条显示位置；使用同一实例配置事务、
  Shift 精调、双击默认值与 Escape 取消。图形仍只反映 source/default/拖动投影，不表示实际输出。
  波表使用非 Pair 音色库或自定义帧时，同一行的 Wave / Morph to 替换为 8 个等距 Position
  缩略图。与主图共享切片计算，按距离高亮相邻位置，点击只提交一次 Position 变更。只读时保留图形。
  Warp Off 隐藏 amount，单声部隐藏 detune/width/phase spread，
  Poly 隐藏 glide。调音/相位、包络曲率按需展开，隐藏项保留源码值并始终可从 Inspect 访问。
  Routing 按原编号显示启用槽位和首个空槽，将 17 个调制源按 LFO、包络、宏与演奏控制分组。
  选定源后同一行可改目标、深度和曲率。Source 改为 Off 隐藏该行，保留其他参数与原始槽号。

新增 source visual controls 同样可由第三方 `registerPluginUi` 布局使用，uiVersion 仍为 1.0：

| kind             | 绑定与图形语义                                                                                                                                                                                                                                                                              |
| ---------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `oscillator`     | wave/morphTo 对应 0…5 的六种内置 cycle；position/phase/spread 是 0…1，unison 为 1…16 enum，detune 为 0…100 cents。可选 bank（0…28）/warpMode（0…3 enum）、warp（0…1）、octave（−4…4 enum）绑定。UI 线程读取共享准备表生成周期图，显示 source/bank 插值及 warp、octave；2D/3D 仅切换堆叠曲线 |
| `subOscillator`  | wave 为 sine/triangle/saw/square/pulse/rounded（0…5 enum），octave −4…4 enum，level 0…1；显示独立 Sub 周期、octave 和幅度                                                                                                                                                                   |
| `filterResponse` | mode 对应 LP/HP/BP enum 0…2，主滤波器可扩展至 3（旁路）。cutoff 为正 Hz，resonance 为 0…1。使用项目采样率和 Q=1/√2+(10−1/√2)r 绘制响应。                                                                                                                                                    |
| `lfoCurve`       | shape 对应 sine/triangle/ramp/square enum 0…3，rate 为正 Hz，phase 为 0…1，显示一个 source 周期及周期秒数                                                                                                                                                                                   |
| `modulation`     | routes 为 1…8 个 `{label, amount}`，amount 绑定现有参数，展示带物理单位的路由深度与双极条                                                                                                                                                                                                   |

以上组件不是任意第三方算法的自动分析器；插件使用它们即声明相同 cycle/filter/LFO
含义。单位/范围/ID 不兼容时走 `PluginUiInvalid` fallback。旧宿主遇到新 kind
同样局部回退，不拒绝音乐。绘图在 UI 线程复用解析式 source cycle/LFO 与 DSP
biquad design，不创建音频实例。波形堆叠不代表 unison 当前 phase，滤波曲线不含
filter envelope/LFO 的瞬时作用；不宣称 effective/live plugin telemetry。

### 同步与工程修改边界

runner 每次新 worker 序列化独立 `pluginUis` 元数据，内容 hash 包括 UI，音乐快照不变。
viewer 自行计算 snapshot（revision 清零）+ assetBaseDir + DSP registrations/hash + policy 的
源内容摘要，不能信任调用者的 hash 跳过验证。同样的音乐源只发布新的 ViewProject，复用 graph、
telemetry、plugin catalog、transport 及音频实例，不 reset 音源/效果器或清空分析历史。
音乐/资源引用/注册内容变化仍走完整 compile 和原子换图。资源与库的实际更新继续要求显式重建、
校验 hash 并重新 authoring；UI 变更不作为重新加载音频资源的隐式请求。

只有 native 接受的快照和局部处理后的布局一起发布；所有窗口观察同一个已接受 Arc。
building、语法错误、runtime exception、执行超时、缺失依赖、native 编译失败时，各窗口显示
Building/Last good 状态，保留最近有效参数、Mix 和布局；恢复后同时更新。页面按稳定 ID 保留，
失效页面回到首个页面；效果器窗口跟随实例身份，owner/slot 随重排更新。关闭窗口不影响音频生命周期。

测试包含共享 TS→JSON→Rust fixture、参数绑定/预算/错误回退、UI-only graph/telemetry 复用、
同 hash 不绕过音乐校验、Mix 更新；实际多窗口 watch 冒烟覆盖语法/runtime/native 拒绝、
坏布局保留上次界面和后续恢复。release 布局基准测控制线程 JSON 解析与校验，不能代表 GPUI
绘制或音频 callback 性能。未锁屏物理输入与独立 NSView companion 仍不由截图替代。

## 内置面板与直接编辑

全部 40 个内置效果器和 7 个音源均有专用分组和可视化。内置图形是宿主已知算法的
原生呈现，不新增第三方 JSON control kind；显式注册的自定义布局仍优先。所有声明
`automation: true` 的插件/音源/宿主参数（含二值开关与多离散枚举）均支持右键（或
Parameters 列表按钮）创建通用自动化片段；二值/枚举参数默认采用阶梯（`step`）曲线，
并在 Automation 编辑器中显示离散状态刻度与自动吸附。

| 处理器                                                          | 图形                                                                                                                                                                                 |
| --------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| EQ、Dynamic EQ、Filter、Nonlinear Filter、Isolator、De-Esser    | 分段/总频响（Dynamic EQ 含静态+最大动态包络与时序；Isolator 含三段 LR4 分频/Kill 与 24 dB/oct 切频；Allpass 绘展开相位，Notch/Allpass 节点控 Q）；非线性含小信号响应                 |
| Resonator、Convolver、Spectral Balancer                         | 调谐模态分布 / IR 湿声带宽 / 目标频谱倾斜角与聚焦频段窗（含低/高频边界节点）                                                                                                         |
| Compressor、Bus Compressor、Gate、Limiter、Maximizer、Compactor | 静态输入/输出与时序示意（Bus Compressor 含并联混合与单/双级释放曲线；Compressor/Limiter 在 `lfoDepth > 0` 时绘制单周期 LFO 闪避曲线）；Gate 标注迟滞区；Maximizer 含 Alt `character` |
| Transient Shaper、Multiband Transient                           | 瞬态/延音参考包络轮廓、分频攻击/延音区域及增益差曲线                                                                                                                                 |
| Multiband、Multiband Dynamics                                   | 三段动态曲线及分频/增益区域                                                                                                                                                          |
| Delay、Reverb、Auto-Pan                                         | 回声/RT60 包络、随节奏周期变化的左右声道调制轨迹                                                                                                                                     |
| Chorus、Flanger、Phaser                                         | 按当前速率、深度和左右相位计算的一周期轨迹                                                                                                                                           |
| Clipper、Saturator、Distortion、Tape、Warmth、Exciter           | 静态整形曲线；Tape 含速率/Head Bump/高频衰减响应，Warmth 含电路轮廓，Exciter 含三段激励区域与天井                                                                                    |
| Bass Enhancer、Bass Contour                                     | 次低频/谐波带通与亚声速高通响应、Push-Pull 轮廓节点与低频单声道聚焦区域                                                                                                              |
| Bitcrush                                                        | 明确标记的 1 kHz 参考信号经采样保持/量化后的阶梯                                                                                                                                     |
| Pitch Shifter、Frequency Shifter                                | 音高映射、带正负号的频率平移                                                                                                                                                         |
| Utility、Spreader、Stereo Imager、Balance                       | M/S 参考圆、三段宽度分频节点与声像/声道矩阵；Balance 含级联一阶全通相位对齐曲线                                                                                                      |
| Wavetable                                                       | 振荡器、Sub、滤波、LFO、包络及调制矩阵                                                                                                                                               |
| Additive                                                        | 64 分音谐波包络/共振峰/梳状响应图、ADSR 与高频阻尼衰减                                                                                                                               |
| Noise                                                           | 色噪声与低切、主滤波器叠加响应，开启 Sweep 后显示对数截止频率与增益轨迹，关闭时显示 Amp 与 Filter ADSR 对比                                                                          |
| Sampler、Multisampler、Slicer                                   | 根音/键位力度区域与包络、slice 触发序列；自动切片显示检测灵敏度                                                                                                                      |
| Drumkit                                                         | 按角色分色且带力度区间的键位映射图、音色倾斜 EQ 与各组混音电平条                                                                                                                     |

图形有坐标/单位，使用初始参数和声明的采样映射，不伪造实际采样波形、频谱、gain
reduction 或 effective 遥测。数据只在参数/接受的工程变化时重新构建，绘制使用缓存的
有界点列。开窗不创建第二个 DSP 实例，不调用 process 或读取音频状态指针。

在 1440 × 920 和 1060 × 720 主窗口的默认尺寸、以及 440 × 540 pt 的面板下，全部 52 款内置设备的首个页面
的原生滚动范围应为零。`pnpm smoke:daw-themes` 补测全部 52 款设备的浅色桌面与深色 440 × 540 pt 窗口，
包括五种分析器的模拟信号。图册和 `pnpm smoke:daw-laptop` 使用实际布局后的 GPUI ScrollHandle
读数，并按当帧字体、字重和控件边界检查旋钮与开关的标题和值能否在单行内显示。
只检查内置布局与默认页面的测试工程。
用户缩小窗口、展开高级控件、切换其他页面或绑定第三方布局时仍允许滚动。
设备窗口与桌面边缘至少相隔 12 pt，外部插件保留自身的尺寸约束。内置设备按可用高度
压缩图表和行距，保留旋钮、数值与节点的字号和命中范围。分频区域的名称避开拖动节点，
区域小到无法容纳文字时省略名称。宽度达到 1024 pt 且高度足够时，EQ 和动态 EQ
并排展示四个频段，动态 EQ 和 Multiband Transient 的 Timing & output 独占底行。
采样器的播放、包络和输出三组参数并排显示。

宽度不足 720 pt 时，内置设备按可用空间用分组按钮切换控件。440 × 540 pt 下有
42 款首页需要切换，共 114 组，其余十款直接展示当前模式的控件。
空间不足以并排摆放三组振荡器，或不足以展示多行参数卡片时，较宽的面板也可固定分组。
1060 × 720 的默认窗口下，Noise、Additive、Drumkit、Dynamic EQ、Multiband Transient
和 Isolator 的每一组均须在切换后完整显示。手动切换回到内容顶部。
点击 EQ、Dynamic EQ 的频段节点或 Noise 的滤波节点
直接显示对应参数，图形位置在拖动时保持稳定。仅切换分组不提交文档操作。
乐器的二级页也按可用空间分组。440 × 540 pt 时共有七个二级页使用 25 个分组，
Routing 在可用宽度内换行。切页回到新页第一组和顶部，关闭选单、清除旧图形选择。
单独执行 `node scripts/smoke/smoke-builtin-panels.mjs --release --resize` 遍历 340 × 180 至 1160 × 772 的
14 种窗口和各个可见分组。检查文字和交互区域的水平边界，按最宽的选项及缩略图校验选择器，
在私有副本上补测参数两端和显示单位转换处的读数，
记录纵向滚动范围，并复核工程版本。窄于 376 pt 的单振荡器列优先保留完整的波形名称，
选单内仍展示波形。中等宽度的矮窗口若会把第三组参数折到图表下方，使用固定分组切换。
Transient Shaper 的检测器高通简写为 Detector HP，Bass Contour 的双极性 Soft / Punch
显示有符号百分比。Inspect 保留原参数名称。
自定义布局保持原分组与顺序。图册工程中每个首页和分组须在默认图形下
显示全部旋钮与读数，滚动范围为零。Dynamic EQ 每个频段显示五个旋钮。

DAW 的 bundled/third-party knob、fader、toggle、choice 共用文档编辑入口；上下拖动旋钮、
左右拖动 fader，Shift 精调，双击恢复 descriptor 默认值。面板内的水平推子（含宿主 Mix）
在按下时按实际有效轨长换算归一化距离，减去两侧留白。Shift 将此后位移的步长缩小到十分之一。
纵向旋钮和波形扫描仍使用 180 pt 相对行程。在未触发边界截断的往返手势中，回到初始位置时
保留原始双精度值，避免对数反算的舍入差改变源码或占用一次撤销。choice 直接选择枚举项。
默认只改当前实例，独立配置窗口保留精确值输入和共享定义范围。窗口级指针 capture
跨越控件边界，Escape、关闭面板和外部文档 revision 取消未提交手势。等待接受时保留
图形投影，拒绝后恢复。重排后仍通过实例的当前使用位置查询配置 site。
所有保存、撤销和重做继续走 Node Document Service；普通 preview 保持只读。

### 图形直接操作与视觉层次

响应图使用更大的坐标区、轻填充、主曲线高亮与有色节点；EQ 四个频段的曲线、节点、
分组和旋钮保持同色，四组随宽度并排、折行或改用固定分组按钮。宽度不足 720 pt 时，多张 source
图按设备实例分页，用标题旁的左右按钮切换；Tape 先显示双卷盘。切换不产生文档操作，
参数分组仍在图下方。图表说明按实际可用宽度保留完整的短语、数值和单位，悬停可见完整说明。
窄窗选中 EQ 或滤波器节点后，节点读数可以占用原图标题的位置。保留频谱开关、翻页与图形位置。
编辑冒烟在按住节点期间核对整行读数与实际显示范围，窗口缩放检查额外覆盖多轴节点。
振荡器分别采用 A/B/C 色，波表视图
提供 12 层 source 切片和当前 position 的高亮填充；Sub 波形幅度跟随声明的 level，
相位、声部数与 octave 以参数读数显示，不推测当前发声状态。

- EQ 节点横向编辑对数频率、纵向编辑增益；Filter/Nonlinear Filter 与声明式 filterResponse
  横向编辑 cutoff、纵向编辑 resonance（Filter `Notch`/`Allpass` 以纵向节点控 Q）。图轴频率映射与响应绘制使用相同的 sampleRate 上限。
- 图中空白处可选取距离最近的节点并拖动；无移动不改值，选中节点在图下显示精确 source 数值。
  EQ 中间频段按 Option/Alt 纵向拖动只改 Q，保留频率与增益。压缩器节点横向改 threshold、
  纵向改 makeup，Option/Alt 只改 knee。传输图显示软拐点、单位斜率参考线与增益差。
  LFO 深度为零时，第二张图用 0 dB 检测器阶跃显示增益平滑器的理论响应。
  两段独立的对数时间轴允许分别拖动 Attack、Release，按一个时间常数定位节点。
  该图不含侧链、检测器或补偿增益，不作实时增益衰减表。
  Compactor 改 threshold/output，Gate 改 threshold，
  Limiter 改 ceiling，Maximizer 横纵改 threshold/ceiling 且 Option/Alt 只改 character。多段处理器分频图提供两个频率节点和三个 band trim 节点。
- 声明式 ADSR 图提供 A/D/S/R 节点和数值条：A/R 横向编辑时间，D 同时编辑 decay 与 sustain，
  S 纵向编辑 sustain；拖动期间时间轴与示意 hold 固定，节点跟随指针。结束手势后自适应缩放，
  右侧保留 Release 拖动空间。hold 仍为明确标注的示意值，图形不表示曲率或 live 包络。
- 每个二维手势包含同一实例的最多两个 plugin 参数。UI 投影与 pending 投影同时覆盖两个参数，
  释放后提交一个 Configuration parameters map，Undo/Redo 作为整体恢复。Shift 降低增量至 1/10，
  双击同时恢复节点所绑定的默认值，Escape/外部 revision 取消整个手势，无移动点击不提交。
  图形绑定保留 descriptor 的范围和 enum 取整；只读 Preview 不可编辑。

Noise 在色噪声和低切叠加后的频响曲线上直接提供 F 节点，横向调节 filter.cutoff，
纵向调节 filter.resonance。主滤波器关闭时移除节点。Sweep & Drift 页复用
filter.cutoff 作为 Start。宽度低于 720 时优先显示
旋钮，图表下移。曲线展示静态参数定义的基础扫频，不含 LFO、随机漂移或实时音频。
主滤波器关闭时仅展示增益轨迹，低切仍可用。

#### 效果器图形和引擎的对应关系

Bitcrush 的 1 kHz 参考信号使用项目采样率和处理器相同的时钟、抖动种子、Drive、Fold、
量化与 Output，显示重建滤波前的阶梯。Exciter 三条强度线各限于对应频段，高频使用实际
一阶低通响应，整形图复用处理器的奇偶谐波曲线。Tape 的静态高频上限按内部二倍采样率限幅。
Chorus 的 Ensemble 绘制全部四个延迟头，Phaser 频率轴覆盖双倍采样下实际可达的扫频范围。
Dynamic EQ 的静态与动态总响应都包含 Output，节点保留单段增益。Nonlinear Filter 的带通
小信号分子含引擎的 `max(k, 0.25)` 补偿。Convolver 反映 20…21 Hz 和 19.8…20 kHz 的旁路渐变。

### 内置实时可视化插件面板（DAW）

5 个内置 passthrough 可视化插件（`oxitone.spectrum`、`oxitone.oscilloscope`、`oxitone.vectorscope`、`oxitone.spectrogram`、`oxitone.loudness`，`1.0.0`）拥有 `920×660` 专用 GPUI 实时分析面板（当未声明自定义面板布局时），直接渲染对应 Channel/Bus insert 位置的 `AudioTap` 立体声采样而不改变音频信号：

- `oxitone.spectrum` 显示 512 点对数频谱、主曲线保持峰值、L/R 与 M/S 模式。默认 Stereo
  逐频点平均 L/R 线性功率，与声谱图一致。首个完整 Hann 窗后按半窗或约 1/30 秒的较短者
  推进，按实际步长对线性功率平滑，峰值取瞬时值，每秒回落 7.5 dB，不低于显示曲线。
  每个对数频带保留带内 FFT 峰值，仅空带插值。Smoothing 同时控制显示频带重叠程度，
  取高斯加权的邻带最大功率，最大时偏离 1/24 倍频程衰减 6 dB，零时关闭时间和频率平滑。
  主声道峰值频率、音名和 dBFS 均取可见频率范围内的原始 FFT。十字线反算倾斜增益。
  冻结时图例对应已采集模式，切换声道或分析长度后重新累计峰值。
- `oxitone.oscilloscope` 显示首末采样点之间的实际时长和振幅，Peak、RMS 和 DC 取自该窗口的原始立体声。
  短窗口逐点绘制，长窗口按物理像素宽度取峰谷，保留首末点，按原始样本时间顺序连接。
  触发查找范围取 50 ms 与显示时长中的较大者，最多使用已有采样。
  悬停读取时间及对应 L/R 或 M/S。触发模式下可拖迟滞上升沿电平，分轨看左声道，其他模式看 Mid。
  自由运行及节拍模式收起触发电平，毫秒和节拍只显示当前有效的时间参数。
- `oxitone.vectorscope` 默认显示以中心为原点的 Lissajous M/S 菱形点云。每对同步 L/R 采样只点亮
  一个纹理像素，不连线、不向邻格扩散。重复命中提高不透明度并逐渐趋向白色，完全静音帧只推进时间。
  Persistence 由 0 到 1 对应最近 1/30 至 8/30 秒，每帧权重按剩余时间比例线性衰减，
  最多保留 65,536 帧。重绘复用当前纹理，收到新采样或改变模式、缩放、余辉、颜色或纹理尺寸时更新。
  仪表按最近 100 ms 的可用原始采样累计功率，独立于绘图设置及 UI 分批。
  相关性为 `Σ(LR) / √(ΣL² · ΣR²)`，宽度为 `100% · √(ΣS² / Σ(M² + S²))`，
  平衡为 `10 log10(ΣR² / ΣL²)`，量程左右各 24 dB。单侧静音时相关性留空，
  双侧静音时全部留空，静音阈值为各声道 RMS −120 dBFS。
- `oxitone.spectrogram` 将 160 列 × 128 个对数频带作为一张 GPUI 纹理提交。
  按已采集帧数每 80 / 40 / 20 ms 形成一列。Stereo 平均左右 FFT 的线性功率，
  Mid 和 Side 分别分析半和与半差。每列用间距不超过半窗的多个 Hann 窗取逐频点最大值，
  防止较慢滚动时漏过短促信号。色标反映带倾斜的显示电平，指针读数为该格的原始 dBFS。
  分析长度、速率、声道或采样率改变后重新积累，空白区无读数。
- `oxitone.loudness`：与导出共用双精度 ITU-R BS.1770-5 K 加权和双门限（见 [导出计量](06-format-and-export.md)），显示 Momentary / Short-term / Integrated LUFS、4× True Peak (dBTP)、Crest 与时序曲线，含 UI 局部 `Reset` 按钮（不触发文档/工程写入）。

分析历史属于同一实例、插件类型与采样率。重新排序保留实例的历史，原槽位或同一 ID 换成另一种分析仪时重新采集。
每个实例单独通知视图。冻结、旁路、暂停时仍清空输入队列，恢复后只采集新信号。
示波器、频谱和声谱图在采集恢复、跳转或队列溢出后从新样本开始组窗，避免跨缺口拼接波形。
重新组窗不清除已完成的频谱读数或声谱图列。
声谱图在分析设置改变或新增一列时通知视图。宿主输出表头继续独立显示通道实际电平。

Lissajous M/S（`mode = 0`）以 `M = (L + R) / 2` 向上、`S = (L − R) / 2` 向左。
满幅边界为 `|M| + |S| = 1`，±L 和 ±R 斜轴端点在四条边的中点。超出显示量程时等比缩小
左右声道至菱形边界，保留方向。XY L/R（`mode = 1`）以 L 向右、R 向上，两轴独立裁切。
响度图按 100 ms 步长显示到最近一次读数的时间差，缺失值处断线。Crest 使用最近已完成的
100 ms 内原始采样峰值与双声道 RMS 的比值，静音时留空。响度和频谱按等间距读数做
保形三次插值，局部极值处斜率为零，填充与描边共用轮廓。密集点直接连接，不改变分析读数。
可拖目标 LUFS 线，或双击复位。超出可见量程时只在边缘标出数值和方向。

宿主栏对 visualizer 显示采样点及 Live / Paused / Frozen 或旁路状态，并隐藏 Chain / Configuration 的 `Insert mix` 控件（保留 `Bypass` 用于切换音频与采样旁通及冻结显示）。修改 visualizer 显示参数或 bypass 通过源码指纹归一化走 UI-only refresh 与实时 `sync_visualizer_taps`，不重建音频图或打断播放。

复用 UI 1.0 的已有绑定，不新增音频回调工作、连续 DSP setter、音频实例或实时遥测协议。
`smoke-builtin-panels.mjs --edit-graph` 通过模拟输出和原生指针事件验证 EQ、Filter、ADSR、
Compressor、Delay、Reverb、Oscilloscope 和 Loudness 的投影、单 revision、实例隔离、整体撤销/重做、取消、
默认值恢复与保存后重开，包括从图面选择节点和 Option/Alt 修改 Q/knee 时其他轴不变。
`--edit-graph --light --narrow --only=tape` 验证三张图的来回切换不改 revision，并在返回后
拖动 Wow 和 Flutter、Shift 微调、保存重开。`--edit-synth` 检查选择波表后与 Pair 旋钮对齐，
点击缩略图仅改变当前实例一次，Undo 恢复连续位置。
`--edit-panel` 检查 Wavetable 切页、第二滤波器、曲线节点、添加与撤销调制路由，以及
Saturator 和 Clipper 的直切与弹出选单，以及 Pitch Shifter 的三种模式、切换时的参数可见性与
隐藏参数的持久化。`--edit-graph` 和 `--edit-panel` 都在打开 DAW 前独立求值工程，保存后再次打开源码，
核对第一实例的指定参数确实发生变化、第二实例的完整设备记录与编辑前一致。

停止播放时，未操作的内置面板可复用 GPUI 的布局和绘制结果。参数、工程、外观、窗口尺寸及
电平变化均须使显示保持同步。无实时显示的外部声明式面板可以在播放时继续复用，
检查页、激活的拖动、小窗选择器、VST3 控制器和外部实时视图除外。播放中的内置设备
可复用静态响应和振荡器背景。没有输出表或动态曲线的紧凑面板以及内置分析器可在两次数据更新间复用整块视图。
分析器的播放和暂停切换必须更新状态。隐藏表头且没有指针表或电子管时跳过额外的电平计算。
同一帧仅保留整块面板或内部静态图层其中一层，
以免切换 Mixer、钢琴卷帘及键盘焦点后重放过期的 GPUI 命中区和文字位置。
普通单参数控件直接借用绑定 ID，只有多参数图形和完整布局校验需要列出全部绑定。
信号、表头、扫频点、
选中波形与拖动目标独立绘制。波表每个振荡器只持有当前音色的一组切片、缩略图和选中周期。
拖动只投影当前实例实际改动的参数，取消时恢复原值与显式标记。工程切换丢弃旧投影。
声谱图仅保留当前历史对应的图像，新增分析列或更改标尺、频率映射、倾斜和配色时重新生成。

Delay 按引擎时间优先级只显示当前生效的时间旋钮：显式 `timeSeconds` 使用秒数，
否则使用 `timeBeats`。时间单位由源配置决定；Inspect 保留全部参数。图形不把
未暴露的实际 IR、onset markers 或 DSP 运行态猜测为信号数据。专用图形只用于
bundled library 的准确 1.0.0 版本，外部库即使使用相同名称也不会套用这些算法。

## P2：独立版本的原生 UI C ABI（macOS-first）

建议入口 `oxitone_plugin_ui_entry_v1`，UI ABI 与 audio ABI 独立协商；该 symbol 目前不加载、不调用。
优先独立 `lib<plugin>_ui.dylib`，DSP dylib 的 audio entry 不变。宿主按显式注册路径/hash/签名策略验证 UI library，平台包与 DSP 包一起分发，不能静默放宽 `signed-only`。

每个入口/host 表都以 `abi_major, abi_minor, struct_size` 开头，仅传固定宽度整数、计数字节切片、C 函数指针及 opaque UI handle。初始接口职责：

| 操作                                     | 所有权与线程                                                                                            |
| ---------------------------------------- | ------------------------------------------------------------------------------------------------------- |
| query capabilities / size                | 主 UI 线程；协商 `macos-nsview`、只读模式、主题和尺寸支持；无 DSP 实例                                  |
| create                                   | 主 UI 线程；独立 UI 实例接收复制的插件身份、slot key、graph generation 和只读上下文                     |
| attach                                   | 宿主创建窗口及原生容器 NSView，插件附加自己的 NSView；parent 为借用对象，不得销毁宿主窗口               |
| update snapshot                          | 主 UI 线程；版本化、带 revision/generation 的有界 source/default 数据；调用期借用，插件要持久保存则复制 |
| resize / scale / appearance / visibility | 宿主传逻辑 points、backing scale、语义主题及可见性；插件不能同步进入嵌套窗口事件循环                    |
| detach / destroy                         | 主 UI 线程；先移除子视图、取消回调/异步任务，再销毁 UI handle；最后释放该 UI library 引用               |

GPUI 继续拥有窗口、自绘标题区和交通灯。原生内容在独立的 AppKit 容器中承载，不把外部 NSView 误当 GPUI element；输入焦点、IME、Tab、Escape/⌘W、缩放和窗口关闭须有原型验收。

UI host 表不提供音频实例指针、render graph 指针、process/reset 调用或任意参数 setter。
通用能力只有按已声明 ID 订阅快照、请求合法显示尺寸和日志/诊断（非实时线程）。UI 写请求在 Preview 一律拒绝；未来若有可编辑产品，必须另行定义代码/authoring 的回写契约，不能绕过“代码为事实来源”。

graph swap 后 slot key 仍是显示地址，generation 必须更新；旧 generation 的回调/数据丢弃。
UI library 活期与 DSP library 活期相互独立，禁止因窗口关闭释放仍在播放的 DSP；也禁止为显示而创建第二个 DSP 实例。UI 关闭不停止 transport，主窗口退出必须回收全部 UI。

版本不兼容、缺失 symbol、初始化失败或 UI 资源错误：显示局部诊断并回退通用详情，保持合法音频图。
同进程 native UI 的野指针、阻塞和崩溃无法靠 C ABI 验证隔离；P2 不能宣称具备崩溃隔离或超时抢占。若发布要求第三方 UI 故障不影响音频，应另设 UI helper 进程与 IPC/surface 协议门禁。

## P3：可选实时参数/专属可视化反馈

- 先定义版本化 `PluginUiSnapshot`，每包带 engine/session、slot、graph generation、audible frame、序号和 drops。只有同代数据能进入当前窗口。
- effective 参数必须来自 Rust 引擎实际合并 host/automation、mapping 后的值；若要承诺平滑后数值，插件必须明确提供对应遥测，不能在 UI 用 source AST 猜测。
- prepare 期建立固定容量 ring/atomic 和订阅表；worker/audio 只写有界数值，无 allocation、锁、日志、JSON、N-API 或 UI 函数调用。控制/UI 线程节流读取并组装快照；满队列丢新可视化帧并计数。
- meter、频谱、包络、波表/鼓机状态使用可协商数据类型与预算。FFT/绘制在 UI/分析线程；窗口最小化或关闭后停止非必要采集。
- 图替换、参数表变化与插件故障使对应反馈失效，不能显示旧值为当前值。

## 分阶段出口

1. **P1**：TS/Rust/schema round-trip；未知 ID/预算/未知组件/旧宿主 fallback；内置 Wavetable 与真实 example.drums、fixture.gain 的声明式面板；双主题、多窗口、watch、只读约束和布局基准。
2. **P2**：公开 UI C header + C/Rust companion fixtures；动态库真实加载、ABI prefix/minor、主题/DPI/resize/焦点/IME、关闭再开、换图/移除、先销毁视图后卸载库；失败不换音频图；未锁屏 AppKit 实机验收。
3. **P3**：frame/generation/乱序/drops 测试，source/default/effective 区分；关闭窗口停止订阅；音频 PCM parity、allocation/free=0、开启多个 UI 的 worker 和真实 callback p95/p99/xrun 长测。

当前交付 P0/P1 的向量组件范围；P2/P3、图片资源扩展、第三方 UI 隔离及正式签名分发仍未完成。
