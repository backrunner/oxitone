# Plugin UI：通用详情、声明式界面与原生扩展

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

## 选择：先提供由 GPUI 渲染的声明式 UI，再提供可选原生 UI

| 形式                    | 提供方                            | 优点                                                      | 代价 / 适用范围                                 |
| ----------------------- | --------------------------------- | --------------------------------------------------------- | ----------------------------------------------- |
| 通用详情（当前）        | 宿主按 descriptor 生成            | 所有内置与 dylib 插件立即可查看                           | 不表达插件自己的视觉结构                        |
| 声明式 UI（P1，已实现） | npm 插件包导出版本化 TS/JSON 布局 | 自定义布局/标题、统一主题和文档事务；不执行第三方 UI 代码 | 受宿主向量组件集合约束                          |
| 原生 UI（P2，可选）     | 插件包附带 UI companion dylib     | 插件可提供自己的 AppKit/Metal 视图                        | 平台专用；同进程原生代码故障可能拖垮整个 viewer |

GPUI 是宿主窗口和声明式组件的渲染层，不把 GPUI/Rust trait 或 Entity 通过 dylib ABI 暴露。
不要求插件作者与宿主使用同一 Rust 编译器或 GPUI git revision，也不要求提供浏览器/JavaScript UI。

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
  四个 Macro 位于 Modulation 页顶部，后接 Amplitude/Filter envelope。
  Glide 归入 Voice & output，A/B、FM、Ring 归入 Oscillator mix，避免跨功能混排。
- 面板顶部只保留一层固定声音分页；Inspect 入口展开 Parameters / Assets / Info，返回后保留声音页。
  枚举项默认显示当前值，点击展开可选项，Escape 先收起选项；内置波形/LFO 选择含周期缩略图。
  放大的振荡器图支持横向拖动 Position，下方同名滑条显示位置；使用同一实例配置事务、
  Shift 精调、双击默认值与 Escape 取消。图形仍只反映 source/default/拖动投影，不表示实际输出。
  波表 Bank 非 Pair 时隐藏 Wave / Morph to；Warp Off 隐藏 amount，单声部隐藏 detune/width/phase spread，
  Poly 隐藏 glide。调音/相位、包络曲率按需展开，隐藏项保留源码值并始终可从 Inspect 访问。
  Routing 仅显示启用槽位及首个空槽，选定 source 后展开目标与深度，保留原有槽位身份。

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

DAW 的 bundled/third-party knob、fader、toggle、choice 共用文档编辑入口；上下拖动旋钮、
左右拖动 fader，Shift 精调，双击恢复 descriptor 默认值；choice 直接选择枚举项。
默认只改当前实例，独立配置窗口保留精确值输入和共享定义范围。窗口级指针 capture
跨越控件边界，Escape、关闭面板和外部文档 revision 取消未提交手势。等待接受时保留
图形投影，拒绝后恢复。重排后仍通过实例的当前使用位置查询配置 site。
所有保存、撤销和重做继续走 Node Document Service；普通 preview 保持只读。

### 图形直接操作与视觉层次

响应图使用更大的坐标区、轻填充、主曲线高亮与有色节点；EQ 四个频段的曲线、节点、
分组和旋钮保持同色，宽窗四组并排，窄窗折行。双振荡器分别采用 A/B 色，波表视图
提供 12 层 source 切片和当前 position 的高亮填充；Sub 波形幅度跟随声明的 level，
相位、声部数与 octave 以参数读数显示，不推测当前发声状态。

- EQ 节点横向编辑对数频率、纵向编辑增益；Filter/Nonlinear Filter 与声明式 filterResponse
  横向编辑 cutoff、纵向编辑 resonance（Filter `Notch`/`Allpass` 以纵向节点控 Q）。图轴频率映射与响应绘制使用相同的 sampleRate 上限。
