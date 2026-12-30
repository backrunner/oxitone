---
title: "插件面板与声明式 UI"
description: "在 GPUI 原生界面中打开和编辑音源/效果器面板，以及通过 ui/panel.json 为插件定义自定义界面。"
order: 3
---

在 `oxitone preview` 和 `oxitone daw` 中，点击混音台通道条顶部的 **FX 数量** 即可展开底部 **Chain**。面板跟随选中的通道、总线或主控，从左到右按信号顺序排列设备。点击设备标题打开独立插件窗口，再次点击会聚焦到原窗口。双击乐器通道条也能打开乐器窗口。

在 Chain 内按 ⌘/Ctrl+F，输入效果器名称或槽号（如 `#07`），按 Enter 或 Shift+Enter 在匹配项之间切换。**Bypassed** 可定位已旁通的效果器。搜索时所有设备仍按实际顺序排列。在 DAW 中可以拖动标题调整顺序，靠近面板边缘时会自动滚动。点击电源灯切换旁通，拖动旋钮调整常用参数或干湿比，使用 **+ Add FX** 在链尾添加效果器。

## 面板视图与交互编辑

内置设备在轨道、混音台、插件库和编辑器里沿用同一组图标与颜色。点击轨头的设备图标可直接打开乐器。

![Glass Harbor 的三振荡器波表面板](/screenshots/wavetable.png)

[查看波表面板原图](/screenshots/wavetable.png)

窄窗口一次显示一张响应图，用图标题旁的左右箭头切换。控件较多时，用顶部按钮切换分组。比如点击 **Osc C** 查看第三个振荡器，或点选 EQ 频段、Noise 滤波节点，查看对应的旋钮。切换分组不会改动工程。

- **Wavetable** 在二维波形和 12 层源表切片之间切换。展开 Bank 可在同一区域翻页选波表。选择音色库或自定义帧后，点击下方八幅缩略图可直接跳到对应位置，也可拖动主图连续扫描。Harmonics 显示当前周期的前 32 个分音。
- **EQ** 和 **Dynamic EQ** 的频段、控制点和旋钮按色对应。拖动控制点同时调频率和增益，按住 Option 调节 Q。右轴按 dBFS 显示整条效果链处理后的通道、总线或主输出频谱。点击 **Channel out**、**Bus out** 或 **Master out** 隐藏或显示频谱。Filter 和 Nonlinear Filter 也提供这项功能。
- **Compressor** 的阴影标出软拐点和偏离单位增益的范围。拖动 T 可调阈值和补偿增益，按住 Option 拖动只调拐点。LFO 深度为零时，右图显示检测器电平跃升到 0 dB 时的增益衰减预览，A 和 R 可分别拖动调节起音、释放时间。
- **Noise** 在频响曲线上显示滤波点 F。左右拖动调节截止频率，上下拖动调节共振。关闭主滤波器后，低切仍然生效。
- **Delay** 显示反馈滤波前最多八次回声，可直接拖动调节左右偏移和反馈。**Reverb** 在房间图旁按频率显示预期衰减 60 dB 所需的时间，拖动房间里的控制点调节衰减和阻尼。
- **Tape** 的两个卷盘分别调节 Wow 和 Flutter，外圈指针显示调制量。播放时卷芯按 15 或 30 ips 转动，暂停、旁路或启用“减弱动态效果”时保持静止。饱和度与音色响应各有一张图。
- **Sampler**、**Slicer** 和 **Convolver** 显示已绑定素材的真实波形和时长。Slicer 还会标记等分切片位置。点击波形可以选择其他采样，也可直接拖入音频。**Multisampler** 和 **Drumkit** 可以从键区或打击垫跳到对应采样，素材较多时用左右箭头翻页。

插件窗口提供以下视图。

- **Panel**：音源或效果器的主操作面板。例如波表合成器（Wavetable）分为 Oscillators、Tone、Modulation、Curves 和 Routing 五个页面，提供可拖动扫描位置的 12 层波表视图与 ADSR 示意图；效果器面板顶部固定保留 **Mix**（干湿比）与电源开关。分析器不改变音频信号，顶部显示采样点和实时状态。
- **Inspect / Specs**：查看每个参数的当前值、源码或默认值来源、自动化标记，以及参数 ID、取值范围、映射方式和平滑参数。
- **Assets / Info**：查看绑定的采样资源、结构化状态、ABI 描述信息，以及校验后的动态库或 `.oxp` 路径、格式和 SHA-256 哈希。

在可编辑的 `oxitone daw` 模式下：

- 垂直拖动旋钮、水平拖动推子；在 EQ、滤波器、压缩器、限制器和多段动态曲线图上可以直接拖动节点同时调整两个轴的参数（按住 `Option/Alt` 单独调整 Q 值或 Knee，按住 `Shift` 精细微调，双击恢复默认值，按 `Esc` 取消当前拖动）。
- 一次完整的拖动在松手时合并为单条源码事务，撤销与重做会整体还原这一次操作。
- 使用 VST3 厂商原生窗口修改参数后，点击 **Apply state to code** 会校验插件类和实例哈希，再将当前参数与完整预设状态写回源码。

## 在效果链里看信号

把分析器插在需要检查的位置。Freeze 保留当前读数，旁路时暂停测量。

- **Spectrum** 标出主曲线的峰值频率、音名和电平。悬停时显示十字线读数，电平已扣除显示倾斜的影响。
- **Oscilloscope** 以毫秒或拍数显示波形。Trigger 模式可直接拖动触发线，左右分轨时用左声道触发，叠加和 Mid/Side 模式用中置信号。悬停可读两个采样值。
- **Vectorscope** 默认在 Lissajous M/S 菱形图中显示以中心为原点的点云。每对左右声道采样落一个点，重叠越多越亮。两条斜轴分别代表左右声道。左右声道相同呈竖线，等幅反相呈横线。切换到 XY L/R 后，横轴为左声道，纵轴为右声道。Persistence 控制 33–267 ms 的余辉。相关性、宽度和左右平衡按最近 100 ms 计算，任一声道静音时相关性留空。
- **Spectrogram** 按速度显示最近 3.2、6.4 或 12.8 秒的采样。Stereo 合并左右声道功率，反相信号也可见。悬停可读该格的相对时间、音高和原始电平。
- **Loudness** 并排列出综合、瞬时和短时响度，以及真峰值和峰均比。拖动参考线可设置目标 LUFS。Reset 只清空这个实例的测量历史。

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
