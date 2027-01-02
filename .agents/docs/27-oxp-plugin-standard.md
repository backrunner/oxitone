# OXP 1.0 插件标准与 Plugin ABI 1.0 规范

本文定义 Oxitone 统一的 **Plugin ABI 1.0** 与 **OXP 1.0（Oxitone Plugin）** 独立分发规范，实现宿主主程序与音源/效果器/可视化插件的彻底解耦，并保持 `DAW <=> Code` 双向同步无缝工作。

## 1. 设计原则

1. **所有插件共享同一接口标准**：全部 52 个第一方内置插件（7 音源 + 40 效果器 + 5 可视化插件）与第三方插件均遵循同一 ABI 1.0 契约；渲染编译器不再对 `oxitone.*` ID 做特殊分支，`crates/oxp-builtin` 可将任意单个内置插件独立编译为导出 `oxitone_plugin_entry_v1` 的单插件动态库。
2. **一插件一 `.oxp`**：每个 `.oxp` 包（固实二进制或解包目录）仅包含一个独立插件（及其跨架构目标二进制、可选声明式 UI、自动生成的 `.d.ts` 类型、预设与资源）。
3. **双形态同构容器**：开发者可按场景自由选择产出：
   - **固实二进制（`solid`，`OXP1` 自定义容器）**：单文件分发，支持 `Store`（可选 4 KiB 页对齐）与 `DeflateRaw` 压缩，零额外外部压缩库依赖，O(1) 扫描 Entry 0 读取 `oxp.json`，带 Header CRC32、TOC CRC32、单条目 SHA-256 与全包 Footer SHA-256。
   - **解包目录包（`bundle`，`*.oxp/`）**：与 `OXP1` 内部逻辑路径完全同构的目录树，便于开发期快速迭代、macOS 原生代码签名与版本控制；内容摘要为排序 `<relpath>:<sha256>\n` 的规范 SHA-256。
4. **Node.js 式项目内 + 全局插件体系**：在项目根 `oxitone.json` 的 `plugins` 段声明依赖（`scope: "auto" | "project" | "global"`、SemVer 范围、可选 `sha256` 及逐目标哈希锁），项目内目录优先于全局目录（`OXITONE_PLUGINS_DIR` 与 OS 标准插件目录），`auto` 模式下项目包自动覆盖全局包。
5. **干净的 `DAW <=> Code` 双向同步**：用户 `.ts` 源码只保留声明式插件引用与参数配置，不写入 `.dylib`/`.so`/`.dll`/`.oxp` 路径或巨型 inline manifest；DAW 分配 `.oxp` 插件时在同一 Document Service 事务中原子更新 `song.ts` 与 `oxitone.json`（共享 Undo/Redo/Save 与冲突恢复），并通过 `oxitone oxp typegen` 生成 `.oxitone/plugins.d.ts` 提供完整 IDE 补全。

## 2. Plugin ABI 1.0 (`include/oxitone_plugin.h`)

权威 C 声明见 [`include/oxitone_plugin.h`](../../include/oxitone_plugin.h)，权威零外部依赖 Rust SDK 见 `crates/plugin`（`oxitone-plugin`），宿主侧校验与实例适配见 `crates/graph/src/abi_c` 与 `crates/render/src/plugins/`。

- **入口符号**：`const OxiPluginEntryV1 *oxitone_plugin_entry_v1(void);`
- **版本与前缀校验**：`abi_major = 1`、`abi_minor = 0`，descriptor / entry / host / process / validate / transport 结构体均带 `struct_size` 前缀。
- **能力标志位（14 项）与可选控制/前瞻入口**：
  - `OXI_SIDECHAIN`、`OXI_REPORTS_TAIL`、`OXI_SUPPORTS_STATE`、`OXI_SUPPORTS_RESOURCES`、`OXI_CONFIG_MIGRATE`
  - `OXI_DYNAMIC_RESOURCES`（通过 `OxiHostCallbacksV1::load_sample` 按需借用最多 256 个宿主解码采样资源，lease 生命周期绑定至 `dispose`）
  - `OXI_AUDIO_PASSTHROUGH`、`OXI_AUDIO_TAP`、`OXI_UI_ONLY_PARAMS`（零延迟音频透传、分析 tap 与 UI-only 参数，替代引擎硬编码 `is_visualizer_plugin`）
  - `OXI_TRANSPORT_AWARE`（每块传递 `OxiTransportInfoV1`：拍位、BPM、拍号、播放/循环状态与 beat-lock 窗）
  - `OXI_MIDI_IN`、`OXI_MIDI_OUT`、`OXI_PREFER_ISOLATION`（MIDI 路由与隔离偏好声明）
  - `OXI_INITIAL_PARAMS_IN_CREATE`（控制线程 `create` 时直接通过 `OxiHostContextV1::initial_params` 读取初始参数，消除首块补发；全部 40 个内置效果器、`oxitone.patina` 与 `example.drums` 均启用此能力）
  - 可选函数指针 `validate_config`（接收 `OxiValidateContextV1`，支持跨参数/资源/状态校验）与 `sync_lookahead_frames`（报告节拍同步前瞻帧数，参与图 PDC 对齐；须 `<= latency_frames`）
