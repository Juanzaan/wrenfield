# 51 - Lunar cosmetics renderer, emotes, model system: implementation-grade RE

Read-only desk over the installed Lunar artifacts. Everything below is class/method names, constants,
data structures and behaviour - no Lunar code is reproduced; the Rust in "port recipe" blocks is ours.

## 0. Scope, artifacts, method, tags

Artifacts [LOCAL]:

- `%TEMP%\lunar-re` - 19,499 class files extracted from `%USERPROFILE%\.lunarclient\offline\multiver\lunar.jar`.
- Decompiler: `%TEMP%\lunar-tools\vineflower.jar` (JDK 21). Scratch trees under `%TEMP%\swarm\cosmetics\{in..in6,out..out6}`.
- Prior maps in this repo: 10, 20, 22, 28, 33, 38, 46, 49.
- Our code: `crates/ojbs-render/src/{gecko.rs, emote_anim.rs, molang.rs, bobj.rs, obj.rs, display_model.rs}`,
  `crates/ojbs-cosmetics/src/`, `crates/ojbs-agent/src/render_scene.rs`.

Tags: **[LOCAL]** = read from the artifact on this machine (decompiled source or bytecode), **[INFERRED]** =
deduced from cited facts. Version gates compare against `xqjpvupnwspita.CURRENT`; this build's gates sit in the
`18352046xx` range, so the "current" branch is `>= 1835204634` where those gates appear.

Class-name convention: obfuscated simple name as-is; the full package is given at first use. `Lc` =
`com.moonsworth.lunar.client`.

---

## 1. Cloth cloak simulation

### 1.1 Class map [LOCAL]

| Class | Role |
|---|---|
| `hwybfswfvqhwls` (`Lc.ssmpdelqclmntm.ygkraympifupqu.ezlxzxbksgqxwi`) | Render layer (`doeygxlykfrdsb`): transform stack, six mesh strips, UV sections, shader-cloak hook, emote-body-pose hook |
| `xjyrnewppvufky` (same pkg) | The simulation: node grid, constraint list, atomics for velocity/crouch, fixed 10 ms step, 8-frame snapshot ring, render interpolation |
| `dxswfevpirskyu` (same pkg) | One node: `pos, prev, rest, normal, normal2, locked` |
| `aukrimxvselmhq` (same pkg) | One distance constraint: `(a, b, restLength)` |
| `gfsnlszyfoigqk` (`...ygkraympifupqu.oxuuwxdlwcakrq.kwzukuxgegywxv`) | Shader-cloak controller: pipeline, FBO, uniforms, vertex layout, screenshot-to-PNG |
| `qvbrogzvhphwpz` (`Lc.util.tmasnbjpisdxbc`) | Cloth descriptor: texture, shader vars, mesh size, uniform list |
| `wlyjvuqxcklczu` (`...kwzukuxgegywxv`) | Vertex re-order/quad helpers used when the shader path is active |
| `znbpisyorthfil` (`...kwzukuxgegywxv`) | Shader pipeline wrapper for the cloth program |
| `mthedipqvswffv` (`...kwzukuxgegywxv`) | Extra per-frame shader pass (only when the descriptor says `fbgpafivzzjdms`) |

### 1.2 Grid, spacing, init [LOCAL]

`xjyrnewppvufky`:

```text
tfwdoiubagyine = 0.1F        // spacing
qsofmwnabbjerz = 5          // columns
pdqnvgnvfogjkx = 8          // rows
pklqjcshouknge = 5000 ms    // idle reset
bgpksacvmtdyih = 10.0       // fixed step, ms
mwfpcdwvbfkeul = 50.0       // frame delta cap, ms
nlzbcquhhgxpsz = 20.0       // render lag, ms
yesycszuyqjxss = 8          // snapshot ring depth
dihudjqmqdmyvp = 6          // floats per node in a snapshot (pos xyz + normal xyz)
grid = dxswfevpirskyu[5][8]  // fopdzarkahepmj[col][row]
```

Init:

```text
y = -0.4
for row in 0..8:
    x = -0.25
    for col in 0..5:
        z = 5e-7 * sin(col*1.2 + row*0.5)
        node[col][row] = (x, y, z)      // pos = prev = rest = this
        x += 0.1
    y += 0.1
node[0][0].lock(); node[4][0].lock()     // two top corners pinned
```

Constraints, built once over the grid:

```text
if col < 4                       -> (node[col][row],     node[col+1][row],   0.1)
if row < 7                       -> (node[col][row],     node[col][row+1],   0.1)
if col < 4 && row < 7             -> (node[col][row],     node[col+1][row+1], 0.14141999)
if col > 0 && row < 7             -> (node[col][row],     node[col-1][row+1], 0.14141999)
```

(Structural count: 4*8 + 5*7 + 4*7 + 4*7 = 32 + 35 + 28 + 28 = 123 constraints.)

### 1.3 Clock and step [LOCAL]

A daemon thread `"Cloth Cloak Physics Thread"` (`odxfzbrawvmbdr.nxjocjpcvtocto`) loops every `Thread.sleep(10)`:

```text
for every live cloth in jmkmslxjuxulpd.fdrcspwuqckfsh().values():
    cloth.step()          // ptppmjwskxcmjz

step(now_ms = monotonicMillis, now_ns_ms = nanoTime/1e6):
    if now_ms - lastUpdateMs > 5000:      // idle reset
        clockMs = now_ns_ms; accumulator = 0; simTimeMs = now_ns_ms
        return
    frameDelta = now_ns_ms - clockMs; clockMs = now_ns_ms
    if frameDelta > 50:                    // clamp, keep sim time coherent
        frameDelta = 50; simTimeMs = now_ns_ms - accumulator - frameDelta
    accumulator += frameDelta
    while accumulator >= 10:
        accumulator -= 10
        simTimeMs += 10
        solveTick(now_ms)                 // lkidhpzvwlccrx
        tickCount++
        snapshot(simTimeMs)               // qugwwxcgvjdhsh
```

### 1.4 One solver tick, exact order [LOCAL]

`lkidhpzvwlccrx(now_ms)`:

```text
impulse = (-velX, velY, velZ) * 0.1          // atomics set from the render side
if |impulse| > 0.2: impulse = normalize(impulse) * 0.2

damping = 0.95
if crouchFlag changed since last tick:
    crouchChangedMs = now_ms
    if crouch && |impulse| <= 1e-4:
        crouchShove()                       // fmupsrucwuojpu
if now_ms - crouchChangedMs < 100: damping = 0.75

forceScale = 0.015                          // var6
for iteration in 0..2:
    for col in 0..5: for row in 0..8:
        node.addForce(impulse * forceScale)                 // opiyvbrmalmggb
        node.addForce(gravity() * forceScale)               // yxhhqbkdegvdad
        node.addForce(wind(col, row, |impulse|, now_ms) * forceScale)  // udqaysxesjyted
        node.damp(damping)                                 // abvjmkxegysfsm
        node.clampBounds(crouch)                           // cmkrjxiknxyrti
        node.recomputeNormal(neighbourA, neighbourB, flip)  // sxyxnzmicxnjvq
    for c in constraints: c.solve()                          // tzvdmadjfjjqwh
```

Gravity (`yxhhqbkdegvdad`):

```text
a = radians(crouch ? -30 : 0)
g = (0, 0.02*cos(a), 0.02*sin(a))
node.addForce(g * forceScale)
```

Wind (`udqaysxesjyted`), per node, `s = |impulse|`:

```text
t     = (now_ms % 180000) / 1000                 // 3-minute period
wFreq = 2.0 * (1 + 4s)
wSpat = 0.3 * (1 + 4s)
amp   = 2e-4 * (1 + s)
ampZ  = amp * (3 + 4000s)
phase = col*0.3 + row*wSpat + t*wFreq
wind  = (0, 0, ampZ * sin(phase)) * forceScale
```

Damping (`abvjmkxegysfsm`), Verlet with velocity retention:

```text
v = (pos - prev) * damping
newPos = pos + v
prev = pos
pos = newPos
```

Bounds (`cmkrjxiknxyrti`): if the node is inside a box, snap it to the nearest face (compute the six
face distances, take the minimum):

```text
box1 = x[-0.29, 0.29]  y[-1.8, crouch ? 0.11 : 1.8]  z[-0.3, -0.016]
box2 = x[-0.35, 0.35]  y[-1.5, -0.5]                 z[-0.15, 0.15]
```

Normals (`sxyxnzmicxnjvq`): `n = normalize(cross(neighbourB - pos, neighbourA - pos))`, negated when the
`flip` boolean is set (the call passes `col>0 && row>0 || col==0 && row==0`), fallback `(0,0,1)` when
`|n|² < 1e-6`.

Constraint (`aukrimxvselmhq.tzvdmadjfjjqwh`), stiffness fixed at `1.0`:

```text
delta = b.pos - a.pos
d = |delta|
if d != 0:
    correction = delta * (0.5 * ((d - rest) / d) * 1.0)
    if !a.locked: a.pos += correction
    if !b.locked: b.pos -= correction
```

Crouch shove (`fmupsrucwuojpu`): for every node, `angle = radians(row == 5 ? 0 : -30)`,
`z += 4.5 * sin(angle) * 0.015`.

### 1.5 Snapshots and render interpolation [LOCAL]

`qugwwxcgvjdhsh(simTimeMs)` under a mutex:

```text
write = (write + 1) % 8
count = min(count + 1, 8)
timestamps[write] = simTimeMs
for each node in column-major (col 0..5, row 0..8):
    frame[write][k++] = pos.xyz      // 3 floats
    frame[write][k++] = normal.xyz   // 3 floats
```

`urgdrmefpwvhof(nowMs)` (render side, 20 ms in the past):

```text
target = nowMs - 20
newest = write; older = write; alpha = 0
for i in 0..count:
    idx = (write - i) mod 8
    older = idx
    if timestamps[idx] <= target:
        if i > 0:
            span = timestamps[newest] - timestamps[idx]
            alpha = span > 0 ? (target - timestamps[idx]) / span : 1
        break
    newest = idx
for each node:
    renderPos    = lerp(frame[older], frame[newest], alpha)
    renderNormal = lerp(frame[older], frame[newest], alpha)   // then normalized, fallback (0,0,1)
```

