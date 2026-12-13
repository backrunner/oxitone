# 多格式工程导入器（`oxitone-importers`）与原生 Rust CLI（`oxitone-cli`）

本文定义纯 Rust 多格式工程导入器 `crates/importers` 与原生 Rust CLI `crates/cli` 的契约、模块边界、安全约束及验证要求。

## 1. 架构定位与许可证边界

- **`oxitone-importers`（`crates/importers`，`MPL-2.0`）**：独立的纯 Rust 多格式 DAW 工程导入 crate，提供可扩展的 `ProjectImporter` trait 与 `ImporterRegistry`（支持按格式 ID 显式指定或按扩展名/文件头魔数自动探测），当前内置 FL Studio（`flp`：`.flp` 与 FL Zipped Loop Package `.zip`），后续可无破坏并列接入 `.dawproject`、`.als` 等格式。
- **Clean-Room 合规**：解析器以 `MPL-2.0` 净室自研，不依赖任何 GPL/AGPL 解析库，不向仓库提交任何受版权保护的商业 `.flp` 文件、FL Studio 音频素材或预设。测试一律使用程序生成的合成二进制 fixture。
- **不进入实时路径**：所有文件解析、ZIP 解压、采样发布、TS 代码生成与离线编译校验均发生在控制/CLI 线程，绝不打开系统音频输出设备。

## 2. 数据流与模块边界

```text
.flp / .zip ──► ProjectImporter (container + parser)
            ──► format-agnostic IR (ir::ImportedProject)
            ──► Oxitone Mapper (samples / mixer DAG / Pattern.parts / playlist / automation)
            ──► Emitter (editable TS project 和/或 portable oxitone.project.json + import-report.json)
            ──► Offline Verify (oxitone::Engine::compile_with_options, 无音频设备)
```

### FLP → Oxitone 核心映射规则

- **容器与安全预算**：
  - `.flp` 强制校验 `FLhd`（length = 6，PPQ > 0）与 `FLdt` 边界；最大文件 64 MiB、最大事件 2,000,000、LEB128 varint 上限 5 字节；超限报 `BudgetExceeded`，损坏报 `InvalidProject`。
  - `.zip` 读取器基于 `flate2` + `crc32fast`（支持 Store / Deflate），校验 CRC-32 与声明解压长度，拒绝绝对路径、`..` 路径穿越、符号链接以及超限解压（单条目 64 MiB、总计 256 MiB、最多 4,096 条目）。
- **时间与拍号**：PPQ tick 转为约分有理数 `Beat`；TS 输出对循环小数（如三连音）保留精确分数表达式（如 `1 / 3`），BPM 夹紧至 `20..=999` 并记录 `FLP_TEMPO_CLAMPED`，非合法拍号退回 `4/4` 并记录 `FLP_TIME_SIG_UNSUPPORTED`。
- **Channel Rack 与 Pattern**：
  - 单通道 FL Pattern 映射为 leaf `Pattern`；多通道 FL Pattern 映射为 Oxitone Composite `Pattern`（`PatternSpec.parts`，1–256 声部）。同一 Playlist Track 上若混放不同 Channel 的单通道 leaf Pattern，自动提升为单声部 Composite Pattern 以保证精确逐片段路由。
  - Piano Roll 24-byte 记录与旧版 Step Sequencer 位图均参与解码；FL Slide/Porta 与每音符 ModX/ModY/Pan/FinePitch 写入诊断告警/信息，不静默丢弃。
  - Sampler 通道按优先级（ZIP 内嵌 → 本地路径 → `--samples-dir` → 源目录）查找采样并经 `oxitone_samples::cache_sample` 内容寻址发布到 `assets/<sha256>.wav`，无绝对路径泄漏；缺失采样或未映射合成器回退为占位 `wavetable()` 并记录诊断。
  - 若工程 Playlist 为空但包含非空 Pattern，自动在默认 Track 放置首个非空 Pattern（`IMPORT_PATTERN_MODE_FALLBACK`），保证产物可立即试听/离线渲染。
- **Mixer 与 Sidechain**：
  - 默认裁剪未被引用的空 Insert（可用 `--keep-empty-mixer` 保留）。
  - 到 Master 的路由写入 `masterSendRatio`；到其他 Insert 且发送量为 0 的 FL Sidechain 路由映射为 `{ sidechain: true, ratio: 1 }`（Oxitone `sidechain: true` 已隔离音频求和，`ratio` 为检测器增益）。
  - 对非 Master Send/Sidechain 边执行 3 色 DFS 环检测，确定性断开回边并记录 `IMPORT_MIXER_CYCLE_BROKEN`。