- **参数与预算上限**：单插件最多 4096 个参数，单块实时处理最多 4096 个参数事件与 1024 个音符事件；`process` / `reset` / `tail_frames` / `latency_frames` / `sync_lookahead_frames` 严格零堆分配、无锁、非阻塞且经 `catch_unwind` 隔离。

## 3. OXP 1.0 自定义二进制格式 (`OXP1`)

小端序（Little-Endian），固定三段式结构：

```text
+-------------------------------------------------------------------+
| 64-byte Header                                                    |
|   [0..8]   magic           = "OXP1\0\r\n\x1A"                     |
|   [8..10]  format_major    = 1 (u16)                              |
|   [10..12] format_minor    = 0 (u16)                              |
|   [12..16] header_flags    = bit0: ALIGNED_4K (u32)               |
|   [16..24] manifest_offset = 64 (u64, Entry 0 offset)             |
|   [24..32] manifest_len    = byte length of oxp.json (u64)        |
|   [32..40] toc_offset      = byte offset of TOC (u64)             |
|   [40..44] toc_entry_count = N (u32, 1..=4096)                    |
|   [44..48] reserved1       = 0 (u32)                              |
|   [48..56] total_file_size = total archive length in bytes (u64)  |
|   [56..60] header_crc32    = IEEE CRC32 over bytes [0..56] (u32)  |
|   [60..64] reserved2       = 0 (u32)                              |
+-------------------------------------------------------------------+
| Entry 0: uncompressed UTF-8 oxp.json (at offset 64, O(1) read)    |
+-------------------------------------------------------------------+
| Entry 1..N-1: canonical UTF-8 sorted relative POSIX entries       |
|   (Store or DeflateRaw; optional 4096B zero-padding for Store)    |
+-------------------------------------------------------------------+
| Table of Contents (TOC) — N records                               |
|   Each record = 64-byte fixed header + path_len UTF-8 bytes:      |
|     [0..2]   path_len          (u16, 1..=512)                     |
|     [2..3]   kind              (u8, 0..=7)                        |
|     [3..4]   compression       (u8, 0=Store, 1=DeflateRaw)        |
|     [4..8]   flags             (u32, bit0: EXECUTABLE)            |
|     [8..16]  data_offset       (u64)                              |
|     [16..24] stored_size       (u64)                              |
|     [24..32] uncompressed_size (u64)                              |
|     [32..64] raw_sha256        ([u8; 32])                         |
|     [64..64+path_len] UTF-8 normalized POSIX relative path        |
+-------------------------------------------------------------------+
| 44-byte Footer                                                    |
|   [0..32]  archive_sha256  = SHA-256 over bytes [0..EOF-44]       |
|   [32..36] toc_crc32       = IEEE CRC32 over TOC bytes (u32)      |
|   [36..44] footer_magic    = "1PXO\0\r\n\x1A"                     |
+-------------------------------------------------------------------+
```

### 包内逻辑目录布局（固实包与目录包完全同构）

```text
<pluginId>.oxp (solid file or directory bundle)
  oxp.json                                 # Entry 0: OxpManifest (oxpVersion: 1)
  binaries/
    darwin-universal/lib<name>.dylib       # 通用 macOS 二进制 (可选)
    darwin-arm64/lib<name>.dylib
    darwin-x86_64/lib<name>.dylib
    windows-x86_64/<name>.dll
    windows-arm64/<name>.dll
    linux-x86_64-gnu/lib<name>.so
    linux-arm64-gnu/lib<name>.so
    linux-x86_64-musl/lib<name>.so
    linux-arm64-musl/lib<name>.so
    wasm32-oxp/<name>.wasm
  ui/panel.json                            # 可选声明式 GPUI 面板 (uiVersion: "1.0")
  types/index.d.ts                         # 自动生成的 @oxitone/core 模块增强声明
  presets/<id>.json                        # 可选预设
  resources/...                            # 可选内置资源
```

## 4. 跨架构目标矩阵与解析优先级

支持的目标 ID（`oxpTargetIdSchema` / `crates/oxp/src/targets.rs`）：

