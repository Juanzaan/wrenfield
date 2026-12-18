---
name: minecraft-189-re
description: Reverse engineer Minecraft 1.8.9 (vanilla + OptiFine) for hooks and field access. Use when a task needs 1.8.9 obfuscated class/field names, MCP mappings, render-loop order, GL state, or OptiFine-specific behavior. Companion to lunar-deobf for Lunar Client work.
---

# Minecraft 1.8.9 RE

1.8.9 is obfuscated (`ave` = Minecraft, `bhc` = ActiveRenderInfo, ...). We have MCP
mappings locally so nothing has to be guessed.

## Local inputs

- Game jar: `%APPDATA%\.minecraft\versions\1.8.9\1.8.9.jar`
- LWJGL: `%APPDATA%\.minecraft\libraries\org\lwjgl\lwjgl\lwjgl\2.9.4-nightly-20150209\lwjgl-2.9.4-nightly-20150209.jar`
- MCP: `research/mcp/1.8.9/joined.srg`, `research/mcp/mcp_stable-22-1.8.9/{fields,methods,params}.csv`
- OptiFine: `OptiFine_v1_8.jar` (HD U M6 pre2) + patcher under the Lunar install (see `research/19-lunar-platform-mappings.md`)
- Docs: `research/02-render-ui-architecture.md` (class map, call order, projection), `research/25-render-pipeline-bible.md` (method-level call order + GL state + hook points)

## Resolve a name

```powershell
# obf -> MCP
Select-String -Path research\mcp\1.8.9\joined.srg -Pattern 'bhm/'
# MCP field name -> obf
Select-String -Path research\mcp\mcp_stable-22-1.8.9\fields.csv -Pattern '^field_70695_bV,'
```

## Verified map (keep this table current)

| Need | Fact |
|---|---|
| Minecraft instance | `ave.A()Lave;` |
| Display size (px) | `ave.d` width, `ave.e` height |
| World | `ave.f` (`bdb`, WorldClient) |
| Local player | `ave.h` (`bew` -> `wn` -> `pr` -> `pk`) |
| Current screen | `ave.m` (`axu`) |
| Font renderer | `ave.k` (`avn`) |
| Entity renderer | `ave.o` (`bfk`) |
| Settings / FOV | `ave.t` (`avh`), `avh.aI` float |
| Timer / partial ticks | private `ave.Y` (`avl`), `avl.c` |
| Net handler | `ave.u()` (`bcy`) |
| Player position | `pk.s/t/u` doubles (prev `p/q/r`) |
| Player motion | `pk.v/w/x` doubles |
| Player yaw/pitch | `pk.y` / `pk.z` |
| Camera feet | static `bhc.b/c/d` doubles (TileEntityRendererDispatcher) |
| Camera yaw/pitch | `auz.f` / `auz.g` (ActiveRenderInfo) |
| Eye height | `wn.bI()` float |
| ModelBiped | `bbj` |
| RenderPlayer | `bln` |
| RendererLivingEntity | `bjl` |
| RenderManager | `biu` |
| GuiIngame / GuiNewChat | `avo` / `avt` |
| ActiveRenderInfo | `auz` (yaw `f`, pitch-ish `g`) |
| TileEntityRendererDispatcher | `bhc` (camera x/y/z are its static `b/c/d`) |
| Held item | `wn.bZ()Lzx;`, name `zx.q()`, count `zx.b` |
| Scoreboard | `adm.Z()Lauo;`, objective `auo.a(1)`, title `auk.d()`, scores `auo.i(auk)` |
| Tab list | `bcy.d()` collection of `bdc`, profile `bdc.a()` |
| Sneaking | `pk.av()` |

## Hooks and render order

Read `research/25-render-pipeline-bible.md` before choosing a hook. Short version:
`ave.h()V` (updateDisplay) runs once per frame after world, HUD and current screen are
drawn and before `Display.update()`, so it is the safe place for overlays; drawing that
needs the world camera should hook `bfk` instead.

## OptiFine

- 1.8.9 OptiFine ships as ~1,050 xdelta patches over vanilla classes (`bfk` included), so
  OptiFine-patched classes are the real runtime classes under Lunar.
- Fast Render disables shaders and blocks HUD Caching; if a hook goes dark with Fast
  Render on, find the OptiFine replacement method rather than the vanilla one.
- `net/optifine/*` classes are on the classpath at runtime; grep for `Config.isFastRender()`.

## Rules

- Read-only jars; extract copies to `%TEMP%`.
- Cite class + method for every claim, tag `[LOCAL]` or `[INFERRED]`.
- Never paste decompiled Minecraft source into the repo; signatures and field facts only.
