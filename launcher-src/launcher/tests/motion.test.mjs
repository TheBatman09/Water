import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { runInNewContext } from 'node:vm'
import ts from 'typescript'
import { launcherScript, modules } from './launcher-source.mjs'

const file = modules.find(module => module.fileName === 'motion.ts')
const script = launcherScript(file.statements
  .filter(node => !ts.isImportDeclaration(node) && !ts.isExportDeclaration(node)).map(node => node.getText()).join('\n'))

function open(windowsIsStill, saved = {}) {
  const root = { dataset: {} }
  const app = {
    document: { documentElement: root }, window: { matchMedia: () => ({ matches: windowsIsStill }) },
    localStorage: { getItem: key => saved[key] ?? null, setItem: (key, value) => { saved[key] = value } },
  }
  runInNewContext(script, app)
  app.applyUiMotion()
  return { app, root, saved }
}

test('animations follow Windows until the player chooses, and the choice is kept', () => {
  assert.equal(open(false).root.dataset.motion, 'on')
  const { app, root, saved } = open(true)
  assert.equal(root.dataset.motion, 'off')
  app.writeUiMotion('on')
  assert.equal(root.dataset.motion, 'on')
  assert.equal(open(true, saved).root.dataset.motion, 'on')
  app.writeUiMotion('off')
  assert.equal(open(false, saved).root.dataset.motion, 'off')
  assert.equal(open(false, { 'water.uiMotion': 'nonsense' }).app.readUiMotion(), 'auto')
})

test('the water behind the launcher stands still while anything runs or nobody looks', () => {
  const scene = readFileSync(new URL('../src/scene.ts', import.meta.url), 'utf8')
  assert.match(scene, /calm = \(\) => document\.hidden \|\| !document\.hasFocus\(\) \|\| !!state\.process\?\.active \|\| state\.starting/)
  assert.match(scene, /if \(calm\(\) \|\| still\(\) \|\| state\.tab !== 'Play'\) \{\s*running = false\s*return/)
})
