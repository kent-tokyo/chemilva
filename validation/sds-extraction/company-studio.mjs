// Reads one file the way chemilva-studio's received-file screen does. Build it from a studio
// checkout:
//   npx esbuild <this file> --bundle --platform=node --format=esm --packages=external \
//     --alias:@studio=./src --alias:@=./src --outfile=<studio checkout>/company-studio.bundle.mjs
// The screen asks the engine for the composition section and falls back to its own
// line-by-line reading where there is none. CHEMILVA names the engine's command-line binary;
// without it only the fallback is read.
import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { candidates } from '@studio/lib/received/composition'
import { extractLines, findComponents } from '@studio/lib/received/extract'

const lines = await extractLines(new Uint8Array(readFileSync(process.argv[2])), 'pdf')
let components
if (process.env.CHEMILVA) {
  const input = lines.map((l) => l.text.replaceAll('\n', ' ')).join('\n')
  const read = JSON.parse(execFileSync(process.env.CHEMILVA, ['sds', '-', '--extract'], { input, maxBuffer: 1 << 26 }).toString())
  if (read.status !== 'no_composition') components = candidates(read)
}
process.stdout.write(JSON.stringify({ lines: lines.length, components: components ?? findComponents(lines) }))
