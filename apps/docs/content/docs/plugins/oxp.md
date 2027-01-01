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
索引不可用时，`scan` 仍会返回本地结果，该源的更新操作会停止。

未配置源时不会联网。配置后默认每天检查一次，失败一小时后重试。
运行 `oxitone oxp configure --mode apply` 才会在用户全局目录自动安装，`--mode off` 可关闭后台任务。
更新只选择符合当前版本 caret 范围、宿主与平台匹配的稳定版本，并校验发布者、插件身份和包内各目标摘要。
旧版保留，可指定原版本或摘要切回。目录包、预发布版、工程锁定项和仅在索引中出现的插件均跳过。

项目更新需显式运行 `oxitone oxp update --project .`。项目安装或 DAW 分配通常会写入摘要锁，
如要切换版本，请显式调整锁定项和源码中的插件版本。后台任务不会修改这些内容。

## 私有源与付费插件

你可以同时使用公共目录和多家开发者的私有源。向开发者获取服务地址、产品 ID、插件 ID 和公钥，通过独立渠道核对公钥。请用凭据管理器向 CLI 或 DAW 进程注入 `ACME_TOKEN` 和 `ACME_LICENSE_ID`。命令参数只填环境变量名。

```sh
oxitone oxp configure --source acme --plugins acme.pro.delay,acme.gain \
  --registry https://plugins.example.invalid/v1/pro/registry.json \
  --public-key ./vendor.pem --product-id pro \
  --token-env ACME_TOKEN --license-id-env ACME_LICENSE_ID --mode check
oxitone oxp scan --source acme --global
oxitone oxp install acme.pro.delay@1.0.0 --source acme --global
oxitone oxp update acme.pro.delay --source acme --global --check
oxitone oxp configure --source acme --mode apply
```

每个插件 ID 只能绑定到一个命名源。各源独立检查和更新。默认目录和临时 `--registry` 会跳过已绑定的 ID，CLI 也会拦截这些插件的公开 npm 安装、发布和暂存。建议把付费插件安装到全局目录，避免分享工程时带上插件文件。

- `check` 只检查。`apply` 自动并排安装该源的兼容稳定版。开发者应保留仍支持的历史版本及其摘要，更新器会先核对已安装的构建。
- `oxitone oxp configure --source acme --mode off` 暂停后台任务并保留绑定。手动扫描和更新仍然可用。
- `oxitone oxp configure --remove-source acme` 移除绑定。此后默认源可以重新匹配这些插件。
- 401 时检查令牌和 License ID。403 时核对购买的产品、有效期或停用状态。授权失败不会回退到 npm，也不会删除已有安装。工程加载和离线渲染无需访问许可证服务。

### 开发者接入

开发者可以在自有 HTTPS 服务上实现[只读 API](https://github.com/backrunner/oxitone/blob/main/registry/private/openapi.yaml)，也可以从 [Cloudflare Worker 范本](https://github.com/backrunner/oxitone/tree/main/registry/private) 开始。账号、支付、订阅和授权由开发者自己的服务管理。此机制用于分发鉴权，不提供运行时 DRM。

将产品对应的单文件包放在 `releases/pro` 中，向离线构建进程注入 Ed25519 PEM 私钥并生成新目录。

```sh
oxitone oxp registry ./releases/pro --product-id pro --out ./assets \
  --signing-key-env OXP_REGISTRY_SIGNING_KEY
```

`assets/v1/pro/` 含索引、签名及按摘要命名的 OXP 文件。三类请求均需鉴权。签名索引的 `access` 只声明产品 ID、凭据要求和可选撤回记录。范本同时校验 `Authorization: Bearer <token>` 和 `X-Oxitone-License-Id`。不要在 URL、清单、工程、日志或索引中存储个人授权信息。

SDK 提供 `writePrivateOxpRegistry` 定制签名策略。`readOxpRegistry` 和 `manageOxpUpdates` 接受相同的 `OxpRegistrySource`。可用 `auth: { tokenEnv: "ACME_TOKEN", licenseIdEnv: "ACME_LICENSE_ID" }`，也可将 `auth` 设为从钥匙串或登录服务按需返回 `{ token, licenseId }` 的异步函数。

## npm 发布与安装

每个 npm 包只携带一个单文件插件。比如 `acme.gain` 对应 `@acme/oxp-gain`，npm 版本与插件版本一致，宿主兼容范围单独声明。scope 和插件短名可用小写字母、数字和中划线。插件最大 25 MiB，发布工具同时生成类型声明和说明文件。

```bash
oxitone oxp publish dist/acme.gain.oxp --repository acme/gain --dry-run --out ./packed
oxitone oxp login
oxitone oxp publish dist/acme.gain.oxp --repository acme/gain --stage
```

第一条命令离线打包并预演。登录使用 npm 账号。`--stage` 会向 npm 提交待审批版本，新包可能出现公开占位版本。省略 `--stage` 和 `--dry-run` 会直接发布。在已绑定的 GitHub Actions 工作流中可用 `--provenance` 生成来源证明。

安装无需 npm 登录。请先核对原生代码的发布者，再指定完整包名和版本。

```bash
oxitone oxp install @acme/oxp-gain@1.0.0 --global
oxitone oxp configure --allow-verified @acme/oxp-gain
oxitone oxp configure --remove-verified @acme/oxp-gain
```

未收录的社区包只能手动安装。官方 `@oxitone` 插件要求配置审核目录，已收录的插件只能从该目录安装获批版本。
开启全局 `apply` 后，官方插件可自动更新。已验证的第三方插件还需要目录许可和用户逐包授权。后两条命令分别授权和取消授权。切换源或公钥路径会清除授权。

撤回的版本显示为 `revoked`，本地文件保留。签名与摘要校验不能隔离原生代码。安装独立版本也不会替换引擎内置代码，完全使用独立包的项目应关闭 `plugins.loadBuiltins` 并提供所需插件。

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