Note the lerp reads the *older* frame as `var17` and the newer as `var18`, with
`var17 + (var18 - var17) * alpha`.

### 1.6 Render input from the player [LOCAL]

`hwybfswfvqhwls.xlibpkvybvcueg`:

```text
velocity = (posX - lastTickX, posY - lastTickY, posZ - lastTickZ) * 20
yaw      = spray/emote manager override ? affigmxobbimfv(player, bodyRot, partial) : bodyRot
rad      = radians(-yaw)
rotated  = ( v.x*cos(rad) - v.z*sin(rad), v.y, v.x*sin(rad) + v.z*cos(rad) )
k        = 0.06
cloth.velX = rotated.x * k;  cloth.velY = rotated.y * k;  cloth.velZ = rotated.z * k
cloth.crouch = player.isVisiblyCrouching()
cloth.time   = monotonicMillis()
cloth.interpolate()                       // xvjkqejtoiqyjj
```

Legacy path (`CURRENT < 1835204634`) reads the same positional deltas directly; the modern path reads a
`jkyfklndcdosmb` record (`bridge$getClothCloakState()`) carrying the already-computed deltas.

### 1.7 Transform stack and mesh [LOCAL]

`xlibpkvybvcueg` transform order (inside a push):

```text
if modern && player is not emoting:
    apply the body matrix from the player model (see 38 §6) or cmonjmzcwgyowj for a Matrix4f
    translate(0, -0.03, 0)
if chest item present: translate(0, 0, 0.08)
translate(0.08, 0.635, 0.14)
rotateX(2.76 deg)
if crouching:
    rotateX(30 deg)
    translate(0, 0.19, 0.21)        // (0, 0.02, 0.31) on the 1.7 renderer
scale(1.5)
```

Legacy pre-transform before that (in `rvailontanacna`): `rotateY(180)`, `rotateZ(180)`,
`translate(0,0,-0.15)`, then inside the draw `cloak().postRender(0.0625)`, `rotateY(180)`,
`rotateZ(180)`, `translate(0,-0.03,-0.15)`.

Six strips, each drawn as a triangle strip with `split()` at strip boundaries. `lerp(v, 0, 4, minU, maxU)`
is the UV helper (`mlrchuglmitnky.jwpkeylzqbzlmq`). `+n` means the render normal, `-n` the negated one.

| Strip fn | UV section | Geometry |
|---|---|---|
| `ofigczetitwkhw` | `dbfwefbuikktjf = (minU 1.0, maxU 0.54545456, minV 0.05882353, maxV 1.0)` | for row 0..7: split; for i 0..5: nodes `[5-i-1][row]`, `[5-i-1][row+1]`; `u = lerp(i,0,4,minU,maxU)`, `v = lerp(row,0,7,minV,maxV)`, `v2 = lerp(row+1,...)`, normals `-n`; split |
| `lsnzwmrgudfirw` | `arqyhbcjlqevdo = (0.045454547, 0.5, 0.05882353, 1.0)` | same loop; vertex pos = `node.pos + n*0.03125`; emits `[row+1]` first then `[row]`; normal `n` |
| `doidtdrkdzoqsq` | `pebngcgkwkuiub = (0.0, 0.045454547, 0.05882353, 1.0)` | one strip on column 4, row 0..8: `u = minU`, `v = lerp(row,0,7,minV,maxV)`, normal `node[4][row].pos - node[3][row].pos` normalized; `pos` then `pos + n*0.03125` |
| `tqahgsnwkpxuhk` | `fsfbwohjjmzmqt = (0.5, 0.54545456, 0.05882353, 1.0)` | column 0, same shape, normal `node[0][row].pos - node[1][row].pos` |
| `fpnzucchduhnpg` | `qkgwqdqvllrpcz = (0.5, 0.95454544, 0.0, 0.05882353)` | bottom row 7, i 0..5: `u = lerp(i,0,4,maxU,minU)` (reversed), `v = maxV` for the offset vertex and `minV` for the node; normal `node[i][7].pos - node[i][6].pos` |
| `sueqvrbsorypmc` | `cooyuqspeinpqn = (0.045454547, 0.5, 0.0, 0.05882353)` | top row 0, normal `node[i][0].pos - node[i][1].pos` |

`lybylcqzfifcik` is a UV rect record `(minU, maxU, minV, maxV)` with `jqfxkzvdahadno(f)` (scale U) and
`lxdghrvhzurxty(f)` (scale V).

Vertex writer `pwpncbvkqloran` (main path): the first vertex of a strip is emitted twice (degenerate
start), `split()` emits one closing vertex and resets. Outline path `aafgbcbzyxutjb` keeps the last four
vertices and, at every odd index `>= 3`, emits two triangles from `(i-3, i-1, i)` and `(i-2, i-1)`. Both
write `pos`, `u`, `v`, `normal`, packed light (`0,10` overlay; per-vertex lightmap), and colour.

### 1.8 Shader path [LOCAL]

`gfsnlszyfoigqk` owns:

- `dztcgjbvjinnps` / `xmufcflckitzua`: per-frame shader floats keyed by `feqptvlhehciyd` (uniform name);
  `znjrksejcrarcz` lets registered writers (`bggcgulzufcgfv.ftysltqvwzajmc`) fill them, `kfvxbrnhxzlipr`
  runs the consumer pass.
- `srckvybsuwtirp`: one `tbngwhkrkdaavb` per shader sampler; the sampler name is
  `jskqqzdujgrwfn.ceayhascstkwqd()`, resolved through `uleuvuyexbemep`.
- FBO `vijjlypoujjdgr` at `(jsnkcqfwoolqaa x hgwyxxlceqnsec)`, pipeline `mkqbbyzhjvjbmu`
  (`"shader_cloak_" + id`), RenderType `whghucxbucmqbr` (`lunar_shader_cloak`, 256 buffer).
- Geometry by `wlyjvuqxcklczu.duquwhgjapdyzq`: same six strips, but vertices are pushed through
  `uaqdmxspxinmrh` (a 3-vertex-per-quad reordering helper, `urlebedcelyuwy` with order `{0,3,1,2}`).
- `nfwukrbjtzthtt()` gates drawing on all samplers loaded + FBO alive + pipeline alive.
- `nozvuwcbmwejec(Consumer<BufferedImage>)` reads the FBO back as RGBA8 into a `BufferedImage`.
- `toaoiqkxgoyqvi(img)` writes a PNG into `screenshots/`.

### 1.9 Port recipe to Rust (ojbs-render `cloth.rs`, new module)

```rust
pub const CLOTH_COLS: usize = 5;
pub const CLOTH_ROWS: usize = 8;
pub const CLOTH_SPACING: f32 = 0.1;
pub const CLOTH_DIAGONAL: f32 = 0.141_419_99;
pub const CLOTH_STEP_MS: f64 = 10.0;
pub const CLOTH_MAX_FRAME_MS: f64 = 50.0;
pub const CLOTH_RENDER_LAG_MS: f64 = 20.0;
pub const CLOTH_IDLE_RESET_MS: i64 = 5_000;
pub const CLOTH_RING: usize = 8;
pub const CLOTH_FLOATS_PER_NODE: usize = 6;
pub const CLOTH_ITERATIONS: u32 = 2;

#[derive(Clone, Copy)]
pub struct ClothNode { pub pos: [f32;3], pub prev: [f32;3], pub rest: [f32;3],
                       pub normal: [f32;3], pub render_pos: [f32;3], pub render_normal: [f32;3],
                       pub locked: bool }

pub struct Cloth { pub nodes: [[ClothNode; CLOTH_ROWS]; CLOTH_COLS],
                   pub constraints: Vec<(usize, usize, f32)>,   // flat node index
                   pub vel: [f32;3], pub crouch: bool,
                   ring: [[f32; CLOTH_COLS*CLOTH_ROWS*CLOTH_FLOATS_PER_NODE]; CLOTH_RING],
                   stamps: [f64; CLOTH_RING], write: usize, count: usize }

impl Cloth {
    /// Fixed 10 ms step; returns how many ticks ran this call.
    pub fn advance(&mut self, now_ms: i64, now_ns_ms: f64) -> u32 { /* 1.3 */ }
    fn solve_tick(&mut self, now_ms: i64) { /* 1.4 */ }
    /// 20 ms-behind interpolated positions/normals for drawing.
    pub fn interpolate(&mut self, now_ms: f64) { /* 1.5 */ }
}
```

Then `ClothLayer::draw` reproduces 1.7: transform stack, then six strips emitting `(pos, u, v, normal)`
through our existing quad/vertex path in `render_scene.rs`.

### 1.10 Our implementation should...

- Add a `cloth` module to `crates/ojbs-render` with the solver above; no GPU work is needed to start -
  our in-world pass is CPU quads.
- Run the solver on the render thread at a fixed 10 ms accumulator instead of Lunar's daemon thread
  (deterministic, and our frame() hook already gives a monotonic clock).
- Feed `velocity = (pos - last_pos) * 20` rotated by body yaw and scaled by `0.06`, and the crouch flag -
  the same three inputs Lunar writes into atomics.
- Anchor the cloak with `translate(0.08, 0.635, 0.14)`, `rotateX(2.76°)`, `scale(1.5)`, crouch
  `+30°` / `+(0, 0.19, 0.21)`. These constants currently exist nowhere in our tree.
- Keep the UV atlas contract 22 x 17 with the six rects from 1.7 if we ever ship a Lunar-compatible
  cloak texture; otherwise use our own rects but keep the per-strip mapping.

---

## 2. Skinning (`vw` weights)

### 2.1 Parse [LOCAL]

`fcjfnmaaspjyjw.sfprurqrlzxjyd` (`...tixtkdomyolljz`) reads BOBJ lines split on `\s`:

- `v x y z` -> a `kswtbgoduhahbt` vertex; on each new `v` (and at EOF) the previous vertex is
  finalized with `nslypaodanejye()`.
