import { setNotice } from '../feedback'
import { renderMods, type ModChange, type ModList } from '../mods'
import { saveConfig } from '../persistence'
import { el, isBusyProcess } from '../render'
import { state } from '../state'
import { type Page, views } from '../views'
import { esc } from '../ui'
import { formatBytes } from '../render'
import { icons } from '../controls'
import { createModManager } from './mod-manager'
import { invoke } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'

function modsLocked(): boolean {
  return state.modsBusy || isBusyProcess() || state.stopping || state.runtimeBusy || state.updateInstalling
}

const arrow = (path: string): string => `<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${path}"/></svg>`

const manager = createModManager({
  config: () => state.config,
  active: () => isBusyProcess() || state.stopping || state.runtimeBusy || state.updateInstalling,
  visible: () => state.tab === 'Mods',
  redraw: () => { if (state.tab === 'Mods') views.renderPane() },
  notice: (text, error) => setNotice(text, error),
  esc,
  formatBytes,
  icons: { ...icons, chevronUp: arrow('m4.5 9.8 3.5-3.6 3.5 3.6'), chevron: arrow('m4.5 6.2 3.5 3.6 3.5-3.6') },
})

/** Its buttons and switches carry data attributes of their own. What it changes shows in the switches below it. */
document.addEventListener('click', event => {
  const button = (event.target as Element | null)?.closest?.<HTMLElement>('.v-library :is([data-work], [data-mod-move], [data-mod-remove])')
  if (button) void manager.click(button).then(() => listMods()).catch(error => setNotice(error, true))
})
document.addEventListener('change', event => {
  if (event.target instanceof HTMLInputElement && event.target.closest('.v-library')) manager.change(event.target)
})

/** The page was opened, or a run ended. */
async function refreshMods(): Promise<void> {
  manager.opened()
  await listMods()
}

async function listMods(): Promise<void> {
  const id = ++state.modsRequest
  const root = state.config.paths.larpExe
  const extra = state.config.paths.modsDir
  try {
    const next = await invoke<ModList>('list_mods', { config: state.config })
    if (id !== state.modsRequest || root !== state.config.paths.larpExe || extra !== state.config.paths.modsDir) return
    state.mods = next
    if (state.tab === 'Mods') views.renderPane()
  } catch (error) {
    if (id === state.modsRequest && state.tab === 'Mods') setNotice(error, true)
  }
}

async function changeMods(action: () => Promise<unknown>): Promise<void> {
  if (modsLocked()) { views.renderPane(); return }
  state.modsBusy = true
  ++state.modsRequest
  const focusId = document.activeElement?.id
  if (state.tab === 'Mods') views.renderPane()
  try {
    await action()
  } catch (error) {
    setNotice(error, true)
  } finally {
    state.modsBusy = false
    state.runtimeAuto?.settled()
    void manager.refresh()
    await listMods()
    if (state.tab === 'Mods' && focusId && document.activeElement === document.body) el(focusId)?.focus({ preventScroll: true })
  }
}

async function setMod(change: ModChange, enabled: boolean): Promise<void> {
  switch (change.kind) {
    case 'native': {
      const previous = state.config.launch.disableNativeMods
      state.config.launch.disableNativeMods = !enabled
      try { await saveConfig('Native mods') }
      catch (error) { state.config.launch.disableNativeMods = previous; throw error }
      break
    }
    case 'file':
      await invoke('toggle_mod', { config: state.config, path: change.path, enabled })
      break
    case 'vise':
      await invoke('toggle_vise', { config: state.config, enabled })
      break
    case 'plugin':
    case 'script':
      await invoke('toggle_vise_item', { config: state.config, kind: change.kind, name: change.name, enabled })
  }
}

async function chooseModFolder(clear: boolean): Promise<void> {
  const old = state.config.paths.modsDir
  const selected = clear ? '' : await open({ directory: true, multiple: false, defaultPath: old || undefined })
  if (typeof selected !== 'string') return
  state.config.paths.modsDir = selected ? await invoke<string>('check_mods_dir', { config: state.config, path: selected }) : ''
  try { await saveConfig('Extra mods folder') }
  catch (error) { state.config.paths.modsDir = old; throw error }
}

function renderModsPage(): string {
  return manager.render() + renderMods(state.mods, state.config.paths.modsDir, state.config.launch.disableNativeMods, modsLocked(), true)
}

function wireModKeys(): void {
  for (const row of document.querySelectorAll<HTMLElement>('.mods-page .mod-row')) {
    row.onkeydown = event => {
      if (event.key === 'ArrowLeft' || event.key === 'ArrowRight' || event.key === 'Enter') {
        event.preventDefault()
        row.querySelector('input')?.click()
      } else if (event.key === 'ArrowUp' || event.key === 'ArrowDown') {
        event.preventDefault()
        const controls = [...document.querySelectorAll<HTMLInputElement>('.mods-page [data-mod]:enabled')]
        const index = controls.indexOf(event.target as HTMLInputElement)
        controls[(index + (event.key === 'ArrowUp' ? -1 : 1) + controls.length) % controls.length]?.focus()
      }
    }
  }
}

const modsPage: Page = {
  render: renderModsPage, restoreFocus: true, mounted: wireModKeys,
}

async function runModAction(name: string, triggerBtn?: HTMLButtonElement): Promise<void> {
  switch (name) {
    case 'mods-refresh':
      await refreshMods()
      break
    case 'mods-add':
    case 'mods-add-folder':
    case 'mods-replace':
    case 'mods-replace-cancel':
    case 'mods-notes-dismiss':
    case 'mods-folder':
    case 'mods-all-off':
    case 'mods-all-on':
      await manager.action(name)
      await listMods()
      break
    case 'mods-open':
      await invoke('open_mods_folder', { config: state.config, kind: triggerBtn?.dataset.folder })
      break
    case 'mods-clear':
    case 'mods-browse':
      await changeMods(() => chooseModFolder(name === 'mods-clear'))
      break
  }
}

export { changeMods, modsPage, refreshMods, runModAction, setMod }
