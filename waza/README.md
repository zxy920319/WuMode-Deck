# Waza Engine · 网页预览

用同一套 TypeScript 播放逻辑预览招式、拖动起终点、调整播放速度和大小。预览页独立于 Deck 主窗口，三份示例和所有代码均内嵌在构建产物中。

## 运行

在 `waza/` 使用 Node.js 22.18+ 或 24 LTS 及 npm。

```sh
npm ci
npm test
npm run build
npm run preview
```

打开 [本机预览](http://127.0.0.1:4175/)，或直接打开 `dist/index.html`。预览命令启动时构建一次，改源码后重启。运行时无需网络、模型或桌面权限。

1. 初始画面停在示例的 55% 处。点播放从头开始。空格播放或暂停，拖动时间轴可逐帧查看，停止会清空特效层。
2. 拖动起点、终点或聚焦后按方向键。右上角可隐藏辅助线、重置位置或展开舞台，Esc 收起。
3. 在 JSON 编辑中修改颜色、图层或时间，点「应用并播放」。无效输入会显示错误，保留原包。导出使用当前编辑内容，招式库里的导出使用已加载包。
4. 网页只保留一个临时自定义槽位。切换招式会替换编辑草稿，导入或应用会替换自定义包。刷新前请导出。速度、音量、特效大小与锚点属于预览环境，不写入包。

在无窗口环境可用 `npm run inspect -- packs/dragon.json 1200` 校验文件并查看指定毫秒的图层采样结果。无效输入返回非零退出码。该命令不渲染、不访问桌面。

## 单文件招式包 v1

UTF-8 JSON，最多 64 KiB。以下示例可直接粘贴到编辑区。把星形的顶点、颜色和旋转角度换掉，即可生成新的飞行物。

```json
{
  "version": 1,
  "name": "星芒",
  "duration": 1400,
  "curve": [-0.38, 0.1],
  "assets": {
    "star": "M 0 -100 L 18 -18 L 74 0 L 18 18 L 0 100 L -18 18 L -74 0 L -18 -18 Z"
  },
  "layers": [
    {"shape":"trail","start":0,"end":1200,"from":0,"to":1,"size":42,"color":"#f2ad40"},
    {"shape":"sprite","asset":"star","start":0,"end":1200,"from":0,"to":1,"size":34,"rotation":270,"color":"#fff0ad"},
    {"shape":"sparks","start":1100,"end":1400,"from":1,"size":100,"color":"#ffe792"}
  ],
  "sounds": [{"at":1100,"ms":240,"hz":480,"toHz":100}]
}
```

| 字段 | 约定 |
|---|---|
| version / name / duration | 版本固定为 1，名称非空且最多 32 个 UTF-16 码元，时长 200–10000 毫秒 |
| curve | 三次贝塞尔的两个控制点分别在全程的 1/3、2/3 处。数组两数给出垂直偏移，范围 -1 到 1，单位为起终点距离。向右飞时负数向上 |
| layers | 1–16 层，按数组顺序从底到顶。每层独立计时，起止阶段自动淡入淡出 |
| shape | ring 光环、sparks 爆散、trail 拖尾、sprite 自定义多边形，另含 dragon、comet、lightning 三种内置绘制样式 |
| start / end | 毫秒，包含开始、不含结束，长度至少 1 毫秒，不超过总时长 |
| from / to | 路径参数 0–1，0 为起点，1 为终点。省略 to 时固定在 from |
| color / size | 六位十六进制颜色，以 # 开头。绘制尺寸 1–160，宿主统一缩放 |
| ease | 可选 linear、in、out、smooth，默认 linear |
| opacity / scaleTo | 可选透明度 0–1、结束尺寸倍数 0–4，均默认 1 |
| rotation | sprite、dragon、comet 可叠加旋转，单位为度，范围 ±1440，默认 0 |
| assets / asset | 最多 12 个内嵌实心多边形，用小写字母开头的短标识符索引。sprite 必须指定 asset。中心为 (0,0)，100 个单位对应 size。仅接受示例的 M、2–64 个 L、Z 和单空格分隔的有符号整数坐标，绝对值不超过 999 |
| sounds | 可选，最多 8 个本地合成音效。at 为开始毫秒，ms 为 10–1500 毫秒，不能超出总时长。hz 和 toHz 为起止频率 40–4000 Hz |

解析器只接受定义的字段，不载入脚本、URL、文件路径、任意 SVG 或外部音频。内置样式在渲染器中实现，可用数据组合与替换。v1 暂不支持位图序列和骨骼动画。

## 宿主接口与验证边界

```ts
import { WazaEngine } from './src/engine.ts'

const player = new WazaEngine(canvas, jsonText, {
  source: { x: 80, y: 240 }, target: { x: 680, y: 180 }
})
player.setVolume(0.35)
player.play() // 在用户操作中调用，以允许浏览器启用音频
```

宿主拥有透明 Canvas、像素比、锚点和业务事件。引擎只使用画布坐标，单实例同时播放一个招式。用 `load(text)` 替换包，`seek(ms)` 静音定位，`play(player.currentTime)` 从暂停处继续（末尾用 `play()` 重播），`stop()` 清空，卸载时调用 `dispose()`。调整画布后用 `setAnchors()` 更新坐标。时间轴从绝对时间采样，跳转无需从头回放。暂停或调音会切断当前音效，恢复时只调度未来的音效。

网页仅模拟起终点。真实会话归属、事件有效期与去重、Windows 跨屏 DPI、点击穿透、焦点和托盘生命周期需要由桌面宿主另行验证。动画结束不表示任务已送达。
