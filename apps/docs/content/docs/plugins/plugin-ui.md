---
title: "插件面板与声明式 UI"
description: "在 GPUI 原生工作室中打开、交互编辑音源与效果器面板，以及通过 ui/panel.json 为内置或 .oxp 插件定制界面。"
order: 3
---

在 `oxitone preview` 与 `oxitone daw` 中，双击混音台上的乐器条带，或在 **Details -> Chain** 中点击任意通道、总线或主控（Master）效果器卡片，即可打开该插槽的独立插件窗口；重复点击同一插槽会聚焦到已打开的窗口。

## 面板视图与实时交互

每个插件窗口包含多个工程视图：

- **Panel**：原生音源或效果器操作界面。例如波表合成器（Wavetable）包含 Oscillators、Tone、Modulation 与 Routing 页面，附带可拖拽扫描波形位置的 12 层波表预览与实时 ADSR 示意图；所有效果器面板顶部始终固定显示 **Mix（干湿比）** 与 **Bypass（旁通）** 控件。
- **Inspect / Specs**：列出全部参数值、源码与默认值来源、自动化标记、参数 ID、范围映射和平滑配置。
- **Assets / Info**：展示绑定采样资源、结构化状态、ABI 描述符以及经过校验的动态库或 `.oxp` 包路径、格式和 SHA-256 哈希。

在可编辑的 `oxitone daw` 模式下：

- 垂直拖拽旋钮、水平拖拽推子；在 EQ / 滤波器 / 压缩器 / 限制器与多段动态曲线图上可直接拖拽节点同时修改多个参数（按住 `Option/Alt` 微调 Q 值或 Knee，按住 `Shift` 精细调整，双击恢复默认，按 `Esc` 取消手势）。
- 一次拖拽手势在释放时作为一个原子源码事务提交，Undo/Redo 可完整恢复整次手势。
- 对于 VST3 厂商原生界面，点击 **Apply state to code** 可捕获当前参数与完整预设状态并经哈希校验后写入源码。

## 为 `.oxp` 插件内嵌声明式界面

内置插件、独立 `.oxp` 插件包与动态库共享同一套声明式布局 Schema（`PluginUiManifest`）。推荐直接将 `ui/panel.json` 打包进 `.oxp`：

```sh
oxitone oxp pack --manifest manifest.json --target darwin-arm64=libacme_gain.dylib --ui ui/panel.json -o dist/acme.gain.oxp
```

也可以在工程代码中调用 `project.registerPluginUi()` 覆盖指定插件版本的面板布局：

```ts
import type { PluginUiManifest } from "oxitone";

const echoPanel: PluginUiManifest = {
  uiVersion: "1.0",
  pluginId: "oxitone.delay",
  pluginVersion: "1.0.0",
  title: "Echo",
  pages: [
    {
      id: "main",
      label: "Main",
      sections: [
        {
          id: "timing",
          title: "Timing",
          controls: [
            { kind: "knob", parameterId: "timeBeats", label: "Time" },
            { kind: "knob", parameterId: "feedback", label: "Feedback" },
          ],
        },
      ],
    },
  ],
};
```

> 完整的控件类型、图表绑定与 VST3 捕获契约可参阅英文同步文档 [Instrument & Effect Windows](/docs/en/plugins/plugin-ui)。
