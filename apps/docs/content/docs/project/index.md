---
title: "项目与工程规范"
description: "Oxitone 的本地必跑验证命令、macOS CI 机制以及贡献与安全报告入口。"
order: 1
---

本节介绍仓库的自动化校验流程、性能基准、开发约定与安全报告渠道。

## 本地必跑检查

提交代码改动前，请确保以下 TypeScript 和 Rust 检查全部通过：

```sh
pnpm format:check
pnpm lint
pnpm typecheck
pnpm test
cargo fmt --all --check
cargo test --workspace
```

涉及插件接口或音频 DSP 的改动，还应验证全部独立 `.oxp` 打包以及对应的专项基准测试：

```sh
pnpm build:oxp --all
cargo bench -p oxitone-bench --bench plugin_process
```

## 本节文档

- [测试、基准与 macOS CI](/docs/project/ci)
- [参与贡献与安全策略](/docs/project/contributing)
