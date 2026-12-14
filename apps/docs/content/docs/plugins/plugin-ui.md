---
title: "插件面板与声明式 UI"
description: "在 GPUI 原生界面中打开和编辑音源/效果器面板，以及通过 ui/panel.json 为插件定义自定义界面。"
order: 3
---

在 `oxitone preview` 和 `oxitone daw` 中，点击混音台通道条顶部的 **FX 数量** 即可展开底部 **Chain**。面板跟随选中的通道、总线或主控，从左到右按信号顺序排列设备。点击设备标题打开独立插件窗口，再次点击会聚焦到原窗口。双击乐器通道条也能打开乐器窗口。

在 Chain 内按 ⌘/Ctrl+F，输入效果器名称或槽号（如 `#07`），按 Enter 或 Shift+Enter 在匹配项之间切换。**Bypassed** 可定位已旁通的效果器。搜索时所有设备仍按实际顺序排列。在 DAW 中可以拖动标题调整顺序，靠近面板边缘时会自动滚动。点击电源灯切换旁通，拖动旋钮调整常用参数或干湿比，使用 **+ Add FX** 在链尾添加效果器。

## 面板视图与交互编辑

每个插件窗口包含以下标签页：

- **Panel**：音源或效果器的主操作面板。例如波表合成器（Wavetable）分为 Oscillators、Tone、Modulation 和 Routing 四个页面，提供可拖动扫描位置的 12 层波表视图与 ADSR 示意图；所有效果器面板顶部都会固定保留 **Mix**（干湿比）与 **Bypass**（旁通）控件。
- **Inspect / Specs**：查看每个参数的当前值、源码或默认值来源、自动化标记，以及参数 ID、取值范围、映射方式和平滑参数。
- **Assets / Info**：查看绑定的采样资源、结构化状态、ABI 描述信息，以及校验后的动态库或 `.oxp` 路径、格式和 SHA-256 哈希。

在可编辑的 `oxitone daw` 模式下：

- 垂直拖动旋钮、水平拖动推子；在 EQ、滤波器、压缩器、限制器和多段动态曲线图上可以直接拖动节点同时调整两个轴的参数（按住 `Option/Alt` 单独调整 Q 值或 Knee，按住 `Shift` 精细微调，双击恢复默认值，按 `Esc` 取消当前拖动）。
- 一次完整的拖动在松手时合并为单条源码事务，撤销与重做会整体还原这一次操作。
- 使用 VST3 厂商原生窗口修改参数后，点击 **Apply state to code** 会校验插件类和实例哈希，再将当前参数与完整预设状态写回源码。

## 为 `.oxp` 插件打包自定义面板

内置插件、`.oxp` 包和动态库共用同一套 `PluginUiManifest` 声明格式。打包 `.oxp` 时可以直接附带 `ui/panel.json`，DAW 加载该插件时会自动启用：

```sh
oxitone oxp pack --manifest manifest.json --target darwin-arm64=libacme_gain.dylib --ui ui/panel.json -o dist/acme.gain.oxp
```

也可以在工程中调用 `project.registerPluginUi()` 覆盖某个插件版本的默认界面：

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

> 完整的控件类型、响应曲线绑定和 VST3 状态捕获规则见英文同步文档 [Instrument & Effect Windows](/docs/en/plugins/plugin-ui)。
