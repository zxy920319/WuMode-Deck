import {
  createElement,
  FolderOpen,
  Download,
  Waypoints,
  Scan,
  Expand,
  Minimize,
  Move,
  Play,
  Pause,
  RotateCcw,
  Square,
  Repeat,
  Volume2,
  VolumeX,
  Layers,
  Braces,
  Check,
  ImagePlus,
  Images,
  AudioLines,
  Trash2,
} from 'lucide'
import { bundle, unpack, maxArchive, emptySources, type Sources } from './archive.ts'
import { readAssets, decodeFrames, decodeAudio, release, type Playback } from './media.ts'
import { WazaEngine } from './engine.ts'
import { maxBytes, parsePack, position, type Point } from './pack.ts'
import { paint } from './render.ts'
import dragon from '../packs/dragon.json'
import comet from '../packs/comet.json'
import storm from '../packs/storm.json'

const $ = <T extends HTMLElement = HTMLElement>(id: string) => document.getElementById(id) as T
const input = (id: string) => $<HTMLInputElement>(id)
const icons = {
  ImagePlus,
  Images,
  AudioLines,
  Trash2,
  FolderOpen,
  Download,
  Waypoints,
  Scan,
  Maximize: Expand,
  Minimize,
  Move,
  Play,
  Pause,
  RotateCcw,
  Square,
  Repeat,
  Volume2,
  VolumeX,
  Layers,
  Braces,
  Check,
}
document
  .querySelectorAll<HTMLElement>('[data-icon]')
  .forEach((i) => i.replaceWith(createElement(icons[i.dataset.icon as keyof typeof icons])))
function icon(id: string, node: typeof Play, title: string) {
  $(id).replaceChildren(createElement(node))
  $(id).title = title
}
const packs = [dragon, comet, storm].map((p) => JSON.stringify(p, null, 2))
let active = 0,
  pack = parsePack(packs[0]),
  loop = false,
  muted = false,
  guides = true,
  zoom = 1
const defaults = () => ({ source: { x: 0.13, y: 0.63 }, target: { x: 0.87, y: 0.48 } })
let anchors = defaults()
const stage = $('stage'),
  grid = $<HTMLCanvasElement>('grid'),
  fx = $<HTMLCanvasElement>('fx')
const editor = $<HTMLTextAreaElement>('json')
const engine = new WazaEngine(fx, packs[0], anchors)
const slider = (id: string) => {
  const el = input(id)
  el.style.setProperty(
    '--progress',
    (100 * (+el.value - Number(el.min))) / (+el.max - Number(el.min)) + '%',
  )
  return Number(el.value)
}
function updateSettings() {
  const speed = slider('speed'),
    size = slider('size'),
    volume = slider('volume')
  $('rate').textContent = speed / 100 + '×'
  $('zoom').textContent = size + '%'
  $('level').textContent = (muted ? 0 : volume) + '%'
  icon('mute', muted || !volume ? VolumeX : Volume2, muted || !volume ? '开启音效' : '静音')
  $('mute').ariaPressed = String(muted || !volume)
  engine.setVolume(muted ? 0 : volume / 100)
  engine.scale = (zoom * size) / 100
  engine.render()
}
$('speed').oninput = () => {
  engine.setSpeed(+input('speed').value / 100)
  updateSettings()
}
$('size').oninput = () => {
  engine.scale = (zoom * slider('size')) / 100
  $('zoom').textContent = input('size').value + '%'
  engine.render()
}
$('volume').oninput = () => {
  muted = false
  updateSettings()
}
$('mute').onclick = () => {
  muted = !muted
  if (!+input('volume').value) {
    input('volume').value = '45'
    muted = false
  }
  updateSettings()
}
$('defaults').onclick = () => {
  input('size').value = input('speed').value = '100'
  input('volume').value = '45'
  muted = false
  engine.setSpeed(1)
  updateSettings()
}

