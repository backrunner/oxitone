---
title: "OXP 1.0 打包与分发标准"
description: "自定义 OXP1 单文件与同构目录包格式、跨架构目标解析、oxitone oxp CLI、项目内/全局插件依赖管理及 TypeScript/Rust SDK。"
order: 2
---

**OXP 1.0（Oxitone Plugin）** 是 Oxitone 的独立单插件分发格式。每个 `.oxp` 文件或目录只包含 **一个插件**，类似于传统 DAW 的 VST3，但原生支持代码编曲类型推导、跨平台二进制、完整性哈希校验与零路径依赖的声明式调用。

## 两种同构产物格式：Solid 与 Bundle

无论打包为单个二进制文件还是目录包，内部逻辑结构完全一致：

```text
<pluginId>.oxp（固实 OXP1 文件或 *.oxp/ 目录包）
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

开发者可在打包时按场景自由选择产物形态，并随时通过 `oxitone oxp convert` 无损互转：

| 格式 | 产物形态 | 适用场景与特性 |
| --- | --- | --- |
| `solid` | 单个 `.oxp` 文件 | 自定义 `OXP1` 二进制容器（支持 `deflate` 压缩或 4 KiB 页对齐 `store`），`O(1)` 读取 `oxp.json` 清单，CRC32 + SHA-256 双重校验，加载时原子解压到内容寻址缓存目录 |
| `bundle` | `*.oxp/` 目录包 | 同构目录树，零拷贝原地 `dlopen`、适合本地开发快速迭代与 macOS 代码签名，具备规范化目录 SHA-256 计算并拒绝符号链接与特殊文件 |

## 跨架构目标优先级

宿主按当前操作系统与 CPU 架构自动选择最匹配的二进制目标：

| 宿主平台 | 解析优先级（高 -> 低） | 二进制格式 |
| --- | --- | --- |
| macOS Apple Silicon | `darwin-arm64` -> `darwin-universal` | `cdylib` |
| macOS Intel | `darwin-x86_64` -> `darwin-universal` | `cdylib` |
| Windows x86_64 | `windows-x86_64` | `cdylib` |
| Windows arm64 | `windows-arm64` | `cdylib` |
| Linux x86_64 | `linux-x86_64-gnu` -> `linux-x86_64-musl` | `cdylib` |
| Linux arm64 | `linux-arm64-gnu` -> `linux-arm64-musl` | `cdylib` |
| Browser / Wasm | `wasm32-oxp` | `wasm` |

## CLI 全流程（`oxitone oxp`）

```sh
# 1. 初始化可编译的 Rust 或 C ABI v3 插件工程（含 oxp-pack.json 与 ui/panel.json）
oxitone oxp init acme.gain --lang rust --kind effect --name "Acme Gain" --vendor "Acme Audio"

# 2. 基于声明式配置文件打包（推荐用于可复现构建）
oxitone oxp pack --config oxp-pack.json

# 或直接通过命令行参数指定多架构目标与产物格式
oxitone oxp pack \
  --manifest manifest.json \
  --target darwin-arm64=target/release/libacme_gain.dylib \
  --target darwin-x86_64=target/release/libacme_gain_x64.dylib \
  --ui ui/panel.json \
  --format solid \
  -o dist/acme.gain.oxp

# 3. 在固实 OXP1 与目录包 *.oxp/ 之间无损互转
oxitone oxp convert dist/acme.gain.oxp dist/acme.gain.bundle.oxp --format bundle
oxitone oxp convert dist/acme.gain.bundle.oxp dist/acme.gain.solid.oxp --format solid --compression store --align-4k

# 4. O(1) 检查清单或执行完整 SHA-256 / CRC32 完整性校验
oxitone oxp inspect dist/acme.gain.oxp
oxitone oxp verify dist/acme.gain.oxp --sha256 <64-hex>

# 5. 安装到当前项目（<project>/plugins/ + 更新 oxitone.json）或全局插件目录
oxitone oxp install dist/acme.gain.oxp --project .
oxitone oxp install dist/acme.gain.oxp --global

# 6. 列出项目级与全局发现的所有插件（仅扫描清单，不执行 dlopen）
oxitone oxp list --project .

# 7. 生成 .oxitone/plugins.d.ts，为 TypeScript 编曲提供参数自动补全与类型检查
oxitone oxp typegen --project .
```

## 项目内与全局依赖解析（`oxitone.json`）

借鉴 Node.js 的包解析模型，插件既可以声明在项目内，也可以安装到系统全局目录，解析优先级遵循 **项目内声明 > 项目本地目录 > 全局目录**：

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

在 TypeScript 编曲源码中无需硬编码任何本地 `.dylib` 路径，直接使用类型安全的插件引用即可：

```ts
import { Project, effectPlugin } from "oxitone";

const project = new Project();
const lead = project.addChannel({
  inserts: [effectPlugin("acme.gain", { gainDb: -2.5 })],
});
```

`DAW <=> Code` 双向同步完全支持 `.oxp` 插件：GPUI 自动载入包内 `ui/panel.json` 面板，推拉参数后会以插件参数字面量 ID 写回你的 TypeScript 源码，并保持共享撤销栈。

## TypeScript 与 Rust 打包 SDK

- **TypeScript (`oxitone/oxp` / `@oxitone/oxp`)**：导出 `packOxp`、`convertOxp`、`inspectOxp`、`verifyOxp`、`resolveProjectPlugins`、`generatePluginTypes` 与 `currentTargetId`。
- **Rust (`oxitone-oxp`)**：提供原生读写 `OXP1` 容器与目录包、安全路径校验、缓存解压与清单验证实现。

> 完整的英文规范、JSON 字段定义与高级安全策略详见英文同步页面 [OXP 1.0 & Plugin ABI v3](/docs/en/plugins/oxp) 及仓库架构规格 `.agents/docs/27-oxp-plugin-standard.md`。