| 宿主平台       | 解析优先级（由高到低）                   | 默认格式 |
| -------------- | ---------------------------------------- | -------- |
| macOS arm64    | `darwin-arm64` → `darwin-universal`      | `cdylib` |
| macOS x86_64   | `darwin-x86_64` → `darwin-universal`     | `cdylib` |
| Windows x86_64 | `windows-x86_64`                         | `cdylib` |
| Windows arm64  | `windows-arm64`                          | `cdylib` |
| Linux x86_64   | `linux-x86_64-gnu` → `linux-x86_64-musl` | `cdylib` |
| Linux arm64    | `linux-arm64-gnu` → `linux-arm64-musl`   | `cdylib` |
| Browser / Wasm | `wasm32-oxp`                             | `wasm`   |

固实 `.oxp` 在运行时按 `<cacheDir>/<binarySha256>/<target>/<filename>` 原子解压并校验二进制 SHA-256 与文件权限后加载，同一二进制 SHA-256 命中缓存直接复用；目录包 `*.oxp/` 拒绝符号链接与特殊文件，直接校验路径与 SHA-256 后就地 `dlopen`（零额外拷贝）。

## 5. 项目内与全局插件解析（`oxitone.json`）

分享 [单文件工程](29-oxi-desktop.md) 时，`pack` 会收集项目内 OXP。在构建目录中，
只收集 `plugins.directories` 直接包含的 `.oxp` 和依赖显式指定的本地 `.oxp`。
固实包与目录包均可随工程移动，包内可用目标架构、哈希锁及运行时加载策略仍由以下规则决定。

```json
{
  "formatVersion": 1,
  "entry": "src/song.ts",
  "sourceRoots": ["src"],
  "plugins": {
    "policy": "signed-only",
    "resolveGlobal": true,
    "directories": ["plugins"],
    "dependencies": {
      "example.drums": {
        "version": "^1.0.0",
        "scope": "project",
        "sha256": "<64-hex>"
      },
      "acme.reverb": {
        "version": "^2.1.0",
        "scope": "global",
        "sha256": "<64-hex>"
      }
    }
  }
}
```

- **搜索目录顺序**：
  1. 项目内按顺序搜索 `oxitone.json` 的 `plugins.directories` 与 `<projectRoot>/plugins`，拒绝逃逸项目根。
  2. 全局（当 `plugins.resolveGlobal !== false`）：环境变量 `OXITONE_PLUGINS_DIR`（多路径按平台分隔符拆分），随后 OS 默认路径：
     - macOS：`~/Library/Audio/Plug-Ins/Oxitone`、`/Library/Audio/Plug-Ins/Oxitone`
     - Linux：`$XDG_DATA_HOME/oxitone/plugins`（默认 `~/.local/share/oxitone/plugins`）、`/usr/local/share/oxitone/plugins`
     - Windows：`%LOCALAPPDATA%\Oxitone\Plugins`、`%CommonProgramFiles%\Oxitone\Plugins`
- **`scope` 语义**：
  - `auto`（默认）：优先项目内匹配 SemVer 范围的最高版本，未命中时回退全局目录。
  - `project`：仅解析项目内目录（支持可选 `path` 显式指向项目内相对 `.oxp`）。
  - `global`：仅解析全局目录（当 `plugins.resolveGlobal === false` 时拒绝回退全局，且不允许声明项目相对 `path`）。
- **完整性与策略**：若声明了 `sha256` 或 `targets[target].sha256`，宿主在解析和加载前双重校验；`plugins.policy` 为 `"signed-only"`（默认）或 `"any"`；`plugins.loadBuiltins` 默认 `true`，设为 `false` 时宿主、CLI 与 GPUI Preview 均以零内嵌插件模式启动并允许 `oxitone.*.oxp` 接管全部第一方插件。

### 5.0 同一插件的多个版本

`dependencies[id]` 可以是一个声明，也可以是 1…32 个声明的数组，每个版本一项：

```json
"example.drums": [
  { "version": "^1.0.0", "scope": "project", "sha256": "<64-hex>" },
  { "version": "^2.0.0", "scope": "project", "sha256": "<64-hex>" }
]
```

