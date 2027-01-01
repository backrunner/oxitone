# 私有 OXP Registry 范本

这个 Cloudflare Worker 按产品分发付费插件。供应商负责账号、付款和授权，Oxitone 负责下载、验签、宿主兼容检查和并排安装。供应商也可以在自己的 HTTPS 服务上实现同一套[只读 API](openapi.yaml)。整个流程无需发布到 npm 或加入 Oxitone 公共目录。

例如 `pro` 产品包含 `acme.pro.delay` 和 `acme.gain`。两者可独立发版。所有拥有该产品权益的账号看到相同的签名索引。不同套餐可使用不同产品目录。需要按单个插件授权时，可以为每个插件建独立产品。

## 1. 离线生成产品目录

从源码运行 CLI 时，先按[仓库构建说明](../../README.md#run-from-a-checkout)安装 Node.js 24+、pnpm、Rust 和 Xcode 命令行工具。然后在仓库根目录运行下面的命令。

```sh
git submodule update --init --recursive
pnpm install --frozen-lockfile
pnpm --filter '@oxitone/cli...' build
pnpm test:oxp-release
```

请将已验证的单文件 `.oxp` 放入独立的 `releases/pro` 目录。每次发版保留仍受支持的旧版本，以便更新器验证已安装副本。插件 ID 遵循普通 OXP 规则，`oxitone.*` 保留给官方。不要把私有包放到公共目录的构建输入中。

Ed25519 私钥只用于离线构建。以下命令创建新密钥目录，只在初次设置时执行。备份私钥并通过独立可信渠道交付公钥。

```sh
umask 077
keys="$(mktemp -d "$HOME/oxp-signing.XXXXXXXX")"
openssl genpkey -algorithm Ed25519 -out "$keys/signing.pem"
openssl pkey -in "$keys/signing.pem" -pubout -out "$keys/vendor.pem"
```

在受信任的构建进程中注入私钥。以下命令只在本地生成文件。后续构建可通过密钥管理器注入同名环境变量。

```sh
OXP_REGISTRY_SIGNING_KEY="$(cat "$keys/signing.pem")" \
  node packages/cli/dist/index.js oxp registry ./releases/pro \
  --product-id pro --out registry/private/assets \
  --signing-key-env OXP_REGISTRY_SIGNING_KEY
```

输出目录为 `assets/v1/pro/`，只含 `registry.json`、`registry.json.sig` 和以 OXP 摘要命名的包。每个产品目录只能生成一次。更新时在新的构建目录中生成全部需要的产品，检查后整体切换 Wrangler 的 `assets.directory`。新目录请命名为 `registry/private/assets-<版本>`，Git 会忽略以 `assets` 开头的目录。每次部署都是完整快照，切勿合并已撤回文件。范本限制单包 25 MiB。更大文件可在授权后从私有对象存储流式返回，同一 URL 下直接响应，客户端上限 512 MiB。

CLI 同时要求令牌和 License ID。自建服务可用 `writePrivateOxpRegistry(input, {outputDirectory, signingKey, access})` 定制策略。`signingKey` 为 PEM 私钥或 Node.js `KeyObject`。以下为撤回旧版时的 `access` 示例，摘要替换为旧包的 `oxpSha256`。将被撤回的包移出构建输入并保留撤回记录。

```json
{
  "productId": "pro",
  "tokenRequired": true,
  "licenseIdRequired": true,
  "revoked": [
    {
      "pluginId": "acme.gain",
      "pluginVersion": "1.0.0",
      "oxpSha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
    }
  ]
}
```

## 2. 对接授权

[worker.mjs](worker.mjs) 中的 `authorize` 是替换点。范本把小规模授权记录保存在 Worker Secret `OXP_LICENSES` 中。生产服务可改为调用自己的账户系统校验访问令牌、许可证归属、订阅期限及产品权益。授权系统不可用时返回 503，禁止放行。对令牌签发、认证失败和下载量分别限流，按内部账号标识审计，避免记录请求头或原始 License ID。

每个 License ID 在同一份授权表中唯一。请为每份授权生成至少 32 个随机字节作为不透明令牌，编码为 base64url，通过安全渠道发给客户。只存储**令牌文本**的 SHA-256 小写十六进制摘要。License ID 用于定位授权，单独的可猜测编号不适合作为付费凭据。示例中的占位数据不能直接用于生产。

```json
{
  "formatVersion": 1,
  "grants": [
    {
      "licenseId": "example-license-001",
      "tokenSha256": "0000000000000000000000000000000000000000000000000000000000000000",
      "products": ["pro"],
      "expiresAt": "2030-01-01T00:00:00.000Z",
      "disabled": false
    }
  ]
}
```

`expiresAt` 采用 UTC 毫秒格式。续订时更新到期日，退款时设置 `disabled`，泄露时轮换令牌和摘要。已有安装继续可用，也能离线编译和播放。此机制只限制分发，无法远程删除文件或阻止已下载的包被复制。

## 3. 验证与部署

`wrangler.jsonc` 中的 `assets.run_worker_first` 必须为 `true`，确保静态文件也先经过授权。请参考 Cloudflare 的 [Worker 路由说明](https://developers.cloudflare.com/workers/static-assets/routing/worker-script/)和 [Secrets 文档](https://developers.cloudflare.com/workers/configuration/secrets/)。不要给同一资产目录另开公开站点、公共桶或绕过 Worker 的 CDN 缓存规则。私钥不能进入 Worker、静态目录或代码仓库。

在本地使用测试授权表。Wrangler 从配置旁边的 `.dev.vars` 读取单行 `OXP_LICENSES='<压缩后的测试 JSON>'`。该文件已被 Git 忽略。使用受本机信任、包含本地服务地址的测试证书，通过 `NODE_EXTRA_CA_CERTS` 将测试 CA 提供给 CLI。保留 TLS 校验。

```sh
pnpm --dir apps/docs exec wrangler deploy --dry-run --no-autoconfig \
  --config ../../registry/private/wrangler.jsonc
pnpm --dir apps/docs exec wrangler dev --local --local-protocol https \
  --config ../../registry/private/wrangler.jsonc \
  --https-key-path "$TLS_KEY" --https-cert-path "$TLS_CERT"
```

准备部署时，先在自己的 Cloudflare 账号下设置独立的 Worker 名称、域名和访问策略。以下两条命令会修改远端。先部署受保护的脚本，再用 Wrangler 的交互输入提交压缩后的授权表。缺少 Secret 时有效格式的认证请求会返回 503。公共目录工作流不会部署本范本。

```sh
pnpm --dir apps/docs exec wrangler deploy --no-autoconfig --config ../../registry/private/wrangler.jsonc
pnpm --dir apps/docs exec wrangler secret put OXP_LICENSES --config ../../registry/private/wrangler.jsonc
```

## 4. 安装和独立更新

由用户的凭据管理器在运行 CLI 或启动 DAW 时注入 `ACME_TOKEN` 与 `ACME_LICENSE_ID`。CLI 参数仅接受环境变量名。环境变量对同一进程内的代码可见。处理不受信任的工程时，建议在独立 CLI 进程中完成安装和更新，退出后再启动 DAW。也可通过 SDK 回调按需获取短期凭据。完整的 CLI 可以用 `node packages/cli/dist/index.js` 代替 `oxitone`。

```sh
oxitone oxp configure --source acme \
  --registry https://plugins.example.invalid/v1/pro/registry.json \
  --public-key ./vendor.pem --product-id pro --plugins acme.pro.delay,acme.gain \
  --token-env ACME_TOKEN --license-id-env ACME_LICENSE_ID --mode check
oxitone oxp scan --source acme --global
oxitone oxp install acme.pro.delay@1.0.0 --source acme --global
oxitone oxp update acme.pro.delay --source acme --global --check
oxitone oxp configure --source acme --mode apply
```

`check` 只检查，`apply` 在用户全局目录并排安装兼容稳定版。`off` 关闭该源的后台请求并保留 ID 绑定。手动扫描或更新仍请求当前索引。`oxitone oxp configure --remove-source acme` 删除绑定后，默认源可以重新匹配这些 ID。其他账号或设备需要各自配置授权。分发付费插件时建议全局安装，避免将插件文件随工程一起分享。

## 5. 自建服务协议

完整的 [OpenAPI 3.1](openapi.yaml) 引用 [Registry v1 JSON Schema](../../schemas/oxp-registry.schema.json)。本范本仅支持以下三个 GET 请求。对每次请求均验证 [Bearer 令牌](https://www.rfc-editor.org/rfc/rfc6750#section-2.1)和 `X-Oxitone-License-Id`，不接受 URL 凭据、查询参数或重定向。返回 `Cache-Control: private, no-store`。

| 路径                                | 200 响应                                                |
| ----------------------------------- | ------------------------------------------------------- |
| `/v1/{productId}/registry.json`     | 至多 4 MiB 的 UTF-8 JSON，`access.productId` 与路径一致 |
| `/v1/{productId}/registry.json.sig` | Ed25519 对上行原始字节的 64 字节签名，保留换行          |
| `/v1/{productId}/{oxpSha256}.oxp`   | 索引同目录的固实 OXP1 二进制，摘要来自 OXP1 页脚        |

签名索引包含 `formatVersion: 1`、`releases` 和 `access`。每条 release 提供插件 ID、版本、厂商、类型、ABI、宿主范围、文件名、OXP 摘要和各目标二进制摘要。禁止把个人信息放进这些字段。自建服务可只要求一种凭据并同步调整签名策略和服务端校验。CLI 仅发送用户显式指定的凭据，服务端不能通过索引指定环境变量或改变下载目的地。

| 状态码    | 处理                                            |
| --------- | ----------------------------------------------- |
| 401       | 缺少凭据或不匹配，重新获取令牌并检查 License ID |
| 403       | 授权过期、禁用或不含该产品，核对购买记录        |
| 404 / 405 | 资源不存在或方法不支持，核对路径和构建快照      |
| 503       | 授权表无效或上游故障，服务恢复后重试            |

上线前对三个路径逐一测试匿名访问、错误凭据、过期授权和跨产品访问。对合法授权验证首次安装、升级、撤回与损坏签名。已授权的每个产品目录必须只包含允许此套餐访问的文件。
