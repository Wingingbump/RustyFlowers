// Rusty Flowers — WebGL2 front-end. All geometry comes from the Rust/wasm module;
// this file only uploads it to the GPU, shades it, and wires up the controls.

// Order must match PALETTES / WRAPS in src/bouquet.rs.
const PALETTES = [
  { name: 'Blush', colors: ['#f7b8c4', '#ee8fa6', '#f9c9a8'] },
  { name: 'Sunset', colors: ['#ff7a45', '#ffd166', '#e63946'] },
  { name: 'Twilight', colors: ['#b39ddb', '#7e57c2', '#6d8bd6'] },
  { name: 'Classic', colors: ['#c81d25', '#7d0a12', '#f3efe8'] },
  { name: 'Meadow', colors: ['#ffd23f', '#9b5de5', '#00bbf9'] },
  { name: 'Snow', colors: ['#fbf8f2', '#e8efe2', '#cdb892'] },
];
const WRAPS = [
  { name: 'Kraft', color: '#c49a6c' },
  { name: 'Blush', color: '#f2c6c8' },
  { name: 'Ivory', color: '#f4efe6' },
  { name: 'Sage', color: '#a9b99a' },
  { name: 'Noir', color: '#2a2a2e' },
  { name: 'Ocean', color: '#3d5a80' },
];

const BLOOM_MS = 1700;
const STRIDE_BYTES = 15 * 4; // must match mesh::STRIDE
const SHADOW_SIZE = 2048;
const query = new URLSearchParams(location.search);
const STILL = query.has('still'); // no animation; handy for screenshots/embeds

const $ = (id) => document.getElementById(id);
const clamp = (x, lo, hi) => Math.min(hi, Math.max(lo, x));
const randomSeed = () => (Math.random() * 0x100000000) >>> 0;

const state = { seed: randomSeed(), count: 15, palette: 0, wrap: 0 };
const view = {
  yaw: Number(query.get('yaw')) || 0,
  pitch: clamp(Number(query.get('pitch')) || 0.3, -0.3, 1.25),
  zoom: clamp(Number(query.get('zoom')) || 1, 0.3, 2.2),
  focus: clamp(Number(query.get('focus')) || 0, 0, 1), // 0 = whole bouquet, 1 = aim at the flowers
  lastInteract: -1e9,
};

function readHash() {
  const h = new URLSearchParams(location.hash.slice(1));
  const num = (key, lo, hi, fallback) => {
    const v = Number(h.get(key));
    return h.has(key) && Number.isFinite(v) ? clamp(Math.floor(v), lo, hi) : fallback;
  };
  state.seed = num('seed', 0, 4294967295, state.seed);
  state.count = num('stems', 7, 30, state.count);
  state.palette = num('palette', 0, PALETTES.length - 1, state.palette);
  state.wrap = num('wrap', 0, WRAPS.length - 1, state.wrap);
}

function writeHash() {
  const { seed, count, palette, wrap } = state;
  history.replaceState(null, '', `${location.pathname}${location.search}#seed=${seed}&stems=${count}&palette=${palette}&wrap=${wrap}`);
}

// ---------------------------------------------------------------- wasm

async function loadWasm() {
  const url = new URL('rusty_flowers.wasm', import.meta.url);
  try {
    const { instance } = await WebAssembly.instantiateStreaming(fetch(url), {});
    return instance.exports;
  } catch {
    // Some hosts serve .wasm without the application/wasm MIME type.
    const bytes = await (await fetch(url)).arrayBuffer();
    const { instance } = await WebAssembly.instantiate(bytes, {});
    return instance.exports;
  }
}

// ---------------------------------------------------------------- WebGL