- 版本由每个实例决定。源码用 `instrumentPlugin("example.drums@1.0.0")`，快照保存 `pluginVersion`。升级一条轨道不改变其他轨道。
- 带 `path`、`sha256` 或 `targets` 的声明锁定一个构建，只解析一次。开放范围解析为工程实际引用、且未被锁定项覆盖的每个版本；没有引用时取最高版本。同一版本解析到两个不同构建时返回 `PluginManifestMismatch`。
- DAW 分配插件时只增加或替换该版本的锁。编辑后不再使用的版本，其锁在同一事务中移除，Undo 一并恢复。在同一插槽切换版本时保留新版本仍接受的参数、资源、状态、mix 和 bypass；VST3 不适用。
- `oxitone oxp install` 遇到同 ID 的另一版本时写入 `<id>@<version>.oxp` 并追加锁，不覆盖现有文件。
- 类型生成同时输出 `"id"`（存在 1.0.0 时指向它，否则为首个声明版本）和每个 `"id@version"`。
- 工程混用版本时，DAW 在插件名称后显示版本号。

### 5.1 宿主兼容与自动发现

- `pluginVersion` 标识插件版本。`minHostVersion` 必填且包含下界，`maxHostVersionExclusive` 可选且排除上界。两者按 SemVer 比较，忽略构建元数据，拒绝空区间。宿主使用与引擎同步发布的 Oxitone 版本。ABI major、目标架构、二进制格式和入口符号单独校验。
- `scanOxpPlugins` 遍历配置目录、默认项目目录、允许的全局目录的直接子项。只读清单，保留重复副本和损坏文件的逐项诊断，跳过符号链接与特殊文件。选择依赖时先过滤宿主、目标、版本范围、作用域和锁定摘要，再按项目优先、版本降序、目录顺序选择。裸完整版本精确匹配。显式路径不回退。加载前复核包与目标摘要。
- 已写入源文件的 Channel 乐器、效果器、Bus insert 引用具体版本。工程求值在原有依赖范围内优先保留该版本。自动发现或更新不能重写引用、改变工程锁或直接替换运行中的实例。

### 5.2 Registry v1 与更新

- Solid 批量构建同时产出 `registry.json` 和私有构建缓存 `index.json`。前者遵循 `schemas/oxp-registry.schema.json`，包含 `formatVersion: 1` 和至多 4096 条 `releases`。每条声明插件 ID、版本、vendor、kind、ABI、宿主范围、同级文件名、OXP1 页脚的 `oxpSha256` 与逐目标二进制 SHA-256。同一 ID、版本优先级、目标不得重复。发布时逐包完整校验，再原子替换索引。无法识别的现有索引、设置、缓存与项目格式保留原文。
- 信任源只来自用户配置或显式 CLI 参数。可指定受信任的本地索引，或 HTTPS 索引及独立获取的 Ed25519 PEM 公钥。签名为索引地址追加 `.sig`，内容为覆盖索引原始字节的 64 字节签名。拒绝重定向、URL 内凭据、查询、片段和任意下载 URL。索引上限 4 MiB、15 秒，包上限 512 MiB、90 秒，解包总预算 1 GiB。索引验签不会放宽原生加载策略。
- `scan` 输出逐个本地副本、损坏项、宿主范围、候选与仅 registry 收录的兼容稳定版。索引离线时保留本地结果和 `registryError`。`update --check` 与 `update` 必须取得当前有效索引。只在相同 ID、vendor、kind 和 ABI major 内，选取宿主和目标匹配、符合已装版本的 caret 约束及工程约束的最高稳定版本。无本地副本、开发目录包、预发布版、路径或摘要锁、系统目录均跳过。版本已满足时不补装中间版本。
- 下载进入安装目录的独立临时目录。核对当前包、下载包、各目标摘要与清单身份，使用同文件系统硬链接以 `<id>@<version>.oxp` 原子发布。相同包重复操作幂等，冲突拒绝覆盖。保留旧包，可用精确版本或摘要选回。下载和验证失败不替换本地包。更新器不执行插件、npm 脚本或工程代码，不管理外部 VST3。
- 用户设置位于 `~/.config/oxitone/oxp-updates.json`，可由 `OXITONE_OXP_CONFIG` 覆盖。未配置无网络动作，配置后默认 `check`，`off` 关闭后台任务，`apply` 只向首个用户全局目录并排安装。开启监视的 DAW 会话启动及每小时检查是否到期，独立进程按源加互斥锁，成功缓存 24 小时，失败时公开源可保留上次可用索引，各源独立在 1 小时后重试。CI 或 `OXITONE_NO_UPDATE_CHECK=1` 禁止后台检查。工程内更新只由显式命令触发。

### 5.3 npm 发布与审核目录

