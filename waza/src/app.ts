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
} from 'lucide'
import { WazaEngine } from './engine.ts'
import { maxBytes, parsePack, position, type Point } from './pack.ts'
import { paint } from './render.ts'
import dragon from '../packs/dragon.json'
import comet from '../packs/comet.json'
import storm from '../packs/storm.json'

const $ = <T extends HTMLElement = HTMLElement>(id: string) => document.getElementById(id) as T
const input = (id: string) => $<HTMLInputElement>(id)
const icons = {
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

function tab(code: boolean) {
  $('library').ariaPressed = String(!code)
  $('code').ariaPressed = String(code)
  $('settings').hidden = code
  $('editor').hidden = !code
}
$('code').onclick = () => tab(true)
$('library').onclick = () => tab(false)
function error(e?: unknown) {
  $('error').hidden = !e
  $('error').textContent = e instanceof Error ? e.message : ''
}
function select(index: number, play: boolean) {
  const next = parsePack(packs[index])
  engine.load(packs[index])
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
    const data = parsePack(text),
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
    paint(c, data, { source: { x: -26, y: 112 }, target: { x: 140, y: 26 } }, data.duration * 0.54, 0.47)
    card.onclick = () => select(i, true)
    $('list').append(card)
  })
  layout()
  poster = !play
  if (play) engine.play()
  else engine.seek(pack.duration * 0.55)
}
function install(text: string) {
  parsePack(text)
  packs[3] = text
  select(3, true)
}
$('apply').onclick = () => {
  try {
    install(editor.value)
  } catch (e) {
    error(e)
  }
}
$('undo').onclick = () => {
  editor.value = packs[active]
  error()
}
$('import').onclick = () => input('file').click()
$('file').onchange = async () => {
  const file = input('file').files?.[0]
  if (!file) return
  input('file').value = ''
  try {
    if (file.size > maxBytes) throw Error('文件大小超过 64 KiB')
    install(await file.text())
    tab(false)
  } catch (e) {
    error(e)
  }
}
$('export').onclick = () => {
  try {
    const text = $('editor').hidden ? packs[active] : editor.value
    const data = parsePack(text)
    const link = document.createElement('a')
    link.href = URL.createObjectURL(new Blob([text], { type: 'application/json' }))
    link.download = data.name.replace(/[^\p{L}\p{N}_-]/gu, '_') + '.waza.json'
    link.click()
    setTimeout(() => URL.revokeObjectURL(link.href), 1000)
    error()
  } catch (e) {
    error(e)
  }
}
updateSettings()
select(0, false)
