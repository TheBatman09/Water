import { renderChoices } from './ui'

const UI_MOTION_KEY = 'water.uiMotion'
const UI_MOTION_CHOICES: [string, string][] = [['auto', 'Auto'], ['on', 'On'], ['off', 'Off']]

let chosenMotion: string | undefined

function readUiMotion(): string {
  if (chosenMotion) return chosenMotion
  try {
    const value = localStorage.getItem(UI_MOTION_KEY)
    return value && UI_MOTION_CHOICES.some(([id]) => id === value) ? value : 'auto'
  } catch {
    return 'auto'
  }
}

/** Auto is what Windows says under Accessibility, Visual effects. The styles read it from the root. */
function applyUiMotion(): void {
  const value = readUiMotion()
  const still = window.matchMedia('(prefers-reduced-motion: reduce)').matches
  document.documentElement.dataset.motion = value === 'off' || (value === 'auto' && still) ? 'off' : 'on'
}

function writeUiMotion(value: string): void {
  chosenMotion = value
  try {
    localStorage.setItem(UI_MOTION_KEY, value)
  } catch {
    // storage unavailable: the choice lasts for this session only
  }
  applyUiMotion()
}

function renderUiMotionControl(): string {
  return renderChoices('ui-motion', 'choice', 'Animations', readUiMotion(), UI_MOTION_CHOICES.map(([value, label]) => ({ value, label })))
}

export { applyUiMotion, readUiMotion, renderUiMotionControl, writeUiMotion }