// Shared vertex code: the same breeze displacement in the shadow and color passes.
const SWAY_GLSL = `
layout(location=0) in vec3 aPos;
layout(location=1) in vec3 aNrm;
layout(location=2) in vec3 aCol;
layout(location=3) in vec4 aMat; // sway, translucency, specular, kind
layout(location=4) in vec2 aUV;
uniform float uTime;
uniform float uTieY;
vec3 swayed() {
  vec3 p = aPos;
  float h = max(p.y - uTieY, 0.0);
  float w = aMat.x * h * h * 0.016;
  p.x += w * sin(uTime * 1.1 + p.y * 2.0 + p.z * 1.3);
  p.z += w * sin(uTime * 0.9 + p.x * 1.7 + 1.3);
  return p;
}`;

const VS = `#version 300 es
${SWAY_GLSL}
layout(location=5) in vec2 aAO; // baked ambient occlusion: front side, back side
uniform mat4 uViewProj;
out vec3 vPos; out vec3 vNrm; out vec3 vCol; out vec2 vMat; out vec2 vUV; out vec2 vAO;
flat out int vKind;
void main() {
  vec3 p = swayed();
  vPos = p; vNrm = aNrm; vCol = aCol; vMat = aMat.yz; vUV = aUV; vAO = aAO;
  vKind = int(aMat.w + 0.5);
  gl_Position = uViewProj * vec4(p, 1.0);
}`;

const DEPTH_VS = `#version 300 es
${SWAY_GLSL}
uniform mat4 uViewProj;
void main() { gl_Position = uViewProj * vec4(swayed(), 1.0); }`;

const DEPTH_FS = `#version 300 es
precision mediump float;
out vec4 o;
void main() { o = vec4(1.0); }`;

