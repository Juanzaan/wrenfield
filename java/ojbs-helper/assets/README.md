# Helper assets

`lunar-gui/` holds in-game GUI textures extracted from a local Lunar Client install
(`lunar.jar` / `lunar-lang.jar` under `%USERPROFILE%\.lunarclient`) purely as a visual
reference for rebuilding `OjbsScreen`'s menu grammar.

**These are Lunar-derived, local-only placeholders. They must be replaced with original
art before any public distribution or open-sourcing of this project.** They are not loaded
by `OjbsScreen` at runtime: the screen draws its Lunar-style layout with `avp` rects and
`avn` text only, using the palette sampled from these files (documented at the top of the
colour block in `src/OjbsScreen.java`).

Layout of `lunar-gui/` mirrors Lunar's resource paths below `assets/lunar/`:

- `ui/` - panel and widget masks (`r_rect-*`, `widgets-*`, `checkbox-*`, circles, arrows)
- `ui/setting/` - settings category icons
- `ui/components/` - hue/alpha selector strips
- `icons/` - close, search, keybind, sort, profile and settings glyphs
- `apollo/` - circular button masks
- `shaders/post/menu_blur.glsl` - Lunar's menu blur shader (reference for the backdrop)
