# 11 · Waypoint / beam / border 3D math (MC 1.8.9, GL 1.1 fixed pipeline)

Target: `java/ojbs-helper/src/OjbsWorld.java` (Java 8, LWJGL 2.9.4, default package, obfuscated 1.8.9 names).
Everything here is derived from the verified fields in `research/02-render-ui-architecture.md` §4 and the Apollo
protos under `research/apollo/protos/lunarclient/apollo/`, plus `research/09-intel-sweep.md` (module rows).
Read-only inputs used: `%USERPROFILE%\.lunarclient\settings\game\waypoints.json`,
`...\Default\mods\WAYPOINTS.json`, `...\offline\multiver\waypoint-patterns.json`.

## 0. Inputs and what each one is

| input | verified fact | use here |
|---|---|---|
| `bhc.b/c/d` | static doubles, camera **feet** position (interpolated view entity) | eye = `(b, c + bI(), d)` |
| `wn.bI()` | eye height (1.62 standing; fallback 1.62) | eye Y |
| `bhc.a.h` / `.i` | camera yaw / pitch in degrees (h = yaw, i = pitch) | θ, φ |
| `bfk.a(FZ)F` | private, returns **vertical** FOV in degrees (vanilla uses `gluPerspective(fov, aspect, 0.05, far)`); fallback `avh.aI` (70) | projection |
| `ave.d/e` | display width/height in pixels | viewport W, H |
| `ave.Y` → `avl.c` | partial ticks | interpolation |

Apollo shapes (all verified in the protos):
`BlockLocation{string world; sint32 x,y,z}` · `Color{int32 color}` (doc: RGB `0xFFAABB`) ·
`Cuboid2D{double min_x,min_z,max_x,max_z}` · `DisplayWaypointMessage{name, location, color, prevent_removal,
hidden, show_beam, highlight_block, highlight_block_line_width, style}` ·
`WaypointTextStyle{show_text, only_show_text_when_looking_near, show_icons, text_icon_scale, label_scale,
box_padding, box_borders, text_shadow, show_distance}` ·
`DisplayBeaconBeamMessage{id, color, location}` · `DisplayBorderMessage{id, world, cancel_entry, cancel_exit,
can_shrink_or_expand, color, bounds, duration_ticks}` · `TeamMember{player_uuid, location, marker_color,
adventure_json_player_name}` · `DisplayMarkerMessage{id, location, owner_id, flag, target, style}`.

The local waypoint store (`waypoints.json`) is the client-side shape we mirror: `renderConfig{showBeam,
showText, showDistance, highlightBlock, icon, color{value}}`, `location{x,y,z}`, `dimension`, `visible`,
`groupId`, `server`, `world`. Apollo's `hidden` is the same visibility bit; `Color` has **no alpha on the
wire** (see §2).

## 1. Camera convention and the world→view matrix

World: right-handed, **+X east, +Y up, +Z south**. Yaw θ (degrees) is 0 = +Z (south) and grows clockwise
seen from above: 90 = -X (west), 180 = -Z (north), 270 = +X (east). Pitch φ is **+ down, - up**
(φ = +90 is straight down), clamp to [-90, 90].

Basis vectors (unit):

    f = ( -sinθ·cosφ , -sinφ ,  cosθ·cosφ )      forward
    r = ( -cosθ      ,  0    , -sinθ      )      right
    u = r × f = ( -sinθ·sinφ , cosφ , cosθ·sinφ ) up

Sanity: θ=0, φ=0 → f=(0,0,1) south, r=(-1,0,0) west, u=(0,1,0). Facing south, west is on your right. ✔

