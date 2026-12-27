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

## 使用自己的素材

1. 在「素材」中点击上传，或把图片和音效一起拖到页面。选择单张透明 PNG、多张 PNG 或一个动态 WebP。序列按文件名自然排序，例如 1、2、10。WebP 需要支持 ImageDecoder 的浏览器，建议在新版 Chrome 或 Edge 打开。
2. 调整名称、演出时长、画面大小和序列帧率。图片沿起终点飞行，保持宽高比和透明度。序列按 1–60 fps 循环，WebP 按原始帧时长循环。总时长决定演出结束点，过长的素材会截断。替换图片会保留已有图片图层及运动参数。移除图片回到默认示例并保留音效。
3. 可选一个 WAV、MP3 或 OGG，拖动「音效起点」设置延迟。自定义音效替代合成音效，仅播放一次，演出结束时停止。可以先选内置招式，再只替换声音。
4. 点击「预览招式」，满意后点「导出 .waza」。在另一页用「导入招式包」打开下载的文件，或直接拖入。原始文件内容连同其中已有的元数据会打进包，程序不额外写入本机路径。上传和解码均在浏览器本地完成。

素材合计最多 32 MiB。单边最多 4096 像素，最多 180 帧，全部帧合计最多 4800 万像素。音效最多 8 MiB、30 秒，以浏览器支持的编码为准。若失败会保留原招式，缩小图片、减少帧数或替换无效文件后重试。

## .waza 容器 v1

使用无压缩的 ZIP STORE，文件名固定。程序验证本地头、CRC、目录、条目集合和清单。为保证校验一致，请在页面编辑后重新导出，通用工具重新压缩或改变 ZIP 头可能导致拒绝。

| 路径 | 内容 |
|---|---|
| manifest.json | UTF-8，最多 64 KiB。version 为 1，timeline 为下方时间轴对象，kind 为 png、webp 或 null，count 为图片文件数，fps 为 PNG 帧率，sound 为 wav、mp3、ogg 或 null，offset 为音效起点毫秒数 |
| frames/000.png 等 | 单图或连续编号的 PNG，从 000 开始 |
| image.webp | 与 PNG 互斥，动画保留原文件 |
| sound.wav、sound.mp3 或 sound.ogg | 最多一个音效 |

含图片的时间轴至少有一个 `shape: "image"` 图层。所有此类图层共享该素材，以各自起点为第零帧，长边按两倍 size 绘制，可用 rotation 旋转。图层统一保留 color 字段，图片使用自身颜色。只有不带二进制素材的招式才能从 JSON 面板单独导出 JSON。

无窗口校验可运行 `npm run inspect -- packs/dragon.json 1200` 或 `npm run inspect -- example.waza 1200`。命令检查包结构与时间轴并返回指定毫秒的图层采样，无效结构返回非零退出码。实际媒体解码在浏览器执行。

无窗口调用也可直接复用打包 API。以下示例在 Node.js 中给已有包替换音效。仅传入已授权的本地文件，调用方应先核对输入大小和编码。打包函数不替代浏览器的实际解码。

```js
import { readFile, writeFile } from 'node:fs/promises'
import { bundle, unpack } from './src/archive.ts'
import { readAssets } from './src/media.ts'

const { text, media } = unpack(await readFile('example.waza'))
const sound = new File([await readFile('effect.wav')], 'effect.wav')
const updated = await readAssets([sound], media)
const result = bundle(text, updated)
await writeFile('variant.waza', new Uint8Array(await result.arrayBuffer()), { flag: 'wx' })
```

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

解析器只接受定义的字段，不载入脚本、URL、任意文件路径或 SVG。独立 JSON 不能引用外部图片或音频。含素材的招式使用 .waza 容器。

## 宿主接口与验证边界

```ts
import { WazaEngine } from './src/engine.ts'

const player = new WazaEngine(canvas, jsonText, {
  source: { x: 80, y: 240 }, target: { x: 680, y: 180 }
})
player.setVolume(0.35)
player.play() // 在用户操作中调用，以允许浏览器启用音频
```

宿主拥有透明 Canvas、像素比、锚点和业务事件。引擎使用画布坐标，单实例同时播放一个招式。用 `load(text, playback?)` 替换包，宿主管理已解码的帧和音效。用 `seek(ms)` 静音定位，`play(player.currentTime)` 从暂停处继续（末尾用 `play()` 重播），`stop()` 清空，卸载时调用 `dispose()`。调整画布后用 `setAnchors()` 更新坐标。恢复时按绝对时间采样画面，自定义音效从相应偏移继续，合成音效只调度未来的事件。

网页仅模拟起终点。真实会话归属、事件有效期与去重、Windows 跨屏 DPI、点击穿透、焦点和托盘生命周期需要由桌面宿主另行验证。动画结束不表示任务已送达。
