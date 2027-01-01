// Runs chemilva-studio's own PDF reader on one file. Build it from a studio checkout:
//   npx esbuild <this file> --bundle --platform=node --format=esm --packages=external \
//     --alias:@studio=./src --outfile=<studio checkout>/company-studio.bundle.mjs
import { readFileSync } from 'node:fs'
import { extractLines, findComponents } from '@studio/lib/received/extract'

const lines = await extractLines(new Uint8Array(readFileSync(process.argv[2])), 'pdf')
process.stdout.write(JSON.stringify({ lines: lines.length, components: findComponents(lines) }))