function layout() {
  const w = stage.clientWidth,
    h = stage.clientHeight,
    dpr = Math.min(devicePixelRatio, 2)
  if (!w || !h) return
  zoom = Math.min(w / 810, h / 450, 1.65)
  const point = ({ x, y }: Point) => ({ x: x * w, y: y * h })
  const abs = { source: point(anchors.source), target: point(anchors.target) }
  for (const canvas of [grid, fx]) {
    if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) {
      canvas.width = Math.round(w * dpr)
      canvas.height = Math.round(h * dpr)
    }
    canvas.getContext('2d')!.setTransform(dpr, 0, 0, dpr, 0, 0)
  }
  const c = grid.getContext('2d')!
  c.clearRect(0, 0, w, h)
  for (let i = 0; i < 500; i++) {
    const a = Math.sin(i * 9.17) * 53,
      b = Math.cos(i * 13.9) * 91
    c.fillStyle = i % 4 ? '#abd4ff52' : '#a7d6ff22'
    const s = i % 11 ? 1 : 1.75
    c.fillRect((a - Math.floor(a)) * w, (b - Math.floor(b)) * h, s, s)
  }
  if (guides) {
    c.fillStyle = '#87aac035'
    for (let x = (w / 2) % 28; x < w; x += 28)
      for (let y = (h / 2) % 28; y < h; y += 28) c.fillRect(x, y, 1.3, 1.3)
    c.beginPath()
    for (let j = 0; j <= 100; j++) {
      const p = position(abs, pack.curve, j / 100)
      c.lineTo(p.x, p.y)
    }
    c.setLineDash([5, 6])
    c.strokeStyle = '#accce077'
    c.stroke()
    for (const id of ['source', 'target'] as const) {
      $(id).style.left = abs[id].x + 'px'
      $(id).style.top = abs[id].y + 'px'
    }
  }
  engine.scale = zoom * (+input('size').value / 100)
  engine.setAnchors(abs)
}
for (const id of ['source', 'target'] as const) {
  const el = $(id)
  function move(x: number, y: number) {
    const w = stage.clientWidth,
      h = stage.clientHeight
    anchors[id] = {
      x: Math.min(1 - 26 / w, Math.max(26 / w, x)),
      y: Math.min(1 - 68 / h, Math.max(70 / h, y)),
    }
    layout()
  }
  el.onpointerdown = (e) => el.setPointerCapture(e.pointerId)
  el.onpointermove = (e) => {
    if (!el.hasPointerCapture(e.pointerId)) return
    const box = stage.getBoundingClientRect()
    move((e.clientX - box.left) / box.width, (e.clientY - box.top) / box.height)
  }
  el.onkeydown = (e) => {
    if (!e.key.startsWith('Arrow')) return
    e.preventDefault()
    const { x, y } = anchors[id]
    move(
      x + (e.key === 'ArrowRight' ? 0.02 : e.key === 'ArrowLeft' ? -0.02 : 0),
      y + (e.key === 'ArrowDown' ? 0.02 : e.key === 'ArrowUp' ? -0.02 : 0),
    )
  }
}
$('guides').onclick = () => {
  guides = !guides
  $('guides').ariaPressed = String(guides)
  stage.classList.toggle('noGuides', !guides)
  layout()
}
$('reset').onclick = () => {
  anchors = defaults()
  layout()
}
function expand() {
  const wide = $('preview').classList.toggle('wide')
  icon('expand', wide ? Minimize : Expand, wide ? '收起舞台' : '展开舞台')
}
$('expand').onclick = expand
new ResizeObserver(layout).observe(stage)
window.addEventListener('keydown', (e) => {
  if (e.key === 'Escape' && $('preview').classList.contains('wide')) expand()
  if (e.code === 'Space' && e.target === document.body) {
    e.preventDefault()
    $('play').click()
  }
})
let wasPlaying = false,
  poster = true
engine.onFrame = (time, playing) => {
  $('elapsed').textContent = (time / 1000).toFixed(2)
  input('seek').value = String(time)
  slider('seek')
  if (wasPlaying !== playing) icon('play', playing ? Pause : Play, playing ? '暂停' : '播放')
  const repeat = wasPlaying && !playing && loop && time === engine.duration
  wasPlaying = playing
  if (repeat) engine.play()
}
$('play').onclick = () => {
  if (engine.playing) engine.pause()
  else engine.play(poster || engine.currentTime === engine.duration ? 0 : engine.currentTime)
  poster = false
}
$('restart').onclick = () => {
  poster = false
  engine.play()
}
$('stop').onclick = () => {
  poster = false
  engine.stop()
}
$('loop').onclick = () => {
  loop = !loop
  $('loop').ariaPressed = String(loop)
}
$('seek').oninput = () => {
  poster = false
  wasPlaying = false
  icon('play', Play, '播放')
  engine.seek(+input('seek').value)
}
document.addEventListener('visibilitychange', () => {
  if (document.hidden) engine.pause()
})
window.addEventListener('pagehide', () => engine.dispose())