Vanilla applies `glRotatef(φ, X); glRotatef(θ+180, Y); glTranslatef(-eye)` (`bfk` orientCamera; same order as
the existing `OjbsWorld.drawWorld`). Because GL post-multiplies, the modelview is

    M_view = Rx(φ) · Ry(θ+180) · T(-eye)

    Rx(φ) = [1 0 0 0; 0 cosφ -sinφ 0; 0 sinφ cosφ 0; 0 0 0 1]
    Ry(θ+180) = [-cosθ 0 -sinθ 0; 0 1 0 0; sinθ 0 -cosθ 0; 0 0 0 1]     (cos(θ+180) = -cosθ, sin(θ+180) = -sinθ)

Multiplying out, with d = p - eye:

    xv = r·d = -cosθ·dx            - sinθ·dz
    yv = u·d = -sinθ·sinφ·dx + cosφ·dy + cosθ·sinφ·dz
    zv = -f·d =  sinθ·cosφ·dx + sinφ·dy - cosθ·cosφ·dz

which is exactly `Rx` applied to `(rv, dy, zv0)`:

    rv  = -cosθ·dx - sinθ·dz
    zv0 =  sinθ·dx - cosθ·dz
    yv  =  cosφ·dy - sinφ·zv0
    zv  =  sinφ·dy + cosφ·zv0

GL eye space looks down **-Z**, so a point in front has zv < 0. Define **depth = -zv = f·d > 0**.
Cross-check (all exact): θ=0,φ=0, p=(0,0,10) → (0,0,-10); p=(-10,0,0) → (+10,0,0) (west on the right);
θ=90, p=(-10,0,0) → (0,0,-10) (facing west); φ=90, p=(0,-10,0) → (0,0,-10) (looking down).

Bobbing / hurt tilt are separate `glRotatef`s in `setupCameraTransform` that `bhc.h/i` do not include; ignoring
them costs up to ~7° of mismatch while walking or hurt, nothing while still.

## 2. Projection and screen coordinates

`OjbsWorld` builds the frustum with `n = 0.05`, `F = 512`, `halfH = tan(fov/2)·n`, `halfW = halfH·aspect`,
`aspect = W/H` (`W = ave.d`, `H = ave.e`). `glFrustum(l,r,b,t,n,F)` with symmetric bounds gives

    x_ndc = xv / (depth · tanHalf · aspect)
    y_ndc = yv / (depth · tanHalf)
    z_ndc = (F+n)/(F-n) - 2Fn / ((F-n)·depth)          tanHalf = tan(radians(fov)/2)

and the viewport (GL origin bottom-left) gives GUI coordinates (top-left origin, y down):

    px = (x_ndc + 1) · W / 2
    py = (1 - y_ndc) · H / 2

Inverse (for picking and for pixel-size math): at depth d, **one pixel = 2·d·tanHalf / H blocks**
(vertically; horizontally identical because aspect cancels: W/(2·d·tanHalf·aspect) = H/(2·d·tanHalf)).

### Worked example

    eye = (10, 65, 5)   θ = 225°   φ = 20°   waypoint = (30, 70, -15)   W,H = 1280,720   fov = 82°

`(10,65,5)` is taken as the eye point; if it is feet, add `bI()` to Y first (py becomes ≈150.7 instead of 120.7).
d = (20, 5, -20). cosθ = sinθ = -0.707107, cosφ = 0.939693, sinφ = 0.342020.

    rv  = -(-0.707107)(20) - (-0.707107)(-20) = 0            (point is horizontally dead ahead)
    zv0 = (-0.707107)(20) - (-0.707107)(-20) = -28.284271
    yv  = 0.939693·5 - 0.342020·(-28.284271) = 14.372254
    zv  = 0.342020·5 + 0.939693·(-28.284271) = -24.868420   → depth = 24.868420

    tanHalf = tan(41°) = 0.869287      aspect = 1280/720 = 1.777778
    x_ndc = 0                                          → px = 640.000
    y_ndc = 14.372254 / (24.868420·0.869287) = 0.664835 → py = (1-0.664835)/2·720 = 120.660