- 一个 `@scope/oxp-slug@version` 对应一个 `scope.slug`，只接受小写字母、数字和中划线。版本与 ABI、清单中声明的插件版本一致，不含 SemVer build metadata。宿主版本、ABI 版本和 npm 插件版本互相独立。第一方 54 个版本由 `registry/official.json` 逐项指定，示例和测试夹具排除在外。
- npm 负责发布账号、组织和审批。只打包固实 `plugin.oxp`、限定的 `package.json`、按清单生成的类型和说明，可附带 LICENSE。OXP 最大 25 MiB、展开最多 128 MiB。读取 public npm 时固定域名、精确版本及 tarball 地址，校验 SHA-512，不跟随重定向，不执行脚本，不释放归档路径。未审核社区包只能按完整包名和版本手动安装。保留 `@oxitone` 给官方。
- `registry/publishers.json` 绑定发布仓库、工作流、Git ref、再分发授权、自动更新许可及 Apple 团队。版本回执与撤回记录在 `registry/releases.json` 追加。只有 PR 审核、npm provenance、OXP 摘要、签名和通用架构验证通过的包才进入只读 Worker。索引按 §5.2 签名，静态镜像以 OXP 摘要命名。操作说明见 [发布手册](../../registry/README.md)。
- Registry v1 可带 `catalog`。此时每个活跃版本必须唯一，且归属于未封禁的 `publishers` 项。按插件、`blockedScopes` 或 `revoked` 中的版本和摘要拒绝分发，扫描报告 `revoked`，不删除本地数据、不干预已运行实例。首次安装与更新均须取得新索引。已装版本未被确认时报告 `unverified` 或摘要差异，禁止自动接管同名开发包。
- 后台 `apply` 同时检查发布者的 `autoUpdate`。官方可直接参与，已验证第三方还要求当前源和公钥配置下的 `allowedVerified` 逐包授权。无授权时管理器显示 `manual`。切换源或公钥路径清除授权。自建普通 registry 沿用显式配置的信任策略。目录缓存仅供展示。

### 5.4 私有源与付费插件

- 用户设置 v1 支持可选默认源和 `sources` 列表。至多 16 个命名源，每个含 `name`、`registry`、`publicKey`、`mode`、1…256 个精确 `plugins` ID，可选 `productId` 和 `auth`。源名和所有 ID 各自唯一，保留源名 `default` 和插件前缀 `oxitone.`。项目、OXP 清单和远端索引均无权设置来源、凭据或自动更新策略。
- 命名源强制 HTTPS 和独立 Ed25519 公钥。CLI 只保存 `auth.tokenEnv`、`auth.licenseIdEnv` 环境变量名。SDK 可提供获取短期凭据的回调。索引和签名共用一次凭据，下载前重新解析。回调等待用户确认的时间不计入传输时限。只发送 `Authorization: Bearer <token>`、`X-Oxitone-License-Id: <id>` 到用户指定的源和同目录文件，禁用重定向和 Cookie。禁止保存凭据值、回显错误正文、跨源复用凭据或将它们传给插件。配置端点变更须重新指定凭据引用。`oxp` 命令不启动宿主 CLI 的后台自更新检查，避免其继承签名密钥或鉴权环境。
- 私有索引在 v1 中声明 `access`，与 `catalog` 互斥，只能经 HTTPS 源读取，不能作为本地索引使用。`productId` 为公开产品名，`tokenRequired` 和 `licenseIdRequired` 至少一项为真。可用 `revoked` 按 ID 与版本或摘要撤回，规则同审核目录。已固定的产品标识必须匹配。索引不得列出已撤回或官方保留的插件。仅更新已在签名目录确认的版本和构建。
- 默认源和单次 `--registry` 都跳过已绑定 ID。含账号的源鉴权失败时不回退、不用旧缓存安装、不删除本地包。`off` 保留绑定，手动操作仍可用。显式移除绑定后默认源可重新匹配。CLI 拒绝从 npm 安装、公开发布或暂存已绑定的插件。各源模式和缓存隔离，批量操作共用一次本地扫描。后台结果只计入该源自己的插件，其他损坏包不影响其状态。下载被拒时丢弃该源的索引缓存，本地摘要不符时保留索引并单独提示。缓存损坏时保留原文件，在日志中报告来源和路径，其他源照常检查。首次安装必须选择确切版本并校验签名、宿主、目标与全部摘要。
- [私有源范本](../../registry/private/README.md)及 [OpenAPI 3.1](../../registry/private/openapi.yaml) 定义按产品授权的三种 GET 请求。CLI 离线生成双凭据要求的签名目录，服务端对每次访问鉴权。账号、付款与订阅状态由供应商维护。鉴权仅影响分发，离线工程和实时回调无许可请求。

## 6. 专用打包 SDK 与 CLI

