# 52 - Lunar mod-menu loader recipe + UI implementation spec

Read-only research. Inputs: `%TEMP%\lunar-re` (19,499 class files from the installed
`lunar.jar`), the Lunar install at `%USERPROFILE%\.lunarclient`, the surviving harness at
`%TEMP%\lunar-menu-spike` (copied to `%TEMP%\swarm\menu\spike` and re-run), and fresh
Vineflower output in `%TEMP%\swarm\menu\vf` (menu package) and `vf-widgets` (option widgets).
Prior docs 12/13/21/28/30/35/42/46/47 were read first. No repo code or existing doc was modified.

Tags: **[LOCAL]** = read from the artifact or observed running in this session;
**[INFERRED]** = deduced from bytecode shape or call sites, not observed. Obfuscated names are
quoted as-is.

Roots (all `com.moonsworth.lunar.client.bhpewoijxhvutg.qzccivjzzflgzg.`):
`sexwudjluyhhpl` (screen), `vahllbxkllsmdw.fjhwqdwpadgqzi` (root), `...rdlpmogbrpgzma` (mods tab),
`...ipmwnevqkatseb` (detail), `...gylxqrnwptrvra` (settings tab), `hblryuzrcuopez.ifirnvugklvfem`
(HUD editor).

---

## 1. Loader recipe

### 1.1 Exact classpath [LOCAL]