- 图中空白处可选取距离最近的节点并拖动；无移动不改值，选中节点在图下显示精确 source 数值。
  EQ 中间频段按 Option/Alt 纵向拖动只改 Q，保留频率与增益。压缩器节点横向改 threshold、
  纵向改 makeup，Option/Alt 只改 knee；Compactor 改 threshold/output，Gate 改 threshold，
  Limiter 改 ceiling，Maximizer 横纵改 threshold/ceiling 且 Option/Alt 只改 character。多段处理器分频图提供两个频率节点和三个 band trim 节点。
- 声明式 ADSR 图提供 A/D/S/R 节点和数值条：A/R 横向编辑时间，D 同时编辑 decay 与 sustain，
  S 纵向编辑 sustain；拖动期间时间轴与示意 hold 固定，节点跟随指针。结束手势后自适应缩放，
  右侧保留 Release 拖动空间。hold 仍为明确标注的示意值，图形不表示曲率或 live 包络。
- 每个二维手势包含同一实例的最多两个 plugin 参数。UI 投影与 pending 投影同时覆盖两个参数，
  释放后提交一个 Configuration parameters map，Undo/Redo 作为整体恢复。Shift 降低增量至 1/10，
  双击同时恢复节点所绑定的默认值，Escape/外部 revision 取消整个手势，无移动点击不提交。
  图形绑定保留 descriptor 的范围和 enum 取整；只读 Preview 不可编辑。

Noise 的 Sweep & Drift 页复用 filter.cutoff 作为 Start。宽度低于 720 时优先显示
旋钮，图表下移。曲线展示静态参数定义的基础扫频，不含 LFO、随机漂移或实时音频。
主滤波器关闭时仅展示增益轨迹，低切仍可用。

### 内置实时可视化插件面板（DAW）

5 个内置 passthrough 可视化插件（`oxitone.spectrum`、`oxitone.oscilloscope`、`oxitone.vectorscope`、`oxitone.spectrogram`、`oxitone.loudness`，`1.0.0`）拥有 `920×660` 专用 GPUI 实时分析面板（当未声明自定义面板布局时），直接渲染对应 Channel/Bus insert 位置的 `AudioTap` 立体声采样而不改变音频信号：

- `oxitone.spectrum`：Hann 窗对数频率 FFT 频谱、Peak Hold、L/R 与 M/S 模式、指针频率/音高/dB 十字线。
- `oxitone.oscilloscope`：带迟滞上升沿触发/自由运行/节拍同步的实时波形示波器、超长窗峰谷包络抽取、Peak/RMS/DC 读数。
- `oxitone.vectorscope`：Polar M/S 测角仪与 Lissajous L/R 立体声相位轨迹、Phase Correlation / Stereo Width / L/R Balance 实时仪。
- `oxitone.spectrogram`：滚动二维时间 × 对数频率瀑布热图（Magma / Cyan / Mono 调色与倾斜/底噪调节）。
- `oxitone.loudness`：与导出共用双精度 ITU-R BS.1770-5 K 加权和双门限（见 [导出计量](06-format-and-export.md)），显示 Momentary / Short-term / Integrated LUFS、4× True Peak (dBTP)、Crest 与时序曲线，含 UI 局部 `Reset` 按钮（不触发文档/工程写入）。

宿主栏对 visualizer 显示 `Audio passthrough · 0 latency`，并隐藏 Chain / Configuration 的 `Insert mix` 控件（保留 `Bypass` 用于切换音频与采样旁通及冻结显示）。修改 visualizer 显示参数或 bypass 通过源码指纹归一化走 UI-only refresh 与实时 `sync_visualizer_taps`，不重建音频图或打断播放。

复用 UI 1.0 的已有绑定，不新增音频回调工作、连续 DSP setter、音频实例或实时遥测协议。
`smoke-builtin-panels.mjs --edit-graph` 通过模拟输出和原生指针事件验证 EQ、Filter、ADSR、
Compressor 的二维投影、单 revision、实例隔离、整体撤销/重做、取消、默认值恢复与保存后重开，
包括从图面选择节点和 Option/Alt 修改 Q/knee 时其他轴不变。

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
