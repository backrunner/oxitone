# OXP 发布与目录维护

公共目录中的每个插件都有自己的 npm 包和 SemVer。npm 负责账号、组织、发布权限和包存储。GitHub 维护允许进入目录的版本和发布者。Cloudflare Workers Static Assets 只提供签名目录和审核过的 OXP1 文件，不接收上传，也不保存用户凭据。安装用户无需注册。

付费或企业内部插件可直接使用[私有 Registry 范本](private/README.md)和[授权 API](private/openapi.yaml)。供应商管理账号、产品和授权，客户端按插件 ID 选择来源。私有包无需提交至此公共目录。

## 首批发布

`official.json` 列出 52 个可独立导出的内置插件、Bitwave 和 Patina。示例 `example.drums` 与测试夹具 `fixture.gain` 只参与开发构建。建议先以 Patina 和 Bitwave 试发，验证实际签名、安装和升级后，分批提交其余 52 个。它们的宿主内嵌版继续随引擎发布。

在已初始化子模块的 macOS 工作区安装 Node 24+、pnpm、npm 11.20、Xcode 命令行工具及两个 Rust 目标。每次构建使用新的输出目录，避免覆盖审核中的文件。

```sh
pnpm install --frozen-lockfile
pnpm --filter @oxitone/protocol build
pnpm --filter @oxitone/oxp build
rustup target add aarch64-apple-darwin x86_64-apple-darwin
pnpm release:oxp plan --check-npm
pnpm release:oxp build --plugins oxitone.patina,oxitone.bitwave --out target/oxp-pilot
pnpm release:oxp build --out target/oxp-batch
```

- `plan` 对照 `releases.json`。加 `--check-npm` 对未收录的精确版本执行匿名查询。已公开的版本标成 `awaiting-review`，继续走收录流程。404 只表示这次未查到公开版本，仍需检查组织权限及 npm 待审批队列。
- `build` 只处理 `pending`，编译双架构动态库，合并并检查两个切片，保留面板、预设和类型，生成 `npm/*.tgz`、`receipts.json` 并执行离线 npm 发布预演。默认使用本地临时签名，回执标记为 `signed: false`，不能提交收录。显式 `--signed` 会使用 Developer ID 并向 Apple 提交公证。
- 以后只改 `official.json` 中需要发布的版本，例如仅把 `oxitone.patina` 从 `1.0.0` 改为 `1.0.1`。Rust 导出入口、OXP 清单、声明文件和 npm 版本会一同更新。无需改根版本、宿主 tag 或其他包。共享 DSP 变更需审核影响范围，逐项选择要发版的插件。已发布的版本不能覆盖，修复需递增版本。

### 生产权限与 npm 提交

