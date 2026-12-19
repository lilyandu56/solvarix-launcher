/* Visionneuse 3D du skin (WebGL pur, sans bibliothèque) : toutes les couches (chapeau, veste, manches, pantalons),
   bras classiques ou fins, skins anciens 64x32, cape, rotation à la souris, zoom à la molette, rotation automatique. */
(() => {
  "use strict";
  const canvas = document.getElementById("skin3d");
  if (!canvas) return;
  const gl = canvas.getContext("webgl", { alpha: true, antialias: true, premultipliedAlpha: false });
  const state = { skin: null, cape: null, slim: false, layers: true, wings: false, yaw: 0.6, pitch: 0.12, dist: 62, auto: true, drag: false };
  window.Skin3D = { state };
  if (!gl) { canvas.replaceWith(Object.assign(document.createElement("p"), { className: "muted", textContent: "WebGL indisponible : aperçu 3D impossible." })); return; }

  const sh = (type, src) => { const s = gl.createShader(type); gl.shaderSource(s, src); gl.compileShader(s); return s; };
  const prog = gl.createProgram();
  gl.attachShader(prog, sh(gl.VERTEX_SHADER, "attribute vec3 p;attribute vec2 t;attribute float b;uniform mat4 m;varying vec2 v;varying float l;void main(){gl_Position=m*vec4(p,1.0);v=t;l=b;}"));
  gl.attachShader(prog, sh(gl.FRAGMENT_SHADER, "#ifdef GL_FRAGMENT_PRECISION_HIGH\nprecision highp float;\n#else\nprecision mediump float;\n#endif\nvarying vec2 v;varying float l;uniform sampler2D s;void main(){vec4 c=texture2D(s,v);if(c.a<0.5)discard;gl_FragColor=vec4(c.rgb*l,c.a);}"));
  gl.linkProgram(prog); gl.useProgram(prog);
  const loc = { p: gl.getAttribLocation(prog, "p"), t: gl.getAttribLocation(prog, "t"), b: gl.getAttribLocation(prog, "b"), m: gl.getUniformLocation(prog, "m") };

  // Une boîte : étendues (x0..x1, y0..y1, z0..z1), disposition de texture (u, v, largeur, hauteur, profondeur) comme dans Minecraft.
  function box(out, [x0, y0, z0, x1, y1, z1], [u, v, tw, th, td], W, H, tf, mir) {
    const faces = [
      // front (+z)
      { q: [[x0, y1, z1], [x1, y1, z1], [x1, y0, z1], [x0, y0, z1]], r: [u + td, v + td, tw, th], l: 0.9 },
      // back (-z)
      { q: [[x1, y1, z0], [x0, y1, z0], [x0, y0, z0], [x1, y0, z0]], r: [u + 2 * td + tw, v + td, tw, th], l: 0.9 },
      // right (-x)
      { q: [[x0, y1, z0], [x0, y1, z1], [x0, y0, z1], [x0, y0, z0]], r: [u, v + td, td, th], l: 0.75 },
      // left (+x)
      { q: [[x1, y1, z1], [x1, y1, z0], [x1, y0, z0], [x1, y0, z1]], r: [u + td + tw, v + td, td, th], l: 0.75 },
      // top (+y)
      { q: [[x0, y1, z0], [x1, y1, z0], [x1, y1, z1], [x0, y1, z1]], r: [u + td, v, tw, td], l: 1.0 },
      // bottom (-y)
      { q: [[x0, y0, z1], [x1, y0, z1], [x1, y0, z0], [x0, y0, z0]], r: [u + td + tw, v, tw, td], l: 0.6 },
    ];
    for (const f of faces) {
      const [ru0, rv0, rw0, rh0] = f.r; const EPS = 0.02;   // on rentre un peu dans chaque face : plus de bavures de texels voisins (petits points / traits)
      const ru = ru0 + EPS, rv = rv0 + EPS, rw = rw0 - 2 * EPS, rh = rh0 - 2 * EPS; const uv = mir ? [[ru + rw, rv], [ru, rv], [ru, rv + rh], [ru + rw, rv + rh]] : [[ru, rv], [ru + rw, rv], [ru + rw, rv + rh], [ru, rv + rh]];
      for (const i of [0, 1, 2, 0, 2, 3]) {
        const P = tf ? tf(f.q[i]) : f.q[i];
        out.push(P[0], P[1], P[2], uv[i][0] / W, uv[i][1] / H, f.l);
      }
    }
  }
  const inf = (a, e) => [a[0] - e, a[1] - e, a[2] - e, a[3] + e, a[4] + e, a[5] + e];
  function bodyMesh(slim, layers, W, H) {
    const out = [], aw = slim ? 3 : 4;
    const parts = [
      // [étendues, [u,v,w,h,d] base, [u,v,w,h,d] couche, inflation de la couche]
      [[-4, 24, -4, 4, 32, 4], [0, 0, 8, 8, 8], [32, 0, 8, 8, 8], 0.5],                          // tête / chapeau
      [[-4, 12, -2, 4, 24, 2], [16, 16, 8, 12, 4], [16, 32, 8, 12, 4], 0.25],                     // corps / veste
      [[-4 - aw, 12, -2, -4, 24, 2], [40, 16, aw, 12, 4], [40, 32, aw, 12, 4], 0.25],            // bras droit / manche
      [[4, 12, -2, 4 + aw, 24, 2], [32, 48, aw, 12, 4], [48, 48, aw, 12, 4], 0.25],              // bras gauche / manche
      [[-4, 0, -2, 0, 12, 2], [0, 16, 4, 12, 4], [0, 32, 4, 12, 4], 0.25],                        // jambe droite / pantalon
      [[0, 0, -2, 4, 12, 2], [16, 48, 4, 12, 4], [0, 48, 4, 12, 4], 0.25],                        // jambe gauche / pantalon
    ];
    for (const [ext, base, over, e] of parts) box(out, ext, base, W, H);
    if (layers) for (const [ext, , over, e] of parts) box(out, inf(ext, e), over, W, H);
    return new Float32Array(out);
  }
  function capeMesh(W, H) {
    const out = [], a = (10 * Math.PI) / 180, c = Math.cos(a), s = Math.sin(a), py = 24, pz = -2;
    const tf = ([x, y, z]) => {                       // retourne la boîte (face « avant » vers l'arrière du joueur), la colle au dos, l'incline
      let X = -x, Y = y + 8, Z = -z - 2.5;
      const dy = Y - py, dz = Z - pz;
      return [X, py + dy * c - dz * s, pz + dy * s + dz * c];
    };
    box(out, [-5, 0, -0.5, 5, 16, 0.5], [0, 0, 10, 16, 1], 64, 32, tf);   // UV en base 64x32 : une texture HD (256x128) reste correctement echantillonnee
    return new Float32Array(out);
  }

  /* Élytres : deux ailes 10x20x2 (texture 22,0 de la cape), accrochées au dos, légèrement ouvertes (15°), comme dans le jeu. */
  function wingsMesh(W, H) {
    const out = [], r = 0.2617994;
    const wing = (ext, px, rz, mir) => {
      const tf = ([x, y, z]) => {
        let mx = x, my = -y, mz = -z;                                   // repère du jeu (y vers le bas, z vers l'arrière)
        let y1 = my * Math.cos(r) - mz * Math.sin(r), z1 = my * Math.sin(r) + mz * Math.cos(r); my = y1; mz = z1;        // rotation X
        let x2 = mx * Math.cos(rz) - my * Math.sin(rz), y2 = mx * Math.sin(rz) + my * Math.cos(rz); mx = x2; my = y2;    // rotation Z
        return [mx + px, 24 - my, -(mz + 2)];
      };
      box(out, ext, [22, 0, 10, 20, 2], W, H, tf, mir);   // 10x20x2 comme dans le jeu (avant : gonflé de 1 => ailes épaisses et larges)
    };
    wing([-10, -20, -2, 0, 0, 0], 5, -r, false);
    wing([0, -20, -2, 10, 0, 0], -5, r, true);
    return new Float32Array(out);
  }
  function legacyTo64(img) {                          // skin 64x32 -> 64x64 (jambe/bras gauches = copies miroir des droits)
    const k = img.width / 64, c = document.createElement("canvas"); c.width = img.width; c.height = img.width;
    const g = c.getContext("2d"); g.imageSmoothingEnabled = false; g.drawImage(img, 0, 0);
    const flip = (sx, sy, w, h, dx, dy) => { g.save(); g.translate((dx + w) * k, dy * k); g.scale(-1, 1); g.drawImage(img, sx * k, sy * k, w * k, h * k, 0, 0, w * k, h * k); g.restore(); };
    flip(4, 16, 4, 4, 20, 48); flip(8, 16, 4, 4, 24, 48); flip(0, 20, 4, 12, 24, 52); flip(4, 20, 4, 12, 20, 52); flip(8, 20, 4, 12, 16, 52); flip(12, 20, 4, 12, 28, 52);
    flip(44, 16, 4, 4, 36, 48); flip(48, 16, 4, 4, 40, 48); flip(40, 20, 4, 12, 40, 52); flip(44, 20, 4, 12, 36, 52); flip(48, 20, 4, 12, 32, 52); flip(52, 20, 4, 12, 44, 52);
    return c;
  }
  function capeCanvas(img) {                          // cape 64x32 (ou HD) ; les formats 22x17 / 46x22 sont posés en haut à gauche ; élytres générées si la cape n'en a pas
    const W = img.width, H = img.height; let k = 1, tw = 64, th = 32;
    if (W % 22 === 0 && H === 17 * (W / 22)) { k = W / 22; tw = 64 * k; th = 32 * k; }
    else if (W % 46 === 0 && H === 22 * (W / 46)) { k = W / 46; tw = 64 * k; th = 32 * k; }
    else if (W % 64 === 0) { k = W / 64; tw = W; th = Math.max(H, 32 * k); }
    const c = document.createElement("canvas"); c.width = tw; c.height = th;
    const g = c.getContext("2d", { willReadFrequently: true }); g.imageSmoothingEnabled = false; g.drawImage(img, 0, 0);
    wingsFill(g, k, th);
    return c;
  }
  function wingsFill(g, s, th) {                      // zone des élytres (22,0 -> 46,22) vide ou unie : les ailes reprennent la face extérieure de la cape
    if (th < 22 * s) return;
    const d = g.getImageData(22 * s, 0, 24 * s, 22 * s).data;
    for (let i = 4; i < d.length; i += 4) if (Math.abs(d[i] - d[0]) > 8 || Math.abs(d[i + 1] - d[1]) > 8 || Math.abs(d[i + 2] - d[2]) > 8 || Math.abs(d[i + 3] - d[3]) > 8) return;
    const F = g.getImageData(s, s, 10 * s, 16 * s).data; let r = 0, gr = 0, b = 0, n = 0;
    for (let i = 0; i < F.length; i += 4) if (F[i + 3] > 0) { r += F[i]; gr += F[i + 1]; b += F[i + 2]; n++; }
    if (!n) return;
    g.fillStyle = `rgb(${Math.round(r / n)},${Math.round(gr / n)},${Math.round(b / n)})`; g.fillRect(22 * s, 0, 24 * s, 22 * s);
    const o = g.createImageData(10 * s, 20 * s);
    for (let y = 0; y < 20 * s; y++) for (let x = 0; x < 10 * s; x++) { const si = (Math.floor(y * 16 / 20) * 10 * s + x) * 4, di = (y * 10 * s + x) * 4; for (let q = 0; q < 4; q++) o.data[di + q] = F[si + q]; }
    g.putImageData(o, 24 * s, 2 * s); g.putImageData(o, 36 * s, 2 * s);
  }  function tex(src) {
    const t = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, t);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, src);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    return t;
  }
  const buf = () => gl.createBuffer();
  let body = null, cape = null;
  function rebuild() {
    if (body) { gl.deleteTexture(body.t); gl.deleteBuffer(body.b); body = null; }
    if (cape) { gl.deleteTexture(cape.t); gl.deleteBuffer(cape.b); cape = null; }
    if (state.skin) {
      const src = state.skin.height < state.skin.width ? legacyTo64(state.skin) : state.skin;
      const d = new Float32Array(bodyMesh(state.slim, state.layers, src.width, src.height)), b = buf();
      gl.bindBuffer(gl.ARRAY_BUFFER, b); gl.bufferData(gl.ARRAY_BUFFER, d, gl.STATIC_DRAW);
      body = { t: tex(src), b, n: d.length / 6 };
    }
    if (state.cape) {
      const src = capeCanvas(state.cape), d = new Float32Array(state.wings ? wingsMesh(64, 32) : capeMesh(64, 32)), b = buf();
      gl.bindBuffer(gl.ARRAY_BUFFER, b); gl.bufferData(gl.ARRAY_BUFFER, d, gl.STATIC_DRAW);
      cape = { t: tex(src), b, n: d.length / 6 };
    }
  }

  const mul = (a, b) => { const o = new Float32Array(16); for (let i = 0; i < 4; i++) for (let j = 0; j < 4; j++) { let s = 0; for (let k = 0; k < 4; k++) s += a[k * 4 + j] * b[i * 4 + k]; o[i * 4 + j] = s; } return o; };
  const persp = (fov, asp, n, f) => { const t = 1 / Math.tan(fov / 2), o = new Float32Array(16); o[0] = t / asp; o[5] = t; o[10] = (f + n) / (n - f); o[11] = -1; o[14] = (2 * f * n) / (n - f); return o; };
  const trans = (x, y, z) => { const o = new Float32Array([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, x, y, z, 1]); return o; };
  const rotX = (a) => { const c = Math.cos(a), s = Math.sin(a); return new Float32Array([1, 0, 0, 0, 0, c, s, 0, 0, -s, c, 0, 0, 0, 0, 1]); };
  const rotY = (a) => { const c = Math.cos(a), s = Math.sin(a); return new Float32Array([c, 0, -s, 0, 0, 1, 0, 0, s, 0, c, 0, 0, 0, 0, 1]); };

  function draw(o) {
    gl.bindBuffer(gl.ARRAY_BUFFER, o.b); gl.bindTexture(gl.TEXTURE_2D, o.t);
    gl.enableVertexAttribArray(loc.p); gl.vertexAttribPointer(loc.p, 3, gl.FLOAT, false, 24, 0);
    gl.enableVertexAttribArray(loc.t); gl.vertexAttribPointer(loc.t, 2, gl.FLOAT, false, 24, 12);
    gl.enableVertexAttribArray(loc.b); gl.vertexAttribPointer(loc.b, 1, gl.FLOAT, false, 24, 20);
    gl.drawArrays(gl.TRIANGLES, 0, o.n);
  }
  function frame() {
    requestAnimationFrame(frame);
    if (!canvas.offsetParent) return;                // page masquée : on ne dessine pas
    const dpr = window.devicePixelRatio || 1, w = Math.round(canvas.clientWidth * dpr), h = Math.round(canvas.clientHeight * dpr);
    if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; }
    if (state.auto && !state.drag) state.yaw += 0.012;
    gl.viewport(0, 0, canvas.width, canvas.height); gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT); gl.enable(gl.DEPTH_TEST);
    const m = mul(persp(0.62, canvas.width / Math.max(1, canvas.height), 12, 220), mul(trans(0, 0, -state.dist), mul(rotX(state.pitch), mul(rotY(state.yaw), trans(0, -16, 0)))));
    gl.uniformMatrix4fv(loc.m, false, m);
    if (body) draw(body);
    if (cape) draw(cape);
  }

  let lx = 0, ly = 0;
  canvas.addEventListener("pointerdown", (e) => { state.drag = true; lx = e.clientX; ly = e.clientY; canvas.setPointerCapture(e.pointerId); });
  canvas.addEventListener("pointermove", (e) => { if (!state.drag) return; state.yaw += (e.clientX - lx) * 0.012; state.pitch = Math.max(-1.3, Math.min(1.3, state.pitch + (e.clientY - ly) * 0.01)); lx = e.clientX; ly = e.clientY; });
  const up = () => { state.drag = false; };
  canvas.addEventListener("pointerup", up); canvas.addEventListener("pointercancel", up);
  canvas.addEventListener("wheel", (e) => { e.preventDefault(); state.dist = Math.max(32, Math.min(130, state.dist * (e.deltaY > 0 ? 1.07 : 0.93))); }, { passive: false });
  canvas.addEventListener("dblclick", () => { state.yaw = 0.6; state.pitch = 0.12; state.dist = 62; });

  // Un skin « fin » (Alex) laisse transparentes les colonnes du bras qui n'existent pas : on le reconnaît comme le fait Minecraft.
  function detectSlim(img) {
    if (!img || img.height < img.width) return false;
    const k = img.width / 64, c = document.createElement("canvas"); c.width = img.width; c.height = img.height;
    const g = c.getContext("2d", { willReadFrequently: true }); g.drawImage(img, 0, 0);
    const empty = (x, y, w, h) => { const d = g.getImageData(x * k, y * k, w * k, h * k).data; for (let i = 3; i < d.length; i += 4) if (d[i] !== 0) return false; return true; };
    return empty(50, 16, 2, 4) && empty(54, 20, 2, 12) && empty(42, 48, 2, 4) && empty(46, 52, 2, 12);
  }
  function load(src, cb) { if (!src) return cb(null); const i = new Image(); i.onload = () => cb(i); i.onerror = () => cb(null); i.src = src; }
  Object.assign(window.Skin3D, {
    setSkin(src, slim, cb) { load(src, (i) => { state.skin = i; state.slim = slim === undefined || slim === null ? detectSlim(i) : !!slim; rebuild(); if (cb) cb(state.slim); }); },
    setCape(src) { load(src, (i) => { state.cape = i; rebuild(); }); },
    setSlim(slim) { state.slim = !!slim; rebuild(); },
    setWings(on) { state.wings = !!on; rebuild(); },
    setLayers(on) { state.layers = !!on; rebuild(); },
    setAuto(on) { state.auto = !!on; },
    face(back) { state.yaw = back ? Math.PI : 0; state.pitch = 0.1; state.auto = false; },
  });
  frame();
})();