- **Playlist Automation**：
  - 全部映射为 Playlist `AutomationLane` + `AutomationClip`；FL Hold/Linear/Smooth/Tension 映射为 `step`/`linear`/`smooth`/单调 `bezier`。
  - Tempo 自动化自动裁切重叠的有效 Playlist clip 以满足 `TempoAutomationConflict` 约束并记录 `IMPORT_TEMPO_OVERLAP_TRIMMED`。
- **可编辑 TS 工程产出（`--format ts`）**：
  - 生成 `oxitone.json`、`import-report.json`、`assets/<sha256>.wav`、`src/song.ts`、`src/mix.ts`、`src/channels.ts`、`src/patterns/*.ts`、`src/arrangement.ts` 与 `src/automation.ts`。
  - 源码不注入任何实体 ID、UUID 注释或绑定装饰器，可直接由 `oxitone daw` 打开编辑或由 `oxitone render` 渲染。

## 3. 原生 Rust CLI（`crates/cli`，二进制 `oxitone`）

`crates/cli` 提供原生 `oxitone` 可执行文件，零 JS 启动开销直跑纯 Rust 命令，同时对依赖 TypeScript AST 双向写回与 `esbuild` 求值的 Source-DAW 命令保持无缝兼容：

| 命令                                                                                                                          | 执行层                          | 说明                                                                                                                                                                                          |
| ----------------------------------------------------------------------------------------------------------------------------- | ------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `--version` / `--help`                                                                                                        | 原生 Rust                       | 版本与帮助输出（交互式终端非阻塞读取 `~/.cache/oxitone/update-check.json` 提示可用更新）                                                                                                      |
| `import [flp\|auto] <in> -o <dir>` / `import --list-formats`                                                                  | 原生 Rust (`oxitone-importers`) | 多格式导入 + 离线 `compile` 自检                                                                                                                                                              |
| `render <snapshot\|dir> <output> [...]`                                                                                       | 原生 Rust (`oxitone`)           | 离线多格式音频导出（WAV/FLAC/MP3/OGG/M4A/AAC）                                                                                                                                                |
| `export-midi <snapshot\|dir> <mid>`                                                                                           | 原生 Rust (`oxitone`)           | 确定性 SMF Type 1 导出                                                                                                                                                                        |
| `doctor [--project <path>]`                                                                                                   | 原生 Rust (`oxitone`)           | 协议版本、安装渠道、全组件（CLI/Document Service/Preview.app/VST3 Host）版本漂移、工程兼容与输出设备查询                                                                                      |
| `oxp <inspect\|verify\|convert\|list\|typegen>`                                                                               | 原生 Rust (`oxitone-oxp`)       | OXP 1.0 查验、转换、发现与 `.d.ts` 生成                                                                                                                                                       |
| `upgrade` / `project <check\|upgrade>` / `daw` / `preview` / `build` / `inspect` / `soundpacks` / `oxp <init\|pack\|install>` | 委托 `@oxitone/cli`             | 按安装渠道（`homebrew`/`npm`/`standalone`）升级与回滚、工程显式升级，以及 Source-DAW Document Service（支持包内 `cli/dist/index.js` 自动定位与 `OXITONE_TS_CLI` / `OXITONE_JS_RUNTIME` 覆盖） |

- `crates/napi` 同步暴露 `importProject` / `listImportFormats`，使 Node/Bun/Deno 下的 `@oxitone/cli` 同样直接调用同一套 Rust `oxitone-importers` 实现。
- `pnpm build:cli` 构建 Release 原生二进制；`pnpm install:cli` 优先链接已构建的原生 Rust `oxitone` 二进制（`--js` 可强制回退 JS 入口）。

## 4. 新工程与离线导出

- Rust 与 npm 入口的无参数调用及 `-h` / `--help` 显示分组帮助与首个导出示例，成功退出。
- `oxitone init [directory]` 委托 TS CLI，默认当前目录。仅创建新目录或使用空目录（允许已有 .git），拒绝目标符号链接和覆盖，保留已有文件和恢复日志。生成 `oxitone.json`、`src/song.ts`、`package.json`、`tsconfig.json` 与 `.gitignore`。不联网安装。CLI 内置 SDK 可直接打开工程或渲染，安装包后可用本地脚本和类型。
- 独立工程另生成 `pnpm-workspace.yaml`，显式禁用 esbuild 安装脚本，使用随平台包安装的二进制。上级目录已有 pnpm 工作区时沿用其策略，不生成嵌套工作区，也不写入父级文件。
- `render` / `export-midi` 接受显式 .ts、.mts、.tsx、.js、.mjs 入口。只运行可信源码。Rust 将这些输入委托给 TS CLI，沿用 Preview 独立进程、SDK 兼容性检查与插件注册，使用 Rust 离线导出，用户日志与 stdout 的 JSON 结果分离。目录和 JSON 继续走原来的便携工程或快照加载路径，不隐式执行目录内的脚本。
