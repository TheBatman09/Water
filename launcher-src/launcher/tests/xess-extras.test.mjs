import assert from 'node:assert/strict'
import test from 'node:test'
import { runtimePlan } from '../src/runtimePlan.ts'

const packages = ['agility', 'sdl', 'dlss', 'fsr', 'xess', 'streamline', 'mfg', 'dlss-int8'].map(id => ({ id, status: 'Missing' }))
const base = { upscaler: 'default', generator: 'default', generation: 'off', rr: 'off', int8: false, unlocker: false }
const ids = (gpu, selected) => runtimePlan(packages, gpu, { ...base, ...selected }).recommended.map(pkg => pkg.id)

test('XeMFG brings the unlocker and XeSS, on any card and without Streamline', () => {
  const amd = { vendorId: 0x1002, arch: 'rdna3' }
  const rtx50 = { vendorId: 0x10de, arch: 'blackwell' }
  assert.deepEqual(ids(amd, {}), ['agility', 'sdl', 'fsr'])
  assert.deepEqual(ids(amd, { xemfg: true }), ['agility', 'sdl', 'fsr', 'xess', 'mfg'])
  assert.deepEqual(ids(rtx50, { xemfg: true }), ['agility', 'sdl', 'dlss', 'xess', 'mfg'])
  assert.ok(!ids(rtx50, { xemfg: true, customUnlocker: true }).includes('mfg'))
})