All jars exist on this machine. Lunar artifacts (`%USERPROFILE%\.lunarclient\offline\multiver\`):

| Jar | Bytes | Why |
|---|---:|---|
| `lunar.jar` | 70,850,623 | all 19,499 Lunar classes + `assets/lunar/**` |
| `genesis-0.1.0-SNAPSHOT-all.jar` | 12,032,548 | `...dfnxgqdagtcvby.inbrlcbzrsvdpb` and the multiver bridge |
| `common-0.1.0-SNAPSHOT-all-nomappings.jar` | 80,289 | Apollo/common support |
| `legacy-0.1.0-SNAPSHOT-all-nomappings.jar` | 33,478,724 | legacy 1.8.9 bridge classes |
| `lunar-lang.jar` | 3,732,659 | `lang/lunar/*.json` (en_US has every menu string) |
| `lunar-platform-mappings-v1_8.jar` | 17,748,600 | 1.8.9 platform mappings |
| `optifine-0.1.0-SNAPSHOT-all.jar` | 93,438 | OptiFine bridge |
| `OptiFine_v1_8.jar` | 2,584,186 | OptiFine 1.8.9 |

Third-party and game jars come from the recon tree
`%TEMP%\opencode\lc-recon\Lopesnextgen__LunarClient\libs\vanilla\`:

`1.8.9.jar`; `joml-1.10.5` (`Vector3ic`); `fastutil-8.5.12` (`Int2IntMap`);
`netty-all-4.0.23.Final` (`ByteBuf`); `guava-17.0`; `gson-2.2.4`; `authlib-1.5.21`;
`lwjgl-2.9.4-nightly-20150209` + `lwjgl_util` + `jinput-2.0.5` + `jutils-1.0.0`;
`commons-lang3-3.3.2`; `commons-io-2.4`; `log4j-api/core-2.22.1`.

Runtime: **Java 17** [LOCAL] — the menu roots are class-file major 61 and the install ships
`jre\...\zulu17.70.201-ca-jre17.0.21.1-win_x64`. The harness was compiled with JDK 21
(`--release 8`) and runs on both 21 and Zulu 17; a Java 8 JVM dies with
`UnsupportedClassVersionError` on the first Lunar class.

Resources on the classpath: `lunarBuildData.txt` (in `lunar.jar`), `assets/lunar/**`
(textures), `lang/lunar/en_US.json` (from `lunar-lang.jar`). No resource pack of ours is needed
beyond those.

### 1.2 Class names, constructors, descriptors [LOCAL `javap -s`]

| Class | Member | Descriptor |
|---|---|---|
| `...qzccivjzzflgzg.sexwudjluyhhpl` | ctor | `(Lcom/moonsworth/lunar/dqzijtbjmcqnnv/kqsgbmqrcnszsl/rkpqyrmmjgnvwb/unvfyvqjemomyl;)V` |
| | ctor + reason | `(L.../unvfyvqjemomyl;Lcom/moonsworth/lunar/client/fezrnkshcocqyz/sxfhddqftyswiu/jfkrvxvhvxfjnp$cjjxjbcfxowpyd;)V` |
| | `xjmcpodcmcqnze` | `()Ljava/util/List;` (protected) |
| | `init` | `()V` |
| | `qbjgtpkisdtuij` | `()L.../vahllbxkllsmdw/fjhwqdwpadgqzi;` |
| | `uwtazfputtkcom` | `()L.../unvfyvqjemomyl;` |
| | `ptybglrnpouuqu` | `()L.../jfkrvxvhvxfjnp$cjjxjbcfxowpyd;` |
| | `getLanguagePath` | `()Ljava/lang/String;` -> `gui.settings` |
| | `close`, `update`, `kslxwdgpttripu`, `refvwliyviyygg`, `goodcbxdxgkoek`, `teypbkfwkoocug` | see §3.1 |
| `...vahllbxkllsmdw.fjhwqdwpadgqzi` | ctor | `(L.../sexwudjluyhhpl;Lcom/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/jukwqtmphkkkou;)V` |
| | `pdtascpqsxosir` | `(FFFF)V` |
| | `wfvqqugcswpwpd` | `(L.../nizdlfnttqxnlg;L.../jwrfjzbrxnwvrj;Z)V` |
| `...vahllbxkllsmdw.rdlpmogbrpgzma` | ctor | `(Lcom/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/jukwqtmphkkkou;)V` |
| `...vahllbxkllsmdw.ipmwnevqkatseb` | ctor | `(L.../fjhwqdwpadgqzi;Lcom/moonsworth/lunar/client/szqtukmelnhzeu/wlqmpowqqreyyo;)V` |
| `...vahllbxkllsmdw.gylxqrnwptrvra` | ctor | `(Lcom/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/jukwqtmphkkkou;)V` |

The screen constructor takes the **current-screen bridge** `unvfyvqjemomyl` and returns a
`GuiScreen`-equivalent (`zgwgfzqpddrsea` chain, no vanilla superclass). The optional second
argument is the open reason enum (`jfkrvxvhvxfjnp$cjjxjbcfxowpyd.MOD_MENU_KEYBIND` is the value
the game uses for the mod-menu keybind). The screen owns the root widget and nothing else.

### 1.3 Static initializers and init sequence [LOCAL]

1. Load `sexwudjluyhhpl` (no init). Its superclass chain is
   `zgwgfzqpddrsea -> guqxwzteavxnzn -> dvrqlycmoiurbq -> java.lang.Object`; the static init of
   `dvrqlycmoiurbq` reaches the resource-location factory `fqdfmzespimhyp.kdsbczjknknprn` and the
   manager registry.
2. `new sexwudjluyhhpl(bridge, reason)`:
   - stores bridge and reason,
   - `dwmgjwxdjpuftx = new xirksnkedtrrum(5000L); start()` (a 5 s animation ticker),
3. `init()` (called by the game after setting the screen): lays the root out at
   `(screenW-492)/2, (screenH-303)/2, 492, 303`.
4. First `initGui`/display triggers `xjmcpodcmcqnze()`: builds the root
   `fjhwqdwpadgqzi(this, null)`, whose constructor builds the mods/settings/staff tabs, the tab
   buttons, the profile rail rows and the footer buttons, and reads the manager registry.
5. `bridge$displayScreen(screen)` shows it. `close()` saves `mods.json` when the active tab is
   the mods tab, then closes the root; the root's `close()` disables the menu keybind gate and
   calls `fahpcbegjwhcpj.uzgmdvedemlzrd().sqrmsirxjaugxx(false)`.

In the real game, managers and bridge are already wired, so no stubbing is needed; in a
standalone harness the three services from doc 47 §2 must be seeded (resource locations, manager
registry map, Minecraft bridge) plus collection/enum filling.

### 1.4 Assets and lang required [LOCAL]

Textures referenced by the menu classes, all present under `assets/lunar/` in `lunar.jar`:
`icons/pencil-64.png`, `icons/exit-17x17.png`, `icons/mainmenu/exit-17x17.png`,
`icons/mainmenu/cog-20x20.png`, `icons/exit-17x17-small.png`, `icons/keybind-24x24.png`,
`icons/reset-position-24x24.png`, `icons/reset-settings-24x24.png`,
`icons/settings/arrow-left-32x32.png`, `icons/assets/magnifying-glass-12x12.png`,
`ui/components/hue_selector.png`, `ui/components/alpha_selector.png`.

Lang keys used by the menu (all present in `lang/lunar/en_US.json`): `gui.settings*`, `searchPlaceholder`,
`editHudLayout` ("EDIT HUD LAYOUT"), `saveNewProfile`, `importProfile`, `profileSharingMenu`,
`resetPosition`, `resetToDefaults`, `toggleKeybind` + `toggleKeybindTooltip*`, `toggleKeybindClash`,
`originalAuthors`, `infoAlphaSupport`, `new`, `profileListFull`, `shortcutsMovement`,
`moveWithPrecision`.

---

## 2. Runnable spike

### 2.1 What was run [LOCAL]

The harness from doc 47 survives at `%TEMP%\lunar-menu-spike` and was copied to
`%TEMP%\swarm\menu\spike` (its `run.ps1` rewritten to that path). Exact command:

```powershell
powershell -ExecutionPolicy Bypass -File "$env:TEMP\swarm\menu\spike\run.ps1"
# expands to:
# javac --release 8 -Xlint:-options -d out src\MenuSpike.java
# java -cp out MenuSpike <classes; joml; fastutil; netty; guava; authlib; gson; 1.8.9.jar;
#   lwjgl; lwjgl_util; jinput; jutils; commons-lang3; commons-io; log4j-api; log4j-core;
#   genesis; common; lunar-lang>
```

### 2.2 Result [LOCAL]

```
LOADED (no init): ...qzccivjzzflgzg.sexwudjluyhhpl
  extends: ...jerkmdnjhrjkte.zgwgfzqpddrsea
STATIC INIT OK
BRIDGE STUB OK: jdk.proxy1.$Proxy2
REASON ENUM OK: MOD_MENU_KEYBIND
[LC] Loading ouhvuxxouywikl...
[LC] Loading srombggdcvsrrz...
[LC Lang] Couldn't get a valid language so we're setting it to ENGLISH.
STUB CTOR FALLBACK ...srombggdcvsrrz: java.lang.NullPointerException: Cannot invoke
  "...wkiqqxzioawaxcl.bridge$getLanguages()" because "...kewlwgzrxblseh.bridge$getLanguageManager()" is null
CTOR OK: ...sexwudjluyhhpl@45815ffc
CALL getWidth -> 0
CALL getHeight -> 0
CALL getLanguagePath -> gui.settings
CALL initGui -> ok
SET resolution -> width=854 height=0
CALL xjmcpodcmcqnze -> [...vahllbxkllsmdw.fjhwqdwpadgqzi@61ce23ac]
GENERATED STUBS (0)
```

The one remaining incomplete stub is the language manager (`srombggdcvsrrz`), exactly as doc 47
predicted; it did not block construction or `initGui`. `getHeight` is 0 because the stub GUI
scale is 0; the layout height is derived from the GUI-scale setting, not the `height` field
(doc 47 risk 7). Calling `xjmcpodcmcqnze()` before `initGui` fails with
`NoSuchMethodException` only because it is `protected` and the harness looked it up with
`getMethod`; after `initGui` the driver invoked it reflectively and got the root instance.

### 2.3 Verdict on pixels [LOCAL/INFERRED]

Class loading, construction, layout and `initGui` are **proven runnable**. Rendering
(`wfvqqugcswpwpd`, `teypbkfwkoocug`) was **not** run: it needs a current GL context, Lunar's
font registry and the texture/asset pack. A headless spike cannot produce pixels; a local LWJGL
2 context could, but that is a separate spike with a window and is not needed to prove the
loader path. [INFERRED] rendering will work only inside the game process where the GL context,
fonts and textures already exist.

---

## 3. UI implementation spec (what `OjbsScreen` lacks)

### 3.1 Screen host `sexwudjluyhhpl` [LOCAL]

```java
class sexwudjluyhhpl extends zgwgfzqpddrsea
    implements dndpfavewpbpel, lxsopkpxnzdbmp, shugdtiglbhntf {
  fjhwqdwpadgqzi root; xirksnkedtrrum ticker(5000L); final unvfyvqjemomyl bridge;
  @Nullable final jfkrvxvhvxfjnp.cjjxjbcfxowpyd reason;
  sexwudjluyhhpl(unvfyvqjemomyl) / (unvfyvqjemomyl, cjjxjbcfxowpyd)
  protected List<jukwqtmphkkkou> xjmcpodcmcqnze() { return ImmutableList.of(root = new fjhwqdwpadgqzi(this, null)); }
  void init() { root.layout(sw/2 - 246, sh/2 - 151.5, 492, 303); }
  void update() {}
  void teypbkfwkoocug(ctx, mouse) { if (world == null) post zpqewlibzfbwdw event; }
  void kslxwdgpttripu(mouse, button) { root.mouseClicked(...); blink cursor }
  void refvwliyviyygg(mouse, button) {}, void goodcbxdxgkoek(char, key) {}
  void close() { if (active tab is mods) modsJson.save(); root.close(); }
  String getLanguagePath() { return super + ".settings"; }
  static Optional<sexwudjluyhhpl> eefgpsubovkmxl() { current screen instanceof this }
}
```

### 3.2 Root `fjhwqdwpadgqzi` [LOCAL]

- Panel 492x303. Header 32. Tab strip y+8, tabs 16 high, width `font(text)+16`, 8 px gaps,
  centred. Close 16x16 at `(w-24, 8)`.
- Left profile rail 105 wide: list panel `(0, y+42, 105, h-70)` radius 8; footer panel
  `(0, y+h-66, 105, 38)` radius 8, or `y+h-80, 105, 52` when profile sharing is available.
- Profile rows: start `y+43`, pitch 16, row 14 high, full 105 width. Icon 8x8 at x+2 (label then
  x+12, else x+8), label drawn letter-spaced (`"A B C"`), pencil 8x8 at x+95 with hit
  `x+95..x+104` (both click and hover).
- Footer buttons: `editHudLayout` 88x11 at `(8, h-15.5)`; `saveNewProfile` 94x12 at `(5, h-46)`;
  `profileSharingMenu` 94x12 at `(5, h-60)`; `importProfile` 94x12 at `(5, h-74)`.
- Content region passed to the active tab: `(x+110, y+42.5, w-115, h-48)`.
- Tabs: `mods` (active by default), `settings`, `waypoints`, `staff` only when a staff mod is
  enabled. `waypoints` does not switch a Java page: its handler opens the WebOSR UI at
  `/navigator` (`yqrlxlrxzcvqku.jcrbsycjvbfgjr`) and marks tab 2 active.
- New-profile button caps at 8 (error toast `profileListFull`), clones the active profile and
  calls `screen.init()`; import and sharing delegate to `vcgpckbrrqrisb`.
- Profile click switches (`vcgpckbrrqrisb#izzkxeudczofbr`), closes any editing detail widget and
  re-inits the screen.

### 3.3 Mods tab `rdlpmogbrpgzma` [LOCAL]

- **Grid geometry.** Card `115 x 112` normal, `115 x 22` compact (`kbrjqhhtkeqlvm` constants
  `rjzohfrhrbbjmm=115`, `qrpzvblvgimygo=22`; `liydtmnolcswvu` `bmtgmcdnyjhezj=115`,
  `elifjhilufdbkk=112`). 3 columns, gap 8 both axes: `x = panelX + (115+8)*col`,
  `y = panelY + 22 + (h+8)*row`, `col = index%3`, `row = index/3`.
- **Top row**: category chips at y+1, 14 high, width `text+16`, 4 px gaps; sort icon 14x14 and
  layout icon 14x14 after the chips; search field 14 high, x after both icons, width to the
  right edge.
- **Chips**: `all` plus `ksgosktpkefgzu.gxtdosimowehvj()` = `new, hud, server, mechanic, dev`
  (`none` excluded). Single select; active fill `0x60A2A2A2`, inactive `0x20A2A2A2`.
- **Sort**: enum `epswbcyymxpcii = LAST_MODIFIED, ALPHABETICAL, CUSTOM`; left click = next,
  right = previous, list rebuilt immediately. `LAST_MODIFIED` = favourite desc, then
  `-lastModified` desc; `ALPHABETICAL` = favourite desc, then display name; `CUSTOM` = list
  order (drag order).
- **Search**: normalise with `flcfmicrtbjetk.qqbdhhaucprwhi`. Two passes: (1) name/description/id
  tokens prefix-match (`crpfbfrubuiwoh#ecjfauqsycpqmh`), (2) option names prefix-match
  (`#ddnyxrhprlphsi`) only when the "search options" setting is on. Dedupe by display name via
  `LinkedHashMap`; the filtered list is sorted by match order. No debounce.
- **Drag reorder**: only in `CUSTOM`, no category, no search. On press: record card and
  `mjcocqfqzjlxpv = now`; offset = card pos - mouse. After **350 ms** (`350L`) the card becomes
  the dragged card. It follows the mouse clamped to the panel; crossing another card swaps
  `panelIndex` live in both directions and saves the aggregate `mods.json`. On release the
  order is committed.
- **Scroll**: viewport `(x, y+20, w, h-20)`, scrollbar 4 wide at `x+w-6`. Thumb height
  `max(min(h*h/content, h), min(16, h/2))`; wheel accumulates and rounds in steps of 5
  (`cldpycywlhyyzf`); dragging the thumb jumps proportionally.
- Cards filtered out are still laid out at `x - width - 10` so they keep state but do not draw.

### 3.4 Detail pane `ipmwnevqkatseb` [LOCAL]

- Header 25 high (radius 8 top), body radius 12 bottom, divider at y+24. Back chevron 8x8 at
  `(x+7, y+4)` with hit `y+3..y+21, x<=25`; title at `(x+30, y+7)` (upper-cased, letter-spaced).
- Right icon row at y+6: reset defaults 14x14 at `x+w-22`; reset position at -18 (HUD mods only);
  keybind at -18; option search 100x14 left of them.
- Description block: wrapped at `width-12`, 8 px line pitch starting y+28.5; author lines
  `originalAuthors: a, b` after it; divider 1 px under the block.
- Option list starts y+27 plus description height. Rows full width by default; "half" options
  split into **two columns of w/2**; non-list options indented **15 px**; group headers not
  indented. Scrollbar 4 wide at `x+w-6`, y+27, height `h-40-desc`.
- Expanded colour options grow the scroll content (`height - 20` collapsed 14) and adjust the
  scrollbar on the next layout pass.

### 3.5 Settings tab `gylxqrnwptrvra` [LOCAL]

- Category rail from `gtdvhbkvwhuvpu` (GENERAL / PERFORMANCE / CONTROLS; GENERAL active by
  default), chips laid out like the mods chips at y+1.
- Option list is the 2-column layout from §3.4, sourced from
  `kvmcavphcxdgtk#xkrjjqfedpqkoe`'s `aiwnpaxkcvnqhk#jgxuxmqdoweheb` map.
- Search 100x14 at `(x+w-104, y+1)`; scrollbar `(x+w-6, y+20, 4, h-20)`.

### 3.6 Cards [LOCAL]

- Full card `liydtmnolcswvu` 115x112: rounded gradient fill `kasjkyykvwcxuw(542594903,
  1348953959)` then `0x20E2E2E2` (551740130) radius 6. Enable pill full width 20 high at
  `y+h-20`; gear row 20 high at `y+h-40`; star 11x11 at `(x+3,y+3)`; icon 26x26 centred at
  `y+h/2-40`; name centred at `y+h/2-3`.
- Compact row `kbrjqhhtkeqlvm` 115x22: icon 10x10 at `(x+6,y+6)`, name at x+20 (or x+6 when no
  icon) `ROBOTO_12_LIGHT` colour `0xFFB5B5B5` (-4868683), enable toggle 22x22 at right edge.
  Locked/override state draws a tooltip (`allowedModDescription` / `modpackAllowedModDescription`
  and the disallowed variants, upper-cased, 5 px radius `Integer.MIN_VALUE` background).
- Favourite star appears when hovered or already favourited; click toggles the per-mod
  `favorite` flag.

### 3.7 Palette, radii, fonts [LOCAL]

Palette as doc 42 §2.4 (panel `0x601E1E1E`/`0x401E1E1E`, border `0xB21A1818`, hairline
`0x20FFFFFF`, card fill `0x20E2E2E2`, option label `0xFFC1C0BE`, toggle on `0xAF29D67A` / off
`0xAFDE2152`, slider track `0xFF1A2323`, handle `0xFF4F94FC`, scrollbar track `0x203D3D3D`,
thumb `0x20E2E2E2` / hover `0x60E2E2E2`). Radii: panel outer 4, inner 3.25, border 5, header 5,
rail list/footer 8, profile row 5, tab/chip 4, card 6, compact 3, toggle 5/2.5, tooltip 4.
Fonts: `ROBOTO_18_LIGHT` labels, `ROBOTO_16_LIGHT` colour name, `ROBOTO_14_BOLD` slider value /
hue hex, `ROBOTO_13_MED` enum values / search, `ROBOTO_12_BOLD` toggle text,
`ROBOTO_12_LIGHT` tooltips / profile rows, `ROBOTO_10_BOLD` slider min/max.

### 3.8 Colour picker `kqtzwpaftqaocc` [LOCAL]

- Collapsed height 14, expanded **80**. Header: name `ROBOTO_16_LIGHT` at `(x, y+1.5)` colour
  -4079426; hex `#AARRGGBB` right-aligned at `x+w-68`; swatch 10x10 at `x+w-84`; favourite 6x6 at
  `x+w-18` (only when non-default); reset 6x6 at `x+w-8`.
- Expanded panel: rounded box `(x, y+14, 112, h-20)` radius 4 fill 536870912.
- **SV square**: origin `(x+118, y+14)`, **114 x (h-20)**; the 114x60 image is generated from
  `Color.HSBtoRGB(hue, u, 1-v)` per pixel, cached per hue, uploaded as the dynamic texture
  `dynamic_hue_image_<optionId>` and deleted on close. Drag math:
  `u = (mouseX - svX) / (114 + offset - 2)`, `v = 1 - (mouseY - svY) / (h - 20 - 2)`, both clamped;
  sets saturation `u`, brightness `v`.
- **Hue column**: `(x+238+offset, y+14, 9, h-20)`; drag `v = (mouseY-(y+15))/(h-22)` clamped -> `setHue(v)`.
- **Alpha column**: `(x+252+offset, y+14, 9, h-20)`; marker at `1 - alpha/255`; drag computes
  `a = 1 - (mouseY-(y+15))/(h-22)` clamped and calls the alpha setter with the fraction.
- Separators 0.5 wide at `x+266, +295, +314` colour 547529378.
- **Swatch grid** (offset `min(0, width-338)`): 12 defaults in 6 rows x 2 cols at
  `x+271.5+offset, y+15+10*row` 8x8; 6 recent at `x+301`; up to 12 saved at `x+318.5`; each has a
  8x8 radius-4 backing 889192448. Recent deque cap 6; saved cap 12.
- **Hex field** 45x10 at `(x+w-68, y+2.5)`, max 8 chars, `[^0-9A-F]` stripped, upper-cased, pads
  with zeros, forces `FF` alpha when the option has no alpha support.
- Default swatch ints `cumghsodvcumng`: `-5636096, -43691, -22016, -171, -16733696, -11141291,
  -11141121, -16733526, -16777046, -11184641, -43521, -5635926, -1, -5592406` (14 values, 12
  shown in the grid loop).

### 3.9 Slider `vliztcnosjptts` [LOCAL]

Height 14, inset 4 px each side. Track `h/4` tall at vertical centre; handle `h/3`.
`pad = (width - trackW)/2`, `trackW = width - h/3*2`.
`t = (mouseX - x - pad)/trackW`; `t<=0.01` snaps to min, `t>=0.99` to max; else
`value = min + t*(max-min)`. Shift precision step
`10^floor(log10(max-min))/10`; values rounded to that step. Display interpolates from the
previous value over **500 ms**, then **250 ms**. Notches: integer range -> one tick per unit
(capped 20), sub-ticks when the option declares a step; notch alpha fades in at 40/255 per frame.
Handle fill animates to full 255 alpha on hover at 40 per frame both directions.
Multi-value variant `izfesurphgnqwq`: one 16x12 text field per value at 20 px pitch, plus an
"apply to all" label at the right that forwards the click to every value.

### 3.10 Keybind capture `mlhrzoylcrlewc` [LOCAL]

Chip at `(x + w - 12 - textWidth, y+2, textWidth, 12)`. Click arms capture (text `?`); Esc clears
to `KEY_NONE`; left click while armed clears; mouse buttons 2..5 map to `KEY_MOUSE(n+1)`.
Holding Shift/Ctrl/Alt records the modifier; on a normal key it builds
`fajrokncsieayj(alt, shift, ctrl, modifier, key)`. A clashing bind renders red (-2538942) vs
normal -4275267. Reset 8x8 at `(x+w-9, y+3)` when non-default.

---

## 4. HUD editor `ifirnvugklvfem` [LOCAL]

Constructor `(tdpauruvfvpdet screen, ctjuqoeopwvlck elementManager, odepvvyqsmwtnv panelIndexManager)`.

- **Anchors: 10, not 11.** `pvwphlfjzuztll` = `TOP_LEFT, TOP_CENTER, TOP_RIGHT, MIDDLE_LEFT,
  MIDDLE_CENTER, MIDDLE_RIGHT, BOTTOM_LEFT, BOTTOM_CENTER_L, BOTTOM_CENTER_R, BOTTOM_RIGHT`
  (doc 12 says 11; the enum has 10). `PAD = 2.0`, `BOTTOM_CENTER_REACH = 30.0`.
- **Origin math** (`anchorOriginX/Y`): x LEFT 2, CENTER `W/2-w/2`, RIGHT `W-w-2`,
  `BOTTOM_CENTER_L W/2-w+30`, `BOTTOM_CENTER_R W/2-30`; y TOP 2, MIDDLE `H/2-h/2`, BOTTOM `H-h-2`.
- **Scale pivot** (`scalePivotX/Y`): `origin - edgeRate*scale`, edgeRate ±2 / `-extent/2` /
  `-extent-2` / `30-extent` / `-30`.
- **Hit test**: reverse z-order, 8 px padding; hover outline + two 8x8 handles (gear = settings,
  X = hide).
- **Drag**: 3 px threshold (`gveybclacwdymy`); `Ctrl+LMB` toggles selection; a group drag moves
  every selected element; arrows nudge with key-repeat ramp (>10 frames, doubled after 20).
- **Snap**: element midpoint within **5.0** of an anchor line, or edge alignment within **2.0**;
  guides drawn live, model unsnapped until commit.
- **RMB reset**: release within **250 ms** of press with no movement resets to the closest
  anchor (sets offsets `(0,0)`, `(0,y)`, `(x,0)` depending on the anchor), with a 1000 ms fade
  animation for the guide lines.
- **Undo**: entries `{id, anchor, scale, x, y, enabled, stepId(timestamp)}`; `Ctrl+Z`/`Ctrl+Y`
  operate on all entries sharing the newest stepId (one drag = one step); history cap 50.
  `Ctrl+X` hides selected as one step. Scale drag rounds to 0.01 and clamps to the element min/max
  (`mlrchuglmitnky.brniyvfwsaebey`).
- **panelIndex**: on release, `odepvvyqsmwtnv#yqdeclsdmjulck(id)` re-sorts; arrow movement and
  anchor changes also re-sort.
- **Shortcut sheet** at bottom-left: 16 px title, one 12 px row per shortcut, `+` between two
  keys, arrow-key legend; drawn only while the editor is open.
- **Reconcile with research/12**: doc 12's anchor count is wrong (11 vs 10); everything else
  matches: Ctrl multi-select, grouped undo, RMB reset, panelIndex ordering, 0.01 scale rounding,
  5.0/2.0 snap thresholds, 3 px drag threshold, 2 px clamp padding, 8 px hit padding.

---

## 5. Patch plan for our repo

### 5.1 `crates/ojbs-launch`

- `src/launch.rs` (classpath assembly, ~line 211-229): append the Lunar multiver jars from the
  detected Lunar install and the third-party jars the multiver classpath needs (joml, fastutil,
  netty, guava, gson, authlib, lwjgl 2.9.4, log4j) before `join_paths`. Guard each with
  `Path::exists` so a non-Lunar install still launches.
- `src/jre.rs` / `src/version.rs` (Java selection): require Java 17+ for the multiver path; the
  Lunar install's own `jre\...\zulu17...` is the preferred runtime.
- `src/profile.rs` / `src/runtime.rs`: record the Lunar install root so the helper can read
  `offline/multiver/*` and `settings/game/*` without a second discovery pass.

### 5.2 `java/ojbs-helper`

- `src/ojbs/ingame/Boot.java`: extend `ByteLoader` with a `findClass` override that first
  delegates to the parent (Lunar's loader in-game) and only then defines from a configured
  Lunar directory; add `openLunarMenu(Object minecraft)` that resolves
  `sexwudjluyhhpl` through the parent, gets the bridge from `kewlwgzrxblseh
  .bridge$getCurrentScreen()`, constructs `(bridge, MOD_MENU_KEYBIND)` and calls `init()` +
  `bridge$displayScreen`. Fail soft with a `Throwable` catch and a disable counter, matching
  the existing `Boot` pattern.
- `src/OjbsHelper.java`: in `openMenu`, try `Boot.openLunarMenu(mc)` first; on failure fall
  back to the existing `OjbsScreen`.
- `src/OjbsScreen.java`: if we keep our own screen, port the gaps in build order from doc 42
  §6 - card grid + compact toggle + drag reorder, persisted favourites, category chips,
  2-column option rows with 15 px indent and per-option reset, multi-value slider with Shift
  precision/notches/smoothing/text edit, HSV picker (assets `ui/components/hue_selector.png`
  and `alpha_selector.png` are already in `assets/lunar-gui/`), multi-modifier keybind capture,
  profile rail (cap 8), save-on-change coalescing with `.settings.lock` + atomic tmp+move.
- `build.ps1`: no change needed for the loader defines; new source files added to the compile
  list only if a new default-package class is introduced.

### 5.3 `crates/ojbs-agent`

- `src/transformer.rs` / `src/hooks.rs`: no new hook is strictly needed for the parent-delegation
  route. If we instead ship a directory loader, add a hook that captures Lunar's class loader
  (`kewlwgzrxblseh` is loaded before our agent's menu call) and pass it to the helper through
  the existing JNI entry point; never define a second copy of `com.moonsworth` classes.
- `src/lib.rs` / `src/render.rs`: if the menu is rendered by Lunar's own render path, the agent
  only needs the existing frame hook; do not add a second input path - route input through the
  bridge's screen methods.

Order: launch classpath -> JRE 17 -> parent-delegation loader -> UI parity. Rendering needs
the game's GL context; no headless pixel test is planned.

---

## 6. Limits

- Pixels were not captured; all visual claims are constants and layout math from bytecode.
- The spike ran with stubbed managers; the language manager remains the one incomplete stub.
- Names are per Lunar release; anchor on shapes (`gui.settings`, 492x303, the bridge interfaces)
  and fail soft when an obf name disappears.
- `lunar-platform-mappings-v1_8.jar` was on the classpath list for launch, not exercised by the
  menu spike.
