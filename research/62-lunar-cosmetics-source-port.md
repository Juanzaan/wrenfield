# 62 - Lunar cosmetics source-port spec (readable 2.22.35 tree)

Worker note: this is the port-ready extraction from the readable renamed Lunar tree at
`%TEMP%\swarm\web\Lunar-Client-Reversal`, cross-checked against our own crates and the earlier
dossiers (`20`, `22`, `38`, `10`). It creates no other file and changes no source.

## 0. Source map, method, limits

Roots read:

- `src/main/java/com/moonsworth/lunar/client/...` - compilable Lunar source (readable).
- `src/reference/java/com/moonsworth/lunar/client/...` - same code, non-compiling but readable;
  the cosmetic renderer lives here.
- `libs/lunar-assets/textures/assets/lunar/...` - shipped `cosmetics.json`, `emotes/emotes.json`,
  `cosmetics/*.molang`, `cosmetics/indexes/shader_textures.json`, `sprays.json`.
- `libs/lunar-bundled-libs.jar` - only for class metadata of the bundled mchorse
  `skin_n_bones` library, where the parser body is not in the tree.

Tags used below: `[SRC]` readable Lunar source, `[JAR]` class metadata from the bundled library,
`[UPSTREAM]` public mchorse/snb source fetched for a body the tree only imports, `[PRIOR]`
already-verified fact from `research/38` or `research/22` (installed 2.23.41), `[OURS]` our crate.

Method names are decompiler-renamed (`method1`, `field1`, ...), so every excerpt keeps the file
path and line numbers; the class names survive and are the stable key.

Known limits, stated once: several classes in the readable tree are stubs
(`GuiImpl`, `EasingManager`, `EmoteController`, `AnimatorEmoticonsController`, all mchorse code),
so a few bodies are cited from the bundled class metadata or the upstream library. Version drift:
the readable tree is 2.22.35, the install is 2.23.41; where `[PRIOR]` differs it is called out.

---

## 1. Cloth cloak simulation

### 1.1 Class map

| Role | File |
|---|---|
| Solver, 5x8 grid, thread, wind/wave/clamp | `src/reference/java/com/moonsworth/lunar/client/cosmetics/ClothCloakSolver.java` |
| One node (pos, prev, normal, locked) | `.../cosmetics/emote/PhysicsPoint.java` |
| Distance constraint | `.../cosmetics/emote/DistanceConstraint.java` |
| Renderer, anchor, UV faces, velocity input | `.../cosmetics/ClothCloakUpdater.java` |
| Shader-cloak pre-pass mesh runner | `.../cosmetics/gecko/MeshPassRunner.java` |
| Solver registry per UUID | `.../cosmetics/CosmeticManager.java:131,495-503,1450` |
| Texture slicing to the 22x17 cell atlas | `.../cosmetics/CloakTextureSlicer.java` |

### 1.2 Grid, init, constraints `[SRC]` `ClothCloakSolver.java:16-22,31-87`

```java
public static final float field1 = 0.1F;     // spacing
public static final int field2 = 5;          // columns (x)
public static final int field3 = 8;          // rows (y)
private static final long field4 = TimeUnit.MILLISECONDS.convert(5L, TimeUnit.SECONDS);
private static final long field5 = TimeUnit.MILLISECONDS.convert(10L, TimeUnit.MILLISECONDS);
private final PhysicsPoint[][] field6 = new PhysicsPoint[5][8];
private final List<DistanceConstraint> field7 = new ArrayList<>();
...
public ClothCloakSolver() {
   float var1 = -0.4F;
   for (int var2 = 0; var2 < 8; var2++) {
      float var3 = -0.25F;
      for (int var4 = 0; var4 < 5; var4++) {
         float var5 = 5.0E-7F * (float)Math.sin(var4 * 1.2F + var2 * 0.5F);
         Vector3f var6 = new Vector3f(var3, var1, var5);
         PhysicsPoint var7 = new PhysicsPoint(this, var6, var4, var2);
         this.field6[var4][var2] = var7;
         var3 += 0.1F;
      }
      var1 += 0.1F;
   }
   this.field6[0][0].lock();
   this.field6[4][0].lock();
   for (int var8 = 0; var8 < 5; var8++) {
      for (int var9 = 0; var9 < 8; var9++) {
         PhysicsPoint var10 = this.field6[var8][var9];
         if (var8 < 4) this.field7.add(new DistanceConstraint(var10, this.field6[var8 + 1][var9], 0.1F));
         if (var9 < 7) this.field7.add(new DistanceConstraint(var10, this.field6[var8][var9 + 1], 0.1F));
         if (var8 < 4 && var9 < 7) this.field7.add(new DistanceConstraint(this.field6[var8][var9], this.field6[var8 + 1][var9 + 1], 0.14141999F));
         if (var8 > 0 && var9 < 7) this.field7.add(new DistanceConstraint(this.field6[var8][var9], this.field6[var8 - 1][var9 + 1], 0.14141999F));
      }
   }
}
```