function tab(which: string) {
  for (const [button, panel] of [
    ['mediaTab', 'materials'],
    ['library', 'settings'],
    ['code', 'editor'],
  ]) {
    $(button).ariaPressed = String(button === which)
    $(panel).hidden = button !== which
  }
}
for (const id of ['mediaTab', 'library', 'code']) $(id).onclick = () => tab(id)
function error(e?: unknown) {
  $('error').hidden = !e
  $('error').textContent = e instanceof Error ? e.message : ''
}
let custom: { sources: Sources; playback: Playback } = {
  sources: emptySources(),
  playback: { offset: 0 },
}
const mediaFor = (i: number) => (i === 3 ? custom : undefined)
function select(index: number, play: boolean) {
  const media = mediaFor(index)
  const next = parsePack(packs[index], !!media?.sources.kind)
  engine.load(packs[index], media?.playback)
  pack = next
  active = index
  error()
  editor.value = packs[active]
  $('name').textContent = pack.name
  input('seek').max = String(pack.duration)
  $('length').textContent = (pack.duration / 1000).toFixed(2)
  const ticks = Array.from({ length: 6 }, (_, i) => {
    const span = document.createElement('span')
    span.textContent = String(+((pack.duration * i) / 5000).toFixed(3)) + 's'
    return span
  })
  $('ticks').replaceChildren(...ticks)
  $('list').replaceChildren()
  $('count').textContent = String(packs.length)
  packs.forEach((text, i) => {
    const data = parsePack(text, !!mediaFor(i)?.sources.kind),
      card = document.createElement('button')
    card.className = 'card' + (i === active ? ' active' : '')
    const preview = document.createElement('canvas'),
      desc = document.createElement('span')
    const title = document.createElement('strong'),
      meta = document.createElement('em')
    title.textContent = data.name
    meta.textContent = (data.duration / 1000).toFixed(2) + ' s'
    desc.append(title, meta)
    card.append(preview, desc)
    if (i === active) card.append(createElement(Check))
    preview.width = 156
    preview.height = 110
    const c = preview.getContext('2d')!
    c.fillStyle = '#070d17'
    c.fillRect(0, 0, 156, 110)
    const tint = data.layers[0].color
    const g = c.createLinearGradient(0, 110, 156, 0)
    g.addColorStop(0, tint + '44')
    g.addColorStop(1, tint + '0a')
    c.fillStyle = g
    c.fillRect(0, 0, 156, 110)
    paint(
      c,
      data,
      { source: { x: -26, y: 112 }, target: { x: 140, y: 26 } },
      data.duration * 0.54,
      0.47,
      mediaFor(i)?.playback.frames,
    )
    card.onclick = () => select(i, true)
    $('list').append(card)
  })
  syncMaterials()
  layout()
  poster = !play
  if (play) engine.play()
  else engine.seek(pack.duration * 0.55)
}
const statusLine = (text: string) => ($('status').textContent = text)
function syncMaterials() {
  const { sources, playback } = mediaFor(active) ?? { sources: emptySources(), playback: undefined }
  const { frames, audio } = playback ?? {}
  const layer = pack.layers.find((l) => l.shape === 'image')
  input('title').value = pack.name
  const thumb = $<HTMLCanvasElement>('thumb'),
    wave = $<HTMLCanvasElement>('wave')
  for (const [id, present] of [
    ['pickImages', !!frames],
    ['pickSound', !!audio],
  ] as const) {
    $(id).classList.toggle('loaded', present)
  }
  $('visualOptions').hidden = thumb.hidden = $('removeImage').hidden = !frames
  $('offsetField').hidden = wave.hidden = $('removeSound').hidden = !audio
  $('fpsField').hidden = sources.images.length < 2
  $('pickImages').querySelector('strong')!.textContent = frames ? '替换画面' : '点击上传或拖入图片'
  $('pickSound').querySelector('strong')!.textContent = audio ? '替换音效' : '添加音效'
  $('imageInfo').textContent = '透明 PNG · PNG 序列帧 · 动态 WebP'
  $('soundInfo').textContent = 'WAV · MP3 · OGG'
  if (frames && layer) {
    const c = thumb.getContext('2d')!,
      b = frames.bitmaps[0],
      k = 104 / Math.max(b.width, b.height)
    c.clearRect(0, 0, 104, 104)
    c.drawImage(b, (104 - b.width * k) / 2, (104 - b.height * k) / 2, b.width * k, b.height * k)
    $('imageInfo').textContent =
      sources.kind!.toUpperCase() + ' · ' + frames.bitmaps.length + ' 帧 · ' + b.width + '×' + b.height
    input('duration').value = String(pack.duration / 1000)
    input('pixels').value = String(layer.size)
    input('fps').value = String(sources.fps)
  }
  if (audio) {
    $('soundInfo').textContent =
      sources.sound!.type.toUpperCase() + ' · ' + audio.duration.toFixed(2) + ' s'
    input('offset').max = String(Math.ceil(pack.duration) - 1)
    input('offset').value = String(sources.offset)
    showDelay()
    const c = wave.getContext('2d')!,
      data = audio.getChannelData(0)
    c.clearRect(0, 0, 380, 64)
    c.fillStyle = '#68edd6'
    for (let i = 0; i < 76; i++) {
      let peak = 0
      for (let j = Math.floor((i * data.length) / 76); j < ((i + 1) * data.length) / 76; j++)
        peak = Math.max(peak, Math.abs(data[j]))
      const h = Math.min(32, peak * 42 + 1)
      c.fillRect(i * 5, 32 - h, 3, 2 * h)
    }
  }
  $('exportJSON').hidden = !!(frames || audio)
  statusLine(
    frames || audio ? '导出 .waza 会包含当前素材和时间轴。' : '素材仅在本机处理，导出时随招式一起打包。',
  )
}