So the waypoint lands at **(640.0, 120.7)** px, i.e. 240 px above the view centre: pitch 20° down pushes the
horizon up, and the waypoint sits 5 blocks above the eye. z_ndc ≈ 0.99617 (depth buffer ≈ 0.99809).

### Behind the camera (w ≤ 0)

`w_clip = depth`. If depth ≤ n (0.05) the vertex is on/behind the near plane; division by w flips the sign
and mirrors the point to a bogus on-screen position. Rules:

- **Icon / label**: if depth < n, do not project. For a direction arrow, intersect the ray with the near
  plane: keep `(xv, yv) · (n / depth)` and clamp to the viewport with a margin, then draw an edge chevron.
- **Beam / box segment A→B**: clip in eye space against `depth = n`:
  `t = (n - depthA) / (depthB - depthA)`, `P = A + (B-A)·t`; drop the segment if both depths < n.
  Clipping before `glBegin` keeps the fixed pipeline from producing slivers when the camera is
  inside or right next to a beam.
- Cull early on the CPU: skip if `depth < n || depth > 512` (FAR), or
  `|xv| > depth·tanHalf·aspect + margin`, or `|yv| > depth·tanHalf + margin`.

## 3. Beam rendering (BlockLocation → vertical column)

Geometry for `BlockLocation{x,y,z}`: axis at `(cx, cz) = (x+0.5, z+0.5)`, base `y0 = y`, top
`y1 = min(256, y0 + MAX_BEAM_HEIGHT)` (1.8.9 world height is 256; skip when `y0 >= 256`). The Apollo
`heightlimit` override is a display limit, not a render limit.

Cross-section half-width `hw = width/2`, width 0.15–0.3 (default 0.2 → hw = 0.1). 8 corners:

    A =(cx-hw,y0,cz-hw) B =(cx+hw,y0,cz-hw) C =(cx+hw,y0,cz+hw) D =(cx-hw,y0,cz+hw)
    A'=(cx-hw,y1,cz-hw) B'=(cx+hw,y1,cz-hw) C'=(cx+hw,y1,cz+hw) D'=(cx-hw,y1,cz+hw)

Four side quads (no caps; top is the build limit): `A B B' A'`, `B C C' B'`, `C D D' C'`, `D A A' D'` →
**16 vertices per beam**. Cull face OFF so winding never matters; draw a second, thinner core
(`hw' = hw·0.35`) for the beacon-hot centre → 32 vertices.

State: `GL_TEXTURE_2D` off, lighting/fog/alpha-test off, `GL_BLEND` on, `GL_DEPTH_TEST` per option,
`glDepthMask(false)` always (translucent geometry must not write depth), `glColor4f` per vertex.

Color: the wire value is a 24-bit RGB (`Color{int32 color}`, doc `0xFFAABB`). Unpack defensively:

    int v = color; int a = (v >>> 24);
    float r = ((v >> 16) & 0xFF)/255f, g = ((v >> 8) & 0xFF)/255f, b = (v & 0xFF)/255f;
    float alpha = (a != 0 ? a/255f : 1f) * renderAlpha;   // renderAlpha from the client option

Per-vertex vertical fade keeps the beacon look in one quad: `alpha(y0) = alpha`, `alpha(y1) = 0.35·alpha`
(interpolated by the fixed pipeline, free).

Blending choice (this is the sorting decision):

- **Additive** `glBlendFunc(GL_SRC_ALPHA, GL_ONE)` — a glow that never occludes, and because addition is
  commutative, overlapping beams are order-independent. Preferred for beams.
- **Standard** `(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA)` — requires back-to-front order (§5).

Depth:

- occluded beam (real beacon): `GL_DEPTH_TEST` on, `glDepthMask(false)`.
- through-blocks (`show_beam`-style option / Apollo beam doc "renders through blocks"): `GL_DEPTH_TEST`
  **off**, draw after all opaque geometry, sorted far→near so a nearer beam tints the farther one.