- **Rust SDK（`crates/oxp` / `oxitone::oxp`）**：`OxpBuilder`、`OxpPackFormat::Solid(SolidWriteOptions)` / `OxpPackFormat::Bundle`、`convert_oxp` / `solid_to_bundle` / `bundle_to_solid`、`OxpPackage::open`、`list_entries`、`list_presets`、`read_preset`、`read_resource`、`inspect_oxp`、`resolve_plugin`、`generate_plugin_dts`。
- **TypeScript SDK（`@oxitone/oxp` / `oxitone/oxp`）**：`packOxp`、`packOxpFromConfig`、`convertOxp`、`openOxp`、`inspectOxp`、`verifyOxp`、`listOxpEntries`、`listOxpPresets`、`readOxpPreset`、`readOxpResource`、`readOxpDeclarativeUi`、`readOxpTypes`、`loadProjectOxpManifest`、`resolveProjectOxp`、`discoverAllOxpPlugins`、`resolveProjectOxpDependencies`、`generatePluginDts`、`generateProjectPluginsDts`。
- **CLI 命令（`oxitone oxp ...`）**：
  - `oxitone oxp init <pluginId> [--dir <path>] [--lang rust|c] [--kind effect|instrument] [--name <name>] [--vendor <vendor>] [--license <spdx>]`
  - `oxitone oxp pack --config <oxp-pack.json> [-o <out.oxp>] [--format solid|bundle] [--compression deflate|store]`
  - `oxitone oxp pack --manifest <plugin.json> --target <target>=<file> [--format solid|bundle] [--compression deflate|store] [--align-4k] [--ui <panel.json>] [--preset <id>:<name>=<file>] [--resource <entry>=<file>] [-o <out.oxp>]`
  - `oxitone oxp convert <input.oxp> <output.oxp> --format solid|bundle [--compression deflate|store] [--align-4k|--no-align-4k]`
  - `oxitone oxp inspect <plugin.oxp>`
  - `oxitone oxp verify <plugin.oxp> [--sha256 <hex>]`
  - `oxitone oxp list [--project <dir>] [--global-only]`
  - `oxitone oxp registry <directory> [--product-id <sku> --out <assets-dir> --signing-key-env <name>]`
  - `oxitone oxp login`
  - `oxitone oxp publish <plugin.oxp> --repository <owner/repo> [--license-file <LICENSE>] [--dry-run | --stage] [--provenance] [--out <directory>]`
  - `oxitone oxp configure [--registry <file|https-url> [--public-key <pem>]] [--mode off|check|apply] [--allow-verified <@scope/oxp-name> | --remove-verified <name>]`
  - `oxitone oxp configure --source <name> [--registry <https-url> --public-key <pem> --plugins <id,...> [--product-id <sku>] [--token-env <name>] [--license-id-env <name>]] [--mode off|check|apply]`
  - `oxitone oxp configure --remove-source <name>`
  - `oxitone oxp install <pluginId>@<version> --source <name> [--global | --project <dir>] [--no-manifest]`
  - `oxitone oxp scan [--project <dir> | --global] [--source <name> | --registry <file|https-url> [--public-key <pem>]]`
  - `oxitone oxp update [pluginId] [--project <dir> | --global] [--check] [--source <name> | --registry <file|https-url> [--public-key <pem>]]`
  - `oxitone oxp install <plugin.oxp | @scope/oxp-name@version> [--global | --project <dir>] [--no-manifest]`
  - `oxitone oxp typegen [--project <dir>] [--out <file.d.ts>]`
- **宿主加载与解耦开关**：
  - Rust：`Engine::new(Some(EngineOptions { load_builtins: Some(false), .. }))` + `engine.register_oxp(&RegisterOxpOptions { .. })`。
  - TypeScript：`createEngine({ loadBuiltins: false, allowPlugins: "any" })` + `registerOxp(engine, { path, expectedOxpHash })`；工程层 `project.withLoadBuiltins(false).withPluginPolicy("any").withOxpRegistration(...)` 与 `plugin(...)` / `instrumentPlugin(...)` / `effectPlugin(...)`（借助 `.oxitone/plugins.d.ts` 模块增强获得静态参数类型）。
- **独立批量构建与历史示例迁移**：
  ```sh
  # 52 个内置插件 + oxitone.bitwave + oxitone.patina + example.drums + fixture.gain（共 56 个独立 .oxp）
  pnpm build:oxp --all

  # 或单独编译某一个内置插件 cdylib
  OXITONE_OXP_PLUGIN_ID=oxitone.wavetable cargo build --release -p oxitone-oxp-builtin
  ```
  `examples/drum-machine`（Midnight Circuit，5 个 `.oxp`）与 `examples/after-the-horizon`（After the Horizon，26 个 `.oxp`）均已全面迁移到 `loadBuiltins: false` 纯 `.oxp` 路径执行，并与内嵌内置插件保持 WAV 位级 SHA-256 一致。