const FS = `#version 300 es
precision highp float;
precision highp sampler2DShadow;
in vec3 vPos; in vec3 vNrm; in vec3 vCol; in vec2 vMat; in vec2 vUV; in vec2 vAO;
flat in int vKind;
uniform vec3 uEye;
uniform vec3 uLightDir;
uniform mat4 uLight;
uniform sampler2DShadow uShadow;
uniform float uTexel;
out vec4 outColor;

vec3 aces(vec3 x) { return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0); }
float hash(vec3 p) { p = fract(p * 0.3183099 + 0.1); p *= 17.0; return fract(p.x * p.y * p.z * (p.x + p.y + p.z)); }
float noise(vec3 x) {
  vec3 i = floor(x), f = fract(x);
  f = f * f * (3.0 - 2.0 * f);
  return mix(mix(mix(hash(i), hash(i + vec3(1,0,0)), f.x), mix(hash(i + vec3(0,1,0)), hash(i + vec3(1,1,0)), f.x), f.y),
             mix(mix(hash(i + vec3(0,0,1)), hash(i + vec3(1,0,1)), f.x), mix(hash(i + vec3(0,1,1)), hash(i + vec3(1,1,1)), f.x), f.y), f.z);
}

// 4x4 PCF on a hardware-filtered shadow map: soft-edged shadows.
float shadowAt(vec3 p, vec3 nl) {
  vec4 lp = uLight * vec4(p + nl * 0.006, 1.0);
  vec3 sc = lp.xyz / lp.w * 0.5 + 0.5;
  if (any(lessThan(sc.xy, vec2(0.0))) || any(greaterThan(sc.xy, vec2(1.0)))) return 1.0;
  float s = 0.0;
  for (int x = 0; x < 4; x++)
    for (int y = 0; y < 4; y++)
      s += texture(uShadow, vec3(sc.xy + (vec2(x, y) - 1.5) * uTexel * 1.2, sc.z - 0.0012));
  return s / 16.0;
}

// Bump mapping without tangents: tilt the normal by the screen-space gradient of a height field.
vec3 bump(vec3 n, float h) {
  vec3 dpdx = dFdx(vPos), dpdy = dFdy(vPos);
  vec3 r1 = cross(dpdy, n), r2 = cross(n, dpdx);
  float det = dot(dpdx, r1);
  vec3 grad = sign(det) * (dFdx(h) * r1 + dFdy(h) * r2);
  vec3 b = abs(det) * n - grad;
  return dot(b, b) > 1e-20 ? normalize(b) : n;
}

// Procedural surface detail by material kind. Returns color; writes a height for bump mapping.
vec3 surface(vec3 c, vec2 uv, int kind, out float h) {
  h = 0.0;
  if (kind == 1 || kind == 7) { // petal: fan of fine veins, deeper base, paler rim
    float s = uv.x * 2.0 - 1.0;
    float fan = s / (0.22 + uv.y);
    float wob = noise(vPos * 40.0);
    // Fine, irregular veins (two interleaved sets so they don't read as even stripes),
    // fading out toward the rim.
    float v1 = smoothstep(0.7, 1.0, abs(sin(fan * 40.0 + wob * 2.5)));
    float v2 = smoothstep(0.8, 1.0, abs(sin(fan * 67.0 + wob * 4.0 + 1.3)));
    float veins = (v1 * 0.7 + v2 * 0.3) * (1.0 - 0.7 * smoothstep(0.4, 1.0, uv.y));
    c *= 1.0 - 0.045 * veins;
    c *= mix(0.8, 1.0, smoothstep(0.0, 0.45, uv.y));
    c = mix(c, min(c * 1.08 + 0.04, vec3(1.0)), smoothstep(0.72, 1.0, abs(s)) * smoothstep(0.25, 1.0, uv.y));
    c *= 0.95 + 0.1 * noise(vPos * 90.0);
    h = (-veins * 0.5 + noise(vPos * 70.0) * 0.5) * 0.00035;
    if (kind == 7) { // lily speckles toward the throat
      vec2 g = uv * vec2(9.0, 16.0);
      vec2 cell = floor(g);
      float r = hash(vec3(cell, 3.0));
      vec2 ctr = cell + 0.25 + 0.5 * vec2(hash(vec3(cell, 7.0)), hash(vec3(cell, 11.0)));
      float d = length((g - ctr) * vec2(1.0, 0.7));
      float region = smoothstep(0.05, 0.15, uv.y) * (1.0 - smoothstep(0.45, 0.65, uv.y)) * (1.0 - smoothstep(0.5, 0.75, abs(s)));
      float spot = (1.0 - smoothstep(0.1, 0.2, d)) * step(0.4, r) * region;
      c = mix(c, c * vec3(0.5, 0.12, 0.28), spot);
      h += spot * 0.0006;
    }
  } else if (kind == 2) { // leaf: midrib + angled side veins
    float s = uv.x * 2.0 - 1.0;
    float side = abs(fract(uv.y * 7.0 - abs(s) * 1.4) - 0.5);
    float vein = smoothstep(0.42, 0.5, side) * (1.0 - abs(s));
    c *= 1.0 + 0.1 * vein;
    c *= 0.94 + 0.1 * noise(vPos * 60.0);
    h = (-vein - exp(-abs(s) * 30.0)) * 0.0008;
  } else if (kind == 3) { // paper: fibres, grain and fine crinkles
    float g = noise(vPos * vec3(220.0, 60.0, 220.0)) * 0.6 + noise(vPos * 25.0) * 0.4;
    c *= 0.93 + 0.12 * g;
    h = (noise(vPos * 14.0) * 0.8 + noise(vPos * 40.0) * 0.2) * 0.0016;
  } else if (kind == 5) { // stem: faint lengthwise ridges
    c *= 0.94 + 0.08 * sin(uv.x * 6.2832 * 7.0);
  } else if (kind == 6) { // flower center: spiral florets
    float a = uv.x * 6.2832, r = uv.y;
    float f = sin(a * 34.0 + r * 28.0) * sin(a * 21.0 - r * 28.0);
    c *= 0.72 + 0.45 * smoothstep(-0.1, 0.7, f);
    h = smoothstep(-0.1, 0.7, f) * 0.0012;
  }
  return c;
}

void main() {
  vec3 n = normalize(vNrm);
  if (!gl_FrontFacing) n = -n;
  vec3 ng = n; // geometric normal, for the shadow lookup
  float h;
  vec3 base = pow(surface(vCol, vUV, vKind, h), vec3(2.2));
  if (h != 0.0) n = bump(n, h);
  float ao = gl_FrontFacing ? vAO.x : vAO.y;
  ao = smoothstep(0.0, 0.75, ao);

  vec3 V = normalize(uEye - vPos);
  vec3 L = uLightDir;
  vec3 L2 = normalize(vec3(0.7, 0.25, -0.65));
  float trans = vMat.x, spec = vMat.y;

  float ndl = dot(n, L);
  float sh = shadowAt(vPos, dot(ng, L) >= 0.0 ? ng : -ng);
  float wrapF = 0.25 + trans * 0.4;
  float diff = max((ndl + wrapF) / (1.0 + wrapF), 0.0) * mix(0.12, 1.0, sh) * mix(0.7, 1.0, ao);
  vec3 sun = vec3(1.0, 0.95, 0.88) * 1.35;
  vec3 amb = mix(vec3(0.42, 0.33, 0.31), vec3(0.93, 0.94, 1.0), n.y * 0.5 + 0.5) * 0.5 * mix(0.2, 1.0, ao);
  float back = max(-ndl, 0.0) * trans * mix(0.35, 1.0, sh) * mix(0.55, 1.0, ao);

  vec3 col = base * (amb + sun * diff) + sqrt(base) * base * back * sun * 0.6;
  vec3 H = normalize(L + V);
  col += sun * spec * 0.35 * pow(max(dot(n, H), 0.0), 16.0 + spec * 70.0) * sh * ao;
  float fres = 1.0 - abs(dot(n, V));
  col += base * pow(fres, 3.0) * 0.3 * (0.5 + 0.5 * max(dot(n, L2), 0.0)) * ao;
  if (vKind == 1 || vKind == 7) {
    col += base * pow(fres, 2.0) * 0.16 * ao; // velvet sheen on petals
    // Light bouncing between petals picks up their colour: crevices glow warmer and richer
    // instead of turning muddy grey-brown.
    col += base * base * (1.0 - ao) * 0.5;
  }

  vec3 outc = pow(aces(col * 1.15), vec3(1.0 / 2.2));
  outc += (hash(vec3(gl_FragCoord.xy, 1.0)) - 0.5) * 0.014; // fine film grain
  outColor = vec4(outc, 1.0);
}`;

