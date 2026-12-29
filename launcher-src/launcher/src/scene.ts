import { applyUiMotion } from './motion'
import { state } from './state'

// The water behind the launcher: its surface seen from below, in the palette's
// colours. It moves on Play only, and stands still while the game runs, shaders
// are prepared, or the window is not in front, so it takes nothing from a game.

const VERTEX = 'attribute vec2 at;void main(){gl_Position=vec4(at,0.,1.);}'

// Light through a rippled surface gathers where the refracted sheet folds, which
// is where the determinant of the bending is near zero. The waves are plain sines,
// so the bending is known exactly and needs no texture.
const FRAGMENT = `precision highp float;
uniform vec2 size;
uniform float time, depth, power;
uniform vec3 deep, light;
uniform vec3 drop[4];
float web(vec2 p) {
  float xx = 0., yy = 0., xy = 0.;
  for (int i = 0; i < 9; i++) {
    float n = float(i), k = 1. + n * .4, a = n * 2.4;
    vec2 d = vec2(cos(a), sin(a));
    float w = dot(d, p) * k + time * sqrt(k) * .55 + n * 1.7;
    float s = sin(w) * k * .21;
    xx -= s * d.x * d.x; yy -= s * d.y * d.y; xy -= s * d.x * d.y;
    p += d * cos(w) * .13;
  }
  return .13 / (abs((1. + xx) * (1. + yy) - xy * xy) + .11);
}
float hash(vec2 p) { return fract(sin(dot(p, vec2(41.3, 289.1))) * 43758.5453); }
void main() {
  vec2 uv = gl_FragCoord.xy / size;
  float down = 1. - uv.y, wide = size.x / size.y, lit = 0.;
  vec2 bend = vec2(0.);
  for (int i = 0; i < 4; i++) {
    if (drop[i].z < 0.) continue;
    vec2 away = (vec2(uv.x, down) - drop[i].xy) * vec2(wide, 1.);
    float far = length(away), ring = far - drop[i].z * .5;
    float wave = exp(-ring * ring * 420.) * exp(-drop[i].z * 2.2);
    bend += away / (far + .01) * wave * .5;
    lit += wave * .3;
  }
  float horizon = mix(.66, .5, depth), up = horizon - down;
  if (up > 0.) {
    float reach = 1. / (up + .12);
    vec2 p = vec2((uv.x - .62) * wide * reach, reach) * 1.55 + bend;
    p.y += time * .12;
    float near = smoothstep(0., horizon, up);
    lit += web(p) * near * near * .95;
  }
  vec2 sun = vec2((uv.x - .7) * wide, down + .3);
  float angle = atan(sun.x, sun.y), fall = max(0., 1. - length(sun) * .72);
  float shafts = (sin(angle * 21. + time * .16) * .5 + .5) * (sin(angle * 34. - time * .11 + 2.) * .5 + .5);
  lit += fall * (.2 + shafts * .34);
  vec2 cell = vec2(uv.x * wide, down) * 9. + vec2(time * .03, -time * .07);
  vec2 id = floor(cell), in_cell = fract(cell) - .5;
  float seed = hash(id);
  vec2 off = (vec2(seed, hash(id + 7.)) - .5) * .7;
  lit += smoothstep(.035, 0., length(in_cell - off)) * step(.62, seed) * (.1 + .16 * uv.y);
  vec3 color = mix(deep * (1. - .22 * down * depth), light, .56 * (1. - exp(-lit * power * 1.7)));
  gl_FragColor = vec4(color + (hash(gl_FragCoord.xy) - .5) / 255., 1.);
}`

const presetDepth: Record<string, number> = { 'low-vram': 0, 'max-fps': 0.25, performance: 0.5, balanced: 0.75, quality: 1 }

