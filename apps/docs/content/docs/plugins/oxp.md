---
title: "OXP 打包与分发"
description: "单文件 OXP1 与目录包格式、跨架构二进制解析、oxitone oxp 命令行工具、oxitone.json 项目/全局依赖与打包 SDK。"
order: 2
---

**OXP（Oxitone Plugin）** 是 Oxitone 的独立插件打包与分发标准。每个 `.oxp` 文件或目录只包含一个插件，定位类似于传统 DAW 的 VST3，同时额外提供跨架构二进制封装、SHA-256 完整性校验、内嵌 GPUI 面板定义以及 TypeScript 参数类型生成。

## 两种产物格式：Solid 与 Bundle

开发者在打包时可以选择输出为单个二进制文件，或输出为目录结构；两种格式内部的逻辑路径完全一致，并可通过 `oxitone oxp convert` 无损互转：

```text
<pluginId>.oxp（单文件 OXP1 或 *.oxp/ 目录包）
  oxp.json                                # 根清单 OxpManifest (oxpVersion: 1)
  binaries/
    darwin-universal/lib<name>.dylib      # 可选 macOS 通用二进制
    darwin-arm64/lib<name>.dylib
    darwin-x86_64/lib<name>.dylib
    windows-x86_64/<name>.dll
    windows-arm64/<name>.dll
    linux-x86_64-gnu/lib<name>.so
    linux-arm64-gnu/lib<name>.so
    linux-x86_64-musl/lib<name>.so
    linux-arm64-musl/lib<name>.so
    wasm32-oxp/<name>.wasm
  ui/panel.json                           # 可选声明式 GPUI 界面
  types/index.d.ts                        # 自动生成的 @oxitone/core 类型扩展
  presets/<id>.json                       # 可选插件预设
  resources/...                           # 可选内嵌资源
```

| 格式 | 产物形态 | 特点与适用场景 |
| --- | --- | --- |
| `solid` | 单个 `.oxp` 文件 | 自定义 `OXP1` 二进制容器（支持 `deflate` 压缩或 4 KiB 页对齐 `store`），`O(1)` 读取 `oxp.json`，带 CRC32 与 SHA-256 校验；加载时将选中目标的二进制原子解压到内容寻址缓存目录，适合对外分发 |
| `bundle` | `*.oxp/` 目录包 | 同构目录结构，无需解压即可原地 `dlopen`，便于本地开发调试与 macOS 代码签名；加载时计算确定性目录 SHA-256，并拒绝符号链接与特殊文件 |

## 跨架构二进制解析优先级

加载插件时，宿主按当前操作系统与 CPU 架构从高到低匹配 `binaries/` 中可用的目标：

| 宿主机平台 | 解析优先级（从高到低） | 二进制格式 |
| --- | --- | --- |
| macOS Apple Silicon | `darwin-arm64` -> `darwin-universal` | `cdylib` |
| macOS Intel | `darwin-x86_64` -> `darwin-universal` | `cdylib` |
| Windows x86_64 | `windows-x86_64` | `cdylib` |
| Windows arm64 | `windows-arm64` | `cdylib` |
| Linux x86_64 | `linux-x86_64-gnu` -> `linux-x86_64-musl` | `cdylib` |
| Linux arm64 | `linux-arm64-gnu` -> `linux-arm64-musl` | `cdylib` |
| Browser / Wasm | `wasm32-oxp` | `wasm` |

## 命令行工作流（`oxitone oxp`）

```sh
# 1. 创建可编译的 Rust 或 C Plugin ABI 插件模板（含 oxp-pack.json 与 ui/panel.json）
oxitone oxp init acme.gain --lang rust --kind effect --name "Acme Gain" --vendor "Acme Audio"

# 2. 按声明式配置文件打包（适合 CI 和可复现构建）
oxitone oxp pack --config oxp-pack.json

# 或直接通过参数指定多架构目标和输出格式
oxitone oxp pack \
  --manifest manifest.json \
  --target darwin-arm64=target/release/libacme_gain.dylib \
  --target darwin-x86_64=target/release/libacme_gain_x64.dylib \
  --ui ui/panel.json \
  --format solid \
  -o dist/acme.gain.oxp

# 3. 在单文件 OXP1 与目录包 *.oxp/ 之间互转
oxitone oxp convert dist/acme.gain.oxp dist/acme.gain.bundle.oxp --format bundle
oxitone oxp convert dist/acme.gain.bundle.oxp dist/acme.gain.solid.oxp --format solid --compression store --align-4k

# 4. 读取清单或校验文件完整性
oxitone oxp inspect dist/acme.gain.oxp
oxitone oxp verify dist/acme.gain.oxp --sha256 <64-hex>

# 5. 安装到当前项目（<project>/plugins/ 并写入 oxitone.json）或全局插件目录
oxitone oxp install dist/acme.gain.oxp --project .
oxitone oxp install dist/acme.gain.oxp --global

# 6. 列出项目内和全局发现的插件（仅扫描清单，不执行 dlopen）
oxitone oxp list --project .

# 7. 生成 .oxitone/plugins.d.ts，为 TypeScript 提供参数补全与类型检查
oxitone oxp typegen --project .
```

