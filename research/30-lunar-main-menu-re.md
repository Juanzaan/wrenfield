# 30 - Lunar main menu / pause menu reverse engineering (1.8.9)

Read-only research desk. No code, other docs or files touched; no commits.
Tag `[LOCAL]` = read from this machine, `[INFERRED]` = deduced, not directly observed.
Obfuscated Lunar names are written as-is with a role label, e.g. `qfzdsprmulbzlx` = main-menu browser host.

Sources read for this doc:
- `%USERPROFILE%\.lunarclient\offline\multiver\lunar.jar` (extracted class tree in `%TEMP%\lunar-re`)
- `...\legacy-0.1.0-SNAPSHOT-all-nomappings.jar` (`%TEMP%\lunar-legacy-re`; 4,734 classes, MCP-mapped MC names)
- `...\lunar-lang.jar` (`%TEMP%\lunar-lang\lang\lunar\en_US.json`)
- `%USERPROFILE%\.lunarclient\ui\3e187ab146bd641ff6863b1e70fb36ec329ae0d1\` - the shipped WebOSR UI bundle (`static\index.js` 4,536,670 B, `assets\index.css` 20,970 B)
- prior docs `research/16`, `research/21`, `research/24`; repo helper `java/ojbs-helper/src/{OjbsHelper,OjbsScreen}.java`, `src/ojbs/ingame/Boot.java`

Notation for eras: Lunar gates features on Minecraft version ids through `@eovileienemtnz(min/max)`; the legacy era is the `1835204608/1835204609` range (`v1_7`/`v1_8`), modern starts `1835204613` (`[LOCAL]` `vjvnnsijimzsze` annotations, `zdiohbwrigdpxt`).

---

## 1. Class map

### 1.1 Main menu shell (the in-game UI host)

| Class | Role | Evidence |
|---|---|---|
| `com.moonsworth.lunar.mainmenu.ui.qfzdsprmulbzlx` | **Main-menu browser host**: create/resize the embedded browser, blit its texture, forward mouse/scroll, route, theme panorama, cosmetic model. All static. | `[LOCAL]` decompiled; `#enjyhtuuggtzdv(II)`, `#jqxoaeqozcpfoe(II)`, `#iclhplgijdigxi(IIZI)`, `#wdrezkcyagkyib(IIII)`, `#jyqcwxybamiyhu(II)`, `#vqsopgauobprbr(String,String)`, `#uvkaguljmmagus()` |
| `com.moonsworth.lunar.mainmenu.ui.fnlssyvcnmjeyh` | **Provider registry + JS RPC bridge**. Registers every data provider, the 11 top-level JS callbacks, and the dirty-data pump. | `[LOCAL]` `#ywmddizibhalam(paxshppymnkzlg)`, `#duooicipzqpzbw()`, `#unpengdxobtkpc`, `#benqppqhkhqfro` |
| `...mainmenu.ui.kpljfigqpcepmo` | Provider SPI: `vjynljcianfney(builder)` for third-party providers; nested `fdflfrwcbghwlm` builder. | `[LOCAL]` javap |
| `...mainmenu.ui.gkcprvxxyozhrq` | `FunctionBus` for one named JS function (`invoke(PromiseJS, Browser, String, String[])`). | `[LOCAL]` decompiled |
| `...mainmenu.ui.leiqmogpgjkhnj` | `FunctionBus` over a provider object: reflects public methods by name to answer JS calls. | `[LOCAL]` `#kkmittwqhtdnds(Class)`, `#pigxitideeaczo` |
| `...mainmenu.provider.rwgqruwaqnxhho` | Route payload provider; `provide()` emits `{"isMainMenu": true}`. | `[LOCAL]` decompiled |

### 1.2 Vanilla hook points (legacy mixins)