- `vw <bone> <weight>` -> `if weight != 0: vertex.influences.add((bone, weight))`.
- `o <name>` starts an object; `o_arm <bone>` names the bone that object is bound to.
- `arm_name`, `arm_bone <name> <parent> x y z <16 floats>`, `arm_ik <target> [chain] [stretch]`,
  `arm_action <anim>` build the armature (`cvfgedzzhsgqxm`, `xsmeghtssdlwoj`, `wsgixmlnvpsibt`).
- `an <name>`, `ao <bone>`, `ag <path> <index>`, `kf <time> <value> [CONSTANT|LINEAR|BEZIER] [hx hy ox oy]`
  build animations (`cbjfofnrilvley`, `gkxalhosmtylej`, `blzztutepuvmob`, `enmoiqtgipotuw.spmcmeqwykpocm`).

`kswtbgoduhahbt.nslypaodanejye()`:

```text
influences.removeIf(w -> w.factor < 0.05)
if !influences.isEmpty():
    sum = Σ factor
    if sum < 1.0: influences.last().factor += 1.0 - sum     // normalize onto the last influence
```

### 2.2 Flatten to 4 influences [LOCAL]

`cxxmtggtnrqoye` (per-object map) and `kbvdxqynvyzlpn` (single merged mesh) allocate per *corner*
`faces*3`:

```text
positions[corner*4 + 0..2] = v.x, v.y, v.z ; positions[corner*4 + 3] = 1.0
uv[corner*2 + 0..1]        = vt.x, 1 - vt.y          // V flipped
normal[corner*3 + 0..2]    = vn.xyz
for i in 0..min(influences, 4):
    bone = armature.bones.get(influence.name)
    weights[corner*4 + i] = bone == null ? 0.0 : influence.factor
    boneIndex[corner*4 + i] = bone == null ? -1 : bone.index
```

`gsafildrvnmuum` holds `positions, uvs, normals, weights, boneIndex, indices, object`.

### 2.3 Dedup [LOCAL]

`aiynrulfjurwtg$iumrtxxqgwuvbe` keys each corner by a packed int list
`[float bits of the attribute..., 4x (float bits weight, bone index)]` (`jqsmjrtubqyrhh`), one map for
positions (`stride 4`) and one for normals (`stride 3`), producing
`lyciijitoxwgst` (unique position order), `yopccyqjnwycjk` (corner -> unique position),
`yjiyzxjnqgkxoj` (corner -> unique normal), `onxovagxanjimq` (unique normal order).

### 2.4 CPU skinning formula [LOCAL]

`aiynrulfjurwtg.tglitaijaukvxy(positions, normals, Matrix4f[] bones)`:

```text
for each unique position p (x,y,z):
    acc = (0,0,0,0); any = false
    for i in 0..4:
        w = weights[i]; if w <= 0: continue
        M = bones[boneIndex[i]]
        acc.x += (M.m00*x + M.m01*y + M.m02*z + M.m03) * w
        acc.y += (M.m10*x + M.m11*y + M.m12*z + M.m13) * w
        acc.z += (M.m20*x + M.m21*y + M.m22*z + M.m23) * w
        acc.w += (M.m30*x + M.m31*y + M.m32*z + M.m33) * w
        any = true
    if !any: acc = (x, y, z, 1)
for each unique normal n:
    acc = (0,0,0); any = false
    for i in 0..4:
        w = weights[i]; if w <= 0: continue
        M = bones[boneIndex[i]]
        acc.x += (M.m00*nx + M.m01*ny + M.m02*nz) * w      // no translation
        ... (m10/m11/m12, m20/m21/m22)
        any = true
    if !any: acc = n
```

The result is stored homogeneous (`w` kept, divided at emit: `x/var22` in `kyygtqvcfztaum`), the normal is
*not* renormalized. Bone matrix is `hhzmzgfmkbqrji()` = `world * inverse(rest)` (see 38 §2.1).

### 2.5 Normal matrix at draw [LOCAL]

`pxydlsfroxrpyq.jxyuqoslylpitd(matrix, consumer)`:

```text
pose = pose * matrix
rot  = matrix.rotationScale()
try rot.invert() catch SingularMatrix -> return
rot.transpose()
normal = normal * rot              // inverse-transpose
```

### 2.6 Our implementation should...

- `crates/ojbs-render/src/bobj.rs` currently documents and skips `vw` and `arm_bone` (module docs,
  lines ~30-32). Add `BobjVertex { pos, uv, normal, influences: [(bone: u16, weight: f32); 4] }` and an
  `Armature { bones: Vec<Bone { name, parent, rest_local, rest_inverse }> }`.
- Port 2.1-2.4 into a `skin.rs` beside `emote_anim.rs`; reuse `emote_anim::pose_at` to produce the bone
  matrices and then skin.
- Keep the exact quirks: `< 0.05` drop, remainder onto the *last* influence, `-1` bone index, passthrough
  when no influence, no normal normalize.
- `emote_anim.rs` already has `MAX_ACTORS 1024` / `MAX_POSES 4096`; add `MAX_INFLUENCES = 4` and a
  per-vertex cap check.

---

## 3. Animation chain, state machines, 33 easings

### 3.1 Chain format [LOCAL]

`ohxdstadfjthpo` (`...dtudxuzctlwvdn`) is a list of `pvjzalpnktagae(name, loopMode, waitTicks)`.
`fromJson` accepts a string (default loop), an array of `{name, loop}`, or an object; `internal.wait`
segments are inserted by builders (`brsfvnboedguxj(ticks)`), with `PLAY_ONCE`, `HOLD_ON_LAST_FRAME`
and repeats. Loop type is `tochenlvzbwrpg` (see 3.7).

### 3.2 The six state machines [LOCAL]

`aivoomjxwzijha.thpdtwxxzuhfdn(context, controllerRegistry)` - each registers controllers with a
transition length (default 10 ticks, `mlrchuglmitnky.ylqwphvtzuzzxh` on the JSON float).

| `state_machine.name` | Class | Controllers registered | Selection rule |
|---|---|---|---|
| `single` | `jnucrqfggmfrun` | one, unnamed | always `anim` |
| `simple_movement` | `fggcjnfzoircou` | one, unnamed | `player.speed > 0.01 ? move_anim : idle_anim` (`hnldboaitpiqcw` = horizontal speed) |
| `attacking` | `gmgvrhbazegugl` | one, unnamed | `now - lastAttack < attack_anim_length*1000` ms (also clamped against last damage) ? `entering_attack_anim` : `leaving_attack_anim`; `idle_anim` when no player (`kivknwzwflptoz.ilpxfmbqonxujz`) |
| `occasional_blended` | `xsqhrhekdcajoj` | `"OccasionalAnim"` + one unnamed | second controller plays `occasional_anim`, first plays `idle_anim`; both stacked |
| `layered` | `oalukzeemslptd` | `"Layer0".."LayerN"` | one controller per `anims[]` entry |
| `molang` | `bbwploolahqjlx` | `controllers[].name` | for each controller, for each state: first `plays_when == 1.0` wins; none -> `STOP` |

`molang` state fields: `plays_when`, `animation_speed`, `anim`, `transition_ticks`, `transition_args`
(`Double[]`), `transition_easing` (default `LINEAR`). `default_transition_ticks` defaults to 10.
The predicate compare is exactly `var8.szmxyqqzashsyu.get(var4) == 1.0` (`bbwploolahqjlx` line 46) - not
`> 0` [LOCAL].

### 3.3 Controller tick equations [LOCAL]

`xgrtzahdmqxsjl.mbamsdobgalruh` (per frame):

```text
wasStopped = state == STOP
speed      = this.speed                      // zdtufirrspowpn, default 1.0
time       = this.time                      // deggjcnikcigng, seconds
tickDelta  = ctx.tickDelta()                 // jroqbanrqhenbu, usually 1.0
partial    = ctx.partialTick()               // bzwlwribenkrzb
now        = tickDelta == 1.0 ? ticks - 1 + partial : ctx.tickTime()
advanced   = tickDelta != 1.0 || now > lastUpdate
delta      = (state != PAUSE && advanced)
             ? (wrap(now, lastUpdate) - lastUpdate) / 20.0 * speed
             : 0.0
time       = timeline == null ? -1
             : time < 0 ? time
             : clamp(time + delta, 0, timeline.total())
if advanced: lastUpdate = now
else if world tick manager frozen: lastUpdate = ctx.tickTime()

if pendingStart == -1 || forceStateMachine:
    state = stateMachine.handle(context)
if state != STOP:
    if timeline != null && Objects.equals(animationBefore, currentAnim):
        if time >= 0 || (delta < 0) == (time == -2): advance(...)
    else: rebuild(...)
else if !wasStopped:
    if time >= 0: time = timeline == null ? -1 : timeline.total()
else if timeline != null && (time >= 0 || (delta < 0) == (time == -2)):
    advance(...)

wrap(a, b) = a > b ? a : a < b - 1 ? b : floor(b) + (a - floor(a))
```

Sentinel times: `-1` = no timeline, `-2` = pinned to the end (reverse playback pending).

### 3.4 Timeline and transitions [LOCAL]

`meqhypzzfiehej.ssvruxwvedctoe(animatable, chain, ctx, easingCtx, transitionTicks)`:

```text
waitLen = transitionTicks / 20.0
cursor  = 0
for each chain entry:
    anim = resolve(entry)
    if anim == null: continue
    if waitLen > 0:
        segments.add(WAIT(cursor, cursor + waitLen, anim))
        cursor += waitLen
    segments.add(PLAY(cursor, cursor + anim.length(), anim, entry.loopType))
    cursor += anim.length()
if segments.isEmpty(): return null
if waitLen > 0: segments.add(WAIT(cursor, cursor + waitLen, last.anim))
```

`meqhypzzfiehej` API: `totalLength()` (last segment end, or start when the last is a wait),
`maxLength()` (last segment end), `segmentFor(time)` (first segment whose end > time, else last),
`nodeFor(time)` (skips wait segments to the neighbouring play segment), `timeWithinSegment`,
`isAtEnd`, `blend(time, old, easing)` (below).