## 自动发现、宿主兼容与更新

在插件清单中填写 `minHostVersion`，也可以设置 `maxHostVersionExclusive`。例如下界为
`0.1.0`、上界为 `0.2.0` 时，宿主 0.1.2 可以加载，0.2.0 已超出范围。插件自身的
`pluginVersion`、ABI 和目标架构独立校验。插件管理器会显示不兼容的原因。

打开 DAW 后，新增或移除项目目录、全局目录里的 OXP 包，列表会在几秒内刷新，当前运行的音频图保持不变。
用下面的命令查看全部副本和损坏项，再从受信任的本地发布目录生成索引并检查更新。

```sh
oxitone oxp scan --project .
oxitone oxp registry ./releases
oxitone oxp configure --registry ./releases/registry.json --mode check
oxitone oxp scan --global
oxitone oxp update --global --check
oxitone oxp update acme.gain --global
```

发布目录中的单文件包与 `registry.json` 放在同一级。用 `pnpm build:oxp` 构建单文件包时会自动生成索引。
远程源必须使用 HTTPS，发布方用 Ed25519 对索引原始字节签名，将 64 字节签名存为 `registry.json.sig`。
用户配置索引 URL 时，用 `--public-key /path/to/publisher.pem` 指定经独立渠道取得的公钥。
索引不可用时，`scan` 仍会返回本地结果，更新操作会停止。

未配置源时不会联网。配置后默认每天检查一次，失败一小时后重试。
运行 `oxitone oxp configure --mode apply` 才会在用户全局目录自动安装，`--mode off` 可关闭后台任务。
更新只选择符合当前版本 caret 范围、宿主与平台匹配的稳定版本，并校验发布者、插件身份和包内各目标摘要。
旧版保留，可指定原版本或摘要切回。目录包、预发布版、工程锁定项和仅在索引中出现的插件均跳过。

项目更新需显式运行 `oxitone oxp update --project .`。项目安装或 DAW 分配通常会写入摘要锁，
如要切换版本，请显式调整锁定项和源码中的插件版本。后台任务不会修改这些内容。

## 项目内与全局依赖解析（`oxitone.json`）

类似于 Node.js 的包管理方式，插件既可以随项目一起存放，也可以安装在系统的全局目录。宿主按 **项目 `dependencies` 显式声明 > 项目本地目录 > 全局目录** 的顺序解析：

```json
{
  "entry": "src/song.ts",
  "plugins": {
    "dependencies": {
      "acme.gain": "./plugins/acme.gain.oxp",
      "oxitone.limiter": {
        "version": "^1.0.0",
        "sha256": "<optional-64-hex-lock>"
      }
    },
    "searchPaths": ["./plugins", "@global"]
  }
}
```

配置完成后，编曲代码不再需要写死本地 `.dylib` 路径，直接按插件 ID 调用即可：

```ts
import { Project, effectPlugin } from "oxitone";

const project = new Project();
const lead = project.addChannel({
  inserts: [effectPlugin("acme.gain", { gainDb: -2.5 })],
});
```

在 `oxitone daw` 中打开工程时，界面会自动加载 `.oxp` 内嵌的 `ui/panel.json` 面板；调整参数后，变更会以插件参数 ID 写回对应的 TypeScript 源码，并接入统一的撤销与重做栈。

## 打包与解析 SDK

- **TypeScript (`oxitone/oxp` / `@oxitone/oxp`)** 提供 `packOxp`、`convertOxp`、`inspectOxp`、`verifyOxp`、`scanOxpPlugins`、`writeOxpRegistry`、`manageOxpUpdates`、`resolveProjectOxpDependencies`、`generateProjectPluginsDts` 与 `currentTargetId`。
- **Rust (`oxitone-oxp`)**：提供 `OXP1` 容器与目录包的原生读写、路径安全检查、缓存解压与完整性验证。

> 完整的字段定义、二进制结构说明和安全校验规则见英文同步文档 [OXP & Plugin ABI](/docs/en/plugins/oxp) 及仓库规格 `.agents/docs/27-oxp-plugin-standard.md`。
