---
title: "项目与工程规范"
description: "了解 Oxitone 的开发检查清单、macOS CI 矩阵、无声音频测试规范以及开源贡献与安全报告流程。"
order: 1
---

Oxitone 遵循严格的实时音频工程规范，确保每一次提交都在 TypeScript 与 Rust 双栈上保持高可靠性与确定性。

## 必跑验证命令

在提交实现类改动前，本地与 CI 均执行以下验证：

```sh
pnpm format:check
pnpm lint
pnpm typecheck
pnpm test
cargo fmt --all --check
cargo test --workspace
```

针对插件与音频核心改动，同时运行 OXP 独立打包与聚焦基准测试：

```sh
pnpm build:oxp --all
cargo bench -p oxitone-bench --bench plugin_process
```

## 深入查阅

- [测试、基准与 macOS CI](/docs/project/ci)
- [参与共建与安全策略](/docs/project/contributing)