`idziizwmyhpbet(time, old, easing)` - the keep-the-old-timeline-as-fade-out rule:

```text
k = segmentFor(time); node = segments[k]; local = time - node.start
if node.isWait:
    last = k >= segments.len - 1
    node = segments[last ? k - 1 : k + 1]
    local = last ? node.anim.length() : 0
if old != null && old.anim == node.anim && !(local * 2.0 < old.time):
    return old.shifted(local, easing)          // qwcrjzefkhhpet
return Timeline(node.anim, easing, node.loopType, local)   // uwoqigvydypwqo
```

`qwcrjzefkhhpet` clamps the time into `[0, anim.length()]` and re-memoizes the index cache.

### 3.5 Keyframe index [LOCAL]

Per animation, per bone, per channel, per axis: `prhhlnlmfaagqm` keeps `zluohavkpvhaob[]` stacks.
Index formula `yeohyjiczbaiev(bone, channel, axis) = bone*9 + channel*3 + axis`, with
`SCALE(0)`, `ROTATION(1)`, `TRANSLATION(2)` and `X(0), Y(1), Z(2)`; the memoized array is one `int` per slot,
`-2` = channel absent, `-1` = before the first key, else the key index. Forward lookup
`qtibiuzvktjmtt` walks forward from the cached index; backward `tqycnalrezeycj` walks back. Values are
`lerp(from, to, ease(progress, args))` with `progress = (t - k0.t) / (k1.t - k0.t)`, `>= 1` returns `to`,
`<= 0` returns `from`.

### 3.6 Easing formulas [LOCAL]

`meixzlmxnidcvr` (`...xbcvatcepcwqni`) is a functional interface; `dubrhzfwkqugjd` is the enum with 32
constants, plus the `catmullrom` inner class = 33 types. `ease(t, arg)`:

```rust
fn sine(t:f64)->f64{1.0-(t*PI/2.0).cos()}
fn quad(t:f64)->f64{t*t}
fn cubic(t:f64)->f64{t*t*t}
fn circle(t:f64)->f64{1.0-(1.0-t*t).sqrt()}
fn expo(t:f64)->f64{2f64.powf(10.0*(t-1.0))}

fn back(t:f64,b:f64)->f64{ let b=if b.is_nan(){1.70158}else{b*1.70158}; t*t*((b+1.0)*t-b) }
fn elastic(t:f64,p:f64)->f64{
    if t==0.0 {0.0} else if t==1.0 {1.0} else {
        let p=if p.is_nan(){1.0}else{p};
        2f64.powf(10.0*t-10.0)*((t-1.0)*p*20.0*PI/3.0).cos() }
}
fn bounce(t:f64,b:f64)->f64{
    let b=if b.is_nan(){0.25}else{b};
    let q0=7.5625*t*t;
    let q1=30.25*b*(t-0.54545456).powi(2)+1.0-b;
    let q2=121.0*b*b*(t-0.8181818).powi(2)+1.0-b*b;
    let q3=484.0*b*b*b*(t-0.95454544).powi(2)+1.0-b*b*b;
    q0.min(q1).min(q2).min(q3)
}
fn step(t:f64,arg:f64)->f64{
    let n=(if arg.is_nan(){2.0}else{arg.max(2.0)}) as i32;
    let s=1.0/n as f64;
    if t<0.0 {return 0.0}
    let max=(n as f64-1.0)*s;
    if t>max {return max}
    let (mut i,mut j)=(0,n-1);
    while j-i!=1 { let k=i+(j-i)/2; if t>=(k as f64)*s {i=k} else {j=k} }
    i as f64*s
}
```

Enum dispatch (the authoritative path for keyframes):

| identifier string | formula |
|---|---|
| `linear`, `none`, `custom` | `t` |
| `step` | `step(t, arg)` |
| `easeinsine` / `easeoutsine` / `easeinoutsine` | `sine(t)` / `1-sine(1-t)` / `t<0.5 ? sine(2t)/2 : 1-sine(2(1-t))/2` |
| `easeinquad` / `easeoutquad` / `easeinoutquad` | `quad(t)` / `1-quad(1-t)` / `t<0.5 ? quad(2t)/2 : 1-quad(2(1-t))/2` |
| `easeincubic` / `easeoutcubic` / `easeinoutcubic` | `cubic(t)` / `1-cubic(1-t)` / `t<0.5 ? cubic(2t)/2 : 1-cubic(2(1-t))/2` |
| `easeinquart` / `easeoutquart` / `easeinoutquart` | `t^4` / `1-(1-t)^4` / `t<0.5 ? (2t)^4/2 : 1-(2(1-t))^4/2` |
| `easeinquint` / `easeoutquint` / `easeinoutquint` | `t^5` / `1-(1-t)^5` / `t<0.5 ? (2t)^5/2 : 1-(2(1-t))^5/2` |
| `easeinexpo` / `easeoutexpo` / `easeinoutexpo` | `t==0 ? 0 : expo(t)` / `t==1 ? 1 : 1-expo(1-t)` / endpoints, else `t<0.5 ? expo(2t)/2 : 1-expo(2(1-t))/2` |
| `easeincirc` / `easeoutcirc` / `easeinoutcirc` | `circle(t)` / `1-circle(1-t)` / `t<0.5 ? circle(2t)/2 : 1-circle(2(1-t))/2` |
| `easeinback` | `back(t, arg)` |
| `easeoutback` | `1 - back(1-t, arg)` |
| `easeinoutback` | `b = arg.is_nan() ? 1.525 : arg*1.525`; `t<0.5 ? back(2t, b)/2 : 1 - back(2(1-t), b)/2` |
| `easeinelastic` | `elastic(t, arg)` |
| `easeoutelastic` | `1 - elastic(1-t, arg)` |
| `easeinoutelastic` | `p = (arg.is_nan()?1.0:arg)/1.5`; `t<0.5 ? elastic(2t,p)/2 : 1-elastic(2(1-t),p)/2` |
| `easeinbounce` | `1 - bounce(1-t, arg)` |
| `easeoutbounce` | `bounce(t, arg)` |
| `easeinoutbounce` | `t<0.5 ? (1-bounce(1-2t))/2 : (1+bounce(2t-1))/2` |
| `catmullrom` | Hermite `0.5*(2p1 + (p2-p0)t + (2p0-5p1+4p2-p3)t² + (3p1-p0-3p2+p3)t³)` |

`catmullrom` is special: `modifyKeyframes(stack, i, ctx)` rewrites key `i`'s easing args to the *values* of
the neighbouring keys (`[k-2.to, k+1.to]`, clamped at the ends), and `apply` evaluates the Hermite with the
current key as `p1` and the neighbour values as `p0/p2/p3`.

Static helpers with hardcoded constants also exist and are *not* what the enum calls:
`easeInBack` uses 1.70158 and `2.70158`, `easeOutBack` the same, `easeInOutBack` 2.5949095/7.189819/3.5949095,
`easeInElastic` no period, `easeInBounce`/`easeOutBounce` the classic `7.5625`/`2.75` thresholds
`0.36363636363636365 / 0.7272727272727273 / 0.9090909090909091`. Use the enum path for compatibility;
the static `bounce(t, 0.25)` equals it exactly.

Registry name -> type (`EASING_TYPES`, a `ConcurrentHashMap(64)`): the 33 names above; `custom` aliases
`linear`, `none` aliases `linear`. Lookup `fromString(name.toLowerCase(Locale.ROOT))` falls back to
`LINEAR` for unknown names.

### 3.7 Loop handlers [LOCAL]

`tochenlvzbwrpg` is a functional interface with a registry:

| id | registered names | behaviour |
|---|---|---|
| `PLAY_ONCE` | `"play_once"`, `"false"` | `shouldKeepPlaying = false` (stops) |
| `HOLD_ON_LAST_FRAME` | `"hold_on_last_frame"` | sets controller time to the segment end, returns true |
| `LOOP` | `"loop"`, `"true"` | sets controller time to `segment.start + (controller.time - segment.end)`, returns true |
| `DEFAULT` | - | delegates to the segment's own loop type |

`fromJson`: boolean -> `LOOP`/`PLAY_ONCE`; string -> registry lookup; anything else -> `PLAY_ONLY`.
`fromString` defaults to `PLAY_ONCE` on unknown.

### 3.8 Descriptor selection: `animation_at` (ours) vs Lunar

Ours (`gecko.rs::AnimationSelection`) flattens a chain to one entry per state and ignores
`animation_speed`, `transition_ticks`, `transition_args`, `transition_easing`,
`default_transition_ticks`, wait segments, repeats and per-entry loop mode. Lunar keeps a controller
per state-machine controller, each with its own clock, speed, transition length/easing and an old+new
timeline pair. Also `gecko.rs` `evaluate_pose` always wraps time with `rem_euclid`, so `Once` and
`HoldOnLastFrame` are not honoured at pose time (register 46 / doc 38 §7 item 14).

### 3.9 Our implementation should...

- `gecko.rs`: store the chain as `Vec<ChainSegment { anim, loop_type, wait_ticks }>` and build the packed timeline
  (`meqhypzzfiehej`: `segments: Vec<{start, end, is_wait, anim, loop}>`).
- Add a `Controller { time, speed, state, last_update, pending_start, current: Option<Timeline>,
  previous: Option<Timeline> }` and the `blend` rule from 3.4 verbatim - the `local*2 < old.time` reuse test is
  what makes transitions look right.
- `molang.rs::ease` already has all 33 formulas (verified: `ease`, lines 779-955). No change; only add a
  test that pins `easeinoutback` to the 1.525 path.
- Honour loop handlers in `evaluate_pose` instead of `rem_euclid`.

---

## 4. Render types, shader cloak, translucency, outline

### 4.1 Render types used by cosmetics [LOCAL]

`aerykxgimdbxzo` (`com.moonsworth.lunar.dqzijtbjmcqnnv...mquwciiagbmeat`) builds one RenderType per
`ResourceLocation` (no atlas). The cosmetic-relevant entries:

| Field | Name string | State |
|---|---|---|
| `ujeczewviwnrwo` | `lunar_cloth_cloak` | OVERLAY, SMOOTH, 256, no cull, no depth-write flag change; LIGHTMAP only on modern |
| `cmcgxcmzcidlcx` | `lunar_cloth_cloak_outline` | as above + LIGHTMAP |
| `redtzvdatgzdos` | `lunar_entity_translucent` | DIFFUSE_LIGHTING, LIGHTMAP, OVERLAY, 256, no cull, depth write |
| `mtlzgtgkadwrpa` | `lunar_cosmetic` | DIFFUSE_LIGHTING, LIGHTMAP, OVERLAY, SMOOTH, extra flag, 256 |
| `xrwwkbbetchqdk` | `lunar_cloak` | LIGHTMAP(modern), OVERLAY, extra flag, 256, depth write |
| `ioiioiqfpfbmhe` | `lunar_entity_translucent_no_cull` | LIGHTMAP(modern), OVERLAY, 256 |
| `iitywbywnunlfi` | `lunar_entity_translucent_no_depth_write` | DIFFUSE_LIGHTING, LIGHTMAP, OVERLAY, 256 |
| `tsvbpnvcbpeoni` | `lunar_entity_solid` | LIGHTMAP, OVERLAY |
| `aerygzungpdhwx` | `lunar_entity_cutout` | DIFFUSE_LIGHTING, LIGHTMAP, OVERLAY |
| `jghkoicgivwchm` | `lunar_entity_cutout_no_cull` | LIGHTMAP, OVERLAY |
| `yrytwtuvrhbahe` | `lunar_entity_cutout_no_cull` (1536) | DIFFUSE_LIGHTING, LIGHTMAP, OVERLAY |
| `baxugmtwbyeaaj` | `lunar_gui_textured_premultiplied` | plain textured GUI |
| `evjxcdahunuuwh` | `lunar_sprays` | DIFFUSE_LIGHTING, LIGHTMAP, SMOOTH, VIEW_OFFSET_Z_LAYERING |
| `zxtejloujzhucz` | `lunar_particle` | LIGHTMAP, VIEW_OFFSET_Z_LAYERING |
| `fjtrivbukbqfig` | `vignette` | textured GUI |
| `amsgnfgoorjqtl` | `lunar_3D` | no layering, 256, 3 params true |

`cszdpchdezdxsv` is the draw mode (`IMMEDIATE`, `BATCHED`); `njuiuubedtsoir` chooses the buffer
backend.

### 4.2 Shader cloak controller [LOCAL]

`gfsnlszyfoigqk` lifecycle: `lduzgqmctfzzkq()` compiles the pipeline from `qvbrogzvhphwpz`
(`jobvapbhtpywsb` = vertex shader source, `ffhkwixieetvwr` = fragment shader source, fetched through
`ifiqmacytguycl.vhdjlcfdulzosq` / `qlhictajqjmnsg`); `yshociqmvpujef(renderTarget)` allocates the FBO
when the graphics support allows; `svnquxzylifjka(vertexConsumer)` draws once per frame; `nfwukrbjtzthtt()`
gates on samplers+FBO+pipeline; `nozvuwcbmwejec` reads back; `cleanup()` releases FBO, RenderType, pipeline.

Vertex layout: `xrspxuodtuhndr` writes either four corner vertices `(0,0),(1,0),(0,1),(1,1)` (when no
custom layout) or delegates to `qbzdsoamaglfia` (from `phrhtsyructfmg.yyfqbpcvkeodsw()`), which receives
`(x, y, z, u, v, r, g, b)` per vertex.

Uniforms are bound by name: for each sampler `tbngwhkrkdaavb` -> `bridge$bindSampler(varName, sampler)`;
for each `feqptvlhehciyd` in the accumulated map -> `bridge$getShaderUniform(varName).bridge$set(float[])`.
Names come from `jskqqzdujgrwfn.ceayhascstkwqd()` in the shader variable list of the descriptor.

### 4.2.1 Outline and translucency selection [LOCAL]

`hwybfswfvqhwls.nlysjwwkbkwpjs`:

```text
if !modern: draw normally
else:
    outline = vertexConsumer.isOutlineBufferSource()
    texture = cosmetic.texture
    type    = (outline ? cmcgxcmzcidlcx : ujeczewviwnrwo).get(texture)
    if bufferSource accepts type:
        draw
        bufferSource.endBatch(type)
```

`aqxbpdlpqagmrz` (body layer) uses `redtzvdatgzdos` for every draw; `pkpvmtlcquxhvn` (head/hat layer)
the same. `is_translucent` in the `.gek.json` selects the translucent draw path, `animated_texture`
loads the `.mcmeta` companion.

### 4.3 Our implementation should...

- `render_scene.rs`: a `RenderPass` enum `{ Opaque, Cutout, Translucent, Outline }` chosen per cosmetic
  from `is_translucent` + `outline` boolean, and draw the outline into a second pass before the main one.
- Alpha blend order matters: translucent parts must be drawn after opaque player parts and with depth write
  off (`lunar_entity_translucent_no_depth_write`), while the cloth keeps depth write on.
- The cloth shader (FBO + custom pipeline) is the last tier; the CPU strips give the same silhouette.

---

## 5. Emote playback animator (G-12)

### 5.1 Asset format [LOCAL]

`lunar:emotes/emotes.json` (`ezjqaxfsubulkf.ginfqgskygvyyo`), parsed by `mdrmdsnpsxykem`:

```json
{ "props":   ["<path>", ...],          // 54 in this build
  "actions": ["<path>", ...],          // 188
  "meshes":  { "<name>": {            // -> jdlnngfzhrvtrq
      "texture": "<resource>", "visible": true, "color": 10511680,
      "smooth": false, "mipmap": false, "blur": false, "cull": true,
      "layers": [ { "texture": "...", "color": 16777215 } ],
      "layer": { "texture": "...", "color": 16777215 } } },
  "emotes": [ {                       // 184 entries
      "name": "...", "duration": <int ticks>, "id": <int>, "looping": <bool>,
      "author": "...", "particleEffect": "...", "morph": "...",
      "stopOnMove": <bool>, "renderCloak": <bool>, "renderWings": <bool>, "renderBodywear": <bool>,
      "interaction": "<name>", "interactRange": <float>, "loopTick": <int>,
      "finishAction": "...", "partnerFinishAction": "...", "poseTimeout": <int>,
      "meshes": [ { "name": "<mesh>", "show_at": <float> } ] } ] }
```

`jdlnngfzhrvtrq` defaults: `filter = 9728` (`dfivmfqihecgtp`), `color = 10511680` (0xA0A0A0),
`visible = true`, `uvLocked = true` (`ndevibjgzuadvd`), `smooth = false`, `mipmap = false`,
`cull = true`, `loadOnStart = false` (`qctvhvpzfidsoz`), plus `blur` and a `List<wknklhtcinbcip>`
of extra texture layers.

`lrahzarjvvrayo` (emote definition) fields: `name`, `opblmdapoozkxo`, `scale = 1`, `lisluigmfesztg = 1`,
`tzkiklnltbglzq = 1`, `qlvqmklblldzlp = true`, `meshTextures: Map<String,jdlnngfzhrvtrq>`,
`meshStates: Map<String,jdlnngfzhrvtrq>`, `headBone = "head"` (`ixmjhjwqtooaqk`), `meshStateTable`
(`icmqzsrhponccq`), `meshStatesByName: Map<String,jdlnngfzhrvtrq>` (`jpliycevropoax`). The record
`jpclvvoejfgzuh { definition, startMs }`.

`icmqzsrhponccq` = table of `mikkexsbplxslg { name, smooth = true, looping = true, speed = 1.0,
fadeTicks = 5.0, tick = 0 }` with `isDefault()` when everything is default.

### 5.2 Model resolution and start [LOCAL]

`pxydlsfroxrpyq.fgjiqzbpzjzazb()`:

```text
model = hfzwhhqmrletkp.zzyifmhrahfqbq.moymtimfdieqhp(emoteName)      // action model (fwodkcduihgaix)
def   = hfzwhhqmrletkp.zzyifmhrahfqbq.ksgvctdfmklugm( model.name )   // emote definition (lrahzarjvvrayo)
emoteDef.rivberveqnyoaq(def)                                          // merge
buildPropList()                                                      // jozfqbgowfypsq = states with loadOnStart
animator = animatorFactory.createAnimator(this)                      // uzfgsaxomtnruu
animator.aahmbiavokgdwh(queuedAction)                                 // zfgcaywckikvnv
clipStartMs = def.startMs
```

`pxydlsfroxrpyq.ehiyicilafnxej()` (called every player tick from `vxrdxxiksexpcw`): increments a counter;
every `> 10` ticks it compares `clipStartMs < definition.startMs` and if so drops the model and restarts
(`hadpwmmbzahajb = null; fgjiqzbpzjzazb()`).

### 5.3 Animator state [LOCAL]

`zfgcaywckikvnv` (`...qxiykbqyzrewos`), fields:

```text
iqvslzfcgjmptx  idle        cdncspzecirlkb  walking     drbkgzilljktgo  running
dnrdsoquwnlxov  sprinting   fdjianhxqceije  crouching   hromfjvnagbiwz  crouching_idle
fltxnvjaeedlcr  swimming    kzulkhcsfajsbn  swimming_idle  mholnrmprsemcm  flying
dragytkfsxomdn  flying_idle detrlgzpbszgem  riding      hpnfbzahnicwcj  riding_idle
rpvwtnliedyaez  dying       vujmultctdxfsm  falling     qughsahnwyzkpl  sleeping
btkmuppxnwsypv  swipe       hglsxixthrzrsj  jump        avecpguqmmdqsi  hurt
zvwxdniwgenirf  land        ileycccthlldnt  shoot       nakqwgmforsdwj  consume
qotagylhgbwowo  queued list
nxnbpsrswffrhv  current    mcnhkkpzizpyhr  previous    xhujumsjfznyqr  overridden
pthsigevoicxon  lastX     ybvcmqkpahtoaq  lastZ        aqbsgvtsupqvwn  motionY
evbjshpjuafsuy  onGround   vnymvssdwjgdeh  usingBow    vexgdrqcrdafyg  consuming
```