const SHADOW_VS = `#version 300 es
layout(location=0) in vec2 aXZ;
uniform mat4 uViewProj; uniform float uY; uniform float uR;
out vec2 vUV;
void main() { vUV = aXZ; gl_Position = uViewProj * vec4(aXZ.x * uR, uY, aXZ.y * uR, 1.0); }`;

const SHADOW_FS = `#version 300 es
precision mediump float;
in vec2 vUV; out vec4 outColor;
void main() {
  float a = 1.0 - smoothstep(0.0, 1.0, length(vUV));
  a = a * a * 0.22;
  outColor = vec4(vec3(0.35, 0.22, 0.2) * a, a);
}`;

function compile(gl, vsSrc, fsSrc) {
  const prog = gl.createProgram();
  for (const [type, src] of [[gl.VERTEX_SHADER, vsSrc], [gl.FRAGMENT_SHADER, fsSrc]]) {
    const sh = gl.createShader(type);
    gl.shaderSource(sh, src);
    gl.compileShader(sh);
    if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(sh));
    gl.attachShader(prog, sh);
  }
  gl.linkProgram(prog);
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(prog));
  const uni = {};
  for (let i = 0, n = gl.getProgramParameter(prog, gl.ACTIVE_UNIFORMS); i < n; i++) {
    const { name } = gl.getActiveUniform(prog, i);
    uni[name] = gl.getUniformLocation(prog, name);
  }
  return { prog, uni };
}

// ---------------------------------------------------------------- app

const canvas = $('scene');
const status = $('status');
const gl = canvas.getContext('webgl2', { antialias: true, alpha: true, premultipliedAlpha: true });