Init: `x = -0.25 + 0.1*i`, `y = -0.4 + 0.1*j`, `z = 5e-7*sin(i*1.2 + j*0.5)`. Pinned:
`(0,0)` and `(4,0)` (top corners). Structural rest `0.1`, shear/diagonal rest `0.14141999`
(the file's value; exact `0.1*sqrt(2) = 0.14142136`).

### 1.3 Step `[SRC]` `ClothCloakSolver.java:89-143`

```java
public void method2() {
   long var1 = ThreadModuleDump63.method3().bridge$getSystemTime();
   if (var1 - this.field14 <= field4) {               // active if rendered within 5 s
      long var3 = var1 - this.lastUpdate;
      if (var3 >= field5) {                            // 10 ms fixed step
         float var5 = (float)((double)var3 / field5);   // dt in 10 ms units
         Vector3f var6 = new Vector3f((float)(-this.field8.get()), (float)this.field9.get(), (float)this.field10.get());
         var6.mul(0.1F);
         var6.mul(var5);
         float var7 = 0.2F;
         if (var6.length() > var7) var6.normalize().mul(var7);   // clamp accel
         float var8 = 0.95F;                            // damping
         if (this.field12 != this.field11.get()) {       // crouch toggled
            this.field12 = this.field11.get();
            this.field13 = var1;
            if (this.field12 && var6.length() <= 1.0E-4F) this.method6();
         }
         if (var1 - this.field13 < 100L) var8 = 0.75F;
         float var9 = 0.015F;
         for (int var10 = 0; var10 < 2; var10++) {       // 2 constraint iterations
            for (int var11 = 0; var11 < 5; var11++) {
               for (int var12 = 0; var12 < 8; var12++) {
                  PhysicsPoint var13 = this.field6[var11][var12];
                  this.method3(var13, var6, var9);       // wind
                  this.method5(var13, var9);             // crouch tilt
                  this.method4(var13, var6, var11, var12, var9); // wave + clamp
                  var13.method2(var8);                  // Verlet damping
                  var13.method4(this.field11.get());    // clamp boxes
                  var13.method3(...neighbours..., ...winding flag...); // normal
               }
            }
            for (DistanceConstraint var15 : this.field7) var15.method1();
         }
         this.lastUpdate = var1;
      }
   }
}
```

### 1.4 Wind, wave, crouch, impulse `[SRC]` `ClothCloakSolver.java:145-192`

```java
private void method3(PhysicsPoint var1, Vector3f var2, float var3) {
   Vector3f var4 = new Vector3f(var2); var4.mul(var3); var1.method1(var4);
}
private void method4(PhysicsPoint var1, Vector3f var2, int var3, int var4, float var5) {
   long var6 = ThreadModuleDump63.method3().bridge$getSystemTime() % 180000L; // 3 min cycle
   float var8 = (float)var6 / 1000.0F;                    // seconds
   float var9 = var2.length();                            // wind speed
   float var10 = 2.0F * (1.0F + var9 * 4.0F);             // frequency
   float var11 = 0.3F * (1.0F + var9 * 4.0F);             // column phase
   float var12 = 2.0E-4F * (1.0F + var9);                 // amplitude base
   float var13 = var12 * (3.0F + var9 * 4000.0F);         // amplitude
   float var14 = var3 * 0.3F;
   float var15 = var4 * var11 + var8 * var10 + var14;
   Vector3f var16 = new Vector3f(0.0F, 0.0F, var13 * (float)Math.sin(var15));
   var16.mul(var5);
   var1.method1(var16);
}
private void method5(PhysicsPoint var1, float var2) {
   Vector3f var3 = new Vector3f();
   float var4 = (float)Math.toRadians(this.field11.get() ? -30.0 : 0.0);
   float var5 = 0.02F;
   var3.y += var5 * (float)Math.cos(var4);
   var3.z += var5 * (float)Math.sin(var4);
   var3.mul(var2);
   var1.method1(var3);
}
private void method6() { // crouch impulse, only if wind ~0
   ... float var5 = (float)Math.toRadians(var2 == 5 ? 0.0 : -30.0);
       float var7 = 4.5F * (float)Math.sin(var5); var4.z += var7;
       var4.mul(0.015F); var3.method1(new Vector3f(var4));
}
```

Thread `[SRC]` `:31-45,249-252`: a daemon `"Cloth Cloak Physics Thread"` loops all solvers in
`CosmeticManager.method59()` and sleeps `10 ms`.

### 1.5 Node math `[SRC]` `PhysicsPoint.java`

```java
public void method1(Vector3f v) { if (!this.locked) this.field4.add(v); }        // accelerate
public void method2(float damping) {                                            // Verlet
   if (!this.locked) {
      Vector3f vel = new Vector3f(this.field4).sub(this.field5).mul(damping);
      Vector3f old = new Vector3f(this.field4);
      this.field4.add(vel);
      this.field5.set(old);
   }
}
public void method3(PhysicsPoint a, PhysicsPoint b, boolean flip) {             // normal
   Vector3f ab = new Vector3f(a.method7()).sub(this.field4);
   Vector3f cb = new Vector3f(b.method7()).sub(this.field4);
   Vector3f n = cb.cross(ab);
   if (flip) n.negate();
   if (n.lengthSquared() < 1.0E-6F) n.set(0.0F, 0.0F, 1.0F);
   this.field6.set(n.normalize());
}
public void method4(boolean crouch) {                                           // clamp
   if (!this.locked) {
      this.method5(-0.29F, 0.29F, -1.8F, crouch ? 0.11F : 1.8F, -0.3F, -0.016F);
      this.method5(-0.35F, 0.35F, -1.5F, -0.5F, -0.15F, 0.15F);
   }
}
```

`method5(minX,maxX,minY,maxY,minZ,maxZ)` clamps the point to the box by pushing it to the
nearest face. `DistanceConstraint.method1` `[SRC]`:

```java
Vector3f d = new Vector3f(b.pos).sub(a.pos);
float len = d.length();
if (len != 0.0F) {
   float k = (len - rest) / len;             // stiffness = 1.0
   Vector3f move = new Vector3f(d).mul(0.5F * k);
   if (!a.isLocked()) a.pos.add(move);
   if (!b.isLocked()) b.pos.sub(move);
}
```

### 1.6 Velocity input and anchor `[SRC]` `ClothCloakUpdater.java:187-283`

```java
// velocity: (pos - lastTick) * 20, rotated by body yaw, * 0.06 into the atomics
var7  = (p.getPosX() - p.lastTickX()) * 20.0;
var9  = (p.getPosY() - p.lastTickY()) * 20.0;
var11 = (p.getPosZ() - p.lastTickZ()) * 20.0;
float yawRad = (float)Math.toRadians(-p.getBodyRot());
float s = (float)Math.sin(yawRad), c = (float)Math.cos(yawRad);
Vector3f rotated = new Vector3f(v.x * c - v.z * s, v.y, v.x * s + v.z * c);
var6.method8().set(rotated.x * 0.06F);   // wind X
var6.method9().set(rotated.y * 0.06F);   // wind Y
var6.method10().set(rotated.z * 0.06F);// wind Z
var6.method11().set(p.isVisiblyCrouching());
var6.method17(System.nanoTime());       // keep solver alive
...
var1.translate(0.08, 0.635, 0.14);
var1.method4(2.76F, 1.0F, 0.0F, 0.0F);                        // rotate X 2.76 deg
if (p.isVisiblyCrouching()) {
   var1.method4(30.0F, 1.0F, 0.0F, 0.0F);
   var1.translate(0.0, 0.19F, 0.21);                            // or (0,0.02,0.31) on Config.field1
}
var1.scale(1.5F, 1.5F, 1.5F);
```

Pre-rotation in `ClothCloakUpdater.method1:82-84`: `rotate(0,180,0); rotate(0,0,180);
translate(0,0,-0.15)` before the anchor block. Legacy model path `:260-266`:
`cloak().bridge$postRender(0.0625F); rotate(0,180,180); translate(0,-0.03,-0.15)`.
Chest item adds `translate(0,0,0.08)` `:268-270`.

### 1.7 Six faces and UV atlas `[SRC]` `ClothCloakUpdater.java:48-61,368-496`

`Data3(u0,u1,v0,v1)`; UV for a node `(i,j)` is
`u = lerp(i, 0..4, u0..u1)`, `v = lerp(j, 0..7, v0..v1)` (`ThreadModuleDump67.method16`).

HD (22x17 cell atlas, selected when `var1` = animated/shader texture):

| Face | Rect | Meaning |
|---|---|---|
| front (inside) | `(0.045454547, 0.5, 0.05882353, 1.0)` | 10x16 cells, left half |
| back | `(1.0, 0.54545456, 0.05882353, 1.0)` | 10x16 cells, right half, U reversed |
| left edge | `(0.5, 0.54545456, 0.05882353, 1.0)` | 1x16 |
| right edge | `(0.0, 0.045454547, 0.05882353, 1.0)` | 1x16 |
| bottom | `(0.5, 0.95454544, 0.0, 0.05882353)` | 10x1 |
| top | `(0.045454547, 0.5, 0.0, 0.05882353)` | 10x1 |

Left/right above are the atlas panels for the `x=0` and `x=4` columns respectively: the
`x=4` face reads `(0.0, 0.045454547, ...)`, the `x=0` face reads `(0.5, 0.54545456, ...)`.

Legacy (64x64 atlas, selected when not animated): `(1/64..11/64, 2/64..34/64)` front,
`(22/64..12/64, 2/64..34/64)` back, `(0..1/64, 2/64..34/64)` left, `(11/64..12/64, 2/64..34/64)`
right, `(11/64..21/64, 0..2/64)` bottom, `(1/64..11/64, 0..2/64)` top.

`CloakTextureSlicer` `[SRC]`: `field1 = 8` pixels per cell. If the input is 2:1 (skin-style),
it is drawn into a `round(h*22/32) x round(h*17/32)` target at `2h x h`; low quality caps
`h` at `32*quality` first. If not 2:1 and low quality, it is resized to `22*quality` wide.

Render loop shape `[SRC]` `:390-496`: for the main faces, seven row strips, each strip emits
two vertices per column (top and bottom), the normal is the node normal (negated for the back),
and the side faces emit one quad per row/column using the cross-neighbour normal. The
`Data2` variant (`:566-616`) reorders a triangle strip into quads `(v0, v2, v3, v1)` for the
outline pass.

### 1.8 Rust port recipe

New file `crates/ojbs-render/src/cloth.rs` (add `pub mod cloth;` to `lib.rs`):

```rust
pub const GRID_X: usize = 5;
pub const GRID_Y: usize = 8;
pub const SPACING: f32 = 0.1;
pub const SHEAR: f32 = 0.141_419_99;
pub const STEP_MS: f64 = 10.0;
pub const ACTIVE_MS: f64 = 5_000.0;
pub const WIND_SCALE: f32 = 0.1;
pub const MAX_ACCEL: f32 = 0.2;
pub const DAMPING: f32 = 0.95;
pub const DAMPING_CROUCH_TOGGLE: f32 = 0.75;
pub const CROUCH_TOGGLE_MS: f64 = 100.0;
pub const DT_SCALE: f32 = 0.015;
pub const ITERATIONS: usize = 2;

#[derive(Clone, Copy)] pub struct ClothPoint { pub pos: [f32;3], pub prev: [f32;3], pub normal: [f32;3], pub locked: bool }
#[derive(Clone, Copy)] pub struct ClothLink { pub a: u16, pub b: u16, pub rest: f32 }
pub struct ClothCloak { pub points: [[ClothPoint; GRID_Y]; GRID_X], pub links: Vec<ClothLink>,
    pub wind: [f32;3], pub crouch: bool, pub was_crouch: bool, pub crouch_at_ms: f64,
    pub last_step_ms: f64, pub last_seen_ms: f64 }

impl ClothCloak {
    pub fn new() -> Self { /* fill grid, lock (0,0),(4,0), build links */ }
    pub fn push_state(&mut self, delta_pos: [f32;3], body_yaw: f32, crouch: bool, now_ns: f64) { /* *20, rotate, *0.06 */ }
    pub fn step(&mut self, now_ns: f64) { /* gate 5 s / 10 ms, dt, wind, damping, 2 iterations */ }
    fn wind_accel(&self) -> [f32;3] { /* clamp to 0.2 */ }
    fn wave(&self, row: usize, col: usize, speed: f32, t: f32) -> f32 { /* 2e-4*(1+s)*(3+s*4000)*sin(...) */ }
    fn clamp_point(&self, p: &mut ClothPoint) { /* two boxes */ }
    fn solve_links(&mut self) { /* 0.5 * (len-rest)/len each side */ }
    fn update_normals(&mut self) { /* cross neighbours, flip flag */ }
    pub fn quads(&self, hd: bool) -> Vec<[([f32;3], [f32;2]); 4]> { /* six faces, UV via lerp */ }
}
```

Notes for the port:

- Use `f64` for the millisecond clocks, `f32` for positions; the source mixes both.
- The source applies wind `* dt` but not gravity/clamp; keep that asymmetry or the cloth
  overshoots at low FPS.
- The solver is intentionally unnormalised Verlet; constraints are the stabiliser. Do not add
  a velocity cap beyond the source's 0.2 accel clamp.
- `quads()` should return quads directly (the source's strip + `Data2` reorder is an OpenGL
  detail). Order: front, back, right, left, bottom, top.
- `our implementation should`: add the simulation to `crates/ojbs-render/src/cloth.rs`, tick it
  from `crates/ojbs-agent/src/render_scene.rs::pose_model` (or a new `cloth_model` path) with
  the player's delta position and body yaw, and draw the result in the cloak attachment branch
  of `build_scene` (`render_scene.rs:598-686`) instead of treating a cloak as a static Gecko
  model. `anchor_y()` must not be used for the cloth; use the anchor block from 1.6.

---

## 2. Skinning (`vw` weights)

### 2.1 What the readable tree contains

The parser body is **not** in the readable tree; it is mchorse `skin_n_bones`, bundled in
`libs/lunar-bundled-libs.jar`. The tree does contain the consumer side and the exact compiled
layout:

`[SRC]` `src/reference/java/com/moonsworth/lunar/client/cosmetics/emote/BOBJMesh.java:27-29`

```java
static BOBJMesh method5(CompiledData compileddata0) {
   return Bridge.getMinecraftVersion().method23() ? new ColorsaturationTask(compileddata0) : new LegacyBOBJMesh(compileddata0);
}
```

`[SRC]` `.../util/colorsaturation/ColorsaturationTask.java:51-55`

```java
@Override
public int method1() {
   return (this.data.posData.length + this.data.texData.length + this.data.normData.length
         + this.data.normData.length + this.data.weightData.length) * 4
      + (this.data.boneIndexData.length + this.data.indexData.length) * 4;
}
```

`[SRC]` `LegacyBOBJMesh.java:39-46,163-181` uploads `texData`, `indexData`, `posData`, `normData`
only - the legacy path ignores `weightData`/`boneIndexData` because the mesh is already skinned
on the CPU by the mchorse armature before it reaches the VBO.

`[JAR]` `BOBJLoader$CompiledData` fields (bundled jar, class metadata):
`float[] posData; float[] texData; float[] normData; float[] weightData; int[] boneIndexData;
int[] indexData; BOBJMesh mesh`. `BOBJLoader$Vertex`:
`float x,y,z; List<Weight> weights`. `BOBJLoader$Weight`: `String name; float factor`.
`BOBJLoader.processFaceVertex(int, IndexGroup, BOBJMesh, BOBJData, List, float[], float[],
float[], float[], int[])`.

### 2.2 Parser semantics `[UPSTREAM]` (mchorse/snb `BOBJLoader.java`; same algorithm the jar was built from)

```java
else if (first.equals("v")) {
   if (vertex != null) vertex.eliminateTinyWeights(data);
   vertices.add(vertex = new Vertex(Float.parseFloat(tokens[1]), ...));
}
else if (first.equals("vw")) {
   float weight = Float.parseFloat(tokens[2]);
   if (weight != 0) vertex.weights.add(new Weight(tokens[1], weight));
}
...
public void eliminateTinyWeights(BOBJData data) {
   Iterator<Weight> it = this.weights.iterator();
   while (it.hasNext()) {
      Weight w = it.next();
      if (w.factor < 0.0001F) it.remove();
   }
   data.maxWeights = Math.max(data.maxWeights, this.weights.size());
}
...
int[] boneIndicesArr = new int[facesList.size() * 3 * data.maxWeights];
float[] weightsArr  = new float[facesList.size() * 3 * data.maxWeights];
float[] posArr      = new float[facesList.size() * 3 * 4];
float[] textCoordArr= new float[facesList.size() * 3 * 2];
float[] normArr     = new float[facesList.size() * 3 * 3];
Arrays.fill(boneIndicesArr, -1); Arrays.fill(weightsArr, -1);
...
for (int i = 0, c = Math.min(data.maxWeights, vec.weights.size()); i < c; i++) {
   Weight weight = vec.weights.get(i);
   BOBJBone bone = mesh.armature.bones.get(weight.name);
   weightsArr[index * data.maxWeights + i] = bone == null ? 0 : weight.factor;
   boneIndicesArr[index * data.maxWeights + i] = bone == null ? -1 : bone.index;
}
...
texCoordArr[index * 2]     = textCoord.x;
texCoordArr[index * 2 + 1] = 1 - textCoord.y;      // V flipped
posArr[index * 4 + 3]      = 1;                    // homogeneous w
```

Installed-build differences `[PRIOR]` (`research/38` §2.2, verified on 2.23.41):
threshold is `factor < 0.05`; if the weight sum is `< 1.0` the remainder is added to the
**last** influence; flattening writes `min(influences, 4)` lanes. Treat those as version
behaviour to match the installed client, and the upstream values as the 2.22.35/libraries
behaviour.

### 2.3 Bone matrices `[UPSTREAM]` `BOBJBone.compute()` / `BOBJArmature.setupMatrices()`

```java
public Matrix4f compute() {
   Matrix4f mat = this.computeMatrix(new Matrix4f());
   this.mat.set(mat);
   this.applyModifiers();
   mat.set(this.mat);
   mat.mul(this.invBoneMat);        // world * inverse(bind)
   return mat;
}
public Matrix4f computeMatrix(Matrix4f m) {
   m.setIdentity();
   this.mat.set(this.relBoneMat);   // parentBind^-1 * bind, root: bind
   this.applyTransformations();    // T(x,y,z) * S(sx,sy,sz) * Rz * Ry * Rx
   if (this.parentBone != null) m = new Matrix4f(this.parentBone.mat);
   m.mul(this.mat);
   return m;
}
// BOBJArmature.setupMatrices(): for (BOBJBone b : orderedBones) matrices[b.index] = b.compute();
```

### 2.4 CPU skinning `[UPSTREAM]` `AnimationMesh.updateMesh()`

```java
int max = this.data.maxWeights;
Vector4f resultVertex = new Vector4f(0, 0, 0, 0);
Vector3f resultNormal = new Vector3f(0, 0, 0);
Matrix4f[] matrices = this.armature.matrices;
for (int i = 0, c = newVertices.length / 4; i < c; i++) {
   int count = 0;
   for (int w = 0; w < max; w++) {
      float weight = this.data.weightData[i * max + w];
      if (weight > 0) {
         int index = this.data.boneIndexData[i * max + w];
         sumVertex.set(oldVertices[i*4], oldVertices[i*4+1], oldVertices[i*4+2], oldVertices[i*4+3]);
         matrices[index].transform(sumVertex);
         sumVertex.scale(weight);
         resultVertex.add(sumVertex);
         sumNormal.set(oldNormals[i*3], oldNormals[i*3+1], oldNormals[i*3+2]);
         matrices[index].transform(sumNormal);      // no inverse-transpose
         sumNormal.scale(weight);
         resultNormal.add(sumNormal);
         count++;
      }
   }
   if (count == 0) { resultNormal.set(oldNormals...); resultVertex.set(oldVertices..., 1); }
   resultVertex.x /= resultVertex.w;
   resultVertex.y /= resultVertex.w;
   resultVertex.z /= resultVertex.w;
   newVertices[i*4] = resultVertex.x; ... newVertices[i*4+3] = 1;
   newNormals[i*3] = resultNormal.x; ...
   resultVertex.set(0,0,0,0); resultNormal.set(0,0,0);
}
```

`[PRIOR]` (`research/38` §2.3) confirms the installed build does the same on the CPU:
`p' = sum w_i * (M_i * p)` with translation, `n' = sum w_i * (M_i.xyz * n)` without,
no influence passes through unchanged, vertices are deduplicated by a packed
position/UV + 4 weights + 4 bone indices key.

### 2.5 Rust port recipe

`crates/ojbs-render/src/bobj.rs` (it currently *skips* `vw` at the `_ => {}` arm, line 547):

```rust
pub struct BobjSkin {
    /// Per vertex, parallel to BobjMesh::vertices.
    pub joints: Vec<[u16; 4]>,
    pub weights: Vec<[f32; 4]>,
}
// in parse_bobj: keep `pending_weights: Vec<(String, f32)>` on the current `v`,
// flush on the next `v` / EOF:
//   drop factor < 0.05 (installed) or < 1e-4 (upstream), then
//   if sum < 1 { last.factor += 1 - sum }
//   keep at most 4, then store.
```

Skinning in `crates/ojbs-render/src/emote_anim.rs` (or a new `skin.rs`):

```rust
pub fn skin_vertex(
    position: [f32; 3],
    matrices: &[[[f32; 4]; 4]],   // armature.matrices, indexed by bone index
    joints: [u16; 4],
    weights: [f32; 4],
) -> [f32; 3] {
    let mut out = [0.0f32; 4];
    for lane in 0..4 {
        let w = weights[lane];
        if w <= 0.0 { continue; }
        let m = &matrices[joints[lane] as usize];
        let p = [position[0], position[1], position[2], 1.0];
        for row in 0..4 { out[row] += w * (m[row][0]*p[0] + m[row][1]*p[1] + m[row][2]*p[2] + m[row][3]); }
    }
    let w = if out[3] != 0.0 { out[3] } else { 1.0 };
    [out[0]/w, out[1]/w, out[2]/w]
}
```

- `our implementation should`: extend `BobjMesh` (`bobj.rs:80-88`) with `joints`/`weights`,
  parse `vw` instead of skipping it, and apply the palette in `emote_anim.rs::pose_at` before
  handing vertices to the renderer. Keep the unweighted path (all weights zero) as passthrough.
- Do not normalise by the weight sum in the skinner; the source divides by homogeneous `w` and
  assumes normalised weights. Normalise at parse time instead, matching the installed build.
- For the Gecko/`.geo` path the equivalent skinning is the per-cube quaternion transform in
  `ModelVertexShader.method2()` (`mat4x3(transform) * vec4(v,1)`), already covered by
  `gecko.rs::evaluate_pose_layers`.

---

## 3. Animation chain, state machine, easing

### 3.1 State-machine data model

`[SRC]` `.../cosmetics/gecko/AnimationStateMachine.java`

```java
public class AnimationStateMachine {
   @JsonProperty(value = "name", required = true) private String name;
   @JsonProperty(value = "states", required = true) private GuiImpl[] field1;
   @JsonProperty("default_transition_ticks") private int field2 = 10;
}
```

`[SRC]` `.../cosmetics/gecko/GuiHandler.java` (one state; `GuiImpl` is the state wrapper)

```java
@JsonProperty("anim") private AnimationBuilder field1;
@JsonProperty("transition_ticks") private @Nullable Evaluatable field2;
@JsonProperty("transition_args") private Double @Nullable [] field3;
@JsonProperty("transition_easing") private EasingType field4 = EasingType.NONE;
```

`[SRC]` `.../cosmetics/gecko/AnimationTaskEntry.java` (a task that owns the machine)

```java
@JsonProperty(value = "id", required = true) private String id;
@JsonProperty("condition") private Evaluatable field1 = new ConstantEvaluatable(1.0);
@JsonProperty("tasks") private InactiveTask @Nullable [] field2;
@JsonProperty("animation") private @Nullable AnimationStateMachine field3;
@JsonProperty("cooldown") private int field4 = 0;
```

Selection semantics, already in our `gecko.rs` and `research/20` §3.3:
for each controller, evaluate each state's `plays_when` (the `GuiImpl` field) in order; the
first state whose value is exactly `1.0` wins; otherwise the controller returns `STOP`.
The chosen state sets the animation, the transition length (`transition_ticks` Molang, else
`default_transition_ticks` = 10) and the easing.

### 3.2 Chain timeline

`[SRC]` `.../cosmetics/emote/EmoteModel.java:83-129,131-155` drives an `AnimationProcessor`;
`AnimationTicker` holds `double field1 = Ref.method14(); int field2`.
`[PRIOR]` (`research/38` §4.1) resolves the chain as: for each chained animation a **wait
segment** of `transitionTicks/20` s holds the old pose before the anim; loops are rewrapped;
transitions keep the old timeline as a fade-out while `newTime*2 < oldLength`.

Our `gecko.rs::chain_segments` and `sample_chain` already implement the wait-before-each and
one-wait-after-last model; the one gap is the fade-out hold rule `newTime*2 < oldLength`
(`gecko.rs:1408-1493` uses segments only).

### 3.3 Keyframes and interpolation `[SRC]`

`AnimationJsonParser.method12` (lines 127-235): animation length converted with
`TickConverter.method2` (`*20`), `loop` flag, sound/particle/timeline keyframes `time*20`,
per-bone scale/position/rotation parsed into `VectorKeyFrameList`.

`AnimationKeyframeParser.method1` (26-91): the JSON key (seconds) minus the previous key is
`*20` ticks; `easing` is parsed as `EasingType.valueOf(capitalize(text))` (`method5`, 105-115);
`easingArgs` becomes the keyframe args; rotation channels negate X/Y and keep Z when the value
is constant (`Math.toRadians(-x)`, `Math.toRadians(z)`, line 45-47).

### 3.4 Easing formulas

`[SRC]` `src/reference/java/com/moonsworth/lunar/client/util/math/Easing.java` - Lunar's own
interpolation (UI, replay, not the Gecko keyframes). Exact bodies (abridged to the formula):

```java
field6  smooth   = t*t*(3-2t)
field7  smooth2  = u*u*(3-2u), u = t*t*(3-2t)
field8  smoother = t*t*t*(t*(t*6-15)+10)
field9  inQuad   = t*t
field10 outQuad  = 1-(1-t)^2
field11 inOutQuad= t<.5 ? 2t*t : 1-(-2t+2)^2/2
field12 inCubic  = t^3
field13 outCubic = (t-1)^3 + 1
field14 inOutCubic = t<.5 ? 4t^3 : 1-(-2t+2)^3/2
field15 inSine   = 1-cos(t*pi/2)
field16 outSine  = sin(t*pi/2)
field17 inOutSine= (1-cos(t*pi))/2
field18 inExpo   = t==0?0:2^(10t-10)
field19 outExpo  = t==1?1:1-2^(-10t)
field20 inOutExpo= t<.5 ? 2^(20t-10)/2 : (2-2^(-20t+10))/2
field21 inCirc   = 1-sqrt(1-t*t)
field22 outCirc  = sqrt(1-(t-1)^2)
field23 inOutCirc= t<.5 ? (1-sqrt(1-4t*t))/2 : (sqrt(1-(-2t+2)^2)+1)/2
field24 inBack   = 2.70158t^3 - 1.70158t^2
field25 outBack  = 1 + 2.70158(t-1)^3 + 1.70158(t-1)^2
field26 inOutBack= t<1? t*t*(3.5949094t-2.5949094)/2 : ((t-2)^2*(3.5949095(t-2)+2.5949095)+2)/2
```

`[SRC]` `libs/lunar-assets/textures/assets/lunar/cosmetics/functions.molang:68-206` - the
Molang `lunar.ease*` set actually used by cosmetic models. The identifiers are
`easeinsine, easeoutsine, easeinoutsine, easeinquad, easeoutquad, easeinoutquad, easeincubic,
easeoutcubic, easeinoutcubic, easeinquart, easeoutquart, easeinoutquart, easeinquint,
easeoutquint, easeinoutquint, easeinexpo, easeoutexpo, easeinoutexpo, easeincirc, easeoutcirc,
easeinoutcirc, easeinback, easeoutback, easeinoutback, easeinelastic, easeoutelastic,
easeinoutelastic, easeinbounce, easeoutbounce, easeinoutbounce`. Notable exact forms:

```molang
lunar.easeinsine(p):    return 1 - math.cos((p * 180) / 2);       // degrees
lunar.easeoutsine(p):   return math.sin((p * 180) / 2);
lunar.easeinoutsine(p): return (math.cos(180 * p) - 1) * -1 / 2;
lunar.easeinexpo(p):    return p == 0 ? 0 : math.pow(2, 10 * p - 10);
lunar.easeoutexpo(p):   return p == 1 ? 1 : 1 - math.pow(2, -10 * p);
lunar.easeinback(p):    t.overshoot=1.70158; return (t.overshoot+1)*p*p*p - t.overshoot*p*p;
lunar.easeoutbounce(p): t.n1=7.5625; t.d1=2.75; // four-branch piecewise
lunar.easeincirc(p):    return math.sqrt(1 - math.pow(p - 1, 2)); // == easeoutcirc (copy bug)
```

So: Molang trig is in degrees, and `easeincirc` is wrong in the shipped asset. GeckoLib's
`EasingType` (`[JAR]` `software/bernie/geckolib3/core/easing/EasingManager`) is the reference
for keyframes; its names are the `easein|easeout|easeinout` x
`Sine, Quad, Cubic, Quart, Quint, Expo, Circ, Back, Elastic, Bounce` set plus `Linear`,
`Step`, `CatmullRom`, `None`, `Custom`. `[PRIOR]` (`research/38` §4.2) gives the exact Gecko
constants: back overshoot `1.70158` (in-out `2.5949095`), elastic
`2^(10t-10)*cos((t-1)*20*pi/3)`, bounce `7.5625/2.75` thresholds `0.3636/0.7272/0.9090`,
step binary search over `floor(t*n)/n`, `catmullrom` rewrites keyframes from neighbours.

`[SRC]` `.../cosmetics/molang/QueryTransition.java:26-52` is how a transition is applied to a
boolean Molang query:

```java
double progress = (now - startTime) / (length * 1000.0);
if (now - startTime >= length * 1000.0) { ... return target; }
progress = EasingManager.ease(progress, this.easingType, list);
return Interpolations.lerp(from, target, progress);
```

`[SRC]` `.../cosmetics/molang/MolangSmoothQuery.java` registers `query.<name>_smooth` and
`query.<name>_smooth_<easing>` for every `EasingType` (`EmoteModel.method7:223-234`).

### 3.5 Rust port recipe

- `our implementation should`: keep `gecko.rs::GekDescriptor::selection` as the selector, but
  make `Transition::weight_at` (`gecko.rs:1563-1578`) route through `molang::ease`, which it
  already does, and add the fade-out hold rule `new_time * 2.0 < old_length` from 3.2.
- `crates/ojbs-render/src/molang.rs::ease` (line 768) already has the 33-name table. Two
  corrections against the source: (a) Molang trig arguments are degrees, so the
  `lunar.ease*` wrappers must convert, not the Rust trig; (b) do **not** copy the
  `easeincirc == easeoutcirc` bug unless bit-exact cosmetic playback is the goal - GeckoLib's
  `EasingManager` uses the correct in-circ.
- Add a `QueryTransition` equivalent (state: `start_time`, `from`, `to`, `length_s`,
  `easing`) next to `MolangContext` so `_smooth` query variants animate like the source; today
  `molang.rs` has no persistent per-query transition state.

---

## 4. Render types and GL state for cloaks

### 4.1 Render types `[SRC]` `bridge/LunarRenderTypes.java`

```java
field43 = method3(LunarRenderTypes::method28);   // lunar_cloth_cloak
field44 = method3(LunarRenderTypes::method29);   // lunar_cloth_cloak_outline
field55 = method3(LunarRenderTypes::method30);   // lunar_cloak

private static RenderLayerBridge method28(ResourceLocationBridge tex) {
   return Bridge.method8().method81()
      .method11(b -> { if (Bridge.getMinecraftVersion().method19()) b.method1(MixinHelper7$Type3.LIGHTMAP); })
      .method2(MixinHelper7$Type7.OVERLAY)
      .method8(MixinHelper7$Data7.method1(tex))
      .method9(MixinHelper7$Type4.SMOOTH)
      .method14(MixinHelper_2.field60, "lunar_cloth_cloak", 256, false, false, true);
}
private static RenderLayerBridge method29(ResourceLocationBridge tex) {  // outline
   ... .method1(LIGHTMAP).method2(OVERLAY).method8(tex).method9(SMOOTH)
       .method14(MixinHelper_2.field61, "lunar_cloth_cloak_outline", 256, false, false, true);
}
private static RenderLayerBridge method30(ResourceLocationBridge tex) {  // flat cloak
   ... LIGHTMAP (conditional), OVERLAY, tex, method12(true)
       .method14(MixinHelper_2.field62, "lunar_cloak", 256, false, true, true);
}
```

`RenderTypeBuilder.method14(pipeline, name, buffer, affectsCrumbling, sortOnUpload,
affectsOutline)` (`bridge/RenderTypeBuilder.java:130-133`). So cloth: no crumbling, no
sort-on-upload, affects outline. `lunar_cloak` adds sort-on-upload.

The shader-cloak render type is built per instance `[SRC]` `ShaderCloakRenderer.java:203-216`:

```java
if (this.field15 == null) {
   this.field15 = Bridge.method8().method81()
      .method5(Bridge.method8().method93("Lunar Shader Cloak #" + this.field3, () -> this.field16))
      .method14(this.field14.method6(), "lunar_shader_cloak", 256, false, false, false);
}
```

### 4.2 Draw state `[SRC]`

- Cloth draw `ClothCloakUpdater.method8:307-335`: push; for old versions
  `Boolean b = var1.method7(); var1.method20();` (save blend, disable), draw, `method21()`
  (restore). The render type itself carries texture/overlay/lightmap; the buffer is finished
  with `var45.method2(BufferBuildMode.BATCHED)`.
- Cosmetic model draw `CosmeticModelRenderer.method1:127`:
  `var0.method2(BridgeType2_9.GL_SRC_ALPHA, BridgeType2_9.GL_ONE_MINUS_SRC_ALPHA)`.
- Gecko layer `CosmeticLayerRendererImpl.method4:168`:
  `var1.method4(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA, GL_ONE, GL_ZERO)` (separate alpha blend).
- Cloth vertices are written with normal, overlay `(0,10)`, lightmap `(var2,var3)`, and ARGB
  colour; depth comes from the pipeline (the cloth type does not set "no depth write").

### 4.3 Shader-cloak pipeline `[SRC]` `ShaderCloakRenderer.java:80-336`

- FBO: `Bridge_52.method2().method1(width, height).method4(texture).method8(true).method3()`
  (line 166); `width/height` come from `shader_textures.json` `renderWidth/renderHeight`
  (`field11/field12`).
- `method17(NativeImageBuilder)` renders only when dirty (`field10`), unless `renderOnTick`
  (`method23` = definition `isRenderOnTick`): apply uniform updaters, bind samplers and
  uniforms, `NativeImageBuilder.build(renderType)`, `method1()` begin, `method13()` emits the
  full-screen quad (or the pipeline's own vertex consumer), `method6()` end.
- `GlslBuiltin.OUT_SIZE` is set to the render size in the constructor (`method1:96-98`).
- `method14(Consumer<VertexBuilder>)` is the entry the cloth uses to feed its mesh into the
  shader pipeline (`MeshPassRunner.method1` runs the six cloth faces with `VertexSink`).
- Shader selection: fragment from `shader_textures.json` (`static` or `custom` `.fsh`),
  vertex `simple` / `positioned` / `positioned_proj`; uniforms `OutSize`, `TimeSeconds`,
  `VelocitySmooth`, `LunarPlusColor`, `BiomeColor`.
- Render sizes observed `[SRC]` `shader_textures.json`: `176x136` (the 22x17x8 base cloth),
  `660x510`, `814x629`, `1716x1326`. The FBO size is independent of the cloth grid.

### 4.5 Rust port recipe

- `our implementation should`: in `crates/ojbs-render/src/gecko.rs` (or a new
  `crates/ojbs-render/src/cloak.rs`) add a `CloakRenderType` enum
  `{ Cloth, ClothOutline, Flat, Shader }` carrying `{ texture, lightmap: bool, smooth: bool,
  sort_on_upload: bool, affects_outline: bool }`, and a `draw_cloth` that:
  1. pushes the anchor matrix from 1.6,
  2. binds the cloth texture,
  3. sets alpha blend `SRC_ALPHA, ONE_MINUS_SRC_ALPHA`,
  4. emits the six face quad lists from `cloth.rs::quads`,
  5. restores blend.
- The shader-cloak pass is a separate small FBO renderer: `ShaderCloak { fbo: (u32,u32),
  pipeline, uniforms, samplers, dirty }` with `render_if_dirty(&mut self, emit: impl FnOnce(&mut VertexSink))`.
  Keep it out of the main scene pass; the cloak then samples the FBO texture like any other.
- `render_scene.rs` currently has no blend/depth state at all; add the blend pair above to
  `SceneQuad` draw or to the attachment's render kind so cloth does not draw opaque.

---

## 5. Emote playback animator

### 5.1 Clip format `[SRC]` `libs/.../emotes/emotes.json`

Top level: `actions` (9 bobj paths), `props` (54 bobj paths), `meshes` (named prop mesh
states: `visible`, `normals`, `texture`), `emotes` (182 entries in the readable tree). Entry:

```json
{ "id": 7, "name": "fresh", "duration": 101, "looping": true, "author": "McHorse" }
```

`[PRIOR]` (`research/22` §2) adds optional `morph`, `meshes [{name, show_at}]`, `stopOnMove`,
`renderCloak`, `renderWings`, `renderBodywear`, `particleEffect`, `interaction`,
`interactRange`, `finishAction`, `partnerFinishAction`, `poseTimeout`. `duration` is in ticks
(20/s); `[SRC]` `Emote.java:119` displays `duration * 50L` ms.

### 5.2 Tick loop and transforms `[SRC]` `EmoteModel.java:83-155`

```java
AnimationData data = value1.getFactory().getOrCreateAnimationData(number2);
if (data.startTick == null) data.startTick = this.getCurrentTick();
if (data.ticker == null) { data.ticker = new AnimationTicker(); ((AnimationTicker)data.ticker).field2 = EventTick.field1; }
if (data.ticker instanceof AnimationTicker t && EventTick.field1 != t.field2) {
   data.tick += EventTick.field1 - t.field2; t.field2 = EventTick.field1;   // catch up after lag
}
if (!Ref.method3().bridge$isGamePaused() || data.shouldPlayWhilePaused)
   this.IIRRRHOOIHIOHCHHOIOROIIRICRIOI = data.tick + Ref.method3().bridge$getTimer().method1(); // ticks + partial
this.method4(this.IIRRRHOOIHIOHCHHOIOROIIRICRIOI + this.tickOffset, number2, ...);
```

`tickOffset = Math.random()` (`:61`) desynchronises identical emotes. `method4` (`:131-155`)
re-evaluates the animation only when the integer tick changes, snapshots every bone
(`BoneSnapshot`), and interpolates between the previous and current snapshot by the fractional
part:

```java
ibone5.setPositionX(method4(value2, prev.positionOffsetX, cur.positionOffsetX));
ibone5.setRotationX(method5(value2, prev.rotationValueX, cur.rotationValueX)); // degrees -> radians -> lerpYaw
...
private static float method4(double t, float a, float b) { return (float)Interpolations.lerp(a, b, t); }
private static float method5(double t, float a, float b) { return (float)Math.toRadians(Interpolations.lerpYaw(Math.toDegrees(a), Math.toDegrees(b), t)); }
```

If a bone's scale product jumps by more than 20x, the interpolation is skipped and the
previous snapshot is used (`:325-347`).

### 5.3 Props and morphs `[SRC]` `EmoteAnimator.java`

- `method5(EmoteController, EntityLiving)` reads `emoteTimer`; for looping emotes with a
  duration it wraps `timer % duration`; when the timer moves backwards or wraps it resets /
  fades the old morph list (`reset()`, `method1()`).
- `morphs` come from `MorphConfiguration.morphs().get(emote.morph)`; each `Morph` has
  `start`, `length`, `bone`, `translate`, `rotation`, `scale`. `method2` activates a
  `MorphRenderer` while `start <= t < start + length` and releases it outside.
- `MorphTimeline.update` (`MorphTimeline.java:61-64`) advances one tick per call and wraps
  `time % field1`.
- `MorphTransform.method1` applies translate, then rotX/rotY/rotZ (degrees), then scale, in
  that order to the bone matrix.
- `MorphRenderer.method12` builds either a Bedrock particle emitter (`snowstorm` morph,
  `Scheme` string) or a `BlockMorphRenderer` (`block` morph).

### 5.4 Applying to the player model `[SRC]` `PlayerModelPartMap.method6`

The emote model is drawn on top of the player: `method6` pushes, applies `AttachedBone`
(bone-space anchor, section 7), applies `ThreadModuleDump91` transformations with the Molang
conditions, scales by the cosmetic's `getScale()`, and calls `PlayerModelPartMap.method1(config)`
which binds the texture, emits the mesh, then the emissive pass.

### 5.5 Rust port recipe

- `our implementation should`: make `crates/ojbs-render/src/emote_anim.rs::pose_at` the
  animation sampler (it already does Bezier with `solve_bezier_t`, epsilon `1e-5`, tolerance
  `5e-4`, matching the source's Bezier), and add snapshot interpolation:
  `struct BoneSnapshot { pos:[f32;3], rot:[f32;3], scale:[f32;3] }`,
  `struct InterpolationState { prev: Vec<BoneSnapshot>, cur: Vec<BoneSnapshot>, tick: i64 }`,
  `fn interpolate(&self, bones: &mut [Bone], frac: f32)` with `lerp` for position/scale and
  yaw-aware lerp for rotation (shortest arc).
- `crates/ojbs-cosmetics/src/clips.rs::build` already indexes clips; add `morph`, `meshes`,
  `particle_effect` and the render flags to `EmoteClip` (`clips.rs:70-88`) and a
  `PropTimeline` (`start`, `length`, `bone`, `transform`) that mirrors `MorphTimeline`.
- Prop lifetime belongs in `crates/ojbs-cosmetics/src/emotes.rs` (catalogue) + a small
  `PropAnimator` in `emote_anim.rs`: activate while `t` is inside `[start, start+length)`,
  release outside, one tick per update, wrap at the morph duration.
- Clip time: `emote_anim.rs::clip_time(time, duration, looping)` already matches the
  `looping ? timer % duration : timer` rule; keep it.

---

## 6. Spray rendering

### 6.1 Entry format `[SRC]` `SprayEntry.java:12-49` and `SprayManager.java:258-280`

```java
private final int field1;          // id
private final String field2;       // name
private final ResourceLocationBridge field3; // "lunar-jit:" + resource path
private final int field4;         // particleColor (ARGB, Integer.decode("#" + hex))
private final float field5;       // width  (default 1.0)
private final float field6;       // height (default 1.0)
private final float field7;       // offsetX (default 0)
private final float field8;       // offsetY (default 0)
private final boolean field9;     // glowing
private final boolean field10;    // animated
private final boolean field11;    // canCover
private final int field12;        // duration ticks, -1 = default
```

Loaded from `lunar:sprays.json` (`field2`, `:87`) with `ThreadModuleDump9.getFloat/...`
defaults. `method2()` = `width <= 1 && height <= 1`; `method3()` = non-default offsets.

### 6.2 Placement `[SRC]` `SprayManager.java`

```java
public static Matrix4f method28(Vector3f pos, HorsestatsType_2 facing, float rotation) {
   Matrix4f m = new Matrix4f();
   m.translate(pos.x() - 0.995F * facing.getOffsetX() + 0.5F,
               pos.y() - 0.995F * facing.getOffsetY() + 0.5F,
               pos.z() - 0.995F * facing.getOffsetZ() + 0.5F);
   if (facing.getAxis().isHorizontal()) {
      m.rotate(YP.rotationDegrees(180.0F - facing.toYRot()));
      m.rotate(ZP.rotationDegrees(180.0F + rotation));
   } else {
      m.rotate(XP.rotationDegrees(-90 * facing.getDirection().offset()));
      m.rotate(YP.rotationDegrees(180.0F));
      m.rotate(ZP.rotationDegrees(rotation));
   }
   m.translate(-0.5F, -0.5F, -0.5F);
   return m;
}
```

Hit position `method26`: block hit + face offset (if negative) + `offset * 0.005` - `0.5` on
axes whose offset is zero; then `method25` snaps (`floor(v+0.5)`) when requested, or snaps to
`0.5` grid with tolerance `0.1` when the "smooth spray" setting is on (`method36`).
`method23` snaps the rotation to the nearest 90 deg when within 5% (0.05) of a multiple.

Quad `[SRC]` `method13` draws four corners at `(offsetX, offsetY+height)`,
`(offsetX+width, offsetY+height)`, `(offsetX+width, offsetY)`, `(offsetX, offsetY)` with UVs
`(0,1),(1,1),(1,0),(0,0)` - i.e. the full texture, aspect from the entry's width/height. The
emissive (`glowing`) pass re-draws the same quad at full light with V `1.0` to `0.5`
(`:396-402`), i.e. it samples only the lower half of the texture for the glow layer.

### 6.3 Lifetime `[SRC]`

```java
private static final int field4 = 900;   // ms between placements
private static final int field5 = 600;   // default duration ticks
public static final int field6 = 8;      // max overlapping sprays
...
int var11 = var1.getDuration() != -1 ? var1.getDuration() : 600;
return new SprayPlacementTracker(var1, EventClientTick.field1 + var11, ...);
```

`method9(EventClientTick)` removes trackers whose `field2 <= EventClientTick.field1`; a
second per-second pass (`method10`) removes sprays whose support blocks disappeared
(`method29`). `method12` draws with `var3` = `-1` (white) for real sprays, `0x88ffffff`
(valid preview) or `0x88ff8888` (invalid preview). There is **no alpha fade** in the source:
sprays pop at expiry. Depth/offset: `var7 = 1 - method5()*0.001` shrinks the face offset by
the placement's overlap level (`method5()` returns the layer index computed by `method17`);
the source gives no comment, [INFERRED] it separates stacked sprays.

### 6.4 Rust port recipe

`crates/ojbs-cosmetics/src/sprays.rs` already parses the catalogue and builds a quad
(`spray_quad`, `facing_normal`, `face_axes`). Add:

```rust
pub struct SprayPlacement {
    pub spec_id: i32,
    pub pos: [f32; 3],
    pub facing: [f32; 3],       // unit face normal
    pub rotation: f32,         // degrees, 0..360
    pub corners: [[f32; 3]; 4],
    pub expires_at_tick: u64,
    pub layer: u32,            // overlapping-spray index, 1..=8
}
pub const MAX_OVERLAP: u32 = 8;
pub const DEFAULT_DURATION_TICKS: u64 = 600;
pub const PLACE_COOLDOWN_MS: u64 = 900;
```

- `our implementation should`: add `placement_matrix(pos, facing, rotation) -> [[f32;4];4]`
  (mirror of 6.2) to `sprays.rs`, use it in `spray_quad` instead of the face-only basis, and
  add `SprayPlacement::expired(tick)` plus a `Vec<SprayPlacement>` in the cosmetic render
  scene. Keep the 8-overlap cap and the 600-tick default.
- No fade: if we want one, it must be our own addition (the source has none).
- The glowing pass is a second draw of the same quad with V `0.5..1.0`; add it as an
  emissive flag in `SpraySpec`.

---

## 7. Bone-space anchor (Lunar's `yoppwxfbekiprb` equivalent)

### 7.1 Exact transform `[SRC]` `reference/java/com/moonsworth/lunar/bridge/ModelRendererBridge.java:39-89`

```java
default void method1(MatrixStackBridge s) {           // legacy fixed-function twin
   float scale = 0.0625F;
   float ax = getRotateAngleX(), ay = getRotateAngleY(), az = getRotateAngleZ();
   float px = getRotatePointX(), py = getRotatePointY(), pz = getRotatePointZ();
   if (ax != 0 || ay != 0 || az != 0) {
      s.translate(px*0.0625F, py*0.0625F, pz*0.0625F);
      if (az != 0) s.rotate(degrees(az), 0, 0, 1);
      if (ay != 0) s.rotate(degrees(ay), 0, 1, 0);
      if (ax != 0) s.rotate(degrees(ax), 1, 0, 0);
   } else if (px != 0 || py != 0 || pz != 0) {
      s.translate(px*0.0625F, py*0.0625F, pz*0.0625F);
   }
}
default void method2(Matrix4f m) {                    // JOML
   ... m.translate(px*0.0625F, py*0.0625F, pz*0.0625F);
   if (az != 0) m.rotate(az, 0, 0, 1);
   if (ay != 0) m.rotate(ay, 0, 1, 0);
   if (ax != 0) m.rotate(ax, 1, 0, 0);
}
```

Order is `T(pivot/16) * Rz * Ry * Rx`; JOML angles are radians, the fixed-function twin
multiplies by `180/pi` (`ModelRendererMixin.lunar$rotatef:140-146`).

`[SRC]` `.../legacy/mixin/ModelRendererMixin.java:109-137`:

```java
public void bridge$postRender(float scale) {
   if (rotateAngleX == 0 && rotateAngleY == 0 && rotateAngleZ == 0) {
      if (rotationPointX != 0 || rotationPointY != 0 || rotationPointZ != 0)
         GlStateManager.translate(rotationPointX*scale, rotationPointY*scale, rotationPointZ*scale);
   } else {
      GlStateManager.translate(rotationPointX*scale, rotationPointY*scale, rotationPointZ*scale);
      if (rotateAngleZ != 0) lunar$rotatef(rotateAngleZ*(180/pi), 0, 0, 1);
      if (rotateAngleY != 0) lunar$rotatef(rotateAngleY*(180/pi), 0, 1, 0);
      if (rotateAngleX != 0) lunar$rotatef(rotateAngleX*(180/pi), 1, 0, 0);
   }
}
```

### 7.2 Per-part dispatch `[SRC]`

- `.../feature/ModuleType.java:8-105`: `HEAD -> bipedHead().bridge$postRender(0.0625F)`,
  `BODY -> bipedBody()`, `RIGHT_ARM/LEFT_ARM -> biped*Arm()`, `RIGHT_LEG/LEFT_LEG -> biped*Leg()`;
  the modern twin is `translateAndRotate(matrixStack)` or `method2(matrix)`.
- `.../cosmetics/gecko/AttachedBone.java:10-17`: `NONE(null)`, `HEAD("head", HEAD)`,
  `SHOULDER("low_body", BODY)`, `LEFT_ARM("left_arm")`, `RIGHT_ARM("right_arm")`,
  `LEFT_LEG("left_leg")`, `RIGHT_LEG("right_leg")`, each with a
  `Function<ModelPlayerBridge, ModelRendererBridge>` supplier.
- `.../cosmetics/PlayerModelPartMap.java:480-484` copies the vanilla part into a Gecko bone:
  `rotationX = -part.rotateAngleX; rotationY = -part.rotateAngleY; rotationZ = part.rotateAngleZ`
  (X/Y negated, Z not - the Bedrock/Gecko convention).
- Armor-part copies `PlayerModelPartMap.method9:307-396` show the full per-part formula for the
  armor overlay:
  `armorHead = head pivot, -head Y`; `armorRightArm pivot = (rightArm.x + 5, 2 - rightArm.y, rightArm.z)`,
  left `-5`; legs `(leg.x +/- 2, 12 - leg.y, leg.z)`.
- Emoting `PlayerModelPartMap.method12/13:412-478`: take the live `BOBJArmature`, call
  `animator.setupMatrix(bone)` (or `setupMatrix(bone, matrixStack)`), then apply
  `rotate(180,0,0)` for the body, or `rotate(0,180,180)` for limbs; `SHOULDER` gets
  `rotate(0,0,180); translate(0,-0.3,0)`.
- `src/reference/java/com/moonsworth/lunar/client/render/turbo/BoneTransformTable.java`
  extends the same idea to
  `head, left_leg, right_leg, low_left_leg, low_leg_right, left_arm, right_arm, low_left_arm,
  low_right_arm, low_left_arm.end, low_right_arm.end, low_left_arm.item, low_right_arm.item,
  body, low_body, anchor` with per-bone scale/translate corrections (e.g. head
  `scale(1,-1,-1)`, body `translate(0,0.375,0); scale(-1,-1,1)`).

### 7.3 Rust port recipe

- `our implementation should`: replace `render_scene.rs::anchor_y` (lines 271-281) with a
  `BoneAnchor` computed from the part's live transform:

```rust
pub struct BoneAnchor { pub pivot: [f32; 3], pub rotation: [f32; 3] } // degrees, radians in matrix
impl BoneAnchor {
    pub fn matrix(&self) -> [[f32; 4]; 4] {
        translate(self.pivot[0]/16.0, self.pivot[1]/16.0, self.pivot[2]/16.0)
            * rotate_z(self.rotation[2]) * rotate_y(self.rotation[1]) * rotate_x(self.rotation[0])
    }
}
```

- Use the same pivot table the vanilla model uses: head/body `(0,0,0)`, arms `(±5,2,0)`,
  legs `(±1.9,12,0)` in model units, then the `RendererLivingEntity` `scale(-1,-1,1)`,
  `translate(0,-1.5078125,0)` from `render_scene.rs:256-263` for the world placement.
- In `pose_model` (`render_scene.rs:296-348`) apply the part matrix per cube instead of one
  global yaw rotation; the `attached_bone` string selects the part exactly like
  `AttachedBone.byName`.
- Keep the per-part Y offsets/x scale from `[PRIOR]` `research/20` §2.4 (`HEAD 0`, `BODY 0.6`,
  `LEGS -0.2`, `ARMS 0.4`, `y 1.035`, `x 0.998` / slim `0.499`) as a **post** transform, not as
  the anchor itself.

---

## 8. Inventory of cosmetic renderer classes

Renderer/entry-point classes in the readable cosmetic source (one line each; `ref` =
`src/reference/java`, `main` = `src/main/java`). Molang math helper classes are omitted except
where they are part of the render path.

### 8.1 Cosmetics core (`com/moonsworth/lunar/client/cosmetics`)

| Class | Purpose |
|---|---|
| `Cosmetic` (ref) | Interface a cosmetic exposes: name, model/texture locations, type, scale, transformations, tick. |
| `AbstractCosmetic` (ref) | Base implementation; loads `cosmetics.json` fields `animated/name/bodyPart/cosmeticType/dynamic/showWithArmor/transformations/compatible/exclude`. |
| `BodywearCosmetic` (ref) | Concrete bodywear (jacket/pants) cosmetic. |
| `OwnedCosmetic` (ref) | One owned instance: id, metadata, category, dynamic texture, visibility, expiry. |
| `CosmeticMetadata` (ref) | Per-player cosmetic record: owned cosmetic + options + json. |
| `CosmeticManager` (ref) | Registry and render pass owner: loads indexes, owns layers, solvers, textures, Apollo cosmetics. |
| `CosmeticCategoryType` (ref) | Enum of categories (CLOAK, WINGS, HAT, BODYWEAR, SHIELDS, ...). |
| `CosmeticSlot` (ref) | Body slot of a cosmetic (HEAD/BODY/arms/legs). |
| `CosmeticCompatibility` / `CosmeticCompatibilityPreset` / `CompiledCompatibilityPreset` | Mutually-exclusive cosmetic rules and compiled presets. |
| `CosmeticIndexEntry` (ref) | One `cosmetics.json` entry (id, name, resource, category, flags, colours, tags). |
| `CosmeticMatcher` (ref) + `IdCosmeticMatcher`, `RegexCosmeticMatcher`, `TypeCosmeticMatcher` | Select a cosmetic by id / regex / type. |
| `CosmeticRenderFilter` (ref) | Per-player filter for which cosmetics to draw. |
| `CosmeticTextureLoader` (ref) | Resolves and uploads a cosmetic texture (dynamic vs static). |
| `CloakTextureSlicer` (ref) | Slices a 2:1 cloak texture into the 22x17 cell atlas. |
| `ShaderCloakRenderer` (ref) | Per-cloak shader pipeline, FBO, uniforms, render type. |
| `ClothCloakSolver` (ref) | 5x8 cloth Verlet solver. |
| `ClothCloakUpdater` (ref) | Cloth layer: anchor, velocity feed, six-face mesh emission, UV rects. |
| `CosmeticLayerRenderer` (ref) | Base cosmetic layer: builds the per-player list of render handles. |
| `CosmeticLayerRendererImpl` (ref) | Gecko/emote layer implementation; Molang context, compute path, per-part draw. |
| `CosmeticLayerExtension` (ref) | Bodywear/hat extension layer (armor-slot hiding, attached bone). |
| `CosmeticModelRenderer` (ref) | Draws a static `.obj` cosmetic at a body part with the per-part transform. |
| `EntityRenderLayer` (ref) | Static layer singletons: HOLOGRAMS, COSMETICS, EMOTES, CAPES, COMPANIONS, SELF_DUMMY. |
| `PlayerModelPartMap` (ref) | Maps cosmetic parts onto vanilla model parts; bone-space copies; full mesh draw. |
| `PlayerModelPartVisibility` (ref) | Hide/show vanilla model parts per cosmetic. |
| `VanillaCapeManager` (ref) | Handles the vanilla cape layer interaction. |
| `ElytraTextureLoader` / `ElytraTextureLoaderLegacy` / `ElytraTextureMetadata` | Chestplate/elytra texture substitution. |
| `Outfit` / `OutfitManager` | Saved cosmetic outfits. |
| `CosmeticPreviewManager` | GUI preview rendering of cosmetics. |
| `SprayEntry` / `SprayManager` / `SprayPlacement` / `SprayPlacementImpl` / `SprayPlacementTracker` | Spray catalogue, placement, collision, lifetime. |
| `ThreadModuleDump91` (ref) | Transformation node: translate/rotate/scale with a condition. |

### 8.2 Gecko model system (`cosmetics/gecko`)

| Class | Purpose |
|---|---|
| `BedrockAnimatedModel` | Base animated model: resolves geometry/texture, owns the animation processor. |
| `BedrockGeometry` / `BedrockGeometryFile` / `BedrockGeometryFileLegacy` | Bedrock 1.12 geometry tree (bones, cubes, UV, texture size). |
| `BedrockBone` / `BedrockBoneLegacy` | One geometry bone: pivot, rotation, cubes, children. |
| `BedrockModel` | Model wrapper around a geometry + texture. |
| `ModelGeometryLoader` / `GeoModelSerializer` / `FormatVersion` | `.geo.json` loading and format-version compatibility. |
| `BoneList` | Flattened bone tree with name lookup and bounds computation. |
| `IBoneSerializer` | A Gecko bone as an `IBone`: transform vectors, pivot, cubes, Molang variable names. |
| `CubeMesh` / `ModelCube` / `ModelQuad` / `PolyMesh` / `TextureMesh` | Baked mesh primitives: cube, quad, polygon, textured mesh. |
| `ModelVertex` | Vertex position + UV. |
| `ModelMatrixStack` / `TransformStack` / `Transform` | Matrix/quaternion stack used by the compute path. |
| `PlayerModelPartMap` (see 8.1) | Bridges Gecko bones to vanilla player parts. |
| `AnimationJsonParser` / `AnimationKeyframeParser` / `AnimationKeyframeParserLegacy` / `AnimationFileLoader` | `.anim.json` parsing into GeckoLib keyframe lists. |
| `AnimationCache` | Name -> animation cache. |
| `AnimationControllerImpl` / `AnimationEventImpl` / `AnimationTicker` | GeckoLib controller wrapper, event, ticker. |
| `AnimationSelector` / `GuiHandler` / `AnimationStateMachine` / `AnimationTaskEntry` | State-machine schema: controller -> states (`anim`, `transition_ticks`, `transition_args`, `transition_easing`), default 10 ticks. |
| `MolangFunctionRegistry` | Registers `query.*`, `lunar.*`, `c.*` functions for models. |
| `AttachedBone` | Enum mapping `attached_bone` strings to player model parts. |
| `InactiveType` / `InactiveTask` / `AbstractTask` / `AbstractTimedTask` / `CombinedTask` / `FishingHandler` / `FishingType` / `AttachToOwnerTask` / `MoveToOwnerTask` / `TeleportToOwnerTask` / `LookAt*Task` / `WanderPositionResolver` | Pet/companion AI tasks (move, look, fish, wander). |
| `MeshPassRunner` | Runs the cloth mesh through a `VertexSink` (shader-cloak pre-pass). |
| `GlResources` | GL buffer set for the compute path. |

### 8.3 Emote system (`cosmetics/emote`)

| Class | Purpose |
|---|---|
| `Emote` | Abstract emote: id, name, animator name, icon, gift, `AnimationTimer`. |
| `EmoteImpl` | Lunar emote implementation; starts via `EmoteAPI.setEmoteClient`. |
| `EmoteManager` | Owns active emotes per UUID, start/stop, sounds, metadata. |
| `EmoteDefinition` | Emote id + display name + gift. |
| `EmoteGift` / `EmoteGiftProvider` | Gift/ownership data. |
| `EmoteModel` | GeckoLib model + Molang runtime, per-tick animation, snapshot interpolation. |
| `EmoteModelRenderer` / `BipedModelRenderer` | Interfaces for the model renderer. |
| `MolangResourceModel` | Emote model whose texture/model come from Molang resource providers. |
| `RenderContext` | Per-draw context: player, model, item, GUI flag, evaluator, metadata. |
| `RenderEntityHandle` | A cosmetic handle (metadata + offhand flag). |
| `EmoteAnimator` / `EmoteMorphAnimator` / `MorphTracker` / `MorphTimeline` / `MorphTransform` / `MorphRenderer` / `BlockMorphRenderer` | Prop/morph playback: morph windows, timelines, transforms, particle/block props. |
| `EmoteRenderLayer` | Wings layer; anchors to `low_body` while emoting. |
| `BOBJModel` / `BOBJMesh` / `LegacyBOBJMesh` | mchorse BOBJ emote mesh loading and legacy GL upload. |
| `PhysicsPoint` / `DistanceConstraint` | Cloth node and link (reused by the cloak solver). |
| `ConditionalOutfitTree` + `*EquipCondition` (`Literal`, `Boolean`, `Liquid`, `Time`, `Named`, `Pattern`, `State`, `String`, `Temperature`, `Condition`) | The emote/model equip-condition expression tree. |
| `GeckoComputePipeline` | GPU compute path for Gecko bones/vertices (bone palette, normal packing, index sort). |
| `CosmeticMeshBuilder` | Emits a `BoneList` through a vertex buffer, with compute-vs-CPU selection. |
| `MeshBatch` | Vertex sink that batches quads. |

### 8.4 Skin layers (`cosmetics/skin`, 8.1 helpers)

| Class | Purpose |
|---|---|
| `SkinLayerRenderer` / `LegacySkinLayerRenderer` | Draw a custom skin layer (hat/body overlay) on the player. |
| `BodyOverlayLayerRenderer` / `HatLayerRenderer` / `SkullSkinLayerRenderer` | Concrete layer renderers for body overlay, hat and skull. |
| `SkinLayerFactory` / `SkinLayerCache` / `SkinDataCache` | Build and cache layer renderers and decoded skin data. |
| `SkinOverlayDetector` / `SkinPartEntry` / `BodyPartSpec` / `CustomizableCube` / `CubeListBuilder` / `SolidPixelWrapper` | Detect overlay pixels, describe parts, build cubes, wrap solid pixels. |

---

## 9. Prioritised build order

| # | Item | Size | Why |
|---|---|---|---|
| 1 | Bone-space anchors replacing `anchor_y` (section 7) | M | Correct height and pose for every hat/wing/bodywear; unblocks cloth and props. |
| 2 | Cloth solver core (section 1.2-1.5) | L | Self-contained simulation, testable against the exact constants. |
| 3 | Cloth mesh + UV + anchor (1.6-1.7) | M | Makes the solver visible; six faces and the 22x17 atlas are exact. |
| 4 | `vw` parse + 4-influence CPU skinning (section 2) | M | Required for animated player meshes; our `bobj.rs` currently drops the weights. |
| 5 | Transition easing + fade-out hold + `_smooth` query state (section 3) | S | Small diff in `gecko.rs`/`molang.rs`, large playback quality gain. |
| 6 | Emote snapshot interpolation + prop timeline (section 5) | M | Removes stutter at low FPS and enables props; reuses `emote_anim.rs`. |
| 7 | Shader-cloak FBO pre-pass (section 4.3) | L | Needed for animated cloaks; depends on 2-3. |
| 8 | Spray placement matrix, overlap cap, expiry (section 6) | S | `sprays.rs` already has the catalogue and quad; the matrix and lifetime are the gap. |

Not ordered because they are not render work: the state-machine JSON schema is already in
`gecko.rs`, and the class inventory in section 8 is reference material, not a build item.
