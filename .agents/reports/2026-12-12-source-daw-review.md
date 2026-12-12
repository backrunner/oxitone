# DAW 与源码双向转换审查

本轮验证以源文件为最终交付物。图形编辑先在候选文本上重新执行工程，检查请求范围内的音乐变化、
未选中对象和构建顺序，再由 Document Service 接受。保存测试关闭文档后从磁盘重新打开，
同时检查源码和快照。任意 TypeScript 工厂的副作用和外部输入无法靠有限样例穷举。

## 已复现的问题与回归入口

| 场景                                               | 修正后的行为                                                                                                  | 主要验证位置                                                                                                    |
| -------------------------------------------------- | ------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------- |
| 入口与共享模块返回同一个 Project                   | 优先改写入口的最终表达式。支持简洁箭头、对象结果中的 project 属性和本地导出绑定。具名导出的编辑在初始化后执行 | `packages/cli/test/project/project-session.test.ts`                                                             |
| 单片段自动化、裁切后复制、共享定义、停用的其他引用 | 将 Playlist 范围转换成源时间，保留控制点相对位置。独立编辑不影响其他片段。直接写入和工程级写入使用相同换算    | `packages/cli/test/project/project-automation.test.ts` 和 `packages/cli/test/source/arrangement-writer.test.ts` |
| 候选生成了新 ID，实体名恰好包含相同文本            | 仅转换有类型的实体引用。校验构建顺序，后续索引操作仍指向原目标                                                | `packages/cli/test/source/arrangement-writer.test.ts`                                                           |
| 外部删除未保存的模块，同时修改其他模块             | 区分缺失、空文件与断开的符号链接。解决时复核路径，保留草稿或接受删除，刷新同批其他文件，监听重建              | `packages/cli/test/project/project-session.test.ts`                                                             |
| 会话中更改入口、源码根或排除项                     | 保持最后一次接受的工程，拒绝保存与当前求值不一致的布局，支持撤销                                              | `packages/cli/test/source/project-config.test.ts`                                                               |
| 速度片段裁切后的曲线、跳变和终值                   | 按源偏移计算原曲线位置，并将跳变点映射回工程时间                                                              | `crates/transport/tests/tempo_playlist.rs`                                                                      |
| 钢琴窗定位与播放线、Pattern、自动化和采样预览      | 按当前源窗口投影，分开缓存不同偏移的曲线。跨循环的波形列取边界两侧的极值                                      | `apps/preview/tests/unit/{transport,pattern,automation,playlist}`                                               |
| 原生模块构建与正在运行的 macOS 文档进程重叠        | 对每个构建结果分别执行同一文件系统内的原子替换，避免覆盖进程正在使用的签名代码页                              | `packages/native-generated/scripts/build-native.mjs`                                                            |

## 端到端证据

- 自动化套件中 CLI 215 项、Core 236 项、Protocol 68 项、VS Code 扩展 3 项通过。
  Rust 工作区最后一轮 904 项通过、3 项忽略。一次并发重跑时 `sample_clip` 读到空 WAV 的哈希，
  复查同一路径时文件哈希已符合预期。单独重跑该套件 10 项及后续全套均通过。并发运行时仍应注意共享测试输出目录。
- `scripts/smoke/smoke-runtimes.mjs` 在 Node 26.13.1、Bun 1.3.14、Deno 2.9.8 通过。
  测试检查依赖变化时拒绝过期编辑，重新求值后写回并保存，连续两次原子替换文件后自动更新，
  以及无效代码和取消求值。该夹具的 CLI MIDI 和离线 WAV 在三个运行时逐字节相同。
- macOS 开发版 Preview 通过 `scripts/smoke/smoke-daw.mjs` 的 CODE、EDITING、AUTOMATION、
  CONTROLS、CONFIGURATION、SAMPLES、PATTERNS、INSERTS 场景。各场景使用临时工程、真实窗口、
  程序驱动的交互和模拟音频输出，核对保存后的源码和新文档中的音乐数据。
- VS Code 1.96.4 Extension Host 通过 `pnpm --filter oxitone-vscode test:host`。
  覆盖未保存的 TS、可见和隐藏缓冲区、保存与自动保存、撤销重做、并发版本竞争、断线重连、
  未保存的重启冲突和扩展启动 CLI。测试宿主将 ESM 客户端打包进 CommonJS，测试服务引用当前文档模块路径。
- 在 Apple Silicon 上保持一个已加载原生模块的文档，执行 `pnpm build:native` 后核对文件身份已变化、
  签名可验证、新旧进程均能读出引擎协议版本。原会话将速度改为 139 BPM，保存并从磁盘重开后仍为 139 BPM。
- `examples/after-the-horizon` 的一次内存验证读取了 46 个文件、44 条轨道、941 个 Pattern 片段、
  41 条自动化与 45 个 Channel。切换首条轨道静音时仅入口 `src/song.ts` 的草稿变化，
  撤销后逐文件文本相同。实际示例未执行 Save，保存重开证据来自临时工程。
- 运行 `node packages/cli/bench/source-daw.mjs` 和
  `cargo bench -p oxitone-bench --bench automation_evaluate -- --quick`。
  前者是 100 音符、2 个放置、48 kHz、128 帧、10 次测量的控制线程基准。
  在 Apple M5 Max、Node 26.13.1 上，最后一轮完整编辑接受、脏文件保存和重开工程的 p95
  分别约 221、80 和 203 ms。小样本的 p95 等于该轮最大值。两项基准均不测真实音频设备、回调时延或 xrun。

## 能力边界

- 自动化面板当前提交源坐标。指定单个 clip 的文档操作不支持只覆盖循环中的某一轮或保持点以后的片段，
  会拒绝该请求。可直接修改源曲线。波形是静态峰值预览，不代表效果器和动态调制后的输出。
- 不能确定安全改写位置或候选改变其他音乐数据时，拒绝语义写回。布局变更应在磁盘上完成后重开工程。
  不保证用户自定义插件、外部进程或依赖随时间变化时仍能精确重放。