Loading (`refresh`): each field is `model.kcwdjhvepsypxu(old, stateTable.name(name), looping)` or
`avthsueirbedjn(old, state, looping, priority)` for `jump` (2) and `hurt` (3). Fade length 5 ticks.

### 5.4 Locomotion state machine [LOCAL]

`vhxyiejhlzqgcy(player)`:

```text
dx = posX - lastX; dz = posZ - lastZ
threshold = flyingCap ? 0.1 : inWater ? 0.025 : 0.01
moving = |dx| > threshold || |dz| > threshold
if override != null          -> override
else if health <= 0          -> dying
else if sleeping             -> sleeping
else if inWater              -> moving ? swimming : swimming_idle
else if riding              -> (entity moved ? riding : riding_idle), track the vehicle pos
else if capabilities.flying   -> moving ? flying : flying_idle
else:
    dist = round(sqrt(dx*dx+dz*dz)*1000)/1000
    if sneaking: dist /= 0.065; (!moving ? crouching_idle : crouching); crouching.speed = forward>0 ? dist : -dist
    else if !onGround && motionY<0 && fallDistance>1.25 -> falling
    else if sprinting -> sprinting, speed = dist/0.281
    else: (!moving ? idle : running); dist /= 0.216; running.speed = moveForward>=0 ? dist : -dist;
          walking.speed = moveForward>0 ? dist : -dist
```

Arbitration `zbniqtmxpbhepy(candidate)`: only replaces when `previous == null` or
`candidate.priority >= previous.priority`; the replaced action gets `tidqmyogvmbqnb()` (start fade-out) and the
candidate gets `reset()`.

Item use: bow -> start `shoot`, drink/eat -> start `consume`; when the use ends, `tidqmyogvmbqnb()` on each.

### 5.4.1 Action time, loop, blend [LOCAL]

`tuuvsgzfzagqjt`:

```text
gyzkvhmxpfubsw = anim.duration           // cbjfofnrilvley.getDuration()
iaollftgsqjpnz = speed * state.speed     // nlqihvaegtdlhr
ndvgsljiybypdg = time (ticks)

update():
    if fading && fadeRemaining > 0: fadeRemaining--
    else if enabled:
        time += speed
        if !looping && !fading && time >= duration: startFade()
        if looping:
            if time >= duration && speed > 0 && state.looping:
                time = time - duration + state.tick
            else if time < 0 && speed < 0 && state.looping:
                time = duration + time - state.tick

sampleTime(partial) = time + partial*speed          // ppphrnvxhsdna

weight(partial) = 1 - (fadeRemaining - partial)/state.fadeTicks   // wmhmvwjlqtmace(...,1-dnznm...)

apply(armature, partial):                            // rufalmdpsxizlw
    for track in anim.tracks.values():
        bone = armature.bones.get(track.name)
        if bone != null: track.apply(bone, sampleTime(partial))

applyBlended(armature, partial, weight):
    track.blend(bone, time, weight)                  // bone = target + (bone - target)*weight
```

`dnznmzbxsjbugd(partial) = (fadeRemaining - partial) / state.fadeTicks`; `qrkhhimjvwsmww()` = fading &&
remaining <= 0 (done); `zatqtvuysmpzcf()` = fading && remaining > 0.

Per-tick update (`vxrdxxiksexpcw`): update current, previous (only while fading), then every queued action;
remove finished ones.

### 5.5 Pose, skinning, and the render hook [LOCAL]

`pxydlsfroxrpyq.nagtsqfewiqrrv(player, armature, partial, t)`:

```text
for bone in armature.bones: bone.reset()
jcuayuzwqfrvxm(player, armature, partial, t)     // apply animator tracks (blended)
for bone in armature.bones:
    armature.boneMatrices[bone.index] = bone.skinMatrix()   // world * inverse(rest)
```

`pxydlsfroxrpyq.qbjnkexhwywnzx` / `kxhpkvvaxskvtu` / `rhwrsktpguutrk`: walk the armature's `isubjwphhrbiay`
ordered bone list, apply `hhzmzgfmkbqrji()` and draw the bone-bound meshes with the per-mesh `aiynrulfjurwtg`
(`kyygtqvcfztaum`) inside a pose push that multiplies by the bone matrix (`jxyuqoslylpitd`).

Render entry points:

- `mdmdgfjpdkawnw` (`CURRENT <= 1835204613`, legacy fixed pipeline): push, translate(pos), scale(scale),
  `rotate(180 - (bodyYaw - 180), Y)`, draw all meshes, pop, then the item/hat layers.
- `euydnjzydvlcqr` (`>= 1835204614`): builds a `Matrix4f` `scale * rotY(180-(yaw-180))`, pushes it into the
  pose stack and the immediate buffer, then `jskygdkhhdbssj` returns a list of `lnovacbfomscby`
  (texture + draw lambda) that the caller replays around the vanilla model, so the emote model draws in
  the same pass as the player (armor/held items interleaved).

Transform constants used by the emote path [LOCAL]: `scale = 0.9375` (`jcbyknzgatnggb` divides the world
position by nothing but scales the euler by `0.9375`); legacy 1.7 branch translates `(0, -1.62, 0)` for self
and NPCs; sleeping rotates by the bed orientation then 270° about Y; otherwise `rotY(180 - (yaw - 180))`
in degrees; the 3D-skin config may scale the whole model (`sgyvazkyaogzpi.getScale()`).

Pose cache `xmtrhnlarfqrpr`: key `(model ref, frame counter lsnlxebgltrtuv, partial ticks)`; stores
`Matrix4f[bone][?]` copies of `xcuhnfgjqfddzt` plus 9 floats per bone (`x,y,z, rotX,rotY,rotZ, scaleX,
scaleY,scaleZ`); `restore()` writes them back. `gqrgomijlgynxu()` bumps the frame counter.

### 5.6 UI hooks [LOCAL]

- `jdqsdivcadrhqo` (`Lc.fezrnkshcocqyz.ptqluowbnpxkso`) is the emote manager: `lyhwzlcdadmrfv(int slot,
  int id)` (equip/select), `durdzjpgecnzew(emote)` (play), `wgbminwpdjqdit(uuid, uuid)`,
  `umyttpbvnbdrke(uuid, uuid, int, int, boolean)` (partner emotes), `affigmxobbimfv(player, partial, ...)`
  (render hook per player), `lsqomoxhfmztta(push)`, `cdsnyatxuxderc(player, push)`.
- Locker page `gowssjewlooojy` (`@CallbackJS`): `emote`, `selectEmote`, `showEmoteLocker`, `unequipAll`,
  `remove`, `add`.
- Settings section registry `ggiklkyijfxfej.xkfugjdyhxvvuk` maps the `emotes` section id.

### 5.7 Our implementation should...

- `crates/ojbs-cosmetics/src/emotes.rs`: extend `EmoteSpec` with `particle_effect`, `interaction`,
  `interact_range`, `loop_tick`, `finish_action`, `partner_finish_action`, `pose_timeout`, `morph`,
  `render_cloak/wings/bodywear`, `stop_on_move`, `meshes[{name, show_at}]`.
- `crates/ojbs-render/src/emote_anim.rs`: add the playback state from 5.3-5.4.1:

```rust
pub struct Playback {
    pub clip: EmoteClip,
    pub started_at: f64,
    pub duration: f32,
    pub looping: bool,
    pub priority: i32,
    pub time: f32,
    pub speed: f32,
    pub fading: bool,
    pub fade_remaining: f32,
    pub fade_ticks: f32,
}
pub struct Animator { pub current: Option<Playback>, pub previous: Option<Playback>,
                      pub queued: Vec<Playback>, pub state_table: EmoteStateTable }
```

- `clip_time` (already there) covers wrap/clamp; the missing piece is the fade-out clock and the
  priority arbitration (`candidate.priority >= current.priority`).
- `pose_at` (already there) can be reused to apply a clip to a bone map; add `apply_blended(weight)` with
  `bone = target + (bone - target) * weight`.
- `crates/ojbs-agent/src/render_scene.rs`: the emote render hook needs the per-entity hook (register G-02);
  until then, preview-only playback in the wardrobe UI is the reachable half.

---

## 6. Spray rendering

### 6.1 Catalogue [LOCAL]

`vlkwwbzvzhmsee` (`Lc.fezrnkshcocqyz.ptqluowbnpxkso`) loads `lunar:sprays.json` into
`Int2ObjectMap<rhavwbsnjdzhvh>` (`iplfqdorrkgeau`). Each record (`rhavwbsnjdzhvh`, 12-arg ctor):
`id, name, resource, particleColor, width = 1, height = 1, offsetX = 0, offsetY = 0, glowing = false,
animated = false, canCover = false, duration = -1`. Constants: `vvvovdssjxnrpb = 8` (max active),
`wcgfqmesvuphds = 900` ms (placement debounce), `zxsdbpsglymyjp = 600` (default duration when
`duration == -1`). Four placement sounds `lunar:sound/spray/spraySound{1..4}.ogg`, chosen by
`spray.hashCode() & 3`.

### 6.2 Placement math [LOCAL]

`lumeemnroqerun(snap, blockPos, facing)`:

```text
neg = facing.direction == NEGATIVE
p = ( block.x + (neg ? facing.offsetX : 0) + facing.offsetX * 0.005 - (facing.offsetX == 0 ? 0.5 : 0),
      block.y + (neg ? facing.offsetY : 0) + facing.offsetY * 0.005 - (facing.offsetY == 0 ? 0.5 : 0),
      block.z + (neg ? facing.offsetZ : 0) + facing.offsetZ * 0.005 - (facing.offsetZ == 0 ? 0.5 : 0) )
snap ? floor(p + 0.5) on the two non-normal axes (face normal axis kept)
     : (when the snap option is on) round each non-normal axis to the 0.5 grid within 0.1
```

`zspatfptjawjvu` is that helper: with `snap`, `axis != X ? floor(x+0.5) : x` etc.; without it, the
`hkhiruxhyiargw(v, 0.5, 0.1)` rounding: `r = round(v/0.5)*0.5; |v-r| <= 0.1 ? r : v`.