1. 保护 `main`，对 `registry/`、发布工作流、校验器及其依赖要求维护者审核，启用必需的目录检查。限制 GitHub 环境 `oxp-publish` 与 `oxp-catalog` 只能从受保护的 `main` 部署，设置独立审批人。保持 `oxp-test` 无密钥。仓库变量 `OXP_TEAM_ID` 固定官方 Apple Team ID。签名和公证沿用现有 Release 的 Apple 凭据，具体变量见 [发布工作流](../.github/workflows/oxp-publish.yml)。
2. 在 GitHub Actions 打开 **OXP packages**。先运行 `dry-run`。初次向 npm 创建包时，可用 `bootstrap` 和短期、最小权限的 `OXP_BOOTSTRAP_TOKEN` 提交待审核包，完成后移除凭据。新包会产生公开占位版本，不能把这一步当成预演。核对 npm 来源证明、回执和内容后，由维护者用 2FA 批准。参阅 [npm staged publishing](https://docs.npmjs.com/staged-publishing/)。
3. 已创建的包逐个绑定 [npm Trusted Publishing](https://docs.npmjs.com/trusted-publishers/) 到 `backrunner/oxitone`、`oxp-publish.yml`、环境 `oxp-publish`，只允许暂存。可在 npm 设置中绑定，或登录后按下面示例配置。后续选择 `stage` 用 OIDC 和来源证明提交，仍由维护者审批。批次中断时先核对 npm 的 staged 列表，重跑时只选未提交的 ID。

```sh
npm trust github @oxitone/oxp-patina --repository backrunner/oxitone \
  --file oxp-publish.yml --environment oxp-publish --allow-stage-publish --no-allow-publish
```

### 收录与部署

从工作流下载 `oxp-receipts`。npm 批准并能读到确切版本后，在配置了公开 `OXP_TEAM_ID` 的 Mac 上生成候选清单。也可以按精确包名补录已公开版本。

```sh
pnpm catalog:oxp propose --receipts /path/to/receipts.json
# 或只提交一个已公开的版本
pnpm catalog:oxp propose @oxitone/oxp-patina@1.0.0
```

审核 `target/oxp-proposal.json` 的增量后，将新增行追加至 `registry/releases.json` 并开 PR。候选文件已存在时需先归档。CI 对比基线，保护历史记录，按精确版本重取 npm 包，校验 SHA-512、OXP 摘要和包结构。Sigstore 验证 GitHub 证书、工作流、分支和签名声明中的包名与摘要。随后校验 macOS 通用架构和 Apple Developer ID 团队。整个审核流程不加载插件、不安装插件依赖。

配置 `oxp-catalog` 环境的 Ed25519 PEM 私钥 `OXP_REGISTRY_SIGNING_KEY`、公钥变量 `OXP_REGISTRY_PUBLIC_KEY`、Cloudflare 凭据 `CLOUDFLARE_API_TOKEN` 和账户变量 `CLOUDFLARE_ACCOUNT_ID`。私钥只交给签名步骤。合并后从 `main` 手动触发 **OXP catalog**，部署到 `oxitone-plugins` Worker。用独立可信渠道分发公钥及实际 HTTPS 地址。客户端校验签名后才下载摘要命名的包。

```sh
oxitone oxp configure --registry "$OXP_INDEX_URL" --public-key ./registry-public.pem --mode check
oxitone oxp install @oxitone/oxp-patina@1.0.0 --global
oxitone oxp update oxitone.patina --global --check
oxitone oxp configure --mode apply
```

## 第三方与撤回

每个第三方 ID 需在 `publishers.json` 的 `verified` 下单独登记。以下示例中的团队号需换成真实核验结果。

```json
{
  "acme.gain": {
    "repository": "acme/gain",
    "workflow": "publish.yml",
    "ref": "refs/heads/main",
    "teamId": "ABCDE12345",
    "redistribute": true,
    "autoUpdate": false
  }
}
```

审核仓库归属、npm scope、协议和再分发授权、原生代码与公证凭证，再审核具体版本。第三方自行完成公证，目录的 Developer ID 检查无法证明公证已经完成。第三方自动更新同时要求维护者开放 `autoUpdate` 和用户逐包同意。未收录社区包只有显式指定完整 npm 包名和版本才能安装。

- 撤回一个版本时，把完整 `@scope/oxp-name@version` 追加到 `releases.json` 的 `revoked`，保留原始回执。封禁发布者时，把插件 ID 或 `@scope` 加到 `publishers.json` 的 `blocked`。合并、重建、签名并重新部署。
- 被撤回或封禁的包不再镜像，配置该目录的客户端会阻止从目录安装，扫描提示 `revoked`。本地文件、运行中的图和项目锁保持原样。用户需主动切换至可信版本。未配置目录或离线的用户无法获知新撤回。
- 每次部署会重新核验全部有效 npm 版本。上游丢失或核验失败时停止发布，保留上一次部署。确认下架后再撤回对应版本。目录上限 4096 条、索引 4 MiB、单个 OXP 25 MiB，超限需调整分发方案。
