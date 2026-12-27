# 工程化与模块边界

适用于手写 TypeScript、Rust、UI、脚本和测试。新增功能与重构遵循相同标准。

## 文件与职责

- 一份文件负责一个可命名的职责。目标 150–250 行；接近 300 行时拆分，避免继续向大文件
  追加新职责。行数按格式化后的源码计算，不通过压缩表达式、删除合理空行规避。
- 一个函数同时处理多个职责，即使文件较短，也应按数据流拆分。布局组合模块只组织子模块，
  不同时承担事件算法、IPC、平台生命周期和绘制细节。
- UI 分为语义主题、通用控件、区域布局、手势状态、坐标/变换算法、绘制与平台适配。
  控件接收明确输入并发出语义动作；源码写回仍经 Document Service，音频所有权不变。
- 按领域和职责命名，例如 `piano_feedback`、`note_transform`、`document_controls`；不使用
  `utils`、`helpers2`、`part1` 等无法解释边界的容器。模块数不是目标，不为几行转发拆文件。
- 默认保持模块私有，只暴露组合层需要的接口。避免循环依赖、跨层修改内部状态，以及为拆分
  新建全局单例或第二份事实来源。Rust 可为同一 UI 类型分职责实现方法，公共协议不能随文件移动改变。

## 测试与例外

- 测试与负责行为的模块对应，目录上与生产源码隔离：Rust 单元测试置于对应 crate/app 的 `tests/unit/`（按 `src/` 相对层级镜像，由所属模块以 `#[cfg(test)] #[path = "..."]` 挂载，`src/` 内不保留测试文件与内联测试模块体），集成测试置于 `tests/` 顶层；TypeScript 测试置于各包/示例的 `test/` 并按领域子目录分组。大测试文件按场景拆分。纯坐标/变换测试不启动窗口，UI smoke
  验证真实布局和事件通路，音频测试仅使用模拟输出或离线渲染。
- 生成的 binding/schema、静态 golden 数据不受行数目标约束，不手工修改生成文件。
  手写协议声明或不可分割的算法需要超过约 300 行时，在变更记录说明具体原因及边界；
  这是工程判断要求，不额外引入用户批准流程。
- 修改已有超长文件时，优先抽取本次涉及的独立职责；不借机重写无关模块。
- Review 核对格式化后行数、依赖方向、接口可见性及行为是否保持。纯移动不需要重复制造测试，
  运行已有针对性测试；行为变化补回归测试，并完成仓库规定的 lint/typecheck/Rust 检查和基准。

Preview 源码按功能组织为多级模块：`app/`（应用壳层、标题栏、菜单、状态栏、快捷键与命令面板 `app/palette/`）、`engine/`（IPC、运行时、模型、分析与协议）、`ui/`（设计令牌 `ui/tokens.rs`、主题颜色 `ui/theme.rs`、通用控件 `ui/controls.rs`、面板框架 `ui/panel.rs`、圆角区域 `ui/island.rs`、通知卡片 `ui/notice.rs` 与 `ui/paint_layer.rs`）、`workspace/`（含 `workspace/windows/` 窗口管理）、`document/`（含 `document/code/` 与 `document/configuration/`）、`transport/`（含 `transport/timeline_grid.rs`）、`browser/`、`playlist/`（标尺 `playlist/ruler.rs`、视口裁剪 `playlist/visible.rs`、几何缓存 `playlist/cache.rs`）、`pattern/`（预览几何 `pattern/preview.rs` 与缩略图 `pattern/thumbnail.rs`）、`piano/`（含 `piano/paint/` 与 `piano/notes/`）、`automation/`、`mixer/`（通道条与看板 `mixer/strip/`、侧栏检视器 `mixer/inspector/`、编辑/自动化/拖入 `mixer/editing/`、插件链 `mixer/inserts/` 与 `mixer/chain/`、以及路由视图 `mixer/routing/`）、`plugin/`（含 `plugin/controls/`、`plugin/layout/`、`plugin/library/`、`plugin/panel/`、`plugin/plot/` 与设备外观 `plugin/skin/`）、`vst3/`、`generator/`、`export/`、`visualizer/` 与 `capture/`（含 `daw/`、`editing/`、`mixer/`、`plugins/`）。手写 UI 使用令牌而非一次性字号与圆角；标题栏、原生窗口拖动、播放控件与菜单命令分别独立。

其他跨层大型目录保持一致的多级领域划分：

- Rust：`crates/mixer/src/` 按 `runtime/`、`bus/`（含 `insert/`、`route/`、`process/`）与 `effects/`（按 `common/`、`dynamics/`、`filter/`、`color/`、`modulation/`、`space/`、`utility/` 组织）分层；`crates/vst3-host/src/` 按 `wire/`、`host/`、`stream/`、`control/`、`edit/`、`editor/` 组织；`crates/render/src/build/` 集中图构建模块；各 crate 与 `apps/preview` 的单元测试统一隔离至 `tests/unit/`。
- TypeScript 与测试：`packages/cli/src/inspection/` 集中音频检视命令与 worker；`packages/cli/test/`、`packages/core/test/`、`packages/protocol/test/`、`packages/native/test/`、`packages/vst3/test/`、`packages/mcp/test/`、`packages/soundpacks/test/` 与 `examples/after-the-horizon/test/` 按领域子目录和职责拆分。
- 示例与脚本：主推示例 `examples/after-the-horizon/` 独立于 `examples/drum-machine/`，通过根目录 `oxitone.json` 声明入口 `src/song.ts`、`sourceRoots: ["src"]` 与 `exclude: ["src/export"]`，源码按 `score/`、`instruments/`、`mix/`、`automation/`、`export/` 分层；`examples/drum-machine/src/` 按 `score/`、`plugins/`、`preview/`、`export/` 分层；`scripts/` 根目录仅保留构建/安装入口，其余按 `soundpacks/`、`smoke/`、`vst3/` 分组。

## 乐器与预设目录

| 职责                         | 路径                                                                                        |
| ---------------------------- | ------------------------------------------------------------------------------------------- |
| 乐器参数、包络和状态校验     | `packages/protocol/src/authoring/instruments/`                                              |
| 乐器构建与出厂预设           | `packages/core/src/instruments/{wavetable,additive,noise,sampling}/`                        |
| 通用预设读写和应用           | `packages/core/src/presets/`                                                                |
| 实时合成与采样播放           | `crates/instruments/src/`                                                                   |
| 离线试听、使用文档与验证脚本 | `examples/offline/src/instruments/`、`examples/offline/docs/`、`scripts/smoke/instruments/` |

Core 的每个合成器用 `instrument.ts` 构建参数，`catalog.ts` 汇集音色，`effects.ts` 定义插入效果，`presets.ts` 负责查询和创建预设。波表音色按基础音色、流派、声部和俱乐部扩展分在 `essentials/`、`genres/`、`roles/`、`club/`。`packages.ts` 负责音色包归属和筛选，目录移动应保持预设 ID、顺序和公开导出稳定。

Rust 波表引擎在 `wavetable/` 下分为 `banks/`（波形与工厂表）、`audio/`（音频分析和重合成）、`modulation/`（曲线与矩阵）、`instance/`（事件、演奏控制和块处理）与 `voice/`（单声部振荡、滤波与渲染）。普通子模块用 Rust 的目录解析，跨目录挂接单元测试时才使用 `#[path]`。