`rhjeereivstxie(snap, facing, player, partial)` - spray rotation:

```text
UP/DOWN: yaw = lerp(prevRotationYawHead, rotationYawHead, partial)
         DOWN negates
         snap ? round(yaw/90)*90 : yaw
other:   0
```

`elbhowegqzmvzg(rotation)` snaps to a multiple of 90 within 0.05 (or 0.95) when the snap option is on.

### 6.3 Quad build and occlusion [LOCAL]

`ctkcwonrpxcuve.giueeghnvtkste(pos, facing, rotation)` is `kozjbgnrujkvle`'s matrix builder (shared with
our `sprays.rs` notes: `FACE_OFFSET 0.5`, `FACE_OFFSET_ALT 0.1`).

`etxzepahdiifcv(def, matrix, facing, strict)`:

```text
center   = matrix translation
half     = (def.width/2, def.height/2)
corners  = pixrmxupealiek(matrix, halfW, halfH, def.offsetX, def.offsetY)
           - right/left axes = normalized matrix columns 0/1
           - normal          = normalized column 2
           - center += right*(offsetX + halfW) + up*(offsetY + halfH)
           - corners = center ± right*halfW ± up*halfH (4 combinations)
bounds   = min/max of the 4 corners, then re-derive the 4 corners by projecting onto the plane
for every block cell the quad's AABB touches:
    if the cell center projects inside the quad:
        if the block is solid against the face (collision if canCover, else view-blocking):
            keep
        else if strict: return null
        else: mark clipped
return (allKept, keptBlocks)
```

`cmdmqyudopstoj(canCover, world, pos, facing)`: false for air/INVISIBLE, else
`canCover ? isCollisionFaceFull(world, pos, facing) : isOcclusionFaceFull(...) && isViewBlocking(...)`.

`wziqvzqcpbfbnj(kept, canCover, facing)`: re-validates a stored spray after a block update, false if any
kept block is no longer valid.

### 6.4 Lifetime and ownership [LOCAL]

`wgjdrjcomfmdfh` (placed spray) = `{ definition, expiryMs, pos, facing, rotation (mod 360), corners: BlockPos[],
collisionLevel }`. Stored per player UUID in `Map<UUID, LinkedList<wgjdrjcomfmdfh>>`.

```text
place: zxftppqtcixsbv(def, pos, facing, rotation, playSound):
    level = vibyyftmekqlqb(def, matrix, facing)       // count of overlapping sprays at that face + 1
    if level > 8: return null
    kept = etzxepahdiifcv(def, matrix, facing, true); if null: return null
    if playSound: spawn effect + play one of the 4 sounds
    duration = def.duration != -1 ? def.duration : 600
    return Placed(def, now + duration, pos, facing, rotation % 360, kept, level)
```

`vibyyftmekqlqb` counts, over every placed spray on the same facing, those whose quad overlaps the new one
(`zikouekaokrtep`, a projected-box overlap test using `kmmuzxphuqoyor`) and returns `maxOverlap + 1`
(short-circuits to 9 when `>= 8`). `veqcetqhblgmbc` trims the list to `maxActiveSprays` (`removeFirst` while
`size >= max`), adds, and sends `UseSprayRequest` (and a `UseSprayPush` when recording).

Expiry is `expiryMs` (a world clock `npaeszlzqdoncz.orqygbyuoxnlki + duration`); on a world tick event each
list drops `expired <= now` entries. Removal by hit: right-click ray trace over the placed list removes the
hit spray and sends `RemoveSprayRequest`.

### 6.5 Draw [LOCAL]

`bpjvhjsffxpgta(matrixStack, spray, colorOverride)`:

```text
ageFactor = 1.0 - spray.ageMs() * 0.001
x = pos.x - ageFactor*offsetX + 0.5   (same for y, z)
translate(x - renderPosX, y - renderPosY, z - renderPosZ)
if facing.axis.horizontal:
    rotate Y(180 - facing.toYRot())
    rotate Z(180 + spray.rotation)
else:
    rotate X(-90 * facing.direction.offset)
    rotate Y(180)
    rotate Z(spray.rotation)
translate(-0.5, -0.5, -0.5)
light = world.getPackedLight(blockPos(pos + offset))
if light == 0: light = first non-zero light over the kept corner blocks
uqxisjmusytvqe(stack, def, light, colorOverride)
```

`uqxisjmusytvqe`: quad `(u,v)` corners `(x0,y1,0)->(0,1)`, `(x1,y1,0)->(1,1)`, `(x1,y0,0)->(1,0)`,
`(x0,y0,0)->(0,0)` through `aerykxgimdbxzo.hqazuundwlgxix` (`lunar_sprays`), with the packed light and the
colour int (default `-1` white; `-1996488705` valid preview, `-1996519288` invalid preview).

Aspect: the quad is always `width x height` from the catalogue in block units, no aspect correction.

### 6.6 Our implementation should...

`crates/ojbs-cosmetics/src/sprays.rs` already has `SpraySpec`, `BLOCK_UNITS = 1.0`, `FACE_OFFSET = 0.5`,
`FACE_OFFSET_ALT = 0.1`. Add:

- the placement point from 6.2 (snap branch is the one Lunar uses for player placement),
- `rotation = up/down ? lerp(head yaw) (negated for DOWN) : 0`, snapped to 90 when the option is on,
- the quad matrix and four corners from 6.3 and the per-cell occlusion test,
- `max_active = 8` + overlap level + expiry `duration != -1 ? duration : 600`,
- fade `1 - age_ms*0.001` applied to the offset, not the alpha (Lunar moves the quad, it does not fade it).

---

## 7. Cosmetic renderer inventory in the jar

### 7.1 Classes implementing `doeygxlykfrdsb` (the actual render layers) [LOCAL]

Found by scanning every class for the interface name; exactly these:

| Class | Draws |
|---|---|
| `aqxbpdlpqagmrz` (`...umanghcbdcrnco.kietwdojtkfyeo`) | Body-wear GeckoLib cosmetic split across the five skin slots (left/right pants, left/right sleeve, jacket); anchors each part to the vanilla limb `ModelRenderer` and emits baked quads |
| `pkpvmtlcquxhvn` (same pkg) | Head/hat GeckoLib cosmetic (plus a second helmet-layer copy) on `bipedHead`; handles skull/helmet occupancy, `showHat`, first person |
| `hwybfswfvqhwls` (`...ezlxzxbksgqxwi`) | Cloth cloak: simulated 5x8 cloth drawn as six strips, or the shader-cloak FBO path |
| `jlhpifqbpounwr$2` (`Lc.util.iwliqdqgohquob`) | Anonymous layer registered by the item-render helper (draws a player-bound item layer) |

### 7.2 Cosmetic model pipeline (`umanghcbdcrnco`, 36 classes) [LOCAL]

| Class | Role |
|---|---|
| `scxzhnqayqoxhe` | 3D-skins / cosmetic render config; registers the head and body layers, owns the hat/body voxel sizes and the `enableHat/Jacket/LeftSleeve/RightSleeve/LeftPants/RightPants` toggles |
| `aqxbpdlpqagmrz` | body layer (above) |
| `pkpvmtlcquxhvn` | hat layer (above) |
| `cjhbrodiabcypg` | One baked model part: bone transform + list of `bmweeukemikebb` boxes; emits via a RenderType |
| `bmweeukemikebb` | One box (6 faces, per-face UV, mirror, inflate, per-face visibility, quad winding fix) |
| `vndarwenoddhgh` | Builds boxes from a voxel skin source (3D skin layers), incl. per-face texture lookups |
| `njuiuubedtsoir` | Per-player baked-model cache and the render helper that resolves it |
| `byekuiddjkdeyx`, `ebgohtubofavfl`, `gtnzubzngpyqiw`, `ieuxcfcdmzodik`, `ilpmyncwbxvbhy`, `lihjestptfyoqx`, `ozquyzugkfxrav`, `aiupailndtgwhu` | No `doeygxlykfrdsb` reference: data/registry/setting helpers around the two layers [INFERRED from absence of the draw interface] |

### 7.3 Cosmetic manager (`fezrnkshcocqyz.ptqluowbnpxkso`, 304 classes) [LOCAL]

Renderer/manager-relevant ones:

| Class | Role |
|---|---|
| `jmkmslxjuxulpd` | Cosmetic manager: catalogue load, owned/equipped maps, per-UUID profile, layer list, cloth registry, texture resolution |
| `vlkwwbzvzhmsee` | Spray manager/renderer |
| `jdqsdivcadrhqo` | Emote manager/renderer |
| `rhwcgqgjthjkep` | Badge manager/renderer |
| `hwybfswfvqhwls` | Cloth cloak layer (shared with the cosmetics package) |
| `hvdlftmlhtkfjx` | Service exposing the layer list (`smhwbfrmgrfloo`) |
| `rklqgcatidrwtj` | Shared spray/emote manager interface |
| `unlyjennzomsux.uxibiwmefcuctj` | Compat/slot table from `compat.json` |
| `wospsvkpidfirw.fxtykuhrhzgdox` / `pjbodaukxgrytt` | Equipped profile / conditional outfit tree |
| `vpmousltlyczzw...` | JIT resources, textures, cosmetic descriptors (`.webp`/`.obj`), shader textures |
| `dscllssadqnsuf.*` | Spray data (`rhavwbsnjdzhvh`, `wgjdrjcomfmdfh`, `ctkcwonrpxcuve`, `nmuoumlijnzojy`) |

### 7.4 Emote pipeline (`...mcgaomixyceohd.spuyblqbnfqkja`) [LOCAL]