let wasm, main, shadow, depth, meshVao, vbo, ibo, aoVbo, shadowVao, shadowTex, shadowFbo;
let indexCount = 0;
let vertexFloats = 0;
let uploadedKey = '';
let frameInfo = [1, -1, 1, -0.6];
let bloomStart = -1;

function readString(ptr, len) {
  return new TextDecoder().decode(new Uint8Array(wasm.memory.buffer, ptr, len));
}

function upload(open) {
  wasm.generate(state.seed, state.count, state.palette, state.wrap, open);
  const mem = wasm.memory.buffer; // read after generate: memory may have grown
  const verts = new Float32Array(mem, wasm.vertex_ptr(), wasm.vertex_len());
  const key = `${state.seed}|${state.count}|${state.palette}|${state.wrap}`;
  gl.bindVertexArray(meshVao);
  gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
  if (key === uploadedKey && verts.length === vertexFloats) {
    // Same bouquet, new bloom stage: topology is unchanged, so only refresh vertices.
    gl.bufferSubData(gl.ARRAY_BUFFER, 0, verts);
  } else {
    const idx = new Uint32Array(mem, wasm.index_ptr(), wasm.index_len());
    gl.bufferData(gl.ARRAY_BUFFER, verts, gl.DYNAMIC_DRAW);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, ibo);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, idx, gl.STATIC_DRAW);
    indexCount = idx.length;
    vertexFloats = verts.length;
    uploadedKey = key;
  }
  gl.bindVertexArray(null);
  frameInfo = Array.from(new Float32Array(mem, wasm.frame_ptr(), 4));
}

function uploadAO(data) {
  gl.bindBuffer(gl.ARRAY_BUFFER, aoVbo);
  gl.bufferData(gl.ARRAY_BUFFER, data, gl.STATIC_DRAW);
}

// Bake ambient occlusion in Rust for the mesh currently in wasm memory (the fully open bouquet).
function bakeAO() {
  const n = wasm.bake_ao();
  uploadAO(new Float32Array(wasm.memory.buffer, wasm.ao_ptr(), n));
}

let aoTimer = 0;
function regenerate({ bloom, quick = false }) {
  writeHash();
  clearTimeout(aoTimer);
  bloomStart = -1;
  // AO is baked once on the fully open bouquet and reused while it blooms
  // (opening never changes the vertex layout).
  upload(1);
  if (quick) {
    // While dragging the slider: neutral AO now, the real bake once it settles.
    uploadAO(new Float32Array((vertexFloats / 15) * 2).fill(0.85));
    aoTimer = setTimeout(() => {
      if (bloomStart < 0) bakeAO();
    }, 250);
  } else {
    bakeAO();
  }
  if (bloom && !STILL) {
    bloomStart = performance.now();
    upload(0.05);
  } else if (STILL && query.has('open')) {
    upload(clamp(Number(query.get('open')) || 0, 0, 1));
  }
  $('name').textContent = readString(wasm.name_ptr(), wasm.name_len());
  $('recipe').textContent = readString(wasm.recipe_ptr(), wasm.recipe_len());
  $('seed-label').textContent = state.seed;
  document.title = `${$('name').textContent} — Rusty Flowers`;
  syncControls();
}

function resize() {
  const dpr = Math.min(window.devicePixelRatio || 1, 2);
  const w = Math.max(1, Math.round(canvas.clientWidth * dpr));
  const h = Math.max(1, Math.round(canvas.clientHeight * dpr));
  if (canvas.width !== w || canvas.height !== h) {
    canvas.width = w;
    canvas.height = h;
  }
}