打包器和两个示例工程共用 `examples/panels/circuit-drums.json`，按 Kick、Snare、Hi-hats、Master
排列 12 个参数。`examples/panels/reference-gain.json` 声明单个 Gain 倍率推子。面板文件和
`scripts/oxp` 下的预设或打包代码变化时重新构建，校验新包并更新索引。

## 7. 独立乐器 Bitwave

`oxitone.bitwave@1.0.0` 由 `crates/bitwave` 实现，仅通过 OXP 分发，内置注册表仍为 52 项。
`pnpm build:oxp --plugins oxitone.bitwave` 同次编译动态库与 manifest 生成器。
`scripts/oxp/bitwave.mjs` 用生成的 descriptor 打包本机目标、Chip / Motion / Color 三页声明式 UI、
类型声明和 `bitwave-presets.mjs` 中的 16 份完整 `{ parameters }` 预设。宿主沿用既有 ABI 校验与信任策略。

- 无音频输入，立体声输出，无外部采样。八声部按触发顺序混合，优先复用空位、其次抢占最早释放中的音符，再抢占最早触发的音符。抢占时保留上一帧并与新声部做 1 ms 交叉淡化。非零 token 精确配对，未指定 token 时按同音高先入先出。reset 清空声部、滤波器、增益和采样保持状态，保留参数目标值。
- 振荡器、包络、噪声、音色处理以 4 倍采样率合成，经 `oxitone-dsp` 两级 97-tap half-band FIR 降采样。只走返回半程，所有设置固定上报 36 帧 PDC。立体声峰值检测复用这个延迟，取 4 倍速域的左右最大绝对值，用无漂移 `u64` Q32 定点滑动和的 24 帧平滑增益（`CEILING = 0.59`）控制两路输出，避免单独削平窄脉冲的正负半周或长时运行浮点累积漂移。释放上报包含染色尾段和最多 72 帧 FIR 残留。
- `pulseA` / `pulseB` 使用去直流的 PolyBLEP 脉冲，`dutyA` / `dutyB` 的 0…3 对应 12.5%、25%、50%、75%。`interval` 以半音偏移 B，`width` 将 A/B 分向左右。`triangle` 为 32 步、16 电平的积分阶梯波，`octave` 的 0…2 对应 −1、0、+1 八度。基频在 0.4…0.5 倍采样率间淡出。
- `noise` 为 15 位 LFSR，`noiseMode` 0/1 周期为 32767/93 次移位，`noiseHz` 指定每秒移位数。`noiseDecay` 为独立衰减秒数，0 表示跟随主包络。四路电平、`width`、`volume` 和 Color 连续控制的内部系数使用 2 ms 线性平滑。
- Color 位于单实例声部混合之后、输出音量之前。先按 `warmth` 混合模拟通路（13.44 kHz 物理采样率不变输入低通、`driveDb` 0…18 dB 软饱和、`toneHz` 600…20000 Hz 低通），再按 `crush` 混合降质通路。后者使用立体声同步采样保持，`crushHz` 1000…48000 Hz，最高为宿主采样率，`bits` 为实际 3…12 位整数。两个混合量均为 0…1，默认 0 完全旁通。湿声做 16 Hz 隔直处理，发声结束后最多保留 40 ms。
- `color-patches.wav` 依次使用包内的 Velvet Lead、Ember Bass、Pixel Keys、Grit Arp 四个预设，120 BPM，每个音色单独演奏两小节。
- 每个 note-on 采样 `attack` / `decay` / `sustain` / `release`，线性起音、二次衰减和释放，尾音按声部剩余释放帧的最大值上报。`sweep` 在 `sweepTime` 秒内回到零，`vibrato` 在 55 ms 后逐渐进入，`vibratoRate` 以 Hz 表示。`arp` 的 0…5 对应关闭、八度、大三、小三、挂四、五度叠加，`arpRate` 为每秒步数。`clock` 的 0/1 选择逐样本或 60 Hz 更新扫音、颤音和琶音，均从音符起点计时。
- `pnpm example:bitwave` 在 `examples/bitwave/target` 构建本机包并离线导出 Star Hop 的干净、模拟、Bitcrush 三版。固定同一编曲，按各自的离线测量值调整 Master 至 −17 LUFS，检查真峰值低于 −1 dBTP。示例禁用全局发现与内置插件，开发包使用项目内 `policy: "any"`。通过 `pnpm --filter @oxitone/example-bitwave test` 检查面板绑定、类型、原生注册、预设、音准、非谐波能量、满载真峰值和静音尾段。用 `cargo bench -p oxitone-bitwave --bench bitwave` 测量 48 kHz、64/128/256 帧、八声部的干净及双效果 Rust process 耗时，设备 callback 和 xrun 均不适用。