| Class | Role |
|---|---|
| `fzcuunqozkeujk` | Model registry/loader (entity models, props, actions, emotes.json) |
| `hfzwhhqmrletkp` | Singleton model registry (`moymtimfdieqhp(name)`, `ksgvctdfmklugm(name)`) |
| `fwodkcduihgaix` | One loaded action model: meshes, animations, animator factory |
| `hwybfswfvqhwls`-adjacent `jdlnngfzhrvtrq` | One mesh's texture/visibility/colour/filter state |
| `aiynrulfjurwtg` | One skinned sub-mesh: buffers, bone binding, GPU buffers, CPU skinning |
| `fcjfnmaaspjyjw` | BOBJ parser + mesh flattening |
| `xsmeghtssdlwoj`, `cvfgedzzhsgqxm`, `gkxalhosmtylej`, `blzztutepuvmob`, `enmoiqtgipotuw` | Bone, armature, track, channel, keyframe |
| `lrahzarjvvrayo`, `icmqzsrhponccq`, `mikkexsbplxslg`, `rzjvymjzdelzry` | Emote definition, state table, one state, prop state |
| `pxydlsfroxrpyq`, `zfgcaywckikvnv`, `tuuvsgzfzagqjt`, `uzfgsaxomtnruu`, `xmtrhnlarfqrpr` | Renderer, animator, playing action, animator factory, pose cache |

### 7.5 Things the cosmetic renderer does that our crates do not

1. Splits one cosmetic across five vanilla skin slots and anchors each to a live limb matrix (our
   `anchor_y()` is a single height constant per `attached_bone`, `render_scene.rs:271-281`).
2. Draws the hat/head cosmetic twice when the helmet is occupied (`pkpvmtlcquxhvn` secondary part).
3. Uses `bridge$isVisible()` and the hide masks to suppress vanilla parts.
4. Selects per-texture RenderTypes with explicit blend/depth/lightmap flags (4.1).
5. Runs an outline pass through the outline vertex consumer before the main pass.
6. Renders the cloth through a shader FBO with per-frame uniforms, and can screenshot it to PNG.
7. Interleaves the emote model with vanilla armor/held items by returning a list of draw lambdas.
8. Keeps a pose cache keyed by frame counter to avoid re-posing when nothing changed.
9. Culls sprays against world collision and tracks 8 active per player with expiry.
10. Has a per-player "show cosmetics" option and a per-category shown set consulted before every layer.

---

## 8. HUD cosmetics count and loading behaviour

[LOCAL] `jmkmslxjuxulpd`:

- Catalogue: `lunar:cosmetics.json` -> `Map<Integer, bcphmverwqzrse> tiwpygrdmdyicf` (`dzfsrvomolafqh`).
  `lunar:dev_cosmetics.json` -> entries with ids starting at `-1000`; dev cosmetics may not override JIT assets.
- Owned: `ujfuhzbbysdbzq(LoginResponse)` builds `Map<Long, wybdbbojwkneor>`; `has_all_cosmetics_flag`
  marks every catalogue entry owned; otherwise each `OwnedCosmetic` with
  `expiry = expires_at.seconds * 1000` (no expiry -> `-1`, permanent). Favourites -> `Set<Integer>`,
  Lunar+ free list -> `List<Integer>`, Discord reward lists -> two more lists.
- What counts as loaded/owned for display: `fmhviwoogbgsha()` returns the owned entries, filtered by
  the "hide expired" option; `sjrrjcujreqowc` is the dev list; `iktlorkcrpgjbv` the Lunar+ free list.
- Per-category: `pculonbxhqvryb.provide()` emits `id, name, icon, display, storeLinkName, isShown,
  parent, children[], amountOwned, hasNewItems`. `amountOwned` counts owned items whose category equals this
  enum value or is one of its children; `hasNewItems` = any not `isKnown()`.
- Which categories are shown: `jtoidjfrtotruf(category)` (option-gated) and the dev-cosmetics special case
  (`only when the dev option is on and the dev list is non-empty`).
- Which cosmetics render on a player: `ikfbwltpmehfgn.sebvexowqmuchf(player).dpyttgoptroabc` (the player's
  equipped profile) plus `noskzayixfchmi.htxyizcmwjaxub(player)` ("show cosmetics" per player) checked in
  `hwybfswfvqhwls.chozdawalpyyvo` and `scxzhnqayqoxhe.wzreptpluqamug`.
- The "types" JSON published to the UI (`jejluxmdxhesac`) is rebuilt on demand (`grxjnzdzzrhuha`) and
  emitted only when marked dirty: `types`, `ownedCosmetics`, `discordCosmeticIds`,
  `discordTagCosmeticIds`, `discordRewardCosmetics`, `freeLunarPlusCosmetics`.

Two texture constants live in the manager: `khrhwbmwtbuyox = (22, 17)` (cloth UV atlas) and
`qivzkazwslhump = (64, 32)` (cosmetic preview target).

---

## 9. Consolidated gap list vs our crates

| Area | Lunar has | We have | Where the work lands |
|---|---|---|---|
| Cloth sim | 5x8 Verlet, 123 constraints, 2 iterations, 10 ms step, wind/gravity/impulse, 8-frame ring | nothing | new `crates/ojbs-render/src/cloth.rs` |
| Skinning | `vw` parse, 4-influence, rest-inverse matrices, CPU skin + inverse-transpose normals | `bobj.rs` skips `vw`/`arm_bone` | `bobj.rs` + new `skin.rs` |
| Easing | 33 types, enum path with args, catmullrom neighbour rewrite | `molang::ease` complete, `gecko.rs` uses it | tests only |
| Chain/transitions | packed timeline, wait segments, old-timeline reuse, loop handlers | single flattened chain, `rem_euclid` at pose time | `gecko.rs` |
| State machines | 6 types, per-controller clocks/speeds | molang flattened, others partial | `gecko.rs` |
| Emote playback | animator with fade clock, priority, locomotion state machine, blend | stateless `EmoteClip` + `clip_time` + Bezier | `emote_anim.rs`, `emotes.rs` |
| Emote render hook | interleaved model+armor pass, pose cache | none | `render_scene.rs` (needs G-02) |
| Render types | per-texture types, translucent/outline selection | none | `render_scene.rs` |
| Spray | occlusion-culled quad, 8 active, expiry, fade-by-offset | catalogue only | `crates/ojbs-cosmetics/src/sprays.rs` |
| Cosmetic anchors | live `ModelRenderer` matrices, 5-slot split | `anchor_y()` constants | `render_scene.rs` |

---

## 10. Top-6 build order

1. **Skinning (`vw` + armature + CPU skin)** - S/M. `bobj.rs` parse + `skin.rs`; every emote and prop
   depends on it, and it is pure CPU with no hook work. Checklist from 2.1-2.4.
2. **Emote playback animator (G-12)** - M. `Playback` + `Animator` state in `emote_anim.rs`: fade clock,
   priority, loop wrap with `state.tick`, blend weight `1 - remaining/fade`. Unlocks the wheel preview and
   the in-world hook.
3. **Animation chain + transitions + loop handlers** - M. `gecko.rs`: packed timeline, `idziizwmyhpbet`
   old-timeline rule, `tochenlvzbwrpg` handlers, honour loop at pose time.
4. **Cloth cloak solver** - M for the CPU solver (L for the shader path). New `cloth.rs`; no GPU needed to
   match the silhouette. Constants in 1.2-1.5.
5. **Bone-space anchors + render type selection** - M. `render_scene.rs`: replace `anchor_y()` with the
   `ModelRenderer` pivot copy (`T(pivot/16) * Rz * Ry * Rx`), add the `RenderPass` enum and the five-slot
   split from 7.5 #1.
6. **Spray placement + occlusion + lifetime** - S. `sprays.rs`: placement point, rotation, quad corners,
   cell occlusion, max 8, expiry, fade-by-offset (6.2-6.5).

Effort: S = under a day of focused work, M = 1-3 days, L = more than 3 days. All are [INFERRED].

## 11. Evidence index and limits

Primary methods read [LOCAL]: `meixzlmxnidcvr.ease` + `dubrhzfwkqugjd.ease` + all static helpers;
`xjyrnewppvufky.{<init>,mfnlybwnrtbtvi,lkidhpzvwlccrx,qugwwxcgvjdhsh,urgdrmefpwvhof,udqaysxesjyted,
yxhhqbkdegvdad}`; `dxswfevpirskyu.{abvjmkxegysfsm,cmkrjxiknxyrti,sxyxnzmicxnjvq}`;
`aukrimxvselmhq.tzvdmadjfjjqwh`; `hwybfswfvqhwls.{xlibpkvybvcueg,nlysjwwkbkwpjs,*strips}`;
`gfsnlszyfoigqk.{znjrksejcrarcz,ljrzuhwktkolqo,xrspxuodtuhndr}`; `fcjfnmaaspjyjw.{sfprurqrlzxjyd,
cxxmtggtnrqoye,kbvdxqynvyzlpn,vdgwtgdydlrtyy}`; `aiynrulfjurwtg.{kyygtqvcfztaum,tglitaijaukvxy}`;
`xgrtzahdmqxsjl.{mbamsdobgalruh,xxwdciwcykkprr,sarzntfuolffin,clwxbctbhlsgfm}`;
`meqhypzzfiehej.*`; `prhhlnlmfaagqm.*`; `tochenlvzbwrpg.*`; the six state machines; `aerykxgimdbxzo.*`;
`pxydlsfroxrpyq.*`; `zfgcaywckikvnv.*`; `tuuvsgzfzagqjt.*`; `vlkwwbzvzhmsee.*`; `jmkmslxjuxulpd.*`;
`pculonbxhqvryb.*`.

Limits:

- The shader source strings (`qvbrogzvhphwpz` vsh/fsh) were located but not read; the uniform *names* come
  from the descriptor's variable list at runtime, so a port needs the actual shader text or its own program.
- `glocjczdwznadl` (the per-face box dimensions in `bsoddohrbcanah`) is only used through `bmweeukemikebb`;
  the values `(8,8,8) / (8,12,4) / (4,14,4) / (4,14,4) / (3,14,4)` are the 1.8.9 model cube sizes.
- `vndarwenoddhgh` (3D skin voxelisation) was read only at the entry points; it is a separate feature from
  cosmetic body-wear.
- Exact `ModelBiped` pivots remain [INFERRED] without a 1.8.9 game jar (same caveat as doc 38).
- The molang state machine's per-state `animation_speed`/easing are wired through `xgrtzahdmqxsjl`; the
  `bbwploolahqjlx` handle was read only at the predicate line.
