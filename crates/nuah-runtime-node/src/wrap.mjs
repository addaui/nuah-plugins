// SPDX-License-Identifier: Apache-2.0
// Runs code.mts once: calls its default export with (input, files) if there is one, and writes what came of it for whoever started the room.
import fs from 'node:fs'
import path from 'node:path'
import { pathToFileURL } from 'node:url'

// HOW kept code is run: `load` looks whether there is something to call, `call` does not go on without it
const { RUN_ANSWER, RUN_FILES, RUN_COUNT, RUN_HOW: HOW } = process.env
const ANSWER = +RUN_ANSWER, FILES = +RUN_FILES, MOST = +RUN_COUNT
for (const k of ['RUN_ANSWER', 'RUN_FILES', 'RUN_COUNT', 'RUN_HOW']) delete process.env[k]
class Problem extends Error {
  constructor(kind, says, kept = says) { super(says); Object.assign(this, { kind, says, kept }) }
}
const isBytes = v => ArrayBuffer.isView(v) || v instanceof ArrayBuffer
const bytes = v => ArrayBuffer.isView(v) ? Buffer.from(v.buffer, v.byteOffset, v.byteLength) : Buffer.from(v)

function left(given) {
  const all = new Map()
  for (const d of fs.existsSync('out') ? fs.readdirSync('out', { withFileTypes: true }) : [])
    if (d.isFile()) all.set(d.name, fs.readFileSync(path.join('out', d.name)))
  for (const [n, v] of Object.entries(given)) {
    if (n.includes('/') || ['', '.', '..'].includes(n)) throw new Problem('files', 'A file has a name, not a path')
    all.set(n, bytes(v))
  }
  if (all.size > MOST) throw new Problem('files', `At most ${MOST} files can be handed back`)
  if ([...all.values()].reduce((s, b) => s + b.length, 0) > FILES) throw new Problem('files', `The files are larger than ${FILES >> 20} MB together`)
  return all
}
// when the code itself began. The clock is taken now: the code may change what `Date` says
const clock = Date.now
let began, done = false
function leave(what, files = new Map()) {
  done = true
  const over = clock()
  fs.writeFileSync('result.bin', Buffer.concat([...files.values()]))
  fs.writeFileSync('result.json', JSON.stringify({ ...what, began: began ?? over, over, files: [...files].map(([name, b]) => ({ name, size: b.length })) }))
}
// said whole to whoever sent the code; what is kept names the kind and the line, never the code
function broke(e) {
  if (e instanceof Problem) return { kind: e.kind, says: e.says, kept: e.kept }
  const stack = String(e?.stack ?? e)
  const line = stack.match(/code\.mts:(\d+)/)?.[1]
  const own = stack.split('\n').filter(l => !/^\s+at /.test(l) || l.includes('code.mts')).join('\n')
  const kind = ['TypeError', 'RangeError', 'SyntaxError', 'ReferenceError', 'URIError', 'AggregateError'].find(k => e?.name === k) ?? 'Error'
  return { kind: 'error', says: own.replaceAll(pathToFileURL(process.cwd() + '/').href, '').slice(0, 4000), kept: kind + (line ? ` in line ${line}` : '') }
}
// whether it broke because there is no way out while it is loaded
const CLOSED = ['ENOTFOUND', 'EAI_AGAIN', 'ECONNREFUSED', 'ECONNRESET', 'ENETUNREACH', 'EHOSTUNREACH', 'ENETDOWN', 'ETIMEDOUT', 'EADDRNOTAVAIL', 'EAFNOSUPPORT', 'UND_ERR_CONNECT_TIMEOUT', 'UND_ERR_SOCKET']
const isOutside = (e, deep = 0) => !!e && deep < 9 && (CLOSED.includes(e.code) || (['EACCES', 'EPERM'].includes(e.code) && !e.path) || isOutside(e.cause, deep + 1) || (Array.isArray(e.errors) && e.errors.some(x => isOutside(x, deep + 1))))
function fail(e) {
  if (!done) {
    let p = broke(e)
    if (HOW === 'load' && isOutside(e)) p = { kind: 'outside', says: `${p.says}\nIt goes outside while it is loaded, and then the way out is closed. Move this into the default function (main)`, kept: `${p.kept}: it goes outside while it is loaded. Move this into the default function (main)` }
    leave({ problem: p })
  }
  process.exit(1)
}
process.on('uncaughtException', fail)
process.on('unhandledRejection', fail)
process.on('exit', code => {
  if (done) return
  try {
    if (code) leave({ problem: { kind: 'ended', says: `The code ended itself with ${code}`, kept: `The code ended itself with ${code}` } })
    else leave({ none: true }, left({}))
  } catch (e) { leave({ problem: broke(e) }); process.exitCode = 1 }
})

fs.mkdirSync('out', { recursive: true })
process.argv = [process.argv[0], path.resolve('code.mts')]
began = clock()
try {
  const { default: main } = await import(pathToFileURL(path.resolve('code.mts')).href)
  if (HOW && typeof main !== 'function') throw new Problem('no_main', 'There is no main to call. Write it as: export default async (input) => ...')
  if (HOW === 'load') {
    leave({ loaded: true })
    process.exit(0)
  }
  if (typeof main === 'function') {
    const names = JSON.parse(fs.readFileSync('files.json', 'utf8'))
    let answer = await main(JSON.parse(fs.readFileSync('input.json', 'utf8')), Object.fromEntries(names.map(n => [n, n])))
    let files = {}
    const two = Array.isArray(answer) && answer.length === 2 && answer[1] && Object.getPrototypeOf(answer[1]) === Object.prototype
    if (two && Object.keys(answer[1]).length && Object.values(answer[1]).every(isBytes)) [answer, files] = answer
    files = left(files)
    let text
    try { text = JSON.stringify(answer) ?? 'null' } catch (e) { throw new Problem('not_json', `The answer cannot be written as JSON: ${e.message.split('\n')[0]}`, 'The answer cannot be written as JSON') }
    if (Buffer.byteLength(text) > ANSWER) throw new Problem('too_big', `The answer is larger than ${ANSWER >> 20} MB. Hand it back as a file`)
    leave({ answer: JSON.parse(text) }, files)
    process.exit(0)
  }
} catch (e) { fail(e) }