// Commit only once the entire draft, including every frame and its audio, is valid.
async function install(text: string, sources: Sources, play = false) {
  const next = parsePack(text, !!sources.kind)
  if (sources.offset >= next.duration) throw Error('音效起点超出招式时长')
  const old = custom
  const playback: Playback = { offset: sources.offset }
  playback.audio =
    sources.sound === old.sources.sound ? old.playback.audio : await decodeAudio(sources.sound)
  if (sources.images === old.sources.images && old.playback.frames) {
    playback.frames = { ...old.playback.frames, fps: sources.fps }
  } else playback.frames = await decodeFrames(sources)
  custom = { sources, playback }
  packs[3] = text
  select(3, play)
  if (old.playback.frames?.bitmaps !== playback.frames?.bitmaps) release(old.playback.frames)
}
let busy = false
async function run(action: () => Promise<void>) {
  if (busy) return
  busy = true
  error()
  $('materials').setAttribute('aria-busy', 'true')
  const locked = ['materials', 'settings', 'editor', 'file', 'export', 'import']
  for (const id of locked) $(id).inert = true
  try {
    await action()
  } catch (e) {
    error(e)
  } finally {
    for (const id of locked) $(id).inert = false
    $('materials').removeAttribute('aria-busy')
    busy = false
  }
}
function current() {
  return {
    timeline: JSON.parse(packs[active]),
    sources: { ...(mediaFor(active)?.sources ?? emptySources()) },
  }
}
function imageTimeline(name: string, duration: number, size: number) {
  return {
    version: 1,
    name,
    duration,
    curve: [-0.42, 0.14],
    layers: [
      {
        shape: 'image',
        start: 0,
        end: duration,
        from: 0,
        to: 1,
        size,
        color: '#68edd6',
        ease: 'smooth',
      },
    ],
  }
}
async function add(files: File[]) {
  const { timeline, sources: old } = current()
  const sources = await readAssets(files, old)
  const changed = sources.images !== old.images
  const name =
    old.kind || active === 3
      ? pack.name
      : files
          .find((f) => /\.(webp|png)$/i.test(f.name))
          ?.name.replace(/\.[^.]+$/, '')
          .trim()
          .slice(0, 32) || pack.name
  const duration = Math.max(2000, pack.duration)
  const next = changed && !old.kind ? imageTimeline(name, duration, 94) : timeline
  await install(JSON.stringify(next, null, 2), sources)
  tab('mediaTab')
  statusLine('素材已就绪。点击预览招式，或拖动时间轴查看。')
}
function onPick(id: string, button: string) {
  const el = input(id)
  $(button).onclick = () => el.click()
  el.onchange = () => {
    const files = Array.from(el.files ?? [])
    el.value = ''
    if (files.length) void run(() => add(files))
  }
}
onPick('images', 'pickImages')
onPick('sound', 'pickSound')
document.addEventListener('dragover', (e) => {
  if (!e.dataTransfer?.types.includes('Files')) return
  e.preventDefault()
  $('stage').classList.add('drag')
})
document.addEventListener('dragleave', (e) => {
  if (!e.relatedTarget) $('stage').classList.remove('drag')
})
document.addEventListener('drop', (e) => {
  e.preventDefault()
  $('stage').classList.remove('drag')
  const files = Array.from(e.dataTransfer?.files ?? [])
  if (files.length)
    void run(() =>
      files.length === 1 && /\.(waza|json)$/i.test(files[0].name) ? openPack(files[0]) : add(files),
    )
})
$('removeSound').onclick = () =>
  run(async () => {
    const { sources } = current()
    delete sources.sound
    sources.offset = 0
    await install(packs[active], sources)
  })