- camera inside the column (`hypot(cx-eyeX, cz-eyeZ) < hw + n`): clip each side quad against the near plane
  (§2) or skip the beam; never let a quad straddle the eye.

## 4. Boxes and borders (12-edge line list)

Corner indexing (bit i = X, j = Y, k = Z, 0 = min, 1 = max):

    c0=(x0,y0,z0) c1=(x1,y0,z0) c2=(x1,y0,z1) c3=(x0,y0,z1)
    c4=(x0,y1,z0) c5=(x1,y1,z0) c6=(x1,y1,z1) c7=(x0,y1,z1)

Exact edge list, 12 edges / 24 vertices:

    bottom  c0-c1  c1-c2  c2-c3  c3-c0
    top     c4-c5  c5-c6  c6-c7  c7-c4
    vertical c0-c4 c1-c5  c2-c6  c3-c7
    static final int[] EDGE = {0,1, 1,2, 2,3, 3,0, 4,5, 5,6, 6,7, 7,4, 0,4, 1,5, 2,6, 3,7};

- **Waypoint `highlight_block`**: x0=x, y0=y, z0=z, x1=x+1, y1=y+1, z1=z+1, inflated by 0.002 on every axis to
  beat z-fighting with the block faces. Color = waypoint color, alpha 1. Line width =
  `highlight_block_line_width` clamped to [1, 4].
- **Border** (`Cuboid2D`): x0=min_x, x1=max_x, z0=min_z, z1=max_z (swap if min > max), y0=0, y1=256. Optional
  local slab `y0=floor(eyeY)-32, y1=floor(eyeY)+32` when the full-height edges are visually useless.
  `duration_ticks` is the shrink/expand animation speed, not a lifetime; `cancel_entry/exit` are movement
  rules, not rendering. Optional 4 wall quads (`16` vertices) at alpha ≈0.08 to read the region as a volume.

Drawing without a DisplayList per frame: immediate mode over the static edge template is 24 `glVertex3f`
calls per box; 8 borders + 64 highlights = 1728 calls, well under any threshold. If you ever cache, cache
**one** list keyed by the whole waypoint-set revision and delete it on resource reload; never one list per
waypoint per frame. `glLineWidth` must be called outside `glBegin`; many drivers clamp it to 1.0, so for a
guaranteed thick outline draw each edge as two camera-facing quads (4 vertices each) instead.

State: texture off, blend on, depth test on, depth mask on (lines are effectively opaque), lighting off.

## 5. Labels, team markers, distances, sorting

**Anchor and projection.** Waypoint anchor = `(x+0.5, y+1.0, z+0.5)` (top face of the block, clears the box);
team marker anchor = `(loc.x, loc.y + 2.2, loc.z)` (above the head). Project with §1–2 to `(px, py)`, skip if
`depth < n`.