function draw(time) {
  resize();
  const t = STILL ? 0 : time;
  const [, , , tieYLight] = frameInfo;

  // Pass 1: depth from the sun into the shadow map (same sway as the color pass).
  const [lt, lb, lr] = frameInfo;
  const lightHalf = Math.hypot((lt - lb) / 2, lr) * 1.02;
  const light = new Float32Array(wasm.memory.buffer, wasm.light((lt + lb) / 2, lightHalf), 19);
  const lightProj = light.slice(0, 16);
  const lightDir = light.slice(16, 19);
  gl.bindFramebuffer(gl.FRAMEBUFFER, shadowFbo);
  gl.viewport(0, 0, SHADOW_SIZE, SHADOW_SIZE);
  gl.enable(gl.DEPTH_TEST);
  gl.clear(gl.DEPTH_BUFFER_BIT);
  gl.enable(gl.POLYGON_OFFSET_FILL);
  gl.polygonOffset(1.5, 3.0);
  gl.useProgram(depth.prog);
  gl.uniformMatrix4fv(depth.uni.uViewProj, false, lightProj);
  gl.uniform1f(depth.uni.uTime, t);
  gl.uniform1f(depth.uni.uTieY, tieYLight);
  gl.bindVertexArray(meshVao);
  gl.drawElements(gl.TRIANGLES, indexCount, gl.UNSIGNED_INT, 0);
  gl.disable(gl.POLYGON_OFFSET_FILL);
  gl.bindFramebuffer(gl.FRAMEBUFFER, null);

  gl.viewport(0, 0, canvas.width, canvas.height);
  gl.clearColor(0, 0, 0, 0);
  gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);

  const aspect = canvas.width / canvas.height;
  const [rawTop, bottom, radius, tieY] = frameInfo;
  // In portrait, leave headroom so the title doesn't sit on the flowers.
  const top = rawTop + (aspect < 0.9 ? (rawTop - bottom) * 0.25 : 0);
  const halfH = (top - bottom) / 2;
  const fit = Math.max(halfH, radius / aspect) / Math.tan(wasm.fov() / 2);
  const dist = fit * 1.12 * view.zoom;
  const cam = new Float32Array(wasm.memory.buffer, wasm.camera(view.yaw, view.pitch, dist, aspect, (top + bottom) / 2 + view.focus * (rawTop - 0.45 - (top + bottom) / 2)), 19);
  const viewProj = cam.subarray(0, 16);

  gl.enable(gl.DEPTH_TEST);

  // soft contact shadow
  gl.enable(gl.BLEND);
  gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  gl.depthMask(false);
  gl.useProgram(shadow.prog);
  gl.uniformMatrix4fv(shadow.uni.uViewProj, false, viewProj);
  gl.uniform1f(shadow.uni.uY, bottom);
  gl.uniform1f(shadow.uni.uR, radius * 0.9);
  gl.bindVertexArray(shadowVao);
  gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
  gl.depthMask(true);
  gl.disable(gl.BLEND);

  // bouquet
  gl.useProgram(main.prog);
  gl.uniformMatrix4fv(main.uni.uViewProj, false, viewProj);
  gl.uniform3fv(main.uni.uEye, cam.subarray(16, 19));
  gl.uniform1f(main.uni.uTime, t);
  gl.uniform1f(main.uni.uTieY, tieY);
  gl.uniformMatrix4fv(main.uni.uLight, false, lightProj);
  gl.uniform3fv(main.uni.uLightDir, lightDir);
  gl.uniform1f(main.uni.uTexel, 1 / SHADOW_SIZE);
  gl.activeTexture(gl.TEXTURE0);
  gl.bindTexture(gl.TEXTURE_2D, shadowTex);
  gl.uniform1i(main.uni.uShadow, 0);
  gl.bindVertexArray(meshVao);
  gl.drawElements(gl.TRIANGLES, indexCount, gl.UNSIGNED_INT, 0);
  gl.bindVertexArray(null);
}

let lastNow = performance.now();
function tick(now) {
  const dt = Math.min(0.1, (now - lastNow) / 1000);
  lastNow = now;
  if (bloomStart >= 0) {
    const k = Math.min(1, (now - bloomStart) / BLOOM_MS);
    upload(0.05 + 0.95 * (1 - Math.pow(1 - k, 3)));
    if (k >= 1) bloomStart = -1;
  }
  if (!STILL && !dragging && now - view.lastInteract > 4000) view.yaw += dt * 0.15;
  draw(now / 1000);
  requestAnimationFrame(tick);
}

