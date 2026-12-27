import { build } from 'esbuild'
import { mkdir, readFile, writeFile } from 'node:fs/promises'
import { createServer } from 'node:http'

const bundle = await build({
  entryPoints: ['src/app.ts'],
  bundle: true,
  write: false,
  minify: true,
  target: 'es2022',
})
const style = await readFile('src/style.css', 'utf8')
const notice = await readFile('node_modules/lucide/LICENSE', 'utf8')
const html = (await readFile('index.html', 'utf8'))
  .replace('</head>', () => '<!-- Lucide icons\n' + notice + '-->\n</head>')
  .replace('/*STYLE*/', () => style)
  .replace('/*APP*/', () => bundle.outputFiles[0].text.replaceAll('</script', '<\\/script'))
await mkdir('dist', { recursive: true })
await writeFile('dist/index.html', html)
if (process.argv.includes('--serve')) {
  createServer((req, res) => {
    if (req.url !== '/') return res.writeHead(404).end()
    res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8', 'Cache-Control': 'no-store' })
    res.end(html)
  }).listen(4175, '127.0.0.1', () => console.log('http://127.0.0.1:4175/'))
}
