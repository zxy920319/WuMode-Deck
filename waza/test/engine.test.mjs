import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { parsePack, sample, position, maxBytes } from '../src/pack.ts'
import { WazaEngine } from '../src/engine.ts'

const anchors = { source: { x: -1120, y: 40 }, target: { x: 200, y: 500 } }
const raw = readFileSync(new URL('../packs/dragon.json', import.meta.url), 'utf8')
const change = (mutate) => {
  const p = JSON.parse(raw)
  mutate(p)
  return JSON.stringify(p)
}

test('all examples round trip and have valid timeline bounds', () => {
  for (const id of ['dragon', 'comet', 'storm']) {
    const pack = parsePack(readFileSync(new URL('../packs/' + id + '.json', import.meta.url), 'utf8'))
    assert.deepEqual(parsePack(JSON.stringify(pack)), pack)
    assert.ok(pack.layers.every((l) => !sample(l, -1) && !sample(l, pack.duration)))
    assert.ok(pack.layers.some((l) => sample(l, pack.duration * 0.55)))
  }
})
test('untrusted packs reject code, references, bad time and excessive work', () => {
  for (const mutate of [
    (p) => (p.version = 2),
    (p) => (p.script = 'alert(1)'),
    (p) => (p.assets.star = '../local.png'),
    (p) => (p.assets.star = 'https://invalid.test/image'),
    (p) => (p.assets.star = '<svg/>'),
    (p) => p.layers.push(...Array(17).fill(p.layers[0])),
    (p) => (p.layers[0].shape = 'constructor'),
    (p) => (p.layers[0].color = 'url(test)'),
    (p) => (p.layers[0].start = -5),
    (p) => (p.layers[0].end = 0),
    (p) => (p.layers[0].rotation = 2000),
    (p) => (p.layers[0].size = '3'),
    (p) => (p.sounds[0].at = p.duration),
    (p) => (p.sounds[0].hz = 0),
    (p) => (p.curve = [0]),
    (p) => (p.assets = {}),
    (p) => (p.layers = []),
    (p) => (p.sounds = null),
    (p) => (p.layers[0].opacity = null),
  ])
    assert.throws(() => parsePack(change(mutate)), /请检查/)
  assert.throws(() => parsePack('x'.repeat(maxBytes + 1)), /64 KiB/)
  assert.throws(() => parsePack('{'), /JSON/)
})
test('curve preserves negative coordinates and supports coincident anchors', () => {
  for (const a of [anchors, { ...anchors, target: anchors.source }]) {
    assert.deepEqual(position(a, [-1, 1], 0), a.source)
    assert.deepEqual(position(a, [-1, 1], 1), a.target)
    assert.deepEqual(position(a, [0, 0], 0.5), {
      x: (a.source.x + a.target.x) / 2,
      y: (a.source.y + a.target.y) / 2,
    })
  }
})
test('sampling is deterministic across seeking, easing and fade', () => {
  const l = {
    ...parsePack(raw).layers[0],
    start: 100,
    end: 500,
    from: 0,
    to: 1,
    size: 20,
    scaleTo: 2,
    rotation: 180,
    ease: 'in',
  }
  const middle = sample(l, 300)
  assert.equal(middle.distance, 0.25)
  assert.equal(middle.size, 25)
  assert.equal(middle.angle, Math.PI / 4)
  assert.equal(sample(l, 100).opacity, 0)
  assert.equal(sample(l, 500), undefined)
  assert.deepEqual(sample(l, 300), middle)
})
test('replay cancels scheduled sound and frame, bad replacement leaves playback intact, stop clears surface', (t) => {
  let next = 0,
    cleared = 0,
    connected = 0
  const frames = new Map()
  const ctx = {
    canvas: { width: 500, height: 300 },
    save() {},
    restore() {},
    resetTransform() {},
    clearRect() {
      cleared++
    },
  }
  const attributes = {
    requestAnimationFrame: (cb) => {
      frames.set(++next, cb)
      return next
    },
    cancelAnimationFrame: (n) => frames.delete(n),
    AudioContext: class {
      currentTime = 0
      createGain() {
        return {
          gain: { setValueAtTime() {}, linearRampToValueAtTime() {}, exponentialRampToValueAtTime() {} },
          connect() {},
        }
      }
      createOscillator() {
        return {
          frequency: { setValueAtTime() {}, exponentialRampToValueAtTime() {} },
          connect(g) {
            connected++
            return g
          },
          start() {},
          stop() {},
          disconnect() {
            connected--
          },
        }
      }
      close() {
        return Promise.resolve()
      }
    },
  }
  for (const [key, value] of Object.entries(attributes)) {
    const old = globalThis[key]
    globalThis[key] = value
    t.after(() => {
      if (old === undefined) delete globalThis[key]
      else globalThis[key] = old
    })
  }
  const engine = new WazaEngine(
    { getContext: () => ctx },
    change((p) => (p.layers[0].start = p.layers[1].start = p.layers[4].start = 10)),
    anchors,
  )
  engine.setVolume(0.5)
  engine.play()
  engine.play()
  assert.equal(connected, 2)
  assert.equal(frames.size, 1)
  assert.throws(() => engine.load('invalid'))
  assert(engine.playing)
  engine.pause()
  assert.equal(connected, 0)
  assert.equal(frames.size, 0)
  engine.play()
  engine.setVolume(0)
  assert.equal(connected, 0)
  const before = cleared
  engine.stop()
  assert.equal(cleared, before + 1)
  assert.equal(frames.size, 0)
  assert.equal(engine.currentTime, 0)
  assert.throws(() => engine.setSpeed(0))
  assert.throws(() => engine.seek(NaN))
  engine.dispose()
})