// ---------------------------------------------------------------- controls

function makeSwatches(container, items, key, background, cls) {
  items.forEach((item, i) => {
    const b = document.createElement('button');
    b.type = 'button';
    b.className = `swatch ${cls}`;
    b.setAttribute('role', 'radio');
    b.title = item.name;
    b.setAttribute('aria-label', item.name);
    b.style.background = background(item);
    b.addEventListener('click', () => {
      state[key] = i;
      regenerate({ bloom: false });
    });
    container.append(b);
  });
}

function syncControls() {
  for (const [id, key] of [['palettes', 'palette'], ['wraps', 'wrap']]) {
    [...$(id).children].forEach((b, i) => b.setAttribute('aria-checked', String(i === state[key])));
  }
  $('count').value = state.count;
  $('count-out').textContent = state.count;
  if (document.activeElement !== $('seed')) $('seed').value = state.seed;
}

function newBouquet() {
  state.seed = randomSeed();
  regenerate({ bloom: true });
}

function wireControls() {
  makeSwatches($('palettes'), PALETTES, 'palette', (p) => `linear-gradient(135deg, ${p.colors.join(', ')})`, 'palette');
  makeSwatches($('wraps'), WRAPS, 'wrap', (w) => w.color, 'wrap');

  $('new').addEventListener('click', newBouquet);
  $('count').addEventListener('input', (e) => {
    state.count = Number(e.target.value);
    regenerate({ bloom: false, quick: true });
  });
  $('seed').addEventListener('change', (e) => {
    const v = Number(e.target.value);
    if (Number.isFinite(v)) {
      state.seed = clamp(Math.floor(v), 0, 4294967295);
      regenerate({ bloom: true });
    }
  });
  $('copy').addEventListener('click', async () => {
    const btn = $('copy');
    try {
      await navigator.clipboard.writeText(location.href);
      btn.textContent = 'Copied!';
    } catch {
      btn.textContent = 'Copy failed';
    }
    setTimeout(() => (btn.textContent = 'Copy link'), 1500);
  });
  $('download').addEventListener('click', savePng);

  window.addEventListener('keydown', (e) => {
    if (e.code === 'Space' && !(e.target instanceof HTMLInputElement) && !(e.target instanceof HTMLButtonElement)) {
      e.preventDefault();
      newBouquet();
    }
  });
  window.addEventListener('hashchange', () => {
    readHash();
    regenerate({ bloom: true });
  });
}

let dragging = false;
let lastX = 0;
let lastY = 0;
function wirePointer() {
  canvas.addEventListener('pointerdown', (e) => {
    dragging = true;
    lastX = e.clientX;
    lastY = e.clientY;
    canvas.setPointerCapture(e.pointerId);
  });
  canvas.addEventListener('pointermove', (e) => {
    if (!dragging) return;
    view.yaw -= (e.clientX - lastX) * 0.008;
    view.pitch = clamp(view.pitch + (e.clientY - lastY) * 0.006, -0.3, 1.25);
    lastX = e.clientX;
    lastY = e.clientY;
    view.lastInteract = performance.now();
  });
  const end = () => {
    dragging = false;
    view.lastInteract = performance.now();
  };
  canvas.addEventListener('pointerup', end);
  canvas.addEventListener('pointercancel', end);
  canvas.addEventListener('wheel', (e) => {
    e.preventDefault();
    view.zoom = clamp(view.zoom * Math.exp(e.deltaY * 0.0012), 0.45, 2.2);
    view.lastInteract = performance.now();
  }, { passive: false });
}