function startScene(canvas: HTMLCanvasElement): void {
  const gl = canvas.getContext('webgl', { alpha: false, antialias: false, depth: false, powerPreference: 'low-power' })
  const root = document.documentElement
  const drops = new Float32Array(12).fill(-1)
  let places: Record<string, WebGLUniformLocation | null> = {}
  let ready = false
  let running = false
  let last = 0
  let clock = 40
  let depth = 0.5
  let nextDrop = 0

  const still = () => root.dataset.motion === 'off'
  /** Something else needs the PC, or nobody looks. */
  const calm = () => document.hidden || !document.hasFocus() || !!state.process?.active || state.starting

  function prepare(): void {
    if (!gl) return
    const program = gl.createProgram()!
    for (const [type, source] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, FRAGMENT]] as const) {
      const shader = gl.createShader(type)!
      gl.shaderSource(shader, source)
      gl.compileShader(shader)
      gl.attachShader(program, shader)
    }
    gl.linkProgram(program)
    // Without it the page keeps the plain gradient of water.css.
    ready = !!gl.getProgramParameter(program, gl.LINK_STATUS)
    canvas.hidden = !ready
    if (!ready) return
    gl.useProgram(program)
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer())
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW)
    const at = gl.getAttribLocation(program, 'at')
    gl.enableVertexAttribArray(at)
    gl.vertexAttribPointer(at, 2, gl.FLOAT, false, 0, 0)
    places = Object.fromEntries(['size', 'time', 'depth', 'power', 'deep', 'light', 'drop']
      .map(name => [name, gl.getUniformLocation(program, name)]))
    recolor()
    resize()
  }

  function recolor(): void {
    if (!gl || !ready) return
    const style = getComputedStyle(root)
    const rgb = (name: string) => [1, 3, 5].map(i => parseInt(style.getPropertyValue(name).trim().slice(i, i + 2), 16) / 255 || 0)
    const paper = style.colorScheme === 'light'
    gl.uniform3fv(places.deep, rgb('--bg'))
    gl.uniform3fv(places.light, rgb(paper ? '--border-strong' : '--accent'))
    gl.uniform1f(places.power, paper ? 0.8 : 0.62)
    paint()
  }

  function resize(): void {
    if (!gl || !ready) return
    // Half the size is enough for soft light, and a quarter of the work.
    const scale = Math.min(0.5 * devicePixelRatio, 960 / Math.max(1, innerWidth))
    canvas.width = Math.max(1, Math.round(innerWidth * scale))
    canvas.height = Math.max(1, Math.round(innerHeight * scale))
    gl.viewport(0, 0, canvas.width, canvas.height)
    paint()
  }

  function paint(): void {
    if (!gl || !ready) return
    gl.uniform2f(places.size, canvas.width, canvas.height)
    gl.uniform1f(places.time, clock)
    gl.uniform1f(places.depth, depth)
    gl.uniform3fv(places.drop, drops)
    gl.drawArrays(gl.TRIANGLES, 0, 3)
  }

  function frame(now: number): void {
    if (calm() || still() || state.tab !== 'Play') {
      running = false
      return
    }
    requestAnimationFrame(frame)
    const passed = now - last
    if (passed < 30) return
    last = now
    const step = Math.min(passed, 100) / 1000
    clock += step
    for (let i = 2; i < drops.length; i += 3) {
      if (drops[i] >= 0) drops[i] = drops[i] > 2.4 ? -1 : drops[i] + step
    }
    const chosen = document.querySelector<HTMLElement>('.depth[aria-checked="true"]')?.dataset.profile
    if (chosen) depth += ((presetDepth[chosen] ?? 0.5) - depth) * Math.min(1, step * 2.5)
    paint()
  }

  function wake(): void {
    const quiet = calm()
    root.toggleAttribute('data-calm', quiet)
    if (running || quiet || !ready || still() || state.tab !== 'Play') return
    running = true
    last = performance.now()
    requestAnimationFrame(frame)
  }

  canvas.addEventListener('webglcontextlost', event => {
    event.preventDefault()
    ready = false
    canvas.hidden = true
  })
  canvas.addEventListener('webglcontextrestored', prepare)
  window.addEventListener('resize', resize)
  for (const type of ['focus', 'blur']) window.addEventListener(type, wake)
  document.addEventListener('visibilitychange', wake)
  // A game can start or end without any event reaching this page's window.
  window.setInterval(wake, 500)
  new MutationObserver(recolor).observe(root, { attributes: true, attributeFilter: ['data-theme', 'style'] })
  document.addEventListener('pointerdown', event => {
    if (!running) return
    drops.set([event.clientX / innerWidth, event.clientY / innerHeight, 0], nextDrop * 3)
    nextDrop = (nextDrop + 1) % 4
  }, { passive: true })
  prepare()
  wake()
}

applyUiMotion()
window.matchMedia('(prefers-reduced-motion: reduce)').addEventListener('change', applyUiMotion)
const sceneCanvas = document.querySelector<HTMLCanvasElement>('#scene')
if (sceneCanvas) startScene(sceneCanvas)
