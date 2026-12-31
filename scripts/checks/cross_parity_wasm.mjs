// Helper of check_chemilva_cross_parity.py: reads [{fn, args}] on stdin, calls
// the built WebAssembly package and writes the JSON strings it returned.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { resolve } from 'node:path';

const pkg = pathToFileURL(resolve(process.argv[2]) + '/');
const w = await import(new URL('chemilva_wasm.js', pkg));
w.initSync({ module: readFileSync(new URL('chemilva_wasm_bg.wasm', pkg)) });

const calls = JSON.parse(readFileSync(0, 'utf8'));
process.stdout.write(JSON.stringify(calls.map(c => w[c.fn](...c.args))));