$('removeImage').onclick = () =>
  run(async () => {
    const { sources } = current()
    await install(packs[0], {
      ...sources,
      kind: null,
      images: [],
      offset: Math.min(sources.offset, dragon.duration - 1),
    })
  })
function showDelay() {
  $('delay').textContent = (slider('offset') / 1000).toFixed(3) + ' s'
}
$('offset').oninput = showDelay
for (const id of ['title', 'pixels', 'duration', 'fps', 'offset']) {
  input(id).onchange = () =>
    run(async () => {
      const { timeline, sources } = current()
      const el = input(id)
      try {
        if (!el.value.trim() || !el.validity.valid) throw Error('请检查输入范围')
        if (id === 'title') timeline.name = el.value.trim()
        if (id === 'fps') sources.fps = +el.value
        if (id === 'offset') sources.offset = +el.value
        if (id === 'pixels')
          timeline.layers.find((l: { shape: string }) => l.shape === 'image').size = +el.value
        if (id === 'duration') {
          const duration = Math.round(+el.value * 1000),
            ratio = duration / timeline.duration
          for (const l of timeline.layers) {
            l.start = Math.round(l.start * ratio)
            l.end = Math.round(l.end * ratio)
          }
          for (const s of timeline.sounds ?? []) {
            s.at = Math.round(s.at * ratio)
            s.ms = Math.min(s.ms, duration - s.at)
          }
          timeline.duration = duration
          sources.offset = Math.min(sources.offset, duration - 1)
        }
        await install(JSON.stringify(timeline, null, 2), sources)
      } catch (e) {
        syncMaterials()
        throw e
      }
    })
}
$('previewMedia').onclick = () => $('restart').click()
$('apply').onclick = () => run(() => install(editor.value, current().sources, true))
$('undo').onclick = () => {
  editor.value = packs[active]
  error()
}
async function openPack(file: File) {
  const archive = file.name.toLowerCase().endsWith('.waza')
  if (file.size > (archive ? maxArchive : maxBytes))
    throw Error(archive ? '招式包超过容量限制' : 'JSON 最多 64 KiB')
  const { text, media } = archive
    ? unpack(new Uint8Array(await file.arrayBuffer()))
    : { text: await file.text(), media: emptySources() }
  parsePack(text, !!media.kind)
  const pretty = JSON.stringify(JSON.parse(text), null, 2)
  await install(new TextEncoder().encode(pretty).length <= maxBytes ? pretty : text, media)
  tab('mediaTab')
  statusLine('已导入招式包。点击预览招式查看完整演出。')
}
$('import').onclick = () => input('file').click()
$('file').onchange = () => {
  const file = input('file').files?.[0]
  input('file').value = ''
  if (file) void run(() => openPack(file))
}
function save(archive: boolean) {
  try {
    const text = $('editor').hidden ? packs[active] : editor.value
    const { sources } = current()
    const data = parsePack(text, !!sources.kind)
    const link = document.createElement('a')
    const blob = archive ? bundle(text, sources) : new Blob([text], { type: 'application/json' })
    link.href = URL.createObjectURL(blob)
    link.download = data.name.replace(/[^\p{L}\p{N}_-]/gu, '_') + (archive ? '.waza' : '.waza.json')
    link.click()
    setTimeout(() => URL.revokeObjectURL(link.href), 1000)
    error()
    if (archive) statusLine('已生成 ' + link.download + ' · ' + Math.ceil(blob.size / 1024) + ' KiB')
  } catch (e) {
    error(e)
  }
}
$('export').onclick = () => save(true)
$('exportJSON').onclick = () => save(false)
updateSettings()
select(0, false)