| Class | Target / role | Evidence |
|---|---|---|
| `...mainmenu.legacy.mixin.client.gui.zdiohbwrigdpxt` | `GuiMainMenu`: panorama swap, panorama tick, open-URL redirect. | `[LOCAL]` `#lunar$swapVanillaPanorama`, `#lunar$tickLunarPanorama`, `#lunar$openWarningLink`, `#lunar$shouldUseLunarPanorama` |
| `...dqzijtbjmcqnnv...ioynvhtfviwdwz.wttmnlgjtjlttj` | `GuiMainMenu` invoker for `renderSkybox(IIF)`. | `[LOCAL]` `@Invoker("renderSkybox") void bridge$renderSkybox(int,int,float)` |
| `...ioynvhtfviwdwz.frwuxzhwcfjkzd` | `GuiMainMenu` implements `pgyinmnqqfqjwg` (menu bridge contract). | `[LOCAL]` `@Mixin({GuiMainMenu.class})` |
| `...legacy.lunar.goqgkrkhdumxca.ogzrwveqbcyuvq.wjvwqykdldbdul.snhkopgbrqotqf` | `GuiMainMenu#drawCenteredString` wrap: keeps the splash text colour. | `[LOCAL]` `#lunar$keepSplashColor` |
| `...core.legacy.mixin.client.gui.fmnknudvmnzwmv` | `GuiMainMenu#actionPerformed`: quit earlier. | `[LOCAL]` `#lunar$quitEarlier`, `#lunar$stopQuit` |
| `...core.legacy.mixin.client.gui.dvifryuoygnimf` | `GuiMultiplayer#actionPerformed`: return to main menu instead of the pause menu when no world is loaded. | `[LOCAL]` `#lunar$actionPerformed` |
| `...ioynvhtfviwdwz.vtwlttqpluqyhf` | `GuiIngameMenu` (pause): `bridge$exitToMainMenu()` clicks button 0. | `[LOCAL]` decompiled |
| `...legacy.lunar...sqbkepfmxyluub` | `Minecraft#<init>` tail: registers screens to blur, incl. `GuiIngameMenu`. | `[LOCAL]` `#lunar$blurMenus` |
| `...ioynvhtfviwdwz.vjvnnsijimzsze` | `@Mixin(Minecraft.class)` - the client bridge (`bridge$displayTitleScreen`, `bridge$displayScreen`, input, `session`). | `[LOCAL]` decompiled |

### 1.3 Data providers (`...client.ui.osr.ofrhfjxikaotcn.rcdsqcxfgdihkj.hucwpmgbymkvbq`)

| Provider key | Class | Emits |
|---|---|---|
| `accounts` | `ztehswvcwjomcb` | account list/session; strings `AddAccount`, `Auth failed: %s`, `Failed to sign in` |
| `alerts` | `eegtbjgqxtizqb` | alert cards, `dismiss(id)` |
| `blogPosts` | `pjhamfuoigbxda` | news posts; `open(id,url)` |
| `homeButtons` | `eretmucbnjhswd` | `buttons` array: singleplayer, multiplayer, discover, store |
| `homeNavigation` | `ctcvzqkequydww` | left nav button list + icons |
| `homeRadio` | `rndfrzbzkbwofh` | `currentSong`, `musicPlaying`, `volume` |
| `homeTheme` | `libxytmnxtgroc` | `main_menu.themes`: `id`, `name`, `splash`, `isSelected`, `additions`, `themes`, `theme`, `year`, `balloonHighscore` |
| `language` | `adgzzuftwmqedr` | locale |
| `metadata` | `feaxlfwspexwio` | `branch`, `fullGitHash`, `production`, `sentrySendErrors`, `minecraftVersionStr`, `minecraftVersion`, `version`, `scale`, `uiBranch`, `uiGitHash`, era (`modern`/`legacy`), `lunarInfo` |
| `route` | `rwgqruwaqnxhho` | `isMainMenu` |
| `socialMedia` | `qnzigcdbyruthc` | social links |
| `store` | `iglvjzftqepjcn` | store state; `https://store.lunarclient.com/`, `urlOpened` |

Streaming providers (pushed, not polled): `friends`, `friendsChat`, `assetsClient` (`fnlssyvcnmjeyh#flyznsfuicpgmt`) `[LOCAL]`.

### 1.4 Browser / render plumbing

`cssgtaryujgmwm` = WebOSR runtime facade (`url()`, browser wrapper, event sinks); `paxshppymnkzlg` = browser wrapper (`dodmymhquonyue(w,h,scale,Listener)`); `laqwrzvaqkukmg` = virtual `FileSystem` serving the UI bundle; `rgzwjsopxlbbvu` = GUI-scale helper; `jgvjufufbfwnfs` = panorama renderer; `povizmdrmipxwd` = 2D draw context; `qpasbndpcabich` = scaled screen dims; `fQdfmzespimhyp` = resource location. `[LOCAL]`

---

## 2. Layout

### 2.1 Where the pixels come from

`[LOCAL]` On 1.8.9 the main menu is **vanilla `GuiMainMenu` with Lunar's HTML UI rendered on top of it in a WebOSR browser surface**:

- Browser texture is blitted over the whole framebuffer at the native size: `ajgmnlrpxdxliq#rkxoasejjurhzv(tex, 0, 0, w, h, w, h)` from `qfzdsprmulbzlx#enjyhtuuggtzdv`; on resize `Browser#triggerResize(w,h)`.
- Mouse coordinates are converted to GUI space by dividing by the GUI scale: `qfzdsprmulbzlx#lxaymprbelngwo` -> `rgzwjsopxlbbvu#jijosnuxuhstuu()` / `#kyudnukasephkr`.
- Web engine iteration is throttled to one pass every **8 ms** (`i - phqrepyanpoest >= 8L`).
- The URL is `System.getProperty("lunar.mainmenu.url")`, else `cssgtaryujgmwm.url()`, else `about:blank` (`#uvkaguljmmagus`).

Background treatment: **panorama, not blur/particles** on the main menu. `zdiohbwrigdpxt#lunar$swapVanillaPanorama` wraps `GuiMainMenu#renderSkybox` and, when the theme setting says so, calls `jgvjufufbfwnfs#upmrrpyxypflng(povizmdrmipxwd#vyttibbnekrmnq(partialTicks), w, h, partialTicks)`; `#lunar$tickLunarPanorama` advances it from `GuiMainMenu#updateScreen`. Six faces per theme ship as `assets/lunar/backgrounds/<theme>/panorama_0..5.png` (59 PNGs, themes incl. `classic`, `christmas`, `japan`, `lunarlion`, `new_year`, `bedrock`). The theme provider swaps the current screen's panorama through `unvfyvqjemomyl#bridge$setPanorama(fqdfmzespimhyp)` with a retry cap of **600** ticks (`qfzdsprmulbzlx#pletvmbhmplevw`).

### 2.2 Widget order and content (from the providers)

`[LOCAL]` `homeButtons` (`eretmucbnjhswd`) adds, in this order:
`gui.components.singleplayer`, `gui.components.multiplayer`, `gui.components.discover`, `settings.labels.store`. Lang: `"singleplayer": "Singleplayer"`, `"multiplayer": "Multiplayer"`, `"store": "STORE"` (`en_US.json`).

`homeNavigation` (`ctcvzqkequydww`) adds, in order, with icon paths:
`btnMenu` (`icons/mainmenu/logo.svg`), `btnLocker` (`cosmetics.svg`), `btnSatellite`, `btnXboxFriends`, `btnOptions` (`cog.svg`), `btnLanguage` (`globe.svg`), `btnRealms` (`gem.svg`), `btnReplayViewer` (`replaymod.png`), `btnFlashback` (`flashback.png`), `btnFabricModMenu`/`btnForgeModMenu` (`modmenu.svg`, era-gated at int `1835204614`). `[LOCAL]`

Right column (`MZ1` in `static/index.js`): `flex; flex-direction: column; align-items: flex-end`, containing the radio card (title = current song, subtitle `Courtesy of Epidemic Sounds`, mute/skip, volume slider, optional santa hat) and the blog-post carousel (`duration: 5` s), then a footer line `Not affiliated with Mojang or Microsoft. Do not distribute!` at `fontSize: 16px`, colour `--colors-neutrals-space-alpha-8`, right aligned. `[LOCAL]`

### 2.3 Style tokens (`assets/index.css`, `[LOCAL]`)

- Fonts: `DMSans` (body, weights 100-900), `Panton` (display), `Minecraft`, `Roboto`, plus theme fonts (`Halloween`).
- Type scale: base `16px`, sm `14px`, xs `12px`; tokens `16/18/20/24/30/36/48/60/72px`.
- Palette (space neutrals): `space-1 #13141a`, `-2 #1a1b21`, `-3 #22232c`, `-4 #282a34`, `-5 #2f313b`, `-6 #383a44`, `-7 #464752`, `-8 #5e606c`, `-9 #6c6e7a`, `-10 #797b87`, `-11 #b1b3c0`, `-12 #edeef3`; window tint `rgba(19,20,26,.93)`.
- Accents: sky blue `#1fc7ff` (9), enchanted purple `#c345ff`, emerald `#00ff65`, redstone `#ff4d4f`, gold `#ffbd2e`.
- Radii: `2, 4, 6, 8, 10, 12, 14, 16, 20, 24, 28, 32, 36, 40, 48, 56, 64, full`.
- Scrollbar: 16 px track, thumb `space-alpha-3`, radius 16, 36 px min, hover `alpha-5`.
- `[INFERRED]` Button hover/active states come from the same token set (`--colors-theme-primary-background-hover` = `space-3`), and the exact per-button widths/paddings live in minified React style objects, which I did not enumerate. No hard-coded pixel constants for individual buttons were found in Java.

---

## 3. Pause menu / in-game menu

