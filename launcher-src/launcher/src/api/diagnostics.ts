import { invoke } from '@tauri-apps/api/core'
import type { Config, LogLine, ProcessStatus } from '../types'

export interface Crash {
  id: string
  /** Unsigned process status, or null when the OS supplied no exit code. */
  exitCode: number | null
  faultingModule: string | null
  likelyCause: string
  nextSteps: string[]
  confidence: 'likely' | 'unknown'
}

/** Payload of process-status. Only unsuccessful, uncancelled Play exits have a card. */
export interface DiagnosticStatus extends ProcessStatus {
  crash: Crash | null
}

/** process-log emits batches. source remains stdout, stderr or launcher. */
export interface DiagnosticLogLine extends LogLine {
  category: 'launcher' | 'game' | 'shaders'
  level: 'info' | 'warn' | 'error'
}

export function buildDiagnostics(config: Config, linesPerSource = 40): Promise<string> {
  return invoke<string>('build_diagnostics', { config, linesPerSource })
}

/** Call from Copy diagnostics or Copy report. Surface clipboard failures to the user. */
export async function copyDiagnostics(config: Config, linesPerSource = 40): Promise<void> {
  await navigator.clipboard.writeText(await buildDiagnostics(config, linesPerSource))
}

/** A zip of the logs and settings with personal paths removed, made in the launcher's own folder. Nothing is sent. */
export interface ProblemReport {
  name: string
  /** It is on the clipboard, as a file. */
  copied: boolean
}

export function makeReport(config: Config): Promise<ProblemReport> {
  return invoke<ProblemReport>('make_report', { config })
}

export function showReport(name: string): Promise<void> {
  return invoke<void>('show_report', { name })
}

export function reportIssue(): Promise<void> {
  return invoke<void>('open_link', { name: 'report-issue' })
}
