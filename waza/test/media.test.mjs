import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { bundle, unpack, emptySources, checkSize } from '../src/archive.ts'
import { parsePack } from '../src/pack.ts'
import { frameIndex, sortImages, readAssets, decodeFrames, decodeAudio } from '../src/media.ts'

const timeline = JSON.stringify({
  name: '飞星',
  version: 1,
  duration: 2000,
  curve: [0, 0.1],
  layers: [{ shape: 'image', from: 0, to: 1, size: 100, start: 0, end: 2000, color: '#ffffff' }],
})
const pixel = Uint8Array.of(1, 2, 3)
const media = {
  kind: 'png',
  images: [pixel, pixel.slice(1)],
  sound: { type: 'wav', bytes: Uint8Array.of(3, 4) },
  offset: 350,
  fps: 12,
}
const bytes = async (blob) => new Uint8Array(await blob.arrayBuffer())
test('standard ZIP header and independent round trips retain media, order and offsets', async () => {
  for (const s of [media, { ...media, kind: 'webp', images: [pixel] }, { ...media, images: [pixel] }]) {
    const raw = await bytes(bundle(timeline, s))
    assert.deepEqual([...raw.slice(0, 4)], [80, 75, 3, 4])
    const copy = unpack(raw)
    assert.equal(copy.text, timeline)
    assert.deepEqual(copy.media, s)
    assert.deepEqual(await bytes(bundle(copy.text, copy.media)), raw)
  }
})
test('bundling legacy JSON requires no image and retains its timeline', async () => {
  const text = readFileSync(new URL('../packs/comet.json', import.meta.url), 'utf8')
  const result = unpack(await bytes(bundle(text, emptySources())))
  assert.deepEqual(parsePack(result.text), parsePack(text))
  assert.throws(() => parsePack(timeline))
  assert.throws(() => bundle(text, media))
  assert.throws(() => bundle(timeline, { ...media, offset: 2000 }))
  assert.throws(() => bundle(timeline, { ...media, kind: 'webp' }))
})
test('truncated, renamed, compressed, CRC-damaged and trailing data are rejected', async () => {
  const raw = await bytes(bundle(timeline, media))
  for (const at of [0, 8, 14, 30, raw.length - 30, raw.length - 1]) {
    const bad = raw.slice()
    bad[at] ^= 1
    assert.throws(() => unpack(bad))
  }
  const traversal = raw.slice()
  traversal.set(new TextEncoder().encode('../'), 30)
  assert.throws(() => unpack(traversal))
  assert.throws(() => unpack(raw.slice(0, -1)))
  assert.throws(() => unpack(Uint8Array.from([...raw, 1])))
  assert.throws(() => checkSize({ ...media, images: Array(181).fill(pixel) }))
})
test('mixed selection preserves natural order and rejects ambiguous sets', async () => {
  const png = (n) => new File([Uint8Array.of(n)], 'img' + n + '.png')
  const wav = new File([pixel], 's.WAV')
  const images = [png(10), png(2), png(1)]
  assert.deepEqual(
    sortImages(images).map((f) => f.name),
    ['img1.png', 'img2.png', 'img10.png'],
  )
  const result = await readAssets([...images, wav], emptySources())
  assert.deepEqual(
    result.images.map((b) => b[0]),
    [1, 2, 10],
  )
  assert.equal(result.sound.type, 'wav')
  await assert.rejects(readAssets([wav, wav], result))
  await assert.rejects(readAssets([png(1), new File([pixel], 'mixed.webp')], result))
  await assert.rejects(readAssets([new File([pixel], 'x.svg')], result))
  await assert.rejects(decodeFrames(result))
  await assert.rejects(decodeAudio(result.sound))
})
test('frame timing respects variable durations, boundaries, looping and backward seeks', () => {
  const frames = { bitmaps: [0, 1, 2], ends: [100, 300, 700], fps: 10 }
  assert.deepEqual(
    [0, 99, 100, 299, 300, 699, 700, 400, 20].map((t) => frameIndex(frames, t)),
    [0, 0, 1, 1, 2, 2, 0, 2, 0],
  )
  frames.ends = []
  assert.deepEqual(
    [0, 99, 100, 200, 300, 149].map((t) => frameIndex(frames, t)),
    [0, 0, 1, 2, 0, 1],
  )
})