`[LOCAL]`
- The pause menu is **vanilla `GuiIngameMenu`**, not a Lunar replacement. Lunar patches it:
  - `GuiIngameMenu#<init>` blurs a set of screens: `GuiIngameMenu`, `GuiVideoSettings`, `GuiOptions`, `GuiScreenOptionsSounds`, `ScreenChatOptions`, `GuiCustomizeSkin`, and either `GuiStreamOptions`+`GuiAchievements` (old) or `GuiScreenAdvancements` (`sqbkepfmxyluub#lunar$blurMenus`).
  - `vtwlttqpluqyhf#bridge$exitToMainMenu()` invokes `actionPerformed(buttonList.get(0))`, i.e. the "Save and quit"-style exit path, via the Lunar screen bridge `epmaypkdanajxk`.
  - `GuiMultiplayer` returns to the main menu (parent screen nulled) when opened from the pause menu with no world (`dvifryuoygnimf#lunar$actionPerformed`).
- Pause screen appearance is user-configurable: lang keys `blurPauseToggle` = "Show Pause Screen Blur", `blurPauseBackground` = "Pause Screen Background Color".
- Apollo **Server Link** buttons are injected into the pause menu: `lnxexbehgmnywx extends omfzrcblxqmhyp` (`super("server_link", "Server Link")`) with options `ServerLinkModule.LEGACY_BUTTON_PLACEMENT` (default `NEW_ROW`) and `MODERN_BUTTON_PLACEMENT` (default `REPLACE_REPORT_BUGS`); `iwyhbjrfazqibi` is the `txkhntiqpjzupn` service that resolves them. `[LOCAL]`
- `[INFERRED]` The main menu and the pause menu share the same blur/panorama machinery; the pause menu has no HTML surface of its own in the legacy path (the WebOSR routes list `/home`, `/mods`, `/store`, `/server`, `/account-*` etc., no pause route).

---

## 4. Integration: Apollo, accounts, server list

- **Apollo** `[LOCAL]`: every subsystem resolves services through `rcbefujmxdxvps#qbhcigmjemlnlz(Class)`. The main menu uses it for general settings/theme (`kvmcavphcxdgtk`), the ServerLink module, and the cosmetic-model render (`mklrccjmcwvcqx#mdtksuikrjrpdh(drawContext, mouse)`). Server-driven overrides are ordinary option writes (`ModSettingModuleImpl#updateOptions`), so a server can change menu options the same way the UI does.
- **Accounts** `[LOCAL]`: the `accounts` provider (`ztehswvcwjomcb`) reads `ymdirrspcitexb` (account manager) and pushes `mmzxglvlbobojy.yqzzioqxzbpcvw` events; failures surface as `Auth failed: %s` / `Failed to sign in`. The session itself lives on `Minecraft.session`, which the `vjvnnsijimzsze` mixin shadows as `@Mutable @Final` and re-sets through `bridge$setSession`.
- **Server list** `[LOCAL]`: `Multiplayer` opens vanilla `GuiMultiplayer`; `Discover` is Lunar's own server discovery (`lunar_feature-servers`, `lunar_feature-server-discovery`, `lunar_lib-server-resolver` manifests in research/24). The menu reads the current server through `kewlwgzrxblseh#bridge$getCurrentServerData()` (vanilla `ServerData`).

---

## 5. What we'd replicate on 1.8.9

### 5.1 Hook points

| Hook | Why |
|---|---|
| `GuiMainMenu#drawScreen(IIF)` | Draw our shell after vanilla; suppress vanilla widgets. |
| `GuiMainMenu#initGui()` | Build our widget list instead of vanilla's. |
| `GuiMainMenu#updateScreen()` | Tick animations/panorama. |
| `GuiMainMenu#actionPerformed(GuiButton)` | Route our button ids (or bypass vanilla entirely). |
| `GuiMainMenu#renderSkybox(IIF)` | Wrap/replace with our panorama or a flat gradient. |
| `GuiIngameMenu#<init>` / `#actionPerformed` | Blur + extra buttons on the pause menu. |
| `Minecraft#runTick` / mouse+keyboard callbacks | Forward input to our shell, keep GUI-scale conversion in one place. |
| `Minecraft#displayGuiScreen` | Detect entering/leaving the main menu to start/stop the shell. |

`[LOCAL]` our helper already documents the 1.8.9 names it relies on: `axu` = `GuiScreen`, `ave` = `Minecraft`; `OjbsScreen` extends `axu` and is shown with `ave.a(axu)`. The `GuiMainMenu` notch name still needs dumping from `1.8.9.jar` (`[INFERRED]` it is a sibling of `axu` in the same package).

### 5.2 Data sources