// A postcard: background + bouquet + its name.
function savePng() {
  draw(performance.now() / 1000); // the GL buffer is only readable in the same task as the draw
  const { width: w, height: h } = canvas;
  const out = document.createElement('canvas');
  out.width = w;
  out.height = h;
  const ctx = out.getContext('2d');
  const g = ctx.createRadialGradient(w / 2, h * 0.35, 0, w / 2, h * 0.35, Math.max(w, h) * 0.8);
  g.addColorStop(0, '#fffaf3');
  g.addColorStop(0.55, '#f7e9e1');
  g.addColorStop(1, '#ead7cf');
  ctx.fillStyle = g;
  ctx.fillRect(0, 0, w, h);
  ctx.drawImage(canvas, 0, 0);
  const px = Math.round(Math.min(w, h) * 0.045);
  ctx.fillStyle = '#3d2f2f';
  ctx.textAlign = 'left';
  ctx.font = `italic ${px}px "Iowan Old Style", "Palatino Linotype", Georgia, serif`;
  ctx.fillText($('name').textContent, px, px * 1.8);
  ctx.fillStyle = '#8a7470';
  ctx.font = `${Math.round(px * 0.36)}px system-ui, sans-serif`;
  ctx.fillText(`${$('recipe').textContent}  ·  No. ${state.seed}`, px, px * 2.6);
  out.toBlob((blob) => {
    const a = document.createElement('a');
    a.href = URL.createObjectURL(blob);
    a.download = `bouquet-${state.seed}.png`;
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 2000);
  });
}

async function init() {
  if (!gl) {
    status.textContent = 'Sorry — this browser does not support WebGL2.';
    return;
  }
  main = compile(gl, VS, FS);
  depth = compile(gl, DEPTH_VS, DEPTH_FS);
  shadow = compile(gl, SHADOW_VS, SHADOW_FS);

  meshVao = gl.createVertexArray();
  vbo = gl.createBuffer();
  ibo = gl.createBuffer();
  gl.bindVertexArray(meshVao);
  gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
  // position, normal, color (3 floats each), material (4), surface uv (2)
  const attribs = [[3, 0], [3, 12], [3, 24], [4, 36], [2, 52]];
  attribs.forEach(([size, offset], loc) => {
    gl.enableVertexAttribArray(loc);
    gl.vertexAttribPointer(loc, size, gl.FLOAT, false, STRIDE_BYTES, offset);
  });
  // Baked ambient occlusion lives in its own buffer (it's computed once, not every bloom frame).
  aoVbo = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, aoVbo);
  gl.enableVertexAttribArray(5);
  gl.vertexAttribPointer(5, 2, gl.FLOAT, false, 0, 0);
  gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, ibo);

  // Shadow map: a depth texture sampled with hardware comparison (sampler2DShadow).
  shadowTex = gl.createTexture();
  gl.bindTexture(gl.TEXTURE_2D, shadowTex);
  gl.texStorage2D(gl.TEXTURE_2D, 1, gl.DEPTH_COMPONENT24, SHADOW_SIZE, SHADOW_SIZE);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_COMPARE_MODE, gl.COMPARE_REF_TO_TEXTURE);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_COMPARE_FUNC, gl.LEQUAL);
  shadowFbo = gl.createFramebuffer();
  gl.bindFramebuffer(gl.FRAMEBUFFER, shadowFbo);
  gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.TEXTURE_2D, shadowTex, 0);
  gl.drawBuffers([gl.NONE]);
  gl.readBuffer(gl.NONE);
  gl.bindFramebuffer(gl.FRAMEBUFFER, null);

  shadowVao = gl.createVertexArray();
  gl.bindVertexArray(shadowVao);
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
  gl.enableVertexAttribArray(0);
  gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
  gl.bindVertexArray(null);

  try {
    wasm = await loadWasm();
    if (query.has('solo')) wasm.set_solo(Number(query.get('solo')) | 0);
  } catch (err) {
    status.textContent = 'Could not load rusty_flowers.wasm — serve this folder over http(s).';
    console.error(err);
    return;
  }

  readHash();
  wireControls();
  wirePointer();
  regenerate({ bloom: true });
  status.hidden = true;
  requestAnimationFrame(tick);
}

init().catch((err) => {
  status.hidden = false;
  status.textContent = `Something went wrong: ${err.message}`;
  console.error(err);
});