## 8. 独立复古染色效果器 Patina

`oxitone.patina@1.0.0` 由 `crates/patina` 实现（`#![forbid(unsafe_code)]`，仅依赖 `oxitone-plugin`），仅通过 OXP 分发，内置注册表仍为 52 项。`pnpm build:oxp --plugins oxitone.patina` 同次编译动态库与 manifest 生成器；`scripts/oxp/patina.mjs` 打包本机目标、`Color` / `Tone` / `Motion` 三页声明式 UI（完整绑定全部 27 项参数）、类型声明以及 `patina-presets.mjs` 中的 14 份完整 `{ parameters }` 出厂预设。

- 立体声输入与立体声输出，拒绝音符事件、外部采样资源与 structured state；`create` 支持 `OXI_INITIAL_PARAMS_IN_CREATE`，`reset` 后首帧参数直接对齐目标值，运行期连续参数采用 8 ms 逐样本线性平滑，跨任意块分片位级确定性一致。固定上报 `48 + round(0.005 × sampleRate)` 帧准备期 PDC 延迟（48 kHz 下为 288 帧）。
- **Drift & Wear**：无源 4 点三阶 Lagrange 分数延迟线（`f64` 环形缓冲，全频带增益 `<= 1`）驱动立体声 `wow`、`flutter` 与 `driftRate` 速率倍率；`dropout` 以确定性伪随机余弦包络模拟磁带掉磁，同时联动一阶高频闷化滤波。
- **Analog Saturation**：零堆分配 97-tap Kaiser（`β = 7.03`）半带 2× 多相过采样，提供 `0 = Tube`（非对称双三极管与阴极动态压降）、`1 = Tape`（磁滞软饱和与高频动态自消磁）、`2 = Transistor`（双极晶体管硬膝咬合）与 `3 = Transformer`（低频磁通铁芯饱和）四种电路（电路切换带 2 ms 无缝交叉淡化），含 `driveColor` 前后互补倾斜、与 48 帧延迟干声严格相位对齐的 `driveMix` 及基采样率 12 Hz `f64` 隔直器。
- **Digital & Sampler**：`rateHz`（400…48000 Hz）采样保持降频、确定性 `jitter` 时钟抖动及 `bits`（2…24 连续过渡）三模式量化（`0 = Vintage DAC` 压扩 R-2R 采样器、`1 = Hard Crush` 均匀量化、`2 = Wavefold` ADAA1 一阶反导数抗混叠折叠溢出），`digitalMix = 0` 完全旁通。
- **Medium & Cabinet**：双精度 RBJ 二阶节实现 `0 = Flat`、`1 = Vinyl`、`2 = Cassette`、`3 = Tube Radio`、`4 = Telephone`、`5 = Small Speaker`、`6 = Dark Felt` 七种介质频响曲线（由 `timbreAmount` 在滤波器增益域平滑缩放，避免并联梳状抵消，档案切换带 5 ms 交叉淡化）及热状态连续过渡的带 `timbreResonance` `lowCutHz` / `highCutHz` 切频。
- **Surface Texture & Stereo**：生成采样率自适应归一化（44.1–192 kHz 频谱一致）的 `0 = Vinyl`（转盘低频隆隆声、粉噪摩擦与随机尘埃爆豆）、`1 = Tape Hiss`、`2 = Tube Hum`、`3 = Radio Static` 四种立体声质感底噪；`noiseFollow = 1` 时严格跟随输入包络并在静音尾段平滑归零，`reports_tail = true` 仅在真实音频输入激活后上报剩余尾音帧数。末级经 `monoLowHz`（20…600 Hz）低频单声道聚拢、Mid/Side `width`（0…2，0 为纯单声道）与 `outputDb` 软天井输出。
- `pnpm example:patina` 在 `examples/patina/target` 构建纯 OXP 依赖（`loadBuiltins: false`）并离线导出八小节试听曲 `velvet-attic.wav`。通过 `pnpm --filter @oxitone/example-patina test` 验证面板 27 项参数绑定、类型声明、14 套预设独立渲染与静音尾段、三极管偶/奇次谐波生成、降采样混叠及单声道收拢。用 `cargo bench -p oxitone-patina --bench patina` 测量 48 kHz、64/128/256 帧六模块全开的离线 Rust process 耗时。