Accounts (`ojbs-accounts`), server list (`servers.dat` + Lunar-style discover feed), news/blog posts (Apollo or HTTP), presence/friends, store link, theme assets (`assets/lunar/backgrounds/<theme>/panorama_0..5.png`, `assets/lunar/icons/`), language strings.

### 5.3 Ten-item build list, mapped to our helper

1. **`OjbsMainMenu` screen** (new `java/ojbs-helper/src/OjbsMainMenu.java`, extends `axu`): owns the widget tree, mirrors `OjbsScreen`'s never-throw contract and revision-based snapshot parsing.
2. **Layout model** in `OjbsMainMenu`: left icon rail, centre primary button stack, right info column (account, news, radio) - the same three regions Lunar's HTML uses.
3. **Widget kit**: rounded rects/9-slice from `java/ojbs-helper/assets/lunar-gui/ui` masks (`r_rect-120x120.png`, `r_rect-120x60.png`), hover/pressed from the token palette.
4. **Theme tokens** in `crates/ojbs-core` config: colours, radii, font sizes copied from §2.3 so the menu and mod menu share one palette.
5. **Background renderer**: panorama (6 faces) or gradient, drawn through `crates/ojbs-render`; optional blur for the pause menu.
6. **Provider bridge** in `OjbsHelper.java`: one method per data slice (`accounts`, `homeButtons`, `homeNavigation`, `blogPosts`, `homeRadio`, `homeTheme`, `metadata`), matching Lunar's names so payloads can be diffed.
7. **Account widget**: `ojbs-accounts` -> helper snapshot -> avatar, name, skin model; click opens the existing account UI.
8. **News/blog card**: title, body, image, carousel timer, `open(url)` through the existing browser open path.
9. **Server status / Discover**: ping the selected server, show MOTD/players/latency, "Discover" opens our server list screen instead of vanilla `GuiMultiplayer`.
10. **Pause overlay**: blur + Lunar-style buttons (Mods, Settings, Server Links) injected into `GuiIngameMenu`, with the same `exitToMainMenu` bridge path.

`[INFERRED]` Items 1-5 are pure helper work; 6-9 need a Rust-side feed (`crates/ojbs-agent`/`ojbs-core`); 10 reuses 3 and 4.

---

## 6. Evidence index

- Main menu host: `qfzdsprmulbzlx#enjyhtuuggtzdv`, `#jqxoaeqozcpfoe`, `#iclhplgijdigxi`, `#wdrezkcyagkyib`, `#jyqcwxybamiyhu`, `#pletvmbhmplevw`, `#uvkaguljmmagus`, `#vqsopgauobprbr`, `#gklcoooeaptupe` `[LOCAL]`
- Provider registry: `fnlssyvcnmjeyh#ywmddizibhalam`, `#duooicipzqpzbw`, `#iqimreznnxlyfo`, `#tqssfcpqqyyvsy`, `#fyzhahdmpjaklw` `[LOCAL]`
- Providers: `eretmucbnjhswd`, `ctcvzqkequydww`, `libxytmnxtgroc`, `rndfrzbzkbwofh`, `pjhamfuoigbxda`, `ztehswvcwjomcb`, `feaxlfwspexwio`, `rwgqruwaqnxhho` `[LOCAL]`
- Panorama: `zdiohbwrigdpxt#lunar$swapVanillaPanorama`, `#lunar$tickLunarPanorama`, `#lunar$shouldUseLunarPanorama`; `wttmnlgjtjlttj#bridge$renderSkybox` `[LOCAL]`
- Splash: `snhkopgbrqotqf#lunar$keepSplashColor` `[LOCAL]`
- Pause: `vtwlttqpluqyhf#bridge$exitToMainMenu`; `sqbkepfmxyluub#lunar$blurMenus`; `dvifryuoygnimf#lunar$actionPerformed`; `lnxexbehgmnywx`, `iwyhbjrfazqibi` `[LOCAL]`
- Assets/tokens: `assets/index.css` in `~/.lunarclient/ui/3e187ab1...`; `assets/lunar/backgrounds/**` in `lunar.jar` `[LOCAL]`
- Lang labels: `en_US.json` keys `singleplayer`, `multiplayer`, `store`, `blurPauseToggle`, `blurPauseBackground` `[LOCAL]`

Open threads: exact per-widget pixel geometry inside the minified React bundle; the panorama renderer's shader maths (`jgvjufufbfwnfs`); whether the modern path (`mainmenu/modern`) changes the widget set - its entrypoint is not present in this 1.8.9 build (`[LOCAL]` `mainmenu/` has only `provider/` and `ui/`).
