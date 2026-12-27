import { readFileSync, statSync } from 'node:fs'
import { parsePack, sample, maxBytes } from './src/pack.ts'
import { unpack, maxArchive } from './src/archive.ts'

try {
  const [, , path, timestamp] = process.argv
  if (!path) throw Error('npm run inspect -- <pack.json> [ms]')
  const file = statSync(path)
  const archive = path.toLowerCase().endsWith('.waza')
  if (!file.isFile() || file.size > (archive ? maxArchive : maxBytes)) throw Error('文件过大或无效')
  const { text, media } = archive
    ? unpack(readFileSync(path))
    : { text: readFileSync(path, 'utf8'), media: undefined }
  const pack = parsePack(text, !!media?.kind)
  const time = Number(timestamp ?? pack.duration / 2)
  if (!Number.isFinite(time) || time < 0 || time > pack.duration) throw Error('时间超出范围')
  const layers = pack.layers.flatMap((layer) => {
    const frame = sample(layer, time)
    return frame ? [{ shape: layer.shape, ...frame }] : []
  })
  console.log(
    JSON.stringify({
      name: pack.name,
      duration: pack.duration,
      time,
      layers,
      media: media && {
        kind: media.kind,
        images: media.images.length,
        fps: media.fps,
        sound: media.sound?.type,
        offset: media.offset,
      },
    }),
  )
} catch (e) {
  console.error(e.message)
  process.exitCode = 1
}