**2D pass.** After the 3D geometry, still inside the state save: push `GL_PROJECTION`, `glLoadIdentity`,
`glOrtho(0, W, H, 0, 1000, 3000)`; push `GL_MODELVIEW`, `glLoadIdentity`, `glTranslatef(0, 0, -2000)`
(same shape as `bfk.j()` and `OjbsHelper`'s HUD). Depth test off, texture on (FontRenderer binds its own).
Draw `mc.k.a(text, x, y, argb)` **outside** any `glBegin/glEnd`, then pop both matrices.

**Placement.** `w = mc.k.a(text)` (pixel width), `fh = mc.k.a` (font height, 9 with shadow).
`x = round(px - w/2)`, `y = round(py) - fh - 3` for the label above the marker; distance line at
`y + fh`. Icon variant: `x = px + 5`, `y = py - fh/2`.

**Distance text.** `dist = sqrt(dx²+dy²+dz²)` from the **eye** (same origin as the projection), displayed as
`(int)Math.floor(dist) + "m"`, only when `style.show_distance` (local `renderConfig.showDistance`).
Color: label ARGB, distance dimmed (alpha ×0.75).

**Distance scaling.** `scale = style.label_scale > 0 ? clamp(style.label_scale, 0.25, 4) : 1`.
`avn` is an 8 px bitmap font, so non-integer scales blur; snap to `{0.5, 1, 2}` unless the style asks
otherwise. Apply with `glPushMatrix; glTranslatef(x,y,0); glScalef(s,s,1); draw at (0,0); glPopMatrix`.
Optional fade beyond 128 blocks: `alpha *= clamp(0, 1, (256 - dist)/128)`.

**Max label length.** Truncate when `mc.k.a(text) > 220` px or `text.length() > 32`: cut and append `"…"`
(measure again after the cut).

**Block → pixel offset.** A perpendicular world offset Δ at depth d is `Δ · H / (2·d·tanHalf)` pixels
(§2). Example: at d = 24.87, H = 720, fov = 82 → 16.65 px per block, so a label 1 block above the anchor
sits 16.65 px higher; an 8 px icon is `8·2·d·tanHalf/H` ≈ 0.48 blocks tall at that depth.

**Team markers** (`UpdateTeamMembersMessage`): project the anchor, draw a 2D diamond in GUI space
(`GL_QUADS`, 4 vertices, 6 px radius, `marker_color`), name label below with the same truncation, cap 16
members. No 3D geometry needed.

**Sorting.** Compute `d²` once per item from the eye. Insertion-sort `float[] key` + `int[] id` descending
(farthest first) for the translucent passes (beams, labels); boxes are opaque and need no order. No
`Collections.sort` (comparator + boxing allocations). Additive beams are order-independent but sorting keeps
output deterministic. Labels additionally go through a placed-rect list (max 64, AABB overlap reject) so
stacked waypoints do not overdraw text.

## 6. Reference pass

```java
// Called from drawWorld()'s try block (matrices already set to the world frustum + camera).
// Owns every state it touches; never throws out.
static void renderWaypoints(ave mc, float pt, float fov, int W, int H,
        double eyeX, double eyeY, double eyeZ, float yawDeg, float pitchDeg) {
    if (mc == null || mc.f == null || mc.k == null) return;          // world / font null
    if (W <= 0 || H <= 0) return;
    if (!(fov > 1.0f && fov < 179.0f)) fov = 70.0f;                  // zero / NaN FOV
    double tanHalf = Math.tan(Math.toRadians(fov) * 0.5);
    if (!(tanHalf > 1.0e-4)) return;
    double aspect = (double) W / (double) H;
    int count = collectVisibleWaypoints(eyeX, eyeY, eyeZ, yawDeg, pitchDeg, tanHalf, aspect);
    if (count == 0) return;
    sortFarFirst(count);

    if (intBuf == null) { intBuf = BufferUtils.createIntBuffer(4); floatBuf = BufferUtils.createFloatBuffer(16); }
    intBuf.clear(); GL11.glGetInteger(GL11.GL_MATRIX_MODE, intBuf); int prevMode = intBuf.get(0);
    intBuf.clear(); GL11.glGetInteger(GL11.GL_TEXTURE_BINDING_2D, intBuf); int prevTex = intBuf.get(0);
    intBuf.clear(); GL11.glGetInteger(GL11.GL_BLEND_SRC, intBuf); int prevSrc = intBuf.get(0);
    intBuf.clear(); GL11.glGetInteger(GL11.GL_BLEND_DST, intBuf); int prevDst = intBuf.get(0);
    intBuf.clear(); GL11.glGetInteger(GL11.GL_DEPTH_WRITEMASK, intBuf); boolean prevMask = intBuf.get(0) != 0;
    floatBuf.clear(); GL11.glGetFloat(GL11.GL_CURRENT_COLOR, floatBuf);
    float pr = floatBuf.get(0), pg = floatBuf.get(1), pb = floatBuf.get(2), pa = floatBuf.get(3);
    floatBuf.clear(); GL11.glGetFloat(GL11.GL_LINE_WIDTH, floatBuf); float prevLW = floatBuf.get(0);
    boolean prevBlend = GL11.glIsEnabled(GL11.GL_BLEND),      prevDepth = GL11.glIsEnabled(GL11.GL_DEPTH_TEST);
    boolean prevLight = GL11.glIsEnabled(GL11.GL_LIGHTING),   prevFog   = GL11.glIsEnabled(GL11.GL_FOG);
    boolean prevAlpha = GL11.glIsEnabled(GL11.GL_ALPHA_TEST), prevCull  = GL11.glIsEnabled(GL11.GL_CULL_FACE);
    boolean prevTex2D = GL11.glIsEnabled(GL11.GL_TEXTURE_2D);
    GL11.glMatrixMode(GL11.GL_MODELVIEW);
    GL11.glPushMatrix();
    try {
        GL11.glDisable(GL11.GL_LIGHTING); GL11.glDisable(GL11.GL_FOG);
        GL11.glDisable(GL11.GL_ALPHA_TEST); GL11.glDisable(GL11.GL_CULL_FACE);
        GL11.glDisable(GL11.GL_TEXTURE_2D);
        GL11.glEnable(GL11.GL_BLEND);
        GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE);        // additive beams
        GL11.glDepthMask(false);
        // --- translucent beams, far -> near
        GL11.glDisable(GL11.GL_DEPTH_TEST);                     // through-blocks option
        for (int i = 0; i < count; i++) if (itemKind[i] == BEAM) drawBeam(i);
        // --- boxes / borders, opaque lines, depth on
        GL11.glEnable(GL11.GL_DEPTH_TEST); GL11.glDepthMask(true);
        GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE_MINUS_SRC_ALPHA);
        GL11.glLineWidth(1.0f);
        for (int i = 0; i < count; i++) {
            if (itemKind[i] == BORDER)     drawBoxEdges(itemX0[i], 0, itemZ0[i], itemX1[i], 256, itemZ1[i], itemColor[i]);
            if (itemKind[i] == HIGHLIGHT)  drawBoxEdges(itemX0[i], itemY0[i], itemZ0[i], itemX1[i], itemY1[i], itemZ1[i], itemColor[i]);
        }
        // --- labels, 2D, far -> near, collision-rejected
        GL11.glMatrixMode(GL11.GL_PROJECTION); GL11.glPushMatrix(); GL11.glLoadIdentity();
        GL11.glOrtho(0, W, H, 0, 1000, 3000);
        GL11.glMatrixMode(GL11.GL_MODELVIEW); GL11.glPushMatrix(); GL11.glLoadIdentity();
        GL11.glTranslatef(0, 0, -2000);
        try {
            GL11.glDisable(GL11.GL_DEPTH_TEST); GL11.glEnable(GL11.GL_TEXTURE_2D);
            GL11.glColor4f(1, 1, 1, 1);
            int placed = 0;
            for (int i = 0; i < count && placed < MAX_LABELS; i++) {
                if (itemKind[i] != LABEL && itemKind[i] != TEAM) continue;
                placed += drawLabel(mc.k, i);
            }
        } finally {                                            // never leak a matrix on exception
            GL11.glMatrixMode(GL11.GL_PROJECTION); GL11.glPopMatrix();
            GL11.glMatrixMode(GL11.GL_MODELVIEW);  GL11.glPopMatrix();
        }
    } finally {
        GL11.glMatrixMode(GL11.GL_MODELVIEW); GL11.glPopMatrix();
        GL11.glMatrixMode(prevMode);
        restoreEnabled(GL11.GL_BLEND, prevBlend);   restoreEnabled(GL11.GL_DEPTH_TEST, prevDepth);
        restoreEnabled(GL11.GL_LIGHTING, prevLight);restoreEnabled(GL11.GL_FOG, prevFog);
        restoreEnabled(GL11.GL_ALPHA_TEST, prevAlpha); restoreEnabled(GL11.GL_CULL_FACE, prevCull);
        restoreEnabled(GL11.GL_TEXTURE_2D, prevTex2D);
        GL11.glDepthMask(prevMask);
        GL11.glLineWidth(prevLW);
        GL11.glBlendFunc(prevSrc, prevDst);
        GL11.glColor4f(pr, pg, pb, pa);
        GL11.glBindTexture(GL11.GL_TEXTURE_2D, prevTex);
    }
}
```

`drawBeam(i)` emits the 4 side quads (16 vertices) with per-vertex `glColor4f`; `drawBoxEdges` loops the
12-edge template; `drawLabel` projects (already cached in `screenX/Y/depth` by `collect…`) and returns
0/1 for the collision list. Every loop is bounded by the caps below.

### Failure table

| condition | detection | handling |
|---|---|---|
| world null / not in world | `mc.f == null` | return before any GL |
| display size 0 | `W <= 0 || H <= 0` | return |
| FOV 0 / NaN / ≥180 | `!(fov>1 && fov<179)` | fallback 70, then clamp; `tanHalf < 1e-4` → return |
| waypoint coord NaN/Inf | `Double.isNaN/isInfinite` on x,y,z | skip that waypoint |
| behind camera | `depth < n` | skip; near-plane clip for beams; edge chevron for icons |
| waypoint in another dimension/world | `BlockLocation.world` ≠ current world, or `dimension` ≠ `mc.f` provider id | skip (preferred: filter in Rust, pass only visible) |
| block Y outside world | `y < 0 || y >= 256` | draw the box, skip the beam |
| border span absurd | `|max-min| > 512` or non-finite | clamp to `eye ± 256` or skip |
| label too wide | `fr.a(text) > 220` | truncate to 32 chars + `"…"` |
| font null | `mc.k == null` | skip labels, keep 3D |
| GL/Java error mid-pass | `try/finally` + outer catch | pop matrices, restore state, count toward `MAX_ERRORS` |

## 7. Perf budget and caps

Per-frame vertex counts at the requested load (64 waypoints + 8 borders + 64 beams):

| element | vertices each | count | total |
|---|---|---|---|
| beam outer (4 quads) | 16 | 64 | 1,024 |
| beam core (optional) | 16 | 64 | 1,024 |
| border edges (12 lines) | 24 | 8 | 192 |
| border wall quads (optional) | 16 | 8 | 128 |
| waypoint highlight box | 24 | 64 | 1,536 |
| label glyphs (`avn`, ~16 chars, shadow ×2) | 4 | 64 × 16 | ~8,192 |
| team diamonds | 4 | 16 | 64 |

Total 3D immediate-mode ≈ **2,900 vertices** (≈1,450 triangles) plus ≈8k glyph vertices: nothing for GL 1.1.
The real cost is Java-side per-item math (128 × ~30 flops), text tessellation, and state changes; budget
< 0.3 ms on the render thread, zero allocations per frame (preallocated arrays, `StringBuilder` for the
distance text).

Enforced caps: `MAX_BEAMS 64`, `MAX_BORDERS 8`, `MAX_WAYPOINTS 128`, `MAX_LABELS 64`, `MAX_TEAM 16`,
`MAX_LABEL_CHARS 32`, `MAX_TEXT_PX 220`, `MAX_BEAM_HEIGHT 256`, `MAX_BORDER_SPAN 512`, `MAX_LINE_WIDTH 4`,
`MIN_DEPTH 0.05`, `MAX_DEPTH 512`, sort list ≤ 256. Frustum-cull on the CPU before building any geometry;
never let the GL work grow with the number of waypoints in the store, only with what is on screen.