/* Liaison avec la page Skins : montre le skin s�lectionn� (et la cape choisie) en 3D. */
(() => {
  "use strict";
  const V = window.Skin3D; if (!V) return;
  const slim = () => document.getElementById("skinVariant")?.value === "slim";
  const _show = window.showSkin;
  window.showSkin = function (s, img) {
    _show.apply(this, arguments);
    const v = s && (s.variant || s.model);
    V.setSkin(img.src, v ? String(v) === "slim" : undefined, (sl) => { document.getElementById("skinVariant").value = sl ? "slim" : "classic"; });
  };
  const syncCape = () => {
    const cc = (typeof S !== "undefined" && S.cfg?.custom_cape) || {};   // la cape perso équipée (boutique, import, Solvarix) prime sur le menu Microsoft
    if (cc.enabled && cc.file) { window.call?.("cape_custom_data", { file: cc.file }, true).then((d) => V.setCape(d)).catch(() => {}); return; }
    const v = document.getElementById("capeSel").value; if (v === "solvarix:custom") { window.call?.("cape_custom_data", { file: "solvarix_cape.png" }, true).then((d) => V.setCape(d)).catch(() => {}); return; } const c = (S.capes || []).find((x) => x.id === v); V.setCape(c ? c.data : null); };
  const _cp = window.capePreview; window.capePreview = function () { _cp.apply(this, arguments); syncCape(); };
  document.getElementById("capeSel").addEventListener("change", syncCape);
  document.getElementById("skinVariant").addEventListener("change", () => V.setSlim(slim()));
  const bind = (id, fn) => { const b = document.getElementById(id); if (b) b.onclick = fn; };
  bind("s3dFront", () => V.face(false)); bind("s3dBack", () => V.face(true));
  bind("s3dAuto", (e) => { V.setAuto(!V.state.auto); e.currentTarget.classList.toggle("on", V.state.auto); });
  const wingBtns = () => { document.getElementById("s3dCape")?.classList.toggle("on", !V.state.wings); document.getElementById("s3dWings")?.classList.toggle("on", V.state.wings); };
  bind("s3dCape", () => { V.setWings(false); wingBtns(); }); bind("s3dWings", () => { V.setWings(true); wingBtns(); }); wingBtns();
  bind("s3dLayers", (e) => { V.setLayers(!V.state.layers); e.currentTarget.classList.toggle("on", V.state.layers); });
})();
