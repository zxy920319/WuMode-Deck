import { readFileSync, statSync } from 'node:fs'
import { parsePack, sample, maxBytes } from './src/pack.ts'

try {
  const [, , path, timestamp] = process.argv
  if (!path) throw Error('npm run inspect -- <pack.json> [ms]')
  const file = statSync(path)
  if (!file.isFile() || file.size > maxBytes) throw Error('请选择最多 64 KiB 的本地文件')
  const pack = parsePack(readFileSync(path, 'utf8'))
  const time = Number(timestamp ?? pack.duration / 2)
  if (!Number.isFinite(time) || time < 0 || time > pack.duration) throw Error('时间超出范围')
  const layers = pack.layers.flatMap((layer) => {
    const frame = sample(layer, time)
    return frame ? [{ shape: layer.shape, ...frame }] : []
  })
  console.log(JSON.stringify({ name: pack.name, duration: pack.duration, time, layers }))
} catch (e) {
  console.error(e.message)
  process.exitCode = 1
}
