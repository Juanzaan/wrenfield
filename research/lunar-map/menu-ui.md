# Lunar corpus map - menu UI

Area: the Java-drawn menu stack. Corpus: `%TEMP%\lunar-re` (19,499 extracted
class files from lunar.jar 2.23.41; 19,465 unique classes indexed), pre-decompiled
source in `%TEMP%\lunar-full-src` (4,761 files), and the readable Reversal tree
`%TEMP%\swarm\web\Lunar-Client-Reversal` (2.22.35) for name matching. Prior dossiers
read first: research 13, 42, 52, 87, 97, 108.

## How the set was found

1. **Package skeleton.** The corpus index (every class with its super, interfaces and UTF-8
   constants) showed the UI module under `com/moonsworth/lunar/client/bhpewoijxhvutg/` -
   `qzccivjzzflgzg` (47: menu, HUD editor, minimap, cosmetics screens), `jerkmdnjhrjkte`
   (163: GuiWidget framework, option widgets, fonts, main menu, notifications) and 70
   support classes in sibling packages - plus the shared `com/moonsworth/lunar/client/ui/`
   package (42 non-OSR classes; the 217 `ui/osr` classes are the WebOSR UI and are out of
   this area).
2. **Needles.** `rg -a` over the class files and the decompiled tree for the area terms
   (GuiScreen, Button, Slider, ColorPicker, ModMenu, SettingsPage, Card, Chip, Dropdown,
   TextField), the menu lang keys (`gui.settings`, `searchPlaceholder`, `editHudLayout`,
   `toggleKeybind`, `applyToAll`, `clashesWith`, `dynamic_hue_image_`) and the icon paths.
3. **Chains, not names.** Obfuscation renames classes but not the package layout, so the
   area was closed by superclass/interface edges: `jukwqtmphkkkou` (GuiWidget),
   `acxpejxooarfcg` (its base implementation, 35 direct subclasses), `zgwgfzqpddrsea`
   (LcuiScreen), `onqgcrwiwomgxr` (page container), `wgzlycmwstkmau` (OptionWidget) and
   `gzexorphvgcbmi` (ClientOption interface, implemented through `gsyqlcjuwlsfny`).
4. **Cross-check.** Known obf names from the dossiers were resolved against the corpus and
   their roles re-read in the full-src tree; Reversal matches were only recorded when the
   readable class exists in the Reversal tree and shares the role/strings.

Confidence is marked [LOCAL] when read from the class declaration/constant pool/source in
this environment, [INFERRED] when deduced from a superclass or naming pattern only.
`high` = [LOCAL], `medium`/`low` = [INFERRED].

Counts: **341 classes mapped** - 95 high, 102 medium, 144 low. **0 fresh decompiles**: 226
classes were read from the existing `lunar-full-src` tree; no class needed a new
Vineflower run because headers and constant pools classified everything else.

Boundary: the option *model* package `muykmylajrcgzz` is a separate area; only the
ClientOption base, the option registry and the option types that widgets bind to are
listed here. `ui/osr` (WebOSR) is excluded. Nested/anonymous classes are listed with their
`$` suffix and get a low-confidence role when their own body carries no evidence.

## Classes

| obf class | role | evidence | Reversal match | conf |
|---|---|---|---|---|
| `com/moonsworth/lunar/client/bhpewoijxhvutg/agyhunptwpmisi` | Screen registry/bridge hub (extends tniyyjpzorocqt<viyeftxhtqjajc>) | extends tniyyjpzorocqt<viyeftxhtqjajc>; implements iqhqbbhellicit | - | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/ambxgbwmktoiiy/ihprdlpxbuanbj` | Settings-style screen with sections/descriptions and a submit button | extends zgwgfzqpddrsea; strings shortDescription/section/description/submit, back arrow, arrow-down | SettingsScreen | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/ambxgbwmktoiiy/ihprdlpxbuanbj$1` | Nested helper of ihprdlpxbuanbj | nested class; super zulnlxhglmgilh | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/ambxgbwmktoiiy/ihprdlpxbuanbj$2` | Nested helper of ihprdlpxbuanbj | nested class; super vkuniijbqhcvof | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/ambxgbwmktoiiy/ihprdlpxbuanbj$kbhysfrfhuooup` | Nested helper of ihprdlpxbuanbj | nested class; super Enum | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/aoguqwmhrespzu/tkdyjmmlwwoxkb` | Competitive disconnect popup (gui.apollo.competitiveDisconnect) | extends xgevecqwbyanyh; string gui.apollo.competitiveDisconnect | CompetitiveDisconnectScreen | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/ciacgtuzebhiou/eyfuwcdljxnstu` | UI data interface | interface | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/ciacgtuzebhiou/mjhyqrfkorthgr` | UI data holder with nested record | interface/record owner; nested record wwtzgbgaktrqlx | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/ciacgtuzebhiou/mjhyqrfkorthgr$wwtzgbgaktrqlx` | Nested helper of mjhyqrfkorthgr | nested class; super Record | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/ehuqvhoquryacd/nodypidvkpdryf` | Profile editor screen (icon picker, profile name, server label, save) | extends zgwgfzqpddrsea implements shugdtiglbhntf; strings icons/profiles/, profileName, lblServer, save; enum NONE/CLOCK/APPLE/HYPIXEL | ProfileEditorScreen | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/ehuqvhoquryacd/nodypidvkpdryf$1` | Nested helper of nodypidvkpdryf | nested class; super zulnlxhglmgilh | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/ehuqvhoquryacd/nodypidvkpdryf$2` | Nested helper of nodypidvkpdryf | nested class; super vkuniijbqhcvof | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/ehuqvhoquryacd/nodypidvkpdryf$owifvqtssoymzv` | Nested helper of nodypidvkpdryf | nested class; super Enum | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/epnrdmvmmxlclb/cgbbokbxwlpyiu` | UI service interface | interface | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/ezofsdowhlhgkk` | UI-scale policy helper for the mod menu | imports dvrqlycmoiurbq and mod-menu settings; picks scale OFF/MODS | - | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/ghejqccaawjpxk/edwghhbkpwfgzh` | Cosmetics/skin screen | extends zgwgfzqpddrsea | CosmeticsScreen | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/ghejqccaawjpxk/ktocozucjkvwgu` | Cosmetics browser widget (back/add, search, text editing) | extends acxpejxooarfcg implements wtfcqomvgtalgw; strings btnReturn, btnAddSkin, searchPlaceholder, cosmetics icons | CosmeticsBrowserWidget | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/hcnicsaffdqqpo/gdihafcmnkknxe` | Cosmetics preview screen | extends zgwgfzqpddrsea | CosmeticsScreen | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/hwkaxficuoyrqs/azclvnykshjxqx` | Notification manager/dispatcher (friend message sound, popups map) | implements nkduuhipfowbcr, otqoevakugofzj; strings sound/friend_message.ogg, notification:clear, popups. | NotificationManager | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/hwkaxficuoyrqs/azclvnykshjxqx$1` | Nested helper of azclvnykshjxqx | nested class; super LinkedHashMap | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/hwkaxficuoyrqs/bavsfniaeyfwgo` | Friend notification (uuid + friend name) | extends ubibqnplmvbgvd; strings uuid, friend | FriendNotification | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/hwkaxficuoyrqs/btbdwcvajziisz` | Friend notification variant (online/offline) | extends bavsfniaeyfwgo | FriendNotification variant | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/hwkaxficuoyrqs/ejuntiyszyxpjt` | Notification type enum | enum owner; used by ubibqnplmvbgvd type field | NotificationType | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/hwkaxficuoyrqs/fxguhomtoodxzn` | Notification popup variant | extends ubibqnplmvbgvd | Notification variant | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/hwkaxficuoyrqs/ipacxnqefwoafp` | Notification anchor enum (topLeft/bottomLeft/topRight/bottomRight) | enum implements zjwodbnplscerm; constants topLeft/bottomLeft/topRight/bottomRight | NotificationAnchor | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/hwkaxficuoyrqs/lhmpdufayulkbu` | Progress notification (percentage text) | extends ubibqnplmvbgvd; strings progress, % | ProgressNotification | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/hwkaxficuoyrqs/lroqyoaaklydnt` | Notification entry record (title, message, icon, action) | record; fields String/String/adqgroibudgrny/Runnable | - | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/hwkaxficuoyrqs/lvgbxxlsfwpsov` | Notification event listener (subscribes 'notification' bus) | implements jffkdndbsimhup; string notification | - | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/hwkaxficuoyrqs/mjxklcktwtmkco` | Notification data interface | interface; used by notification records | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/hwkaxficuoyrqs/ubibqnplmvbgvd` | Base notification popup (id/type/anchor/duration, fonts, title/message) | implements ruqozytktnspky; strings ROBOTO_14_LIGHT, ROBOTO_12_BOLD, id/type/anchor/durationMs/title/message | Notification base | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/hwkaxficuoyrqs/ubibqnplmvbgvd$cbkwbyymunaxmt` | Nested helper of ubibqnplmvbgvd | nested class; super Object | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/hwkaxficuoyrqs/ubibqnplmvbgvd$isttpypikslcao` | Nested helper of ubibqnplmvbgvd | nested class; super Object | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jafxuskdkojvuo/pwwvczjvnmylyf` | Native file dialog helper (AWT FileDialog with zenity/kdialog fallbacks) | strings zenity/kdialog/yad/qarma/matedialog; nested WindowAdapter | FileDialogBridge | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jafxuskdkojvuo/pwwvczjvnmylyf$1` | Nested helper of pwwvczjvnmylyf | nested class; super WindowAdapter | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/acxpejxooarfcg` | Base GuiWidget implementation (bounds, hover, press/click/release) | implements jukwqtmphkkkou, vggzhqcnimnagm; 35 direct subclasses | GuiWidget (base) | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/dmbrfmfgixkosj` | Sound picker option widget (expandable list of sounds + volume) | extends hvpobrxygnvhwr | SoundListOptionWidget | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/dsplnkhucshlpu` | Deferred keybind update service (conflict refresh) | strings ', '; method runDeferredKeyBindUpdates used by AutoService entries; dossier 42 profile switch | Keybind dispatcher helper | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/dsplnkhucshlpu$qisjocjgkvcyvb` | Nested helper of dsplnkhucshlpu | nested class; super Record | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/abdcdgimbzyobz` | Option widget interface over an option type | interface <T extends gzexorphvgcbmi<?>> extends jukwqtmphkkkou; dossier 108 | OptionWidget contract | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/asbpsqjxjkvtpt` | Day/night (sun/moon) toggle widget | extends wgzlycmwstkmau<wufoihhfnbgyvf>; strings sun-64/moon-64, ROBOTO_18_LIGHT | ToggleGroupWidget (day/night) | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/bgubaxclzxoard` | UI support class | super Object | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/bmnkzpvoehoikh` | Keybind option widget base (chip + capture/clear/clash) | extends wgzlycmwstkmau<T>; string clashesWith; parents mdeqcdkcmgtqip/mlhrzoylcrlewc/spxulthbbpqbxa | Keybind option widget base | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/bxzxujkgksuxei` | Option row with numeric/string value display and reset | extends wgzlycmwstkmau<xbypqowvbvnpmq>; strings ROBOTO_18_LIGHT/12_BOLD/10_BOLD, 1.7, Default | NumberOptionWidget variant | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/cbpislvyaiqrss` | Scrollable list container with scrollbar, wheel accumulator, thumb drag | extends acxpejxooarfcg; dossier 42/97 scrollbar geometry | DropdownWidget / ScrollContainer | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/cgzlzntgbawazr` | Enum option as left/right arrows with wrapping value | extends wgzlycmwstkmau<mptyhmccliabmt<T>>; strings arrow-left/right-18x18, resetToDefaults; dossier 42/108 | CyclingEnumOptionWidget | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/clctsmiopkwrkl` | Resource-pack carousel (left/right arrows, ellipsised value) | extends wgzlycmwstkmau<hkajgsnmrxghae>; arrow-left/right-18x18, '...' | Carousel option widget | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/ctnyvtcxkpcqtd` | Colour option variant with apply-to-all | extends kqtzwpaftqaocc; string applyToAll | ColorPickerOptionWidget variant | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/ddkjlnghsykuzl` | Checked checkbox widget (checked-14x14 icon) | extends acxpejxooarfcg; strings ROBOTO_13_MED, checked-14x14 | CheckboxWidget | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/dmshmdcrfoffcn` | Text-entry variant | extends vhjuopzkujussg; string ROBOTO_14_BOLD | MenuButtonWidget variant | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/ecksewrmckjmtr/euftjhpdupnjlb` | Custom sky resource-pack option (save/delete/vanilla description) | extends wgzlycmwstkmau<hkajgsnmrxghae>; strings customSkySave/DeleteConfirm/NoThumbnail/ResourcePackDescription | CustomSkyPackOptionWidget | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/ecksewrmckjmtr/iasgcicycwyyyh` | Moon phase enum (full_moon..waning_gibbous) with per-phase record | enum owner; constants full_moon/waning_gibbous/third_quarter/...; nested record x/y/z | MoonPhase enum | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/ecksewrmckjmtr/iasgcicycwyyyh$fikhfiigjipszb` | Nested helper of iasgcicycwyyyh | nested class; super Object | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/ecksewrmckjmtr/jozjkghvsdqvwj` | Custom sky settings option (preview time/ticks, folder/refresh icons) | extends wgzlycmwstkmau<gzexorphvgcbmi<Integer>>; strings customSkyPreviewTime, %02d:%02d, folder-24x24, refresh-16x16 | CustomSkyOptionWidget | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/emfcoekskfnhds` | UI support class | super Object | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/femfzvwhzexprq` | Number option row: slider + editable 16x12 value field + reset | extends wgzlycmwstkmau<gzexorphvgcbmi<T>> implements wtfcqomvgtalgw; strings [^0-9.], %.2f, ROBOTO_14_BOLD; dossier 108 section 4 | NumberOptionWidget | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/fwakppimtgootj` | Expandable boolean option row (on/off + children) | extends qthwbsbcloqqxd<xbypqowvbvnpmq> implements bgubaxclzxoard; strings on/off, arrow-right-18x18 | ExpandableListOptionWidget | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/gamvrdcltjbvgl` | Expandable list option row (down/right chevrons) | extends qthwbsbcloqqxd<fxmynhruaolgtw> implements bgubaxclzxoard; strings down-arrow/right-arrow-32x32, ROBOTO_12_BOLD | ExpandableListOptionWidget | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/ggkjdgmygtdzym` | Boolean option with apply-to-all | extends lmsagvaapngybn; string applyToAll, ROBOTO_12_BOLD | HoverInfoOptionWidget variant | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/htbyqeumlbobqz` | Searchable list option widget (search field, rows, play/folder icons) | extends wgzlycmwstkmau<cxjsbftrypfunq> implements wtfcqomvgtalgw; magnifier/play/folder/accept/warning icons | MultiSelectWidget | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/htbyqeumlbobqz$thkjigdrrjuivn` | Nested helper of htbyqeumlbobqz | nested class; super acxpejxooarfcg | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/htbyqeumlbobqz$vkxlsekiexqlpf` | Nested helper of htbyqeumlbobqz | nested class; super acxpejxooarfcg | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/hvpobrxygnvhwr` | Sound option widget base | extends acxpejxooarfcg; parent of dmbrfmfgixkosj | SoundListOptionWidget | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/ixjvstgapwsrxo/nfyycpefahicwm` | Clear/deny button widget | extends acxpejxooarfcg; string deny-16x16 | ClearButtonWidget | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/ixjvstgapwsrxo/xenxqulujmxjms` | Armor/equipment slot display option (helmet..boots, inv/hotbar/offhand prefixes) | extends wgzlycmwstkmau<berwvweoizffyj<String>>; strings helmet/chestplate/leggings/boots, inv:, hotbar:, offhand | EquipmentOptionWidget | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/izfesurphgnqwq` | Multi-value slider: N text fields at 20 px pitch + apply-to-all | extends femfzvwhzexprq<T>; strings applyToAll, ROBOTO_18_LIGHT; dossier 108 section 4.5 | MultiNumberOptionWidget | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/jdfrhmonplaxzl` | Device-select carousel (arrows, ellipsised value, no-device state) | extends wgzlycmwstkmau<xhplxvmxynmqhn<T>>; string No Device Selected; dossier 42 enum-of-objects | DeviceSelectOptionWidget | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/jrfwjwfxlixprn` | Enum option arrow cycler (generic option type) | extends wgzlycmwstkmau<gzexorphvgcbmi<T>>; arrow icons; ROBOTO_16_LIGHT/13_MED | CyclingEnumOptionWidget (generic) | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/kaxusyracckuji/eelzakuzjycudv` | Resource-pack list option (btnAddPack, draw outdated warning) | extends wgzlycmwstkmau<berwvweoizffyj<String>> implements wtfcqomvgtalgw; strings btnAddPack, resourcepacks, Component draw outdated | PackListWidget | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/kaxusyracckuji/jakqtghrdbyhbq` | Generic resource-pack entry widget | extends wgzlycmwstkmau<berwvweoizffyj<T>> implements wtfcqomvgtalgw | PackEntryWidget | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/kaxusyracckuji/noxwrllkmluzpx` | Resource-pack row (add icon, name) | extends wgzlycmwstkmau<berwvweoizffyj<String>> implements wtfcqomvgtalgw; strings ROBOTO_13_MED, add-12x12 | PackRowWidget | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/kaxusyracckuji/qkxiuskdfjctgg` | Resource-pack accept/deny button | extends acxpejxooarfcg; strings accept-16x16/deny-16x16, ROBOTO_13_MED | PackActionButton | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/kaxusyracckuji/vzebeoflkcgole` | Resource-pack reorder up/down buttons | extends acxpejxooarfcg; strings arrow-up/down-17x17-small | PackOrderButton | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/kaxusyracckuji/yuyxyzfusnegrm` | Resource-pack add button | extends wgzlycmwstkmau<ranlfwcvghxttd> implements wtfcqomvgtalgw; strings add-12x12, ROBOTO_13_MED | PackAddWidget | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/kqtzwpaftqaocc` | Colour option with expanded HSV picker: SV square, hue/alpha columns, hex, swatches | extends wgzlycmwstkmau<tywpacxvzklnav> implements wtfcqomvgtalgw; strings hue_selector.png, alpha_selector.png, dynamic_hue_image_, recent; dossiers 42/52/97/108 | ColorPickerOptionWidget | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/lhmsaxwsiznevn` | UI support class | super acxpejxooarfcg | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/lmsagvaapngybn` | Boolean toggle row: 30x10 track, 20x10 knob, 100 ms slide, on/off caption | extends wgzlycmwstkmau<gzexorphvgcbmi<Boolean>>; strings on/off, ROBOTO_12_BOLD; dossier 108 section 3 | HoverInfoOptionWidget | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/mdeqcdkcmgtqip` | Single-key keybind chip mirroring a Minecraft KeyBinding | extends bmnkzpvoehoikh<wdsjuweixzradp> implements wtfcqomvgtalgw; strings KEY_MOUSE, ? | KeybindResetWidget | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/mlhrzoylcrlewc` | Multi-modifier keybind capture chip (?, KEY_MOUSE, Esc clear, clash red) | extends bmnkzpvoehoikh<rghasejmfutemn> implements wtfcqomvgtalgw; strings KEY_MOUSE, ?, resetToDefaults; dossier 42/87/97 | KeybindCaptureWidget | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/mmrbwxrkpfosrc` | Group/heading option row | extends wgzlycmwstkmau<lnmkfvnctptioq>; string ROBOTO_12_BOLD | ListOptionRowWidget (heading) | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/msyrfkyukrzubz` | UI support class | super Object | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/oimlgclmbsuubp` | Expandable toggle row: header toggle + collapsible child options | extends qthwbsbcloqqxd<gzexorphvgcbmi<Boolean>> implements rxolitfrztaycn; strings on/off/description; dossier 108 section 3.3 | ExpandableListOptionWidget | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/pkamwiwbtlwjks` | Checkbox/boolean widget with checked icon | extends wgzlycmwstkmau<gzexorphvgcbmi<Boolean>>; strings ROBOTO_16_LIGHT, checked-14x14 | CheckboxWidget | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/qsvtjupexlwcpd` | UI support class | super acxpejxooarfcg | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/qthwbsbcloqqxd` | Collapsible option group base (header + children) | extends wgzlycmwstkmau<O> implements bgubaxclzxoard, wtfcqomvgtalgw; string Description | AbstractExpandableOptionWidget | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/qyznwxipeqksdu` | Expandable option row variant (description) | extends fwakppimtgootj implements rxolitfrztaycn; string description | ExpandableListOptionWidget variant | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/rncanvxfuztdym` | Option row with checked icon and multi-line value | extends wgzlycmwstkmau<xbypqowvbvnpmq>; strings ROBOTO_18/14_LIGHT, checked-14x14 | Option row | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/rqnwcqszsqczcw` | Enum option with apply-to-all | extends cgzlzntgbawazr<T>; string applyToAll | CyclingEnumOptionWidget variant | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/rxolitfrztaycn` | UI support class | super Object | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/spxulthbbpqbxa` | Auto-text hotkey widget (keybind + /Command field, locked state) | extends bmnkzpvoehoikh<zfbtsccfreahhv> implements wtfcqomvgtalgw; strings hotkeyBtnLocked, KEY_MOUSE, /Command; dossier 108 #16 | KeybindCaptureWidget (auto-text) | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/swckecqglyhydi` | Collapsible section header row | extends qthwbsbcloqqxd<lnmkfvnctptioq> implements bgubaxclzxoard; string ROBOTO_12_BOLD | GroupHeaderWidget | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/trhrefvqmkaxdo` | List option carousel (left/right arrows, allowed values) | extends wgzlycmwstkmau<jpzzxdiuvnslhv<T>>; arrow icons, resetToDefaults | SliderOptionWidget / list carousel | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/ttzyhkoxefnjpq` | UI support class | super acxpejxooarfcg | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/uhawswxdrvxgkn` | Day/night option row | extends wgzlycmwstkmau<thjyejlokuuhmu>; string ROBOTO_18_LIGHT | ToggleGroupWidget | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/uwehowwacsuslz/nhejktyiesrgjk` | Crosshair preset editor option (preset file names, gui.crosshair_edit) | extends wgzlycmwstkmau<gzexorphvgcbmi<Integer>>; strings custom_crosshair_preset_, gui.crosshair_edit | CrosshairEditorWidget | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/uwehowwacsuslz/nhejktyiesrgjk$hxlrsvuxghkdlf` | Nested helper of nhejktyiesrgjk | nested class; super Record | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/uwehowwacsuslz/nugkgknchlvhxi` | Biome preview option (biome_N.png thumbnails) | extends wgzlycmwstkmau<gzexorphvgcbmi<Integer>>; strings previews/biome_ | BiomePreviewWidget | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/uwehowwacsuslz/pvtnakofszcruo` | Profile share/load option (share code LCCH-, reset, load icons, help text) | extends wgzlycmwstkmau<pvlyhqshjddkoa>; strings LCCH-, help, description1/2, share-24/reset-settings-24x24/load-24; dossier 42 profile sharing | ProfileShareWidget | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/uwehowwacsuslz/pvtnakofszcruo$1` | Nested helper of pvtnakofszcruo | nested class; super ztbismcbdejafl | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/uwehowwacsuslz/pvtnakofszcruo$2` | Nested helper of pvtnakofszcruo | nested class; super Object | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/uwehowwacsuslz/pvtnakofszcruo$ezjybzqseuartc` | Nested helper of pvtnakofszcruo | nested class; super Record | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/uwehowwacsuslz/pvtnakofszcruo$tdysmmbhlszfaq` | Nested helper of pvtnakofszcruo | nested class; super Enum | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/uwhobmzkxlcjbu` | Command entry field (/Command prefix) | extends vhjuopzkujussg; strings /Command, ROBOTO_14_BOLD | CommandOptionWidget | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/vhjuopzkujussg` | Base text-entry widget with caret | extends acxpejxooarfcg; string '_', ROBOTO_14_BOLD; parent of dmshmdcrfoffcn/uwhobmzkxlcjbu | MenuButtonWidget base | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/vkuniijbqhcvof` | Base option list container (font 22_LIGHT) for popup pages | extends onqgcrwiwomgxr<jukwqtmphkkkou>; string ROBOTO_22_LIGHT; parent of fumfppozribgmg/zztlgylsyeluwt | ListOptionWidget | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/vliztcnosjptts` | Number slider track/handle/notches; drag, Shift precision, 500/250 ms display smoothing | extends acxpejxooarfcg; dossier 42/52/97/108 slider geometry | NumberSliderWidget | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/vpilounmtjmkod` | Option row renderer for a generic option type | extends wgzlycmwstkmau<rkhwupwpylwpdw>; string ROBOTO_12_BOLD | Option row | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/vvartfsmmkobfm` | Per-option reset icon (8x8, shown when non-default) | extends acxpejxooarfcg; strings '\n', ROBOTO_12_LIGHT; dossier 42 reset row | ToggleButtonWidget (reset icon) | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/wbdptrkrjuaxeb` | Text option widget (string option) | extends xbahabuzivdswj | CommandOptionWidget | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/wgzlycmwstkmau` | OptionWidget base: binds a ClientOption, tooltip from name+Description, reset | extends acxpejxooarfcg; implements abdcdgimbzyobz<T>; strings Description, ROBOTO_12_LIGHT/BOLD; dossier 108 section 2 | OptionWidget | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/wizceltyvcyapc` | On/off enum row | extends wgzlycmwstkmau<plidiellqmgeic>; strings off/on/slash | CyclingEnumOptionWidget | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/wizceltyvcyapc$1` | Nested helper of wizceltyvcyapc | nested class; super Object | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/wlkjijimawzsht` | Number entry widget variant with its own text field | extends wgzlycmwstkmau<yfatypbqllqzre<T>> implements wtfcqomvgtalgw; strings [^0-9.], ROBOTO_16_BOLD | NumberOptionWidget variant | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/xbahabuzivdswj` | Text field widget: caret, blink, selection, clipboard, max 256 | extends acxpejxooarfcg implements wtfcqomvgtalgw; string '_'; dossier 97 section 5.6 | MenuButtonWidget | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/xbahabuzivdswj$1` | Nested helper of xbahabuzivdswj | nested class; super Object | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/xriansanqcoatz` | Search text field (magnifier icon, placeholder) | extends xbahabuzivdswj; used by mods/settings/staff/detail searches | MenuButtonWidget (search) | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/yiusbtwrqzmqrg` | UI support class | super acxpejxooarfcg | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/yklagzgbsyivgz` | Compact enum option row | extends wgzlycmwstkmau<mptyhmccliabmt<T>>; string ROBOTO_12_BOLD | Enum option variant | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/zktobklfbmhesb` | UI support class | super acxpejxooarfcg | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/zulnlxhglmgilh` | Option list container variant | extends onqgcrwiwomgxr<jukwqtmphkkkou> | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/hxbfhfhzgfjkkm/aqfxkrpkwdsevq` | Animation subclass (timed interpolation used by widgets) | extends zsaxepwsrelelm; xirksnkedtrrum is the 5 s screen ticker | Animation subclass | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/hxbfhfhzgfjkkm/ddghzvzztsbtcp` | Easing/lerp helper | extends ykxxfxsdrevkdq | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/hxbfhfhzgfjkkm/euvqcrjjdawqbq` | Animation subclass (timed interpolation used by widgets) | extends zsaxepwsrelelm; xirksnkedtrrum is the 5 s screen ticker | Animation subclass | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/hxbfhfhzgfjkkm/kasjkyykvwcxuw` | Colour/gradient animation (rounded gradient fill used by cards) | extends zsaxepwsrelelm; called as kasjkyykvwcxuw(542594903, 1348953959) from card render | ColorAnimation | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/hxbfhfhzgfjkkm/kptfahjqclfkrl` | Animation base (tick, duration, easing) | no super; parent of zsaxepwsrelelm | Animation base | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/hxbfhfhzgfjkkm/lwfxeymofxeown` | Animation subclass (timed interpolation used by widgets) | extends zsaxepwsrelelm; xirksnkedtrrum is the 5 s screen ticker | Animation subclass | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/hxbfhfhzgfjkkm/qdqbbpprysvcxc` | Animation subclass (timed interpolation used by widgets) | extends zsaxepwsrelelm; xirksnkedtrrum is the 5 s screen ticker | Animation subclass | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/hxbfhfhzgfjkkm/wiyxlambcauswc` | Animation subclass (timed interpolation used by widgets) | extends zsaxepwsrelelm; xirksnkedtrrum is the 5 s screen ticker | Animation subclass | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/hxbfhfhzgfjkkm/wwsthlupoiapdl` | Animation subclass (timed interpolation used by widgets) | extends zsaxepwsrelelm; xirksnkedtrrum is the 5 s screen ticker | Animation subclass | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/hxbfhfhzgfjkkm/xirksnkedtrrum` | Animation subclass (timed interpolation used by widgets) | extends zsaxepwsrelelm; xirksnkedtrrum is the 5 s screen ticker | Animation subclass | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/hxbfhfhzgfjkkm/zsaxepwsrelelm` | Timed animation implementation | extends kptfahjqclfkrl; 8 direct subclasses (hover, expand, colour fades) | Animation | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/ijyzmzvwnywkby` | AutoService bootstrap entries for deferred keybind updates | nested classes implement ekiqxbyrbiftqh; bootstrap calls dsplnkhucshlpu.runDeferredKeyBindUpdates | - | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/ijyzmzvwnywkby$phbfvatuadvfeb` | Nested helper of ijyzmzvwnywkby | nested class; super Object | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/ijyzmzvwnywkby$wumqkscpnxeqak` | Nested helper of ijyzmzvwnywkby | nested class; super Object | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/jukwqtmphkkkou` | GuiWidget interface: layout, render, input, wheel, tooltip, cursor | interface extends sumuegengdknbr; dossier 97 section 4 method table | GuiWidget | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/onqgcrwiwomgxr` | Base page/container widget with child widget list | extends acxpejxooarfcg; implements wtfcqomvgtalgw; superclass of settings/mod list pages | WidgetContainer | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/ovbtwulettmfiu` | Bell/smoothing kernel math for animations (64 segments, cosine windows) | constants 64, double[65] tables; strings Stride must be positive / Segments must divide 64 | Animation easing helper | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/ovbtwulettmfiu$jzpncippxqbvtv` | Nested helper of ovbtwulettmfiu | nested class; super Object | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/aefzznoxdjcmxp` | Main menu theme manager config (main_menu_theme_manager.json: selected/automatic) | implements ttcbokqrwkigpz; RecordCodecBuilder; strings main_menu_theme_manager.json, automatic | MainMenuThemeManager data | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/aefzznoxdjcmxp$zfkmhwygqicwuw` | Nested helper of aefzznoxdjcmxp | nested class; super Record | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/afbquuyijlgnxs` | Main menu background theme: classic | implements sybqlkfrgunots; background/splash resource constants | MainMenuBackground (classic) | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/bzrackxypgkgma` | Main menu background theme: spring/summer | implements sybqlkfrgunots; background/splash resource constants | MainMenuBackground (spring/summer) | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/crtolfnhaoqxly` | Main menu background theme: japan cherry-blossom | implements sybqlkfrgunots; background/splash resource constants | MainMenuBackground (japan cherry-blossom) | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/ehcqcxqekmjonj` | Main menu background theme: christmas | implements sybqlkfrgunots; background/splash resource constants | MainMenuBackground (christmas) | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/fqsecnzoxrpwzd` | Main menu background theme: new year | implements sybqlkfrgunots; background/splash resource constants | MainMenuBackground (new year) | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/japkvomvqiscqd` | Factory interface for selecting a main menu theme | interface over sybqlkfrgunots; implemented by ydmkbvnzivqvkg | - | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/kdukyebzmbtjqr` | Main menu background theme: default lunar | implements sybqlkfrgunots; background/splash resource constants | MainMenuBackground (default lunar) | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/mhbzranyurleqa` | Main menu background theme: vanilla minecraft | implements sybqlkfrgunots; background/splash resource constants | MainMenuBackground (vanilla minecraft) | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/nzmerkoskcvinb` | Main menu background theme: anniversary | implements sybqlkfrgunots; background/splash resource constants | MainMenuBackground (anniversary) | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/pxnsyfrhvgskax` | Theme provider implementation | implements ktenpbcoezprky | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/stxwdixxpvgzwp/oazybmnjgcdwbo` | Main menu background theme: bedrock | implements sybqlkfrgunots; background/splash resource constants | MainMenuBackground (bedrock) | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/sybqlkfrgunots` | Main menu theme/background contract | interface extends iqhqbbhellicit; implemented by 12 seasonal backgrounds | MainMenuTheme | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/tkzvoszjxslpoz` | Main menu background theme: tournament | implements sybqlkfrgunots; background/splash resource constants | MainMenuBackground (tournament) | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/untjtdqoqmeogg` | Main menu background theme: spring | implements sybqlkfrgunots; background/splash resource constants | MainMenuBackground (spring) | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/ydmkbvnzivqvkg` | Theme selection service (date/event predicates, selected theme persistence) | implements japkvomvqiscqd; nested predicates MonthDay/LocalDateTime/Month | MainMenuThemeManager | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/ydmkbvnzivqvkg$adsivwpikpvytv` | Nested helper of ydmkbvnzivqvkg | nested class; super Object | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/ydmkbvnzivqvkg$ajlgpsvxlhymvp` | Nested helper of ydmkbvnzivqvkg | nested class; super Object | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/ydmkbvnzivqvkg$cypynzwbqebczh` | Nested helper of ydmkbvnzivqvkg | nested class; super ydmkbvnzivqvkg$ajlgpsvxlhymvp | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/ydmkbvnzivqvkg$lrerxwuvuezpah` | Nested helper of ydmkbvnzivqvkg | nested class; super ydmkbvnzivqvkg | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/ydmkbvnzivqvkg$napdknkkymffcl` | Nested helper of ydmkbvnzivqvkg | nested class; super ydmkbvnzivqvkg | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/ydmkbvnzivqvkg$qgbrbvqyydvhbc` | Nested helper of ydmkbvnzivqvkg | nested class; super ydmkbvnzivqvkg | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/ydmkbvnzivqvkg$vkikfojpgbbaam` | Nested helper of ydmkbvnzivqvkg | nested class; super ydmkbvnzivqvkg | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/zrnveujrahnfak` | Main menu background theme: halloween | implements sybqlkfrgunots; background/splash resource constants | MainMenuBackground (halloween) | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/bnzbxwasjbhsbc` | Polling-rate detection thread/service (headless guard) | implements iqhqbbhellicit; strings PollingRateDetectionThread, polling_rate | - | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/bqhqcoxmobyyfg` | Main menu feature hook (extends framework base) | extends afhfmknfnakhxe; implements amzijsbwxtattv | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/donstyfxtkkgnu` | Main menu widget contract | interface; implemented by fcygzljaobejqy, kvvaiayiwxxxpw | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/ebapevowcwwaga` | Main menu service (implements menu + bootstrap interfaces) | implements ydwuoiniskjfiq, iqhqbbhellicit | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/fcygzljaobejqy` | Main menu widget implementation | implements donstyfxtkkgnu | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/fdfynmauxagtve/vybfmpjzfjnggi` | Social link enum (Discord, Twitter, Twitch) | enum constants Discord/Twitter/Twitch | SocialLink enum | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/gqpitialipyvxm` | Main menu CTA/button provider | implements ekiqxbyrbiftqh (bootstrap service) | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/hepjytdgdiplpg` | Main menu CTA/button provider | implements ekiqxbyrbiftqh (bootstrap service) | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/jdckpogjqxxuxe` | Base main-menu screen (language path '.mainmenu') | extends zgwgfzqpddrsea; string '.mainmenu'; parent of kbudpihamklbdm/gcohccaeupkzvx | MainMenuScreen | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/jgvjufufbfwnfs` | Main menu renderer/background drawing helper | imports GL11, resource locations, screen bridge; long render helper | - | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/kbudpihamklbdm` | Lunar main menu screen | extends jdckpogjqxxuxe | MainMenuScreen | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/kvvaiayiwxxxpw` | Store badge widget | implements donstyfxtkkgnu, ekiqxbyrbiftqh; string storeBadge | Store badge | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/lesmpxwjqsdmeb/gyeabddkkurias` | Main menu news/CTA entry (name + predicate) | nested record zveneugjnufqbx(BiPredicate); used by theme selection | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/lesmpxwjqsdmeb/gyeabddkkurias$zveneugjnufqbx` | Nested helper of gyeabddkkurias | nested class; super gyeabddkkurias | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/lnkdhraujucryo` | Main menu service | implements ydwuoiniskjfiq | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/ssbydurwhrivzk` | Main menu background contract | interface; implemented by themed background classes | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/vqqkfcevbsmpcy` | Main menu static flags (animation pause, scale supplier) | static Float/boolean/BooleanSupplier fields | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/wazssrjqnvykqc` | Main menu CTA registry (memeLogo, blog, trailer, wrapped, liveExperience, advent, discordCta) | string constants of CTA ids; imports background classes | MainMenuWidget CTA list | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/xtezsjyzvbftuy` | Animated Lunar logo widget | extends acxpejxooarfcg; strings animatedlogo/128/logo_128_no_stars, star_ | AnimatedLogoWidget | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/xtezsjyzvbftuy$jajkaxhxrxrzbc` | Nested helper of xtezsjyzvbftuy | nested class; super zsaxepwsrelelm | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/racskmracrxcjw` | Base popup/child screen class | extends zgwgfzqpddrsea; parent of kobjapvpocvhut (world options popup) | LcuiPopupScreen | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/ryivuivwmkclpb` | Chroma texture helper (lunar_chroma_tex, sector math) | strings lunar_chroma_tex, Unexpected sector: ; used by colour widgets | ChromaTexture | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/ugoswekobgqeod` | Marker interface for option-container pages | interface; implemented by ipmwnevqkatseb | - | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/wtfcqomvgtalgw` | Marker for widgets that can own text focus (isEditing gate) | interface; implemented by text fields, sliders, colour picker, keybind widgets | Focusable widget contract | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/yinisaxwlseqyh/gsswwfcqegmtqg` | Font provider implementation | implements hvpxgmvehaafzb | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/yinisaxwlseqyh/hvpxgmvehaafzb` | Font provider interface | interface; implemented by gsswwfcqegmtqg and tdwwnlbcervprl | - | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/yinisaxwlseqyh/nelvhugjtbeosi` | Font manager: loads CFont resources, fallback Arial, colour-code mapping | implements sddkmtsiznmkev; strings -cfont_default-, Couldn't find the CFont resource file, 0123456789abcdefklmnor | FontManager | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/yinisaxwlseqyh/nelvhugjtbeosi$aqwfekaopisisn` | Nested helper of nelvhugjtbeosi | nested class; super Object | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/yinisaxwlseqyh/nelvhugjtbeosi$mzdnojmgjkeykk` | Nested helper of nelvhugjtbeosi | nested class; super Object | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/yinisaxwlseqyh/puvgbcstzksfxn` | Bold/italic font renderer with colour-code parsing and wrapping | extends nelvhugjtbeosi; strings -cfont_bold-, -cfont_italic-, Unrecognized resource id | FontRenderer | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/yinisaxwlseqyh/puvgbcstzksfxn$alnlofvqtuhlns` | Nested helper of puvgbcstzksfxn | nested class; super Record | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/yinisaxwlseqyh/puvgbcstzksfxn$usrtqbsmckolkb` | Nested helper of puvgbcstzksfxn | nested class; super Record | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/yinisaxwlseqyh/pyxwpjcioadmub` | Font load error reporting (Failed to load font / scaled font) | strings Failed to load font, Failed to load scaled font | - | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/yinisaxwlseqyh/tdwwnlbcervprl` | Font provider implementation | implements hvpxgmvehaafzb | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/zgwgfzqpddrsea` | Lunar screen base: widget list, render/input/wheel dispatch, ESC gate | extends guqxwzteavxnzn; implements viyeftxhtqjajc, iqhqbbhellicit, vggzhqcnimnagm, ttgjmmsngprdpi, amzijsbwxtattv; strings 'gui', 'LCUI ' | LcuiScreen | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/jezbkdbirgpjim/godubqgojbkapx` | UI service interface | interface | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/nfqnvnpfalhyce/lqbokiwbnclcmg` | Render-scale setting contract with a default no-op implementation | interface with anonymous default impl (isEnabled/scale); implemented by settings | - | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/nfqnvnpfalhyce/lqbokiwbnclcmg$1` | Nested helper of lqbokiwbnclcmg | nested class; super Object | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/nlyfevfhpjbfgo/bxfgfimtmuuhih` | Utility class (non-instantiable) | string 'This is a utility class and cannot be instantiated' | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/nlyfevfhpjbfgo/ebilpkgjxnxgcd` | UI rendering helper | no super; no constants | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/nlyfevfhpjbfgo/jhtvqflkdbwgrp` | UI rendering/asset interface | interface; used by nlyfevfhpjbfgo helpers | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/nlyfevfhpjbfgo/nckogrrguzrpgz` | UI rendering/asset interface | interface; used by nlyfevfhpjbfgo helpers | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/nlyfevfhpjbfgo/rvrmqimyicjsuy` | UI rendering/asset interface | interface; used by nlyfevfhpjbfgo helpers | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/nlyfevfhpjbfgo/yqdlaqshnqzhci` | UI rendering/asset interface | interface; used by nlyfevfhpjbfgo helpers | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/nlyfevfhpjbfgo/zjdtdspzbzixok` | UI rendering/asset interface | interface; used by nlyfevfhpjbfgo helpers | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/nlyfevfhpjbfgo/zukxqbcgtkwgft` | Framebuffer cache helper (framebuffer/<id>-<n>) | class; strings lunar, framebuffer/, -; parent of tzrytpbucmgzuy | FramebufferCache | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/ofluwyekiibyzl/lozlshjqldcqqe` | UI service interface | interface; nested record tlltugdswzscbr | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/ofluwyekiibyzl/lozlshjqldcqqe$tlltugdswzscbr` | Nested helper of lozlshjqldcqqe | nested class; super Record | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/ofluwyekiibyzl/ylzsirseqeumsv` | UI service interface | interface | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/oqbwgfewmvamxl/xgevecqwbyanyh` | Warning/confirmation popup screen (cancel/understood, lineOne/lineTwo) | extends zgwgfzqpddrsea implements shugdtiglbhntf; strings cancel/understood/warning/lineOne/lineTwo | LcuiPopupScreen | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/hblryuzrcuopez/bxqmrbymfyrtov/cskjxxxizavugn` | HUD panel-index manager implementation | implements odepvvyqsmwtnv | panelIndex manager impl | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/hblryuzrcuopez/bxqmrbymfyrtov/nwzrpnlopcbeqi` | HUD element manager implementation | implements ctjuqoeopwvlck | HudEditor element manager impl | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/hblryuzrcuopez/bxqmrbymfyrtov/tpsrxsarvphqvy` | HUD element handle implementation | implements caelilrkygjgvv | HudEditor element impl | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/hblryuzrcuopez/dykyhzwcbyeqzz` | HUD editor screen host; ctor wires element/panel managers | extends zgwgfzqpddrsea; implements tdpauruvfvpdet, jwanolbvjdrpkj, dndpfavewpbpel, shugdtiglbhntf; strings Mouse1/Mouse2/CTRL | HudEditor screen | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/hblryuzrcuopez/dykyhzwcbyeqzz$aknaqvpggnwxrt` | Nested helper of dykyhzwcbyeqzz | nested class; super vhjuopzkujussg | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/hblryuzrcuopez/hrcmlocdngdbol/caelilrkygjgvv` | HUD element handle interface (render/tick contract) | interface; implemented by tpsrxsarvphqvy | HudEditor element | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/hblryuzrcuopez/hrcmlocdngdbol/ctjuqoeopwvlck` | HUD element manager interface | interface; implemented by nwzrpnlopcbeqi | HudEditor element manager | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/hblryuzrcuopez/hrcmlocdngdbol/odepvvyqsmwtnv` | HUD panel-index manager interface (z-order) | interface; implemented by cskjxxxizavugn; dossier 52 panelIndex re-sort | panelIndex manager | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/hblryuzrcuopez/hrcmlocdngdbol/tdpauruvfvpdet` | HUD editor screen interface (extends screen bridge) | interface; extends sumuegengdknbr | HudEditorOverlay contract | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/hblryuzrcuopez/hrcmlocdngdbol/ztobuffbxebbsg` | Data record used by the UI | record class in qzccivjzzflgzg/hblryuzrcuopez/hrcmlocdngdbol | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/hblryuzrcuopez/ifirnvugklvfem` | HUD editor overlay: hit test, drag/scale, snapping, undo, shortcut sheet | extends none (screen helper); strings shortcutsMovement, help, icons/exit-17x17-small; dossier 52 section 4 | HudEditorOverlay / HudEditor | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/hblryuzrcuopez/ifirnvugklvfem$nvxzojkoidafst` | Nested helper of ifirnvugklvfem | nested class; super Object | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/hblryuzrcuopez/ifirnvugklvfem$xnhlljskrleusf` | Nested helper of ifirnvugklvfem | nested class; super Object | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/hblryuzrcuopez/mcdtemauvkmiia/yqirvmlhnjicmk` | Scale-handle enum (dyucfbcyqcympv corner quadrants) and record | enum owner; nested enum TOP_LEFT/TOP_RIGHT/BOTTOM_LEFT/BOTTOM_RIGHT; dossier 52 scale pivot | HudEditor scale handle | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/hblryuzrcuopez/mcdtemauvkmiia/yqirvmlhnjicmk$dyucfbcyqcympv` | Nested helper of yqirvmlhnjicmk | nested class; super Enum | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/hblryuzrcuopez/mcdtemauvkmiia/yqirvmlhnjicmk$wzmdezptxhgtil` | Nested helper of yqirvmlhnjicmk | nested class; super Record | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/hblryuzrcuopez/rpotkctyimjnzf` | HUD element data record holder | implements lertvklpmjrxfy | HudEditor element model | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/jfwkojafvwsxtu` | Interface for HUD editor entry point | interface; implemented by rgdjrleycmnizx | - | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/jfwkojafvwsxtu$cbrynrsnrrojkx` | Nested helper of jfwkojafvwsxtu | nested class; super Object | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/lertvklpmjrxfy` | Interface for HUD element data | interface; implemented by rpotkctyimjnzf | - | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/lertvklpmjrxfy$yltjyaaaffpynp` | Nested helper of lertvklpmjrxfy | nested class; super Object | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/lxsopkpxnzdbmp` | Marker interface for menu screens that expose a root widget list | extends viyeftxhtqjajc; implemented by sexwudjluyhhpl | - | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/rgdjrleycmnizx` | AutoService entry that opens the HUD editor from the mod menu | implements jfwkojafvwsxtu; AutoService import; ctor wires fjhwqdwpadgqzi/ipmwnevqkatseb | - | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/sexwudjluyhhpl` | Mod-menu screen host (492x303); owns root widget, ticker, bridge, open reason | extends zgwgfzqpddrsea; implements dndpfavewpbpel/lxsopkpxnzdbmp/shugdtiglbhntf; string '.settings'; root = fjhwqdwpadgqzi | FeatureSettingsScreen (mod-menu host) | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/asqbueevfidkir` | Chip/label variant (special styling) | extends ldgisfbczyhyjs | EditableLabelWidget variant | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/dvamtixozlrffw` | Gear/cog footer or header icon button | extends acxpejxooarfcg; string icons/mainmenu/cog-20x20.png | IconButton (cog) | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/ewasxipcfriehq` | Category filter chip (14 px high), single-select | extends ldgisfbczyhyjs; dossier 42 chip rendering/hit test | EditableLabelWidget / CategoryChip | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/fakaeqjouwwjql` | 'Edit HUD layout' footer button | extends acxpejxooarfcg; dossier 42 ctor string editHudLayout | EditHudLayoutButton | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/feomieedcqcsmp` | Static helpers for mod option defaults (zero offset/scale checks) | no super; methods gdvclvrhrpvxgu/qeiyijgtwotjjr over pvuffyrkqffubb | - | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/fjhwqdwpadgqzi` | Menu root widget: header logo/close, tab strip, profile rail, footer, content dispatch | extends acxpejxooarfcg; strings mods/settings/waypoints/staff, /navigator, pencil/exit icons | ModMenuWidget | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/fumfppozribgmg` | Confirmation popup option list (okIUnderstand / takeMeThere) | extends vkuniijbqhcvof; strings okIUnderstand, takeMeThere | - | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/gylxqrnwptrvra` | Settings tab: category rail + search + two-column option list | extends onqgcrwiwomgxr<jukwqtmphkkkou>; strings searchPlaceholder; dossier 42 reads GENERAL/PERFORMANCE/CONTROLS | FeatureSettingsWidget | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/ihughobzesjlkm` | Staff mod marker (mod-staff-xray) | implements kybxwcvcnbcolc; string mod-staff-xray | - | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/ipmwnevqkatseb` | Mod detail pane: title/back, description, option search, option widgets, resets | extends onqgcrwiwomgxr<abdcdgimbzyobz<?>>; strings searchPlaceholder/resetToDefaults/toggleKeybind | FeatureSettingsWidget / ModDetailWidget | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/kbrjqhhtkeqlvm` | Compact mod row 115x22 with enable toggle and locked/override tooltips | extends mteyaajhueemvn<wlqmpowqqreyyo>; strings modpackAllowedModDescription etc.; dossier 42 constants 115/22 | ModCompactWidget | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/kybxwcvcnbcolc` | Interface for a mod category/tag marker | interface; implemented by ihughobzesjlkm | - | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/ldgisfbczyhyjs` | Base clickable label widget for tab/chip/button text | extends acxpejxooarfcg; parent of ewasxipcfriehq and asqbueevfidkir | EditableLabelWidget | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/liydtmnolcswvu` | Full mod card 115x112 (icon, name, enable pill, gear, favourite) | extends mteyaajhueemvn<wlqmpowqqreyyo>; dossier 42 constants 115/112 | ModCardWidget | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/lkatmlqbsdalgv` | Sort indicator button (12x12 icon, tooltip, cycles sort mode) | extends acxpejxooarfcg; strings icons/sort_icons/, .sortModes | SortButtonWidget | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/mteyaajhueemvn` | Base class for the two mod list entries (card and compact row) | extends acxpejxooarfcg; parent of liydtmnolcswvu and kbrjqhhtkeqlvm | ModEntryWidget base | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/plfloitdlmazwm` | Card gear button opening the mod detail pane | extends acxpejxooarfcg; strings cog-20x20, options | ModSettingsButton | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/rdlpmogbrpgzma` | Mods tab: category chips, search, sort, layout toggle, card grid, drag reorder, scroll | extends onqgcrwiwomgxr; string 'all'; dossier 42 reads grid/drag/350 ms settle | ModListWidget | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/tjguwrzbgfhxzt` | Favourite star (11x11) toggling per-mod favourite flag | extends acxpejxooarfcg; strings star-64x64/star-filled-64x64; dossier 42 | FavouriteStarWidget | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/vpidbdmgavccip` | Card enable pill + locked/override state with tooltips | extends acxpejxooarfcg; strings enabled/disabled/locked/allowedModDescription...; dossier 42 | ModEnablePillWidget | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/zmsrknsxwciqws` | Staff tab: mod card grid filtered to staff mods | extends onqgcrwiwomgxr; strings searchPlaceholder; dossier 42 role | ModListWidget (staff filter) | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/znvuexovlhpqbb` | Grid/compact layout toggle (12x12 icon) | extends acxpejxooarfcg; strings large-menu-24x24/compact-menu-24x24 | LayoutToggleWidget | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/zztlgylsyeluwt` | Keybind capture popup option list (toggleKeybind / done) | extends vkuniijbqhcvof; strings toggleKeybind, done | - | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzmwfojdxldbqb/qrqxczmjrulwhu` | Reduced-debug-info notice popup | class; strings reducedDebugInfoTitle/Body; nested class implements wlqmpowqqreyyo | - | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/qzmwfojdxldbqb/qrqxczmjrulwhu$ildxcacyokasui` | Nested helper of qrqxczmjrulwhu | nested class; super Object | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/rxytddzcxmgitg/axulntptmkxtgj` | Confirmation popup screen (cancel/title/lineOne) | extends zgwgfzqpddrsea; strings cancel/title/lineOne | LcuiPopupScreen | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/rxytddzcxmgitg/gcohccaeupkzvx` | Main-menu popup with chevron and consumer callback | extends jdckpogjqxxuxe; strings icons/chevron.png, cancel/title/lineOne, gui. | LcuiPopupScreen | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/rxytddzcxmgitg/kobjapvpocvhut` | World options popup (host/close world, allow cheats, game mode, save) | extends racskmracrxcjw; strings hostWorld/closeWorld/worldOptions/allowCheats/gameMode/save | WorldOptionsPopup | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/rxytddzcxmgitg/kobjapvpocvhut$1` | Nested helper of kobjapvpocvhut | nested class; super Object | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/tzrytpbucmgzuy` | UI support class | super zukxqbcgtkwgft | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/ubtagthjidcbcf/wbdlkkrfxfqobi` | Minimap screen (zoom, waypoint add, coordinates, gui.minimap) | extends zgwgfzqpddrsea; strings addWaypoint, %.2f, mapCenter, gui.minimap, minimize/maximize icons | MinimapScreen | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/ubtagthjidcbcf/zxxwzbiqzbvcce` | Minimap widget/option row (gui.minimap) | extends onqgcrwiwomgxr; string gui.minimap; nested anonymous widget | MinimapOptionWidget | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/ubtagthjidcbcf/zxxwzbiqzbvcce$1` | Nested helper of zxxwzbiqzbvcce | nested class; super zulnlxhglmgilh | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/ukksqzlmwgxgzr/hficphvjemkuho` | Colour registry entry | no super; paired with ndjipdjpltyqmb | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/ukksqzlmwgxgzr/ivwokbpxsyopvj` | Colour value holder | no super; paired with ndjipdjpltyqmb | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/ukksqzlmwgxgzr/ndjipdjpltyqmb` | Colour registry map (string -> colour) for UI themes | extends Object2ObjectOpenHashMap; nested record xzaajrxyrqhrld(string, color) | - | medium |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/ukksqzlmwgxgzr/ndjipdjpltyqmb$xzaajrxyrqhrld` | Nested helper of ndjipdjpltyqmb | nested class; super Object | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/yfbsjidcqxzexi/aamjzsgmdndayh` | Main menu render contract | interface; implemented by oysoywalorekzy/ktenpbcoezprky | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/yfbsjidcqxzexi/ktenpbcoezprky` | Main menu render contract | interface; implemented by pxnsyfrhvgskax | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/yfbsjidcqxzexi/oysoywalorekzy` | Main menu background/logo renderer (splash, logo-128x117, missingno fallback) | class; strings backgrounds/splash.png, logo-128x117.png, Unable to load logo | MainMenuRenderer | high |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/yfbsjidcqxzexi/sddkmtsiznmkev` | Font/render service interface | interface; implemented by nelvhugjtbeosi | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/ylomvktiaalxcc/ofsoiwipofpssj` | UI service interface | interface | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/zycvaqyuzugjab/mmdleummaoootb` | UI service interface | interface | - | low |
| `com/moonsworth/lunar/client/bhpewoijxhvutg/zycvaqyuzugjab/wrpvnjndezrmjx` | UI service interface | interface | - | low |
| `com/moonsworth/lunar/client/muykmylajrcgzz/berwvweoizffyj` | Generic value option type (pack entries) | bound by xenxqulujmxjms/noxwrllkmluzpx etc. | - | low |
| `com/moonsworth/lunar/client/muykmylajrcgzz/cxjsbftrypfunq` | Searchable list option type | bound by htbyqeumlbobqz | MultiSelectOption | medium |
| `com/moonsworth/lunar/client/muykmylajrcgzz/gtdvhbkvwhuvpu` | Settings page category enum (GENERAL/PERFORMANCE/CONTROLS) | enum; dossier 52 settings tab rail | SettingsPage (subset) | high |
| `com/moonsworth/lunar/client/muykmylajrcgzz/gzexorphvgcbmi` | ClientOption base: id, default, value, codec, children, change consumers | interface set nlsjhkzigxdwde/sumuegengdknbr/nebqwvucdvxyqq/acicqrptkgfhhc/yczowkfdmbvtvz; dossier 42 section 5 | ClientOption | high |
| `com/moonsworth/lunar/client/muykmylajrcgzz/hkajgsnmrxghae` | Resource-pack option type | bound by euftjhpdupnjlb/clctsmiopkwrkl widgets | PackOption | medium |
| `com/moonsworth/lunar/client/muykmylajrcgzz/jpzzxdiuvnslhv` | List option type (allowed values carousel) | bound by trhrefvqmkaxdo; dossier 42 list carousel | ListOption | medium |
| `com/moonsworth/lunar/client/muykmylajrcgzz/lnmkfvnctptioq` | Group/section option type (children, collapsible) | bound by swckecqglyhydi/mmrbwxrkpfosrc | GroupOption | medium |
| `com/moonsworth/lunar/client/muykmylajrcgzz/mptyhmccliabmt` | Enum option type (arrows cycle enum values) | extends option model; bound by cgzlzntgbawazr/yklagzgbsyivgz widgets | EnumOption | medium |
| `com/moonsworth/lunar/client/muykmylajrcgzz/plidiellqmgeic` | On/off list option type | bound by wizceltyvcyapc | - | low |
| `com/moonsworth/lunar/client/muykmylajrcgzz/rghasejmfutemn` | Modifier-keybind option type (key combo) | bound by mlhrzoylcrlewc; builds fajrokncsieayj(alt,shift,ctrl,modifier,key) | ModifierKeybindOption | medium |
| `com/moonsworth/lunar/client/muykmylajrcgzz/rkhwupwpylwpdw` | Option type displayed by vpilounmtjmkod | bound by vpilounmtjmkod | - | low |
| `com/moonsworth/lunar/client/muykmylajrcgzz/thjyejlokuuhmu` | Day/night option type | bound by asbpsqjxjkvtpt | ToggleGroupOption | low |
| `com/moonsworth/lunar/client/muykmylajrcgzz/tywpacxvzklnav` | Colour option type (ARGB + chroma children) | bound by kqtzwpaftqaocc; dossier 108 section 5 | ColorOption | high |
| `com/moonsworth/lunar/client/muykmylajrcgzz/wdsjuweixzradp` | Single keybind option type | bound by mdeqcdkcmgtqip | SimpleKeybindOption | medium |
| `com/moonsworth/lunar/client/muykmylajrcgzz/wufoihhfnbgyvf` | Day/night toggle option type | bound by asbpsqjxjkvtpt | - | low |
| `com/moonsworth/lunar/client/muykmylajrcgzz/xbypqowvbvnpmq` | Option registry/factory: registers option metadata and builds option instances | extends acjtghpbeqrpuh; subclasses nxamsouglqyran; referenced by every widget signature | OptionFactory / OptionRegistry | high |
| `com/moonsworth/lunar/client/muykmylajrcgzz/xhplxvmxynmqhn` | Object/enum carousel option type (devices) | bound by jdfrhmonplaxzl | NamedEnumOption | medium |
| `com/moonsworth/lunar/client/muykmylajrcgzz/yfatypbqllqzre` | Number option type with NumberRule | bound by vliztcnosjptts/wlkjijimawzsht; dossier 108 section 4 | NumberOption | medium |
| `com/moonsworth/lunar/client/muykmylajrcgzz/zfbtsccfreahhv` | Auto-text hotkey option type | bound by spxulthbbpqbxa | AutoTextHotkeyOption | medium |
| `com/moonsworth/lunar/client/ui/adqgroibudgrny` | Phosphor icon enum (icon ids such as PI_AI01_SOLID) | enum with nested enum SOLID; used by profile editor and notifications | PhosphorIconLegacy | high |
| `com/moonsworth/lunar/client/ui/adqgroibudgrny$ekxzfzrvwnkdxf` | Shared UI support class | super Enum | - | low |
| `com/moonsworth/lunar/client/ui/aopesjzajozdgs` | Shared UI support class | super Object | - | low |
| `com/moonsworth/lunar/client/ui/cdldgxvkrjiklp/dfoniwqvcqmfjw` | Shared UI support class | super Object | - | low |
| `com/moonsworth/lunar/client/ui/cdldgxvkrjiklp/fgtrzjvekulwgu/acznxvkezuddvp` | Shared UI support class | super Object | - | low |
| `com/moonsworth/lunar/client/ui/cdldgxvkrjiklp/fgtrzjvekulwgu/hrubveztqejgvl` | Shared UI support class | super Object | - | low |
| `com/moonsworth/lunar/client/ui/cdldgxvkrjiklp/fgtrzjvekulwgu/immbpuanlulwko` | Shared UI support class | super Object | - | low |
| `com/moonsworth/lunar/client/ui/cdldgxvkrjiklp/fgtrzjvekulwgu/mzcwfnruksvttt` | Shared UI support class | super Object | - | low |
| `com/moonsworth/lunar/client/ui/cdldgxvkrjiklp/fgtrzjvekulwgu/olciajqyzdxrso` | Shared UI support class | super Object | - | low |
| `com/moonsworth/lunar/client/ui/cdldgxvkrjiklp/fgtrzjvekulwgu/qlxlhexwvyrako` | Shared UI support class | super Object | - | low |
| `com/moonsworth/lunar/client/ui/cdldgxvkrjiklp/fgtrzjvekulwgu/sfhhkmoejbdcar` | Shared UI support class | super Object | - | low |
| `com/moonsworth/lunar/client/ui/cdldgxvkrjiklp/fgtrzjvekulwgu/uvxwrbcgbivgen` | Shared UI support class | super Object | - | low |
| `com/moonsworth/lunar/client/ui/cdldgxvkrjiklp/vtologzleyhdol` | Shared UI support class | super Record | - | low |
| `com/moonsworth/lunar/client/ui/dvrqlycmoiurbq` | Resolution and UI-scale provider (display/logical height, scale factor) | read by the 1.8.9 screen adapter; dossier 97 section 2 | GuiResolution | high |
| `com/moonsworth/lunar/client/ui/fdsxvfpbucknby` | Shared UI support class | super Object | - | low |
| `com/moonsworth/lunar/client/ui/ggrjetzxpdqfgc/tmulzdnnoxehif` | Shared UI support class | super Object | - | low |
| `com/moonsworth/lunar/client/ui/ggrjetzxpdqfgc/tmulzdnnoxehif$bpnyhyevozxzso` | Shared UI support class | super Object | - | low |
| `com/moonsworth/lunar/client/ui/hwlvbzukbwyzzc` | Coordinate wrapper: raw x/y plus per-space scale (pixel, GUI, mouse, render) | nested spaces xwaedvoezzaokd/jwrfjzbrxnwvrj/seyehkvefyjkep/ahaawxrxgnocgw/ywejlsakcyvtoo; dossier 97 section 2 | MousePosition / GuiResolution coordinate spaces | high |
| `com/moonsworth/lunar/client/ui/hwlvbzukbwyzzc$ahaawxrxgnocgw` | Shared UI support class | super hwlvbzukbwyzzc | - | low |
| `com/moonsworth/lunar/client/ui/hwlvbzukbwyzzc$jwrfjzbrxnwvrj` | Shared UI support class | super hwlvbzukbwyzzc | - | low |
| `com/moonsworth/lunar/client/ui/hwlvbzukbwyzzc$seyehkvefyjkep` | Shared UI support class | super hwlvbzukbwyzzc | - | low |
| `com/moonsworth/lunar/client/ui/hwlvbzukbwyzzc$xwaedvoezzaokd` | Shared UI support class | super hwlvbzukbwyzzc | - | low |
| `com/moonsworth/lunar/client/ui/hwlvbzukbwyzzc$ywejlsakcyvtoo` | Shared UI support class | super hwlvbzukbwyzzc | - | low |
| `com/moonsworth/lunar/client/ui/jffkdndbsimhup` | Cursor manager (request/apply cursor type once per frame) | implements qzdzeaizbrcmwo; nested fpebpmmtmnwutu; dossier 97 cursor section | CursorManager | high |
| `com/moonsworth/lunar/client/ui/jffkdndbsimhup$ljedowkwjkxdgf` | Shared UI support class | super Object | - | low |
| `com/moonsworth/lunar/client/ui/lzybnbyeiczbzz` | Shared UI support class | super Object | - | low |
| `com/moonsworth/lunar/client/ui/motqoohtgoigty` | Shared UI support class | super Object | - | low |
| `com/moonsworth/lunar/client/ui/penjjvosmquucc/jkyluhzjuxblpx` | Shared UI support class | super Object | - | low |
| `com/moonsworth/lunar/client/ui/penjjvosmquucc/kftilxnslekfwu` | Shared UI support class | super ntfvqilrdqsiwk | - | low |
| `com/moonsworth/lunar/client/ui/penjjvosmquucc/kftilxnslekfwu$zhiodlaqvtirxz` | Shared UI support class | super Enum | - | low |
| `com/moonsworth/lunar/client/ui/pquyvgkvvqpasx` | Keyboard/mouse state bridge (isKeyDown, button state) | nested classes expose isKeyDown; implemented by sxkiuvpuvpkhzn | KeyboardBridge / MouseHelperBridge | high |
| `com/moonsworth/lunar/client/ui/pquyvgkvvqpasx$jaxhsqdilpzwbv` | Shared UI support class | super Object | - | low |
| `com/moonsworth/lunar/client/ui/pquyvgkvvqpasx$zlcfkfunbngnsm` | Shared UI support class | super Object | - | low |
| `com/moonsworth/lunar/client/ui/qvlysccmeavphs/pnztrkhdbgzpje` | Shared UI support class | super ntfvqilrdqsiwk | - | low |
| `com/moonsworth/lunar/client/ui/qvlysccmeavphs/qsdxastcukyftc` | Shared UI support class | super ntfvqilrdqsiwk | - | low |
| `com/moonsworth/lunar/client/ui/qvlysccmeavphs/qsdxastcukyftc$ulcubjasutrvdb` | Shared UI support class | super Object | - | low |
| `com/moonsworth/lunar/client/ui/sxkiuvpuvpkhzn` | Shared UI support class | super Object | - | low |
| `com/moonsworth/lunar/client/ui/txkhntiqpjzupn` | Shared UI support class | super Object | - | low |
| `com/moonsworth/lunar/client/ui/txkhntiqpjzupn$wcrpsucbvmjnxz` | Shared UI support class | super Enum | - | low |
| `com/moonsworth/lunar/client/ui/vujxauaqdcctjn/abuzhjdbnjcpcd` | Shared UI support class | super Object | - | low |
| `com/moonsworth/lunar/client/ui/vujxauaqdcctjn/ydbbooizgmogqu` | Shared UI support class | super ntfvqilrdqsiwk | - | low |
| `com/moonsworth/lunar/client/ui/vxakzfxwsooatv` | Shared UI support class | super Object | - | low |

## JSON index

```json
[
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/agyhunptwpmisi",
  "role": "Screen registry/bridge hub (extends tniyyjpzorocqt<viyeftxhtqjajc>)",
  "evidence": "extends tniyyjpzorocqt<viyeftxhtqjajc>; implements iqhqbbhellicit",
  "reversal": "-",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/ambxgbwmktoiiy/ihprdlpxbuanbj",
  "role": "Settings-style screen with sections/descriptions and a submit button",
  "evidence": "extends zgwgfzqpddrsea; strings shortDescription/section/description/submit, back arrow, arrow-down",
  "reversal": "SettingsScreen",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/ambxgbwmktoiiy/ihprdlpxbuanbj$1",
  "role": "Nested helper of ihprdlpxbuanbj",
  "evidence": "nested class; super zulnlxhglmgilh",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/ambxgbwmktoiiy/ihprdlpxbuanbj$2",
  "role": "Nested helper of ihprdlpxbuanbj",
  "evidence": "nested class; super vkuniijbqhcvof",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/ambxgbwmktoiiy/ihprdlpxbuanbj$kbhysfrfhuooup",
  "role": "Nested helper of ihprdlpxbuanbj",
  "evidence": "nested class; super Enum",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/aoguqwmhrespzu/tkdyjmmlwwoxkb",
  "role": "Competitive disconnect popup (gui.apollo.competitiveDisconnect)",
  "evidence": "extends xgevecqwbyanyh; string gui.apollo.competitiveDisconnect",
  "reversal": "CompetitiveDisconnectScreen",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/ciacgtuzebhiou/eyfuwcdljxnstu",
  "role": "UI data interface",
  "evidence": "interface",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/ciacgtuzebhiou/mjhyqrfkorthgr",
  "role": "UI data holder with nested record",
  "evidence": "interface/record owner; nested record wwtzgbgaktrqlx",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/ciacgtuzebhiou/mjhyqrfkorthgr$wwtzgbgaktrqlx",
  "role": "Nested helper of mjhyqrfkorthgr",
  "evidence": "nested class; super Record",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/ehuqvhoquryacd/nodypidvkpdryf",
  "role": "Profile editor screen (icon picker, profile name, server label, save)",
  "evidence": "extends zgwgfzqpddrsea implements shugdtiglbhntf; strings icons/profiles/, profileName, lblServer, save; enum NONE/CLOCK/APPLE/HYPIXEL",
  "reversal": "ProfileEditorScreen",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/ehuqvhoquryacd/nodypidvkpdryf$1",
  "role": "Nested helper of nodypidvkpdryf",
  "evidence": "nested class; super zulnlxhglmgilh",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/ehuqvhoquryacd/nodypidvkpdryf$2",
  "role": "Nested helper of nodypidvkpdryf",
  "evidence": "nested class; super vkuniijbqhcvof",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/ehuqvhoquryacd/nodypidvkpdryf$owifvqtssoymzv",
  "role": "Nested helper of nodypidvkpdryf",
  "evidence": "nested class; super Enum",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/epnrdmvmmxlclb/cgbbokbxwlpyiu",
  "role": "UI service interface",
  "evidence": "interface",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/ezofsdowhlhgkk",
  "role": "UI-scale policy helper for the mod menu",
  "evidence": "imports dvrqlycmoiurbq and mod-menu settings; picks scale OFF/MODS",
  "reversal": "-",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/ghejqccaawjpxk/edwghhbkpwfgzh",
  "role": "Cosmetics/skin screen",
  "evidence": "extends zgwgfzqpddrsea",
  "reversal": "CosmeticsScreen",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/ghejqccaawjpxk/ktocozucjkvwgu",
  "role": "Cosmetics browser widget (back/add, search, text editing)",
  "evidence": "extends acxpejxooarfcg implements wtfcqomvgtalgw; strings btnReturn, btnAddSkin, searchPlaceholder, cosmetics icons",
  "reversal": "CosmeticsBrowserWidget",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/hcnicsaffdqqpo/gdihafcmnkknxe",
  "role": "Cosmetics preview screen",
  "evidence": "extends zgwgfzqpddrsea",
  "reversal": "CosmeticsScreen",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/hwkaxficuoyrqs/azclvnykshjxqx",
  "role": "Notification manager/dispatcher (friend message sound, popups map)",
  "evidence": "implements nkduuhipfowbcr, otqoevakugofzj; strings sound/friend_message.ogg, notification:clear, popups.",
  "reversal": "NotificationManager",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/hwkaxficuoyrqs/azclvnykshjxqx$1",
  "role": "Nested helper of azclvnykshjxqx",
  "evidence": "nested class; super LinkedHashMap",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/hwkaxficuoyrqs/bavsfniaeyfwgo",
  "role": "Friend notification (uuid + friend name)",
  "evidence": "extends ubibqnplmvbgvd; strings uuid, friend",
  "reversal": "FriendNotification",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/hwkaxficuoyrqs/btbdwcvajziisz",
  "role": "Friend notification variant (online/offline)",
  "evidence": "extends bavsfniaeyfwgo",
  "reversal": "FriendNotification variant",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/hwkaxficuoyrqs/ejuntiyszyxpjt",
  "role": "Notification type enum",
  "evidence": "enum owner; used by ubibqnplmvbgvd type field",
  "reversal": "NotificationType",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/hwkaxficuoyrqs/fxguhomtoodxzn",
  "role": "Notification popup variant",
  "evidence": "extends ubibqnplmvbgvd",
  "reversal": "Notification variant",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/hwkaxficuoyrqs/ipacxnqefwoafp",
  "role": "Notification anchor enum (topLeft/bottomLeft/topRight/bottomRight)",
  "evidence": "enum implements zjwodbnplscerm; constants topLeft/bottomLeft/topRight/bottomRight",
  "reversal": "NotificationAnchor",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/hwkaxficuoyrqs/lhmpdufayulkbu",
  "role": "Progress notification (percentage text)",
  "evidence": "extends ubibqnplmvbgvd; strings progress, %",
  "reversal": "ProgressNotification",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/hwkaxficuoyrqs/lroqyoaaklydnt",
  "role": "Notification entry record (title, message, icon, action)",
  "evidence": "record; fields String/String/adqgroibudgrny/Runnable",
  "reversal": "-",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/hwkaxficuoyrqs/lvgbxxlsfwpsov",
  "role": "Notification event listener (subscribes 'notification' bus)",
  "evidence": "implements jffkdndbsimhup; string notification",
  "reversal": "-",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/hwkaxficuoyrqs/mjxklcktwtmkco",
  "role": "Notification data interface",
  "evidence": "interface; used by notification records",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/hwkaxficuoyrqs/ubibqnplmvbgvd",
  "role": "Base notification popup (id/type/anchor/duration, fonts, title/message)",
  "evidence": "implements ruqozytktnspky; strings ROBOTO_14_LIGHT, ROBOTO_12_BOLD, id/type/anchor/durationMs/title/message",
  "reversal": "Notification base",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/hwkaxficuoyrqs/ubibqnplmvbgvd$cbkwbyymunaxmt",
  "role": "Nested helper of ubibqnplmvbgvd",
  "evidence": "nested class; super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/hwkaxficuoyrqs/ubibqnplmvbgvd$isttpypikslcao",
  "role": "Nested helper of ubibqnplmvbgvd",
  "evidence": "nested class; super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jafxuskdkojvuo/pwwvczjvnmylyf",
  "role": "Native file dialog helper (AWT FileDialog with zenity/kdialog fallbacks)",
  "evidence": "strings zenity/kdialog/yad/qarma/matedialog; nested WindowAdapter",
  "reversal": "FileDialogBridge",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jafxuskdkojvuo/pwwvczjvnmylyf$1",
  "role": "Nested helper of pwwvczjvnmylyf",
  "evidence": "nested class; super WindowAdapter",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/acxpejxooarfcg",
  "role": "Base GuiWidget implementation (bounds, hover, press/click/release)",
  "evidence": "implements jukwqtmphkkkou, vggzhqcnimnagm; 35 direct subclasses",
  "reversal": "GuiWidget (base)",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/dmbrfmfgixkosj",
  "role": "Sound picker option widget (expandable list of sounds + volume)",
  "evidence": "extends hvpobrxygnvhwr",
  "reversal": "SoundListOptionWidget",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/dsplnkhucshlpu",
  "role": "Deferred keybind update service (conflict refresh)",
  "evidence": "strings ', '; method runDeferredKeyBindUpdates used by AutoService entries; dossier 42 profile switch",
  "reversal": "Keybind dispatcher helper",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/dsplnkhucshlpu$qisjocjgkvcyvb",
  "role": "Nested helper of dsplnkhucshlpu",
  "evidence": "nested class; super Record",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/abdcdgimbzyobz",
  "role": "Option widget interface over an option type",
  "evidence": "interface <T extends gzexorphvgcbmi<?>> extends jukwqtmphkkkou; dossier 108",
  "reversal": "OptionWidget contract",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/asbpsqjxjkvtpt",
  "role": "Day/night (sun/moon) toggle widget",
  "evidence": "extends wgzlycmwstkmau<wufoihhfnbgyvf>; strings sun-64/moon-64, ROBOTO_18_LIGHT",
  "reversal": "ToggleGroupWidget (day/night)",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/bgubaxclzxoard",
  "role": "UI support class",
  "evidence": "super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/bmnkzpvoehoikh",
  "role": "Keybind option widget base (chip + capture/clear/clash)",
  "evidence": "extends wgzlycmwstkmau<T>; string clashesWith; parents mdeqcdkcmgtqip/mlhrzoylcrlewc/spxulthbbpqbxa",
  "reversal": "Keybind option widget base",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/bxzxujkgksuxei",
  "role": "Option row with numeric/string value display and reset",
  "evidence": "extends wgzlycmwstkmau<xbypqowvbvnpmq>; strings ROBOTO_18_LIGHT/12_BOLD/10_BOLD, 1.7, Default",
  "reversal": "NumberOptionWidget variant",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/cbpislvyaiqrss",
  "role": "Scrollable list container with scrollbar, wheel accumulator, thumb drag",
  "evidence": "extends acxpejxooarfcg; dossier 42/97 scrollbar geometry",
  "reversal": "DropdownWidget / ScrollContainer",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/cgzlzntgbawazr",
  "role": "Enum option as left/right arrows with wrapping value",
  "evidence": "extends wgzlycmwstkmau<mptyhmccliabmt<T>>; strings arrow-left/right-18x18, resetToDefaults; dossier 42/108",
  "reversal": "CyclingEnumOptionWidget",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/clctsmiopkwrkl",
  "role": "Resource-pack carousel (left/right arrows, ellipsised value)",
  "evidence": "extends wgzlycmwstkmau<hkajgsnmrxghae>; arrow-left/right-18x18, '...'",
  "reversal": "Carousel option widget",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/ctnyvtcxkpcqtd",
  "role": "Colour option variant with apply-to-all",
  "evidence": "extends kqtzwpaftqaocc; string applyToAll",
  "reversal": "ColorPickerOptionWidget variant",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/ddkjlnghsykuzl",
  "role": "Checked checkbox widget (checked-14x14 icon)",
  "evidence": "extends acxpejxooarfcg; strings ROBOTO_13_MED, checked-14x14",
  "reversal": "CheckboxWidget",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/dmshmdcrfoffcn",
  "role": "Text-entry variant",
  "evidence": "extends vhjuopzkujussg; string ROBOTO_14_BOLD",
  "reversal": "MenuButtonWidget variant",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/ecksewrmckjmtr/euftjhpdupnjlb",
  "role": "Custom sky resource-pack option (save/delete/vanilla description)",
  "evidence": "extends wgzlycmwstkmau<hkajgsnmrxghae>; strings customSkySave/DeleteConfirm/NoThumbnail/ResourcePackDescription",
  "reversal": "CustomSkyPackOptionWidget",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/ecksewrmckjmtr/iasgcicycwyyyh",
  "role": "Moon phase enum (full_moon..waning_gibbous) with per-phase record",
  "evidence": "enum owner; constants full_moon/waning_gibbous/third_quarter/...; nested record x/y/z",
  "reversal": "MoonPhase enum",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/ecksewrmckjmtr/iasgcicycwyyyh$fikhfiigjipszb",
  "role": "Nested helper of iasgcicycwyyyh",
  "evidence": "nested class; super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/ecksewrmckjmtr/jozjkghvsdqvwj",
  "role": "Custom sky settings option (preview time/ticks, folder/refresh icons)",
  "evidence": "extends wgzlycmwstkmau<gzexorphvgcbmi<Integer>>; strings customSkyPreviewTime, %02d:%02d, folder-24x24, refresh-16x16",
  "reversal": "CustomSkyOptionWidget",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/emfcoekskfnhds",
  "role": "UI support class",
  "evidence": "super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/femfzvwhzexprq",
  "role": "Number option row: slider + editable 16x12 value field + reset",
  "evidence": "extends wgzlycmwstkmau<gzexorphvgcbmi<T>> implements wtfcqomvgtalgw; strings [^0-9.], %.2f, ROBOTO_14_BOLD; dossier 108 section 4",
  "reversal": "NumberOptionWidget",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/fwakppimtgootj",
  "role": "Expandable boolean option row (on/off + children)",
  "evidence": "extends qthwbsbcloqqxd<xbypqowvbvnpmq> implements bgubaxclzxoard; strings on/off, arrow-right-18x18",
  "reversal": "ExpandableListOptionWidget",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/gamvrdcltjbvgl",
  "role": "Expandable list option row (down/right chevrons)",
  "evidence": "extends qthwbsbcloqqxd<fxmynhruaolgtw> implements bgubaxclzxoard; strings down-arrow/right-arrow-32x32, ROBOTO_12_BOLD",
  "reversal": "ExpandableListOptionWidget",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/ggkjdgmygtdzym",
  "role": "Boolean option with apply-to-all",
  "evidence": "extends lmsagvaapngybn; string applyToAll, ROBOTO_12_BOLD",
  "reversal": "HoverInfoOptionWidget variant",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/htbyqeumlbobqz",
  "role": "Searchable list option widget (search field, rows, play/folder icons)",
  "evidence": "extends wgzlycmwstkmau<cxjsbftrypfunq> implements wtfcqomvgtalgw; magnifier/play/folder/accept/warning icons",
  "reversal": "MultiSelectWidget",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/htbyqeumlbobqz$thkjigdrrjuivn",
  "role": "Nested helper of htbyqeumlbobqz",
  "evidence": "nested class; super acxpejxooarfcg",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/htbyqeumlbobqz$vkxlsekiexqlpf",
  "role": "Nested helper of htbyqeumlbobqz",
  "evidence": "nested class; super acxpejxooarfcg",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/hvpobrxygnvhwr",
  "role": "Sound option widget base",
  "evidence": "extends acxpejxooarfcg; parent of dmbrfmfgixkosj",
  "reversal": "SoundListOptionWidget",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/ixjvstgapwsrxo/nfyycpefahicwm",
  "role": "Clear/deny button widget",
  "evidence": "extends acxpejxooarfcg; string deny-16x16",
  "reversal": "ClearButtonWidget",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/ixjvstgapwsrxo/xenxqulujmxjms",
  "role": "Armor/equipment slot display option (helmet..boots, inv/hotbar/offhand prefixes)",
  "evidence": "extends wgzlycmwstkmau<berwvweoizffyj<String>>; strings helmet/chestplate/leggings/boots, inv:, hotbar:, offhand",
  "reversal": "EquipmentOptionWidget",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/izfesurphgnqwq",
  "role": "Multi-value slider: N text fields at 20 px pitch + apply-to-all",
  "evidence": "extends femfzvwhzexprq<T>; strings applyToAll, ROBOTO_18_LIGHT; dossier 108 section 4.5",
  "reversal": "MultiNumberOptionWidget",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/jdfrhmonplaxzl",
  "role": "Device-select carousel (arrows, ellipsised value, no-device state)",
  "evidence": "extends wgzlycmwstkmau<xhplxvmxynmqhn<T>>; string No Device Selected; dossier 42 enum-of-objects",
  "reversal": "DeviceSelectOptionWidget",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/jrfwjwfxlixprn",
  "role": "Enum option arrow cycler (generic option type)",
  "evidence": "extends wgzlycmwstkmau<gzexorphvgcbmi<T>>; arrow icons; ROBOTO_16_LIGHT/13_MED",
  "reversal": "CyclingEnumOptionWidget (generic)",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/kaxusyracckuji/eelzakuzjycudv",
  "role": "Resource-pack list option (btnAddPack, draw outdated warning)",
  "evidence": "extends wgzlycmwstkmau<berwvweoizffyj<String>> implements wtfcqomvgtalgw; strings btnAddPack, resourcepacks, Component draw outdated",
  "reversal": "PackListWidget",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/kaxusyracckuji/jakqtghrdbyhbq",
  "role": "Generic resource-pack entry widget",
  "evidence": "extends wgzlycmwstkmau<berwvweoizffyj<T>> implements wtfcqomvgtalgw",
  "reversal": "PackEntryWidget",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/kaxusyracckuji/noxwrllkmluzpx",
  "role": "Resource-pack row (add icon, name)",
  "evidence": "extends wgzlycmwstkmau<berwvweoizffyj<String>> implements wtfcqomvgtalgw; strings ROBOTO_13_MED, add-12x12",
  "reversal": "PackRowWidget",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/kaxusyracckuji/qkxiuskdfjctgg",
  "role": "Resource-pack accept/deny button",
  "evidence": "extends acxpejxooarfcg; strings accept-16x16/deny-16x16, ROBOTO_13_MED",
  "reversal": "PackActionButton",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/kaxusyracckuji/vzebeoflkcgole",
  "role": "Resource-pack reorder up/down buttons",
  "evidence": "extends acxpejxooarfcg; strings arrow-up/down-17x17-small",
  "reversal": "PackOrderButton",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/kaxusyracckuji/yuyxyzfusnegrm",
  "role": "Resource-pack add button",
  "evidence": "extends wgzlycmwstkmau<ranlfwcvghxttd> implements wtfcqomvgtalgw; strings add-12x12, ROBOTO_13_MED",
  "reversal": "PackAddWidget",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/kqtzwpaftqaocc",
  "role": "Colour option with expanded HSV picker: SV square, hue/alpha columns, hex, swatches",
  "evidence": "extends wgzlycmwstkmau<tywpacxvzklnav> implements wtfcqomvgtalgw; strings hue_selector.png, alpha_selector.png, dynamic_hue_image_, recent; dossiers 42/52/97/108",
  "reversal": "ColorPickerOptionWidget",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/lhmsaxwsiznevn",
  "role": "UI support class",
  "evidence": "super acxpejxooarfcg",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/lmsagvaapngybn",
  "role": "Boolean toggle row: 30x10 track, 20x10 knob, 100 ms slide, on/off caption",
  "evidence": "extends wgzlycmwstkmau<gzexorphvgcbmi<Boolean>>; strings on/off, ROBOTO_12_BOLD; dossier 108 section 3",
  "reversal": "HoverInfoOptionWidget",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/mdeqcdkcmgtqip",
  "role": "Single-key keybind chip mirroring a Minecraft KeyBinding",
  "evidence": "extends bmnkzpvoehoikh<wdsjuweixzradp> implements wtfcqomvgtalgw; strings KEY_MOUSE, ?",
  "reversal": "KeybindResetWidget",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/mlhrzoylcrlewc",
  "role": "Multi-modifier keybind capture chip (?, KEY_MOUSE, Esc clear, clash red)",
  "evidence": "extends bmnkzpvoehoikh<rghasejmfutemn> implements wtfcqomvgtalgw; strings KEY_MOUSE, ?, resetToDefaults; dossier 42/87/97",
  "reversal": "KeybindCaptureWidget",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/mmrbwxrkpfosrc",
  "role": "Group/heading option row",
  "evidence": "extends wgzlycmwstkmau<lnmkfvnctptioq>; string ROBOTO_12_BOLD",
  "reversal": "ListOptionRowWidget (heading)",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/msyrfkyukrzubz",
  "role": "UI support class",
  "evidence": "super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/oimlgclmbsuubp",
  "role": "Expandable toggle row: header toggle + collapsible child options",
  "evidence": "extends qthwbsbcloqqxd<gzexorphvgcbmi<Boolean>> implements rxolitfrztaycn; strings on/off/description; dossier 108 section 3.3",
  "reversal": "ExpandableListOptionWidget",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/pkamwiwbtlwjks",
  "role": "Checkbox/boolean widget with checked icon",
  "evidence": "extends wgzlycmwstkmau<gzexorphvgcbmi<Boolean>>; strings ROBOTO_16_LIGHT, checked-14x14",
  "reversal": "CheckboxWidget",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/qsvtjupexlwcpd",
  "role": "UI support class",
  "evidence": "super acxpejxooarfcg",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/qthwbsbcloqqxd",
  "role": "Collapsible option group base (header + children)",
  "evidence": "extends wgzlycmwstkmau<O> implements bgubaxclzxoard, wtfcqomvgtalgw; string Description",
  "reversal": "AbstractExpandableOptionWidget",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/qyznwxipeqksdu",
  "role": "Expandable option row variant (description)",
  "evidence": "extends fwakppimtgootj implements rxolitfrztaycn; string description",
  "reversal": "ExpandableListOptionWidget variant",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/rncanvxfuztdym",
  "role": "Option row with checked icon and multi-line value",
  "evidence": "extends wgzlycmwstkmau<xbypqowvbvnpmq>; strings ROBOTO_18/14_LIGHT, checked-14x14",
  "reversal": "Option row",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/rqnwcqszsqczcw",
  "role": "Enum option with apply-to-all",
  "evidence": "extends cgzlzntgbawazr<T>; string applyToAll",
  "reversal": "CyclingEnumOptionWidget variant",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/rxolitfrztaycn",
  "role": "UI support class",
  "evidence": "super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/spxulthbbpqbxa",
  "role": "Auto-text hotkey widget (keybind + /Command field, locked state)",
  "evidence": "extends bmnkzpvoehoikh<zfbtsccfreahhv> implements wtfcqomvgtalgw; strings hotkeyBtnLocked, KEY_MOUSE, /Command; dossier 108 #16",
  "reversal": "KeybindCaptureWidget (auto-text)",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/swckecqglyhydi",
  "role": "Collapsible section header row",
  "evidence": "extends qthwbsbcloqqxd<lnmkfvnctptioq> implements bgubaxclzxoard; string ROBOTO_12_BOLD",
  "reversal": "GroupHeaderWidget",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/trhrefvqmkaxdo",
  "role": "List option carousel (left/right arrows, allowed values)",
  "evidence": "extends wgzlycmwstkmau<jpzzxdiuvnslhv<T>>; arrow icons, resetToDefaults",
  "reversal": "SliderOptionWidget / list carousel",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/ttzyhkoxefnjpq",
  "role": "UI support class",
  "evidence": "super acxpejxooarfcg",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/uhawswxdrvxgkn",
  "role": "Day/night option row",
  "evidence": "extends wgzlycmwstkmau<thjyejlokuuhmu>; string ROBOTO_18_LIGHT",
  "reversal": "ToggleGroupWidget",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/uwehowwacsuslz/nhejktyiesrgjk",
  "role": "Crosshair preset editor option (preset file names, gui.crosshair_edit)",
  "evidence": "extends wgzlycmwstkmau<gzexorphvgcbmi<Integer>>; strings custom_crosshair_preset_, gui.crosshair_edit",
  "reversal": "CrosshairEditorWidget",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/uwehowwacsuslz/nhejktyiesrgjk$hxlrsvuxghkdlf",
  "role": "Nested helper of nhejktyiesrgjk",
  "evidence": "nested class; super Record",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/uwehowwacsuslz/nugkgknchlvhxi",
  "role": "Biome preview option (biome_N.png thumbnails)",
  "evidence": "extends wgzlycmwstkmau<gzexorphvgcbmi<Integer>>; strings previews/biome_",
  "reversal": "BiomePreviewWidget",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/uwehowwacsuslz/pvtnakofszcruo",
  "role": "Profile share/load option (share code LCCH-, reset, load icons, help text)",
  "evidence": "extends wgzlycmwstkmau<pvlyhqshjddkoa>; strings LCCH-, help, description1/2, share-24/reset-settings-24x24/load-24; dossier 42 profile sharing",
  "reversal": "ProfileShareWidget",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/uwehowwacsuslz/pvtnakofszcruo$1",
  "role": "Nested helper of pvtnakofszcruo",
  "evidence": "nested class; super ztbismcbdejafl",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/uwehowwacsuslz/pvtnakofszcruo$2",
  "role": "Nested helper of pvtnakofszcruo",
  "evidence": "nested class; super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/uwehowwacsuslz/pvtnakofszcruo$ezjybzqseuartc",
  "role": "Nested helper of pvtnakofszcruo",
  "evidence": "nested class; super Record",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/uwehowwacsuslz/pvtnakofszcruo$tdysmmbhlszfaq",
  "role": "Nested helper of pvtnakofszcruo",
  "evidence": "nested class; super Enum",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/uwhobmzkxlcjbu",
  "role": "Command entry field (/Command prefix)",
  "evidence": "extends vhjuopzkujussg; strings /Command, ROBOTO_14_BOLD",
  "reversal": "CommandOptionWidget",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/vhjuopzkujussg",
  "role": "Base text-entry widget with caret",
  "evidence": "extends acxpejxooarfcg; string '_', ROBOTO_14_BOLD; parent of dmshmdcrfoffcn/uwhobmzkxlcjbu",
  "reversal": "MenuButtonWidget base",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/vkuniijbqhcvof",
  "role": "Base option list container (font 22_LIGHT) for popup pages",
  "evidence": "extends onqgcrwiwomgxr<jukwqtmphkkkou>; string ROBOTO_22_LIGHT; parent of fumfppozribgmg/zztlgylsyeluwt",
  "reversal": "ListOptionWidget",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/vliztcnosjptts",
  "role": "Number slider track/handle/notches; drag, Shift precision, 500/250 ms display smoothing",
  "evidence": "extends acxpejxooarfcg; dossier 42/52/97/108 slider geometry",
  "reversal": "NumberSliderWidget",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/vpilounmtjmkod",
  "role": "Option row renderer for a generic option type",
  "evidence": "extends wgzlycmwstkmau<rkhwupwpylwpdw>; string ROBOTO_12_BOLD",
  "reversal": "Option row",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/vvartfsmmkobfm",
  "role": "Per-option reset icon (8x8, shown when non-default)",
  "evidence": "extends acxpejxooarfcg; strings '\\n', ROBOTO_12_LIGHT; dossier 42 reset row",
  "reversal": "ToggleButtonWidget (reset icon)",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/wbdptrkrjuaxeb",
  "role": "Text option widget (string option)",
  "evidence": "extends xbahabuzivdswj",
  "reversal": "CommandOptionWidget",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/wgzlycmwstkmau",
  "role": "OptionWidget base: binds a ClientOption, tooltip from name+Description, reset",
  "evidence": "extends acxpejxooarfcg; implements abdcdgimbzyobz<T>; strings Description, ROBOTO_12_LIGHT/BOLD; dossier 108 section 2",
  "reversal": "OptionWidget",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/wizceltyvcyapc",
  "role": "On/off enum row",
  "evidence": "extends wgzlycmwstkmau<plidiellqmgeic>; strings off/on/slash",
  "reversal": "CyclingEnumOptionWidget",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/wizceltyvcyapc$1",
  "role": "Nested helper of wizceltyvcyapc",
  "evidence": "nested class; super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/wlkjijimawzsht",
  "role": "Number entry widget variant with its own text field",
  "evidence": "extends wgzlycmwstkmau<yfatypbqllqzre<T>> implements wtfcqomvgtalgw; strings [^0-9.], ROBOTO_16_BOLD",
  "reversal": "NumberOptionWidget variant",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/xbahabuzivdswj",
  "role": "Text field widget: caret, blink, selection, clipboard, max 256",
  "evidence": "extends acxpejxooarfcg implements wtfcqomvgtalgw; string '_'; dossier 97 section 5.6",
  "reversal": "MenuButtonWidget",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/xbahabuzivdswj$1",
  "role": "Nested helper of xbahabuzivdswj",
  "evidence": "nested class; super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/xriansanqcoatz",
  "role": "Search text field (magnifier icon, placeholder)",
  "evidence": "extends xbahabuzivdswj; used by mods/settings/staff/detail searches",
  "reversal": "MenuButtonWidget (search)",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/yiusbtwrqzmqrg",
  "role": "UI support class",
  "evidence": "super acxpejxooarfcg",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/yklagzgbsyivgz",
  "role": "Compact enum option row",
  "evidence": "extends wgzlycmwstkmau<mptyhmccliabmt<T>>; string ROBOTO_12_BOLD",
  "reversal": "Enum option variant",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/zktobklfbmhesb",
  "role": "UI support class",
  "evidence": "super acxpejxooarfcg",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/zulnlxhglmgilh",
  "role": "Option list container variant",
  "evidence": "extends onqgcrwiwomgxr<jukwqtmphkkkou>",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/hxbfhfhzgfjkkm/aqfxkrpkwdsevq",
  "role": "Animation subclass (timed interpolation used by widgets)",
  "evidence": "extends zsaxepwsrelelm; xirksnkedtrrum is the 5 s screen ticker",
  "reversal": "Animation subclass",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/hxbfhfhzgfjkkm/ddghzvzztsbtcp",
  "role": "Easing/lerp helper",
  "evidence": "extends ykxxfxsdrevkdq",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/hxbfhfhzgfjkkm/euvqcrjjdawqbq",
  "role": "Animation subclass (timed interpolation used by widgets)",
  "evidence": "extends zsaxepwsrelelm; xirksnkedtrrum is the 5 s screen ticker",
  "reversal": "Animation subclass",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/hxbfhfhzgfjkkm/kasjkyykvwcxuw",
  "role": "Colour/gradient animation (rounded gradient fill used by cards)",
  "evidence": "extends zsaxepwsrelelm; called as kasjkyykvwcxuw(542594903, 1348953959) from card render",
  "reversal": "ColorAnimation",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/hxbfhfhzgfjkkm/kptfahjqclfkrl",
  "role": "Animation base (tick, duration, easing)",
  "evidence": "no super; parent of zsaxepwsrelelm",
  "reversal": "Animation base",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/hxbfhfhzgfjkkm/lwfxeymofxeown",
  "role": "Animation subclass (timed interpolation used by widgets)",
  "evidence": "extends zsaxepwsrelelm; xirksnkedtrrum is the 5 s screen ticker",
  "reversal": "Animation subclass",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/hxbfhfhzgfjkkm/qdqbbpprysvcxc",
  "role": "Animation subclass (timed interpolation used by widgets)",
  "evidence": "extends zsaxepwsrelelm; xirksnkedtrrum is the 5 s screen ticker",
  "reversal": "Animation subclass",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/hxbfhfhzgfjkkm/wiyxlambcauswc",
  "role": "Animation subclass (timed interpolation used by widgets)",
  "evidence": "extends zsaxepwsrelelm; xirksnkedtrrum is the 5 s screen ticker",
  "reversal": "Animation subclass",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/hxbfhfhzgfjkkm/wwsthlupoiapdl",
  "role": "Animation subclass (timed interpolation used by widgets)",
  "evidence": "extends zsaxepwsrelelm; xirksnkedtrrum is the 5 s screen ticker",
  "reversal": "Animation subclass",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/hxbfhfhzgfjkkm/xirksnkedtrrum",
  "role": "Animation subclass (timed interpolation used by widgets)",
  "evidence": "extends zsaxepwsrelelm; xirksnkedtrrum is the 5 s screen ticker",
  "reversal": "Animation subclass",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/hxbfhfhzgfjkkm/zsaxepwsrelelm",
  "role": "Timed animation implementation",
  "evidence": "extends kptfahjqclfkrl; 8 direct subclasses (hover, expand, colour fades)",
  "reversal": "Animation",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/ijyzmzvwnywkby",
  "role": "AutoService bootstrap entries for deferred keybind updates",
  "evidence": "nested classes implement ekiqxbyrbiftqh; bootstrap calls dsplnkhucshlpu.runDeferredKeyBindUpdates",
  "reversal": "-",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/ijyzmzvwnywkby$phbfvatuadvfeb",
  "role": "Nested helper of ijyzmzvwnywkby",
  "evidence": "nested class; super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/ijyzmzvwnywkby$wumqkscpnxeqak",
  "role": "Nested helper of ijyzmzvwnywkby",
  "evidence": "nested class; super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/jukwqtmphkkkou",
  "role": "GuiWidget interface: layout, render, input, wheel, tooltip, cursor",
  "evidence": "interface extends sumuegengdknbr; dossier 97 section 4 method table",
  "reversal": "GuiWidget",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/onqgcrwiwomgxr",
  "role": "Base page/container widget with child widget list",
  "evidence": "extends acxpejxooarfcg; implements wtfcqomvgtalgw; superclass of settings/mod list pages",
  "reversal": "WidgetContainer",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/ovbtwulettmfiu",
  "role": "Bell/smoothing kernel math for animations (64 segments, cosine windows)",
  "evidence": "constants 64, double[65] tables; strings Stride must be positive / Segments must divide 64",
  "reversal": "Animation easing helper",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/ovbtwulettmfiu$jzpncippxqbvtv",
  "role": "Nested helper of ovbtwulettmfiu",
  "evidence": "nested class; super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/aefzznoxdjcmxp",
  "role": "Main menu theme manager config (main_menu_theme_manager.json: selected/automatic)",
  "evidence": "implements ttcbokqrwkigpz; RecordCodecBuilder; strings main_menu_theme_manager.json, automatic",
  "reversal": "MainMenuThemeManager data",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/aefzznoxdjcmxp$zfkmhwygqicwuw",
  "role": "Nested helper of aefzznoxdjcmxp",
  "evidence": "nested class; super Record",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/afbquuyijlgnxs",
  "role": "Main menu background theme: classic",
  "evidence": "implements sybqlkfrgunots; background/splash resource constants",
  "reversal": "MainMenuBackground (classic)",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/bzrackxypgkgma",
  "role": "Main menu background theme: spring/summer",
  "evidence": "implements sybqlkfrgunots; background/splash resource constants",
  "reversal": "MainMenuBackground (spring/summer)",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/crtolfnhaoqxly",
  "role": "Main menu background theme: japan cherry-blossom",
  "evidence": "implements sybqlkfrgunots; background/splash resource constants",
  "reversal": "MainMenuBackground (japan cherry-blossom)",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/ehcqcxqekmjonj",
  "role": "Main menu background theme: christmas",
  "evidence": "implements sybqlkfrgunots; background/splash resource constants",
  "reversal": "MainMenuBackground (christmas)",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/fqsecnzoxrpwzd",
  "role": "Main menu background theme: new year",
  "evidence": "implements sybqlkfrgunots; background/splash resource constants",
  "reversal": "MainMenuBackground (new year)",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/japkvomvqiscqd",
  "role": "Factory interface for selecting a main menu theme",
  "evidence": "interface over sybqlkfrgunots; implemented by ydmkbvnzivqvkg",
  "reversal": "-",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/kdukyebzmbtjqr",
  "role": "Main menu background theme: default lunar",
  "evidence": "implements sybqlkfrgunots; background/splash resource constants",
  "reversal": "MainMenuBackground (default lunar)",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/mhbzranyurleqa",
  "role": "Main menu background theme: vanilla minecraft",
  "evidence": "implements sybqlkfrgunots; background/splash resource constants",
  "reversal": "MainMenuBackground (vanilla minecraft)",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/nzmerkoskcvinb",
  "role": "Main menu background theme: anniversary",
  "evidence": "implements sybqlkfrgunots; background/splash resource constants",
  "reversal": "MainMenuBackground (anniversary)",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/pxnsyfrhvgskax",
  "role": "Theme provider implementation",
  "evidence": "implements ktenpbcoezprky",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/stxwdixxpvgzwp/oazybmnjgcdwbo",
  "role": "Main menu background theme: bedrock",
  "evidence": "implements sybqlkfrgunots; background/splash resource constants",
  "reversal": "MainMenuBackground (bedrock)",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/sybqlkfrgunots",
  "role": "Main menu theme/background contract",
  "evidence": "interface extends iqhqbbhellicit; implemented by 12 seasonal backgrounds",
  "reversal": "MainMenuTheme",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/tkzvoszjxslpoz",
  "role": "Main menu background theme: tournament",
  "evidence": "implements sybqlkfrgunots; background/splash resource constants",
  "reversal": "MainMenuBackground (tournament)",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/untjtdqoqmeogg",
  "role": "Main menu background theme: spring",
  "evidence": "implements sybqlkfrgunots; background/splash resource constants",
  "reversal": "MainMenuBackground (spring)",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/ydmkbvnzivqvkg",
  "role": "Theme selection service (date/event predicates, selected theme persistence)",
  "evidence": "implements japkvomvqiscqd; nested predicates MonthDay/LocalDateTime/Month",
  "reversal": "MainMenuThemeManager",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/ydmkbvnzivqvkg$adsivwpikpvytv",
  "role": "Nested helper of ydmkbvnzivqvkg",
  "evidence": "nested class; super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/ydmkbvnzivqvkg$ajlgpsvxlhymvp",
  "role": "Nested helper of ydmkbvnzivqvkg",
  "evidence": "nested class; super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/ydmkbvnzivqvkg$cypynzwbqebczh",
  "role": "Nested helper of ydmkbvnzivqvkg",
  "evidence": "nested class; super ydmkbvnzivqvkg$ajlgpsvxlhymvp",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/ydmkbvnzivqvkg$lrerxwuvuezpah",
  "role": "Nested helper of ydmkbvnzivqvkg",
  "evidence": "nested class; super ydmkbvnzivqvkg",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/ydmkbvnzivqvkg$napdknkkymffcl",
  "role": "Nested helper of ydmkbvnzivqvkg",
  "evidence": "nested class; super ydmkbvnzivqvkg",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/ydmkbvnzivqvkg$qgbrbvqyydvhbc",
  "role": "Nested helper of ydmkbvnzivqvkg",
  "evidence": "nested class; super ydmkbvnzivqvkg",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/ydmkbvnzivqvkg$vkikfojpgbbaam",
  "role": "Nested helper of ydmkbvnzivqvkg",
  "evidence": "nested class; super ydmkbvnzivqvkg",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/auahsdcqopbdbw/zrnveujrahnfak",
  "role": "Main menu background theme: halloween",
  "evidence": "implements sybqlkfrgunots; background/splash resource constants",
  "reversal": "MainMenuBackground (halloween)",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/bnzbxwasjbhsbc",
  "role": "Polling-rate detection thread/service (headless guard)",
  "evidence": "implements iqhqbbhellicit; strings PollingRateDetectionThread, polling_rate",
  "reversal": "-",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/bqhqcoxmobyyfg",
  "role": "Main menu feature hook (extends framework base)",
  "evidence": "extends afhfmknfnakhxe; implements amzijsbwxtattv",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/donstyfxtkkgnu",
  "role": "Main menu widget contract",
  "evidence": "interface; implemented by fcygzljaobejqy, kvvaiayiwxxxpw",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/ebapevowcwwaga",
  "role": "Main menu service (implements menu + bootstrap interfaces)",
  "evidence": "implements ydwuoiniskjfiq, iqhqbbhellicit",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/fcygzljaobejqy",
  "role": "Main menu widget implementation",
  "evidence": "implements donstyfxtkkgnu",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/fdfynmauxagtve/vybfmpjzfjnggi",
  "role": "Social link enum (Discord, Twitter, Twitch)",
  "evidence": "enum constants Discord/Twitter/Twitch",
  "reversal": "SocialLink enum",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/gqpitialipyvxm",
  "role": "Main menu CTA/button provider",
  "evidence": "implements ekiqxbyrbiftqh (bootstrap service)",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/hepjytdgdiplpg",
  "role": "Main menu CTA/button provider",
  "evidence": "implements ekiqxbyrbiftqh (bootstrap service)",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/jdckpogjqxxuxe",
  "role": "Base main-menu screen (language path '.mainmenu')",
  "evidence": "extends zgwgfzqpddrsea; string '.mainmenu'; parent of kbudpihamklbdm/gcohccaeupkzvx",
  "reversal": "MainMenuScreen",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/jgvjufufbfwnfs",
  "role": "Main menu renderer/background drawing helper",
  "evidence": "imports GL11, resource locations, screen bridge; long render helper",
  "reversal": "-",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/kbudpihamklbdm",
  "role": "Lunar main menu screen",
  "evidence": "extends jdckpogjqxxuxe",
  "reversal": "MainMenuScreen",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/kvvaiayiwxxxpw",
  "role": "Store badge widget",
  "evidence": "implements donstyfxtkkgnu, ekiqxbyrbiftqh; string storeBadge",
  "reversal": "Store badge",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/lesmpxwjqsdmeb/gyeabddkkurias",
  "role": "Main menu news/CTA entry (name + predicate)",
  "evidence": "nested record zveneugjnufqbx(BiPredicate); used by theme selection",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/lesmpxwjqsdmeb/gyeabddkkurias$zveneugjnufqbx",
  "role": "Nested helper of gyeabddkkurias",
  "evidence": "nested class; super gyeabddkkurias",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/lnkdhraujucryo",
  "role": "Main menu service",
  "evidence": "implements ydwuoiniskjfiq",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/ssbydurwhrivzk",
  "role": "Main menu background contract",
  "evidence": "interface; implemented by themed background classes",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/vqqkfcevbsmpcy",
  "role": "Main menu static flags (animation pause, scale supplier)",
  "evidence": "static Float/boolean/BooleanSupplier fields",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/wazssrjqnvykqc",
  "role": "Main menu CTA registry (memeLogo, blog, trailer, wrapped, liveExperience, advent, discordCta)",
  "evidence": "string constants of CTA ids; imports background classes",
  "reversal": "MainMenuWidget CTA list",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/xtezsjyzvbftuy",
  "role": "Animated Lunar logo widget",
  "evidence": "extends acxpejxooarfcg; strings animatedlogo/128/logo_128_no_stars, star_",
  "reversal": "AnimatedLogoWidget",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/xtezsjyzvbftuy$jajkaxhxrxrzbc",
  "role": "Nested helper of xtezsjyzvbftuy",
  "evidence": "nested class; super zsaxepwsrelelm",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/racskmracrxcjw",
  "role": "Base popup/child screen class",
  "evidence": "extends zgwgfzqpddrsea; parent of kobjapvpocvhut (world options popup)",
  "reversal": "LcuiPopupScreen",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/ryivuivwmkclpb",
  "role": "Chroma texture helper (lunar_chroma_tex, sector math)",
  "evidence": "strings lunar_chroma_tex, Unexpected sector: ; used by colour widgets",
  "reversal": "ChromaTexture",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/ugoswekobgqeod",
  "role": "Marker interface for option-container pages",
  "evidence": "interface; implemented by ipmwnevqkatseb",
  "reversal": "-",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/wtfcqomvgtalgw",
  "role": "Marker for widgets that can own text focus (isEditing gate)",
  "evidence": "interface; implemented by text fields, sliders, colour picker, keybind widgets",
  "reversal": "Focusable widget contract",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/yinisaxwlseqyh/gsswwfcqegmtqg",
  "role": "Font provider implementation",
  "evidence": "implements hvpxgmvehaafzb",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/yinisaxwlseqyh/hvpxgmvehaafzb",
  "role": "Font provider interface",
  "evidence": "interface; implemented by gsswwfcqegmtqg and tdwwnlbcervprl",
  "reversal": "-",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/yinisaxwlseqyh/nelvhugjtbeosi",
  "role": "Font manager: loads CFont resources, fallback Arial, colour-code mapping",
  "evidence": "implements sddkmtsiznmkev; strings -cfont_default-, Couldn't find the CFont resource file, 0123456789abcdefklmnor",
  "reversal": "FontManager",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/yinisaxwlseqyh/nelvhugjtbeosi$aqwfekaopisisn",
  "role": "Nested helper of nelvhugjtbeosi",
  "evidence": "nested class; super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/yinisaxwlseqyh/nelvhugjtbeosi$mzdnojmgjkeykk",
  "role": "Nested helper of nelvhugjtbeosi",
  "evidence": "nested class; super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/yinisaxwlseqyh/puvgbcstzksfxn",
  "role": "Bold/italic font renderer with colour-code parsing and wrapping",
  "evidence": "extends nelvhugjtbeosi; strings -cfont_bold-, -cfont_italic-, Unrecognized resource id",
  "reversal": "FontRenderer",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/yinisaxwlseqyh/puvgbcstzksfxn$alnlofvqtuhlns",
  "role": "Nested helper of puvgbcstzksfxn",
  "evidence": "nested class; super Record",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/yinisaxwlseqyh/puvgbcstzksfxn$usrtqbsmckolkb",
  "role": "Nested helper of puvgbcstzksfxn",
  "evidence": "nested class; super Record",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/yinisaxwlseqyh/pyxwpjcioadmub",
  "role": "Font load error reporting (Failed to load font / scaled font)",
  "evidence": "strings Failed to load font, Failed to load scaled font",
  "reversal": "-",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/yinisaxwlseqyh/tdwwnlbcervprl",
  "role": "Font provider implementation",
  "evidence": "implements hvpxgmvehaafzb",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/zgwgfzqpddrsea",
  "role": "Lunar screen base: widget list, render/input/wheel dispatch, ESC gate",
  "evidence": "extends guqxwzteavxnzn; implements viyeftxhtqjajc, iqhqbbhellicit, vggzhqcnimnagm, ttgjmmsngprdpi, amzijsbwxtattv; strings 'gui', 'LCUI '",
  "reversal": "LcuiScreen",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/jezbkdbirgpjim/godubqgojbkapx",
  "role": "UI service interface",
  "evidence": "interface",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/nfqnvnpfalhyce/lqbokiwbnclcmg",
  "role": "Render-scale setting contract with a default no-op implementation",
  "evidence": "interface with anonymous default impl (isEnabled/scale); implemented by settings",
  "reversal": "-",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/nfqnvnpfalhyce/lqbokiwbnclcmg$1",
  "role": "Nested helper of lqbokiwbnclcmg",
  "evidence": "nested class; super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/nlyfevfhpjbfgo/bxfgfimtmuuhih",
  "role": "Utility class (non-instantiable)",
  "evidence": "string 'This is a utility class and cannot be instantiated'",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/nlyfevfhpjbfgo/ebilpkgjxnxgcd",
  "role": "UI rendering helper",
  "evidence": "no super; no constants",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/nlyfevfhpjbfgo/jhtvqflkdbwgrp",
  "role": "UI rendering/asset interface",
  "evidence": "interface; used by nlyfevfhpjbfgo helpers",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/nlyfevfhpjbfgo/nckogrrguzrpgz",
  "role": "UI rendering/asset interface",
  "evidence": "interface; used by nlyfevfhpjbfgo helpers",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/nlyfevfhpjbfgo/rvrmqimyicjsuy",
  "role": "UI rendering/asset interface",
  "evidence": "interface; used by nlyfevfhpjbfgo helpers",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/nlyfevfhpjbfgo/yqdlaqshnqzhci",
  "role": "UI rendering/asset interface",
  "evidence": "interface; used by nlyfevfhpjbfgo helpers",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/nlyfevfhpjbfgo/zjdtdspzbzixok",
  "role": "UI rendering/asset interface",
  "evidence": "interface; used by nlyfevfhpjbfgo helpers",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/nlyfevfhpjbfgo/zukxqbcgtkwgft",
  "role": "Framebuffer cache helper (framebuffer/<id>-<n>)",
  "evidence": "class; strings lunar, framebuffer/, -; parent of tzrytpbucmgzuy",
  "reversal": "FramebufferCache",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/ofluwyekiibyzl/lozlshjqldcqqe",
  "role": "UI service interface",
  "evidence": "interface; nested record tlltugdswzscbr",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/ofluwyekiibyzl/lozlshjqldcqqe$tlltugdswzscbr",
  "role": "Nested helper of lozlshjqldcqqe",
  "evidence": "nested class; super Record",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/ofluwyekiibyzl/ylzsirseqeumsv",
  "role": "UI service interface",
  "evidence": "interface",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/oqbwgfewmvamxl/xgevecqwbyanyh",
  "role": "Warning/confirmation popup screen (cancel/understood, lineOne/lineTwo)",
  "evidence": "extends zgwgfzqpddrsea implements shugdtiglbhntf; strings cancel/understood/warning/lineOne/lineTwo",
  "reversal": "LcuiPopupScreen",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/hblryuzrcuopez/bxqmrbymfyrtov/cskjxxxizavugn",
  "role": "HUD panel-index manager implementation",
  "evidence": "implements odepvvyqsmwtnv",
  "reversal": "panelIndex manager impl",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/hblryuzrcuopez/bxqmrbymfyrtov/nwzrpnlopcbeqi",
  "role": "HUD element manager implementation",
  "evidence": "implements ctjuqoeopwvlck",
  "reversal": "HudEditor element manager impl",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/hblryuzrcuopez/bxqmrbymfyrtov/tpsrxsarvphqvy",
  "role": "HUD element handle implementation",
  "evidence": "implements caelilrkygjgvv",
  "reversal": "HudEditor element impl",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/hblryuzrcuopez/dykyhzwcbyeqzz",
  "role": "HUD editor screen host; ctor wires element/panel managers",
  "evidence": "extends zgwgfzqpddrsea; implements tdpauruvfvpdet, jwanolbvjdrpkj, dndpfavewpbpel, shugdtiglbhntf; strings Mouse1/Mouse2/CTRL",
  "reversal": "HudEditor screen",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/hblryuzrcuopez/dykyhzwcbyeqzz$aknaqvpggnwxrt",
  "role": "Nested helper of dykyhzwcbyeqzz",
  "evidence": "nested class; super vhjuopzkujussg",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/hblryuzrcuopez/hrcmlocdngdbol/caelilrkygjgvv",
  "role": "HUD element handle interface (render/tick contract)",
  "evidence": "interface; implemented by tpsrxsarvphqvy",
  "reversal": "HudEditor element",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/hblryuzrcuopez/hrcmlocdngdbol/ctjuqoeopwvlck",
  "role": "HUD element manager interface",
  "evidence": "interface; implemented by nwzrpnlopcbeqi",
  "reversal": "HudEditor element manager",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/hblryuzrcuopez/hrcmlocdngdbol/odepvvyqsmwtnv",
  "role": "HUD panel-index manager interface (z-order)",
  "evidence": "interface; implemented by cskjxxxizavugn; dossier 52 panelIndex re-sort",
  "reversal": "panelIndex manager",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/hblryuzrcuopez/hrcmlocdngdbol/tdpauruvfvpdet",
  "role": "HUD editor screen interface (extends screen bridge)",
  "evidence": "interface; extends sumuegengdknbr",
  "reversal": "HudEditorOverlay contract",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/hblryuzrcuopez/hrcmlocdngdbol/ztobuffbxebbsg",
  "role": "Data record used by the UI",
  "evidence": "record class in qzccivjzzflgzg/hblryuzrcuopez/hrcmlocdngdbol",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/hblryuzrcuopez/ifirnvugklvfem",
  "role": "HUD editor overlay: hit test, drag/scale, snapping, undo, shortcut sheet",
  "evidence": "extends none (screen helper); strings shortcutsMovement, help, icons/exit-17x17-small; dossier 52 section 4",
  "reversal": "HudEditorOverlay / HudEditor",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/hblryuzrcuopez/ifirnvugklvfem$nvxzojkoidafst",
  "role": "Nested helper of ifirnvugklvfem",
  "evidence": "nested class; super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/hblryuzrcuopez/ifirnvugklvfem$xnhlljskrleusf",
  "role": "Nested helper of ifirnvugklvfem",
  "evidence": "nested class; super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/hblryuzrcuopez/mcdtemauvkmiia/yqirvmlhnjicmk",
  "role": "Scale-handle enum (dyucfbcyqcympv corner quadrants) and record",
  "evidence": "enum owner; nested enum TOP_LEFT/TOP_RIGHT/BOTTOM_LEFT/BOTTOM_RIGHT; dossier 52 scale pivot",
  "reversal": "HudEditor scale handle",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/hblryuzrcuopez/mcdtemauvkmiia/yqirvmlhnjicmk$dyucfbcyqcympv",
  "role": "Nested helper of yqirvmlhnjicmk",
  "evidence": "nested class; super Enum",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/hblryuzrcuopez/mcdtemauvkmiia/yqirvmlhnjicmk$wzmdezptxhgtil",
  "role": "Nested helper of yqirvmlhnjicmk",
  "evidence": "nested class; super Record",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/hblryuzrcuopez/rpotkctyimjnzf",
  "role": "HUD element data record holder",
  "evidence": "implements lertvklpmjrxfy",
  "reversal": "HudEditor element model",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/jfwkojafvwsxtu",
  "role": "Interface for HUD editor entry point",
  "evidence": "interface; implemented by rgdjrleycmnizx",
  "reversal": "-",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/jfwkojafvwsxtu$cbrynrsnrrojkx",
  "role": "Nested helper of jfwkojafvwsxtu",
  "evidence": "nested class; super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/lertvklpmjrxfy",
  "role": "Interface for HUD element data",
  "evidence": "interface; implemented by rpotkctyimjnzf",
  "reversal": "-",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/lertvklpmjrxfy$yltjyaaaffpynp",
  "role": "Nested helper of lertvklpmjrxfy",
  "evidence": "nested class; super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/lxsopkpxnzdbmp",
  "role": "Marker interface for menu screens that expose a root widget list",
  "evidence": "extends viyeftxhtqjajc; implemented by sexwudjluyhhpl",
  "reversal": "-",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/rgdjrleycmnizx",
  "role": "AutoService entry that opens the HUD editor from the mod menu",
  "evidence": "implements jfwkojafvwsxtu; AutoService import; ctor wires fjhwqdwpadgqzi/ipmwnevqkatseb",
  "reversal": "-",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/sexwudjluyhhpl",
  "role": "Mod-menu screen host (492x303); owns root widget, ticker, bridge, open reason",
  "evidence": "extends zgwgfzqpddrsea; implements dndpfavewpbpel/lxsopkpxnzdbmp/shugdtiglbhntf; string '.settings'; root = fjhwqdwpadgqzi",
  "reversal": "FeatureSettingsScreen (mod-menu host)",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/asqbueevfidkir",
  "role": "Chip/label variant (special styling)",
  "evidence": "extends ldgisfbczyhyjs",
  "reversal": "EditableLabelWidget variant",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/dvamtixozlrffw",
  "role": "Gear/cog footer or header icon button",
  "evidence": "extends acxpejxooarfcg; string icons/mainmenu/cog-20x20.png",
  "reversal": "IconButton (cog)",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/ewasxipcfriehq",
  "role": "Category filter chip (14 px high), single-select",
  "evidence": "extends ldgisfbczyhyjs; dossier 42 chip rendering/hit test",
  "reversal": "EditableLabelWidget / CategoryChip",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/fakaeqjouwwjql",
  "role": "'Edit HUD layout' footer button",
  "evidence": "extends acxpejxooarfcg; dossier 42 ctor string editHudLayout",
  "reversal": "EditHudLayoutButton",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/feomieedcqcsmp",
  "role": "Static helpers for mod option defaults (zero offset/scale checks)",
  "evidence": "no super; methods gdvclvrhrpvxgu/qeiyijgtwotjjr over pvuffyrkqffubb",
  "reversal": "-",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/fjhwqdwpadgqzi",
  "role": "Menu root widget: header logo/close, tab strip, profile rail, footer, content dispatch",
  "evidence": "extends acxpejxooarfcg; strings mods/settings/waypoints/staff, /navigator, pencil/exit icons",
  "reversal": "ModMenuWidget",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/fumfppozribgmg",
  "role": "Confirmation popup option list (okIUnderstand / takeMeThere)",
  "evidence": "extends vkuniijbqhcvof; strings okIUnderstand, takeMeThere",
  "reversal": "-",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/gylxqrnwptrvra",
  "role": "Settings tab: category rail + search + two-column option list",
  "evidence": "extends onqgcrwiwomgxr<jukwqtmphkkkou>; strings searchPlaceholder; dossier 42 reads GENERAL/PERFORMANCE/CONTROLS",
  "reversal": "FeatureSettingsWidget",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/ihughobzesjlkm",
  "role": "Staff mod marker (mod-staff-xray)",
  "evidence": "implements kybxwcvcnbcolc; string mod-staff-xray",
  "reversal": "-",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/ipmwnevqkatseb",
  "role": "Mod detail pane: title/back, description, option search, option widgets, resets",
  "evidence": "extends onqgcrwiwomgxr<abdcdgimbzyobz<?>>; strings searchPlaceholder/resetToDefaults/toggleKeybind",
  "reversal": "FeatureSettingsWidget / ModDetailWidget",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/kbrjqhhtkeqlvm",
  "role": "Compact mod row 115x22 with enable toggle and locked/override tooltips",
  "evidence": "extends mteyaajhueemvn<wlqmpowqqreyyo>; strings modpackAllowedModDescription etc.; dossier 42 constants 115/22",
  "reversal": "ModCompactWidget",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/kybxwcvcnbcolc",
  "role": "Interface for a mod category/tag marker",
  "evidence": "interface; implemented by ihughobzesjlkm",
  "reversal": "-",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/ldgisfbczyhyjs",
  "role": "Base clickable label widget for tab/chip/button text",
  "evidence": "extends acxpejxooarfcg; parent of ewasxipcfriehq and asqbueevfidkir",
  "reversal": "EditableLabelWidget",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/liydtmnolcswvu",
  "role": "Full mod card 115x112 (icon, name, enable pill, gear, favourite)",
  "evidence": "extends mteyaajhueemvn<wlqmpowqqreyyo>; dossier 42 constants 115/112",
  "reversal": "ModCardWidget",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/lkatmlqbsdalgv",
  "role": "Sort indicator button (12x12 icon, tooltip, cycles sort mode)",
  "evidence": "extends acxpejxooarfcg; strings icons/sort_icons/, .sortModes",
  "reversal": "SortButtonWidget",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/mteyaajhueemvn",
  "role": "Base class for the two mod list entries (card and compact row)",
  "evidence": "extends acxpejxooarfcg; parent of liydtmnolcswvu and kbrjqhhtkeqlvm",
  "reversal": "ModEntryWidget base",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/plfloitdlmazwm",
  "role": "Card gear button opening the mod detail pane",
  "evidence": "extends acxpejxooarfcg; strings cog-20x20, options",
  "reversal": "ModSettingsButton",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/rdlpmogbrpgzma",
  "role": "Mods tab: category chips, search, sort, layout toggle, card grid, drag reorder, scroll",
  "evidence": "extends onqgcrwiwomgxr; string 'all'; dossier 42 reads grid/drag/350 ms settle",
  "reversal": "ModListWidget",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/tjguwrzbgfhxzt",
  "role": "Favourite star (11x11) toggling per-mod favourite flag",
  "evidence": "extends acxpejxooarfcg; strings star-64x64/star-filled-64x64; dossier 42",
  "reversal": "FavouriteStarWidget",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/vpidbdmgavccip",
  "role": "Card enable pill + locked/override state with tooltips",
  "evidence": "extends acxpejxooarfcg; strings enabled/disabled/locked/allowedModDescription...; dossier 42",
  "reversal": "ModEnablePillWidget",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/zmsrknsxwciqws",
  "role": "Staff tab: mod card grid filtered to staff mods",
  "evidence": "extends onqgcrwiwomgxr; strings searchPlaceholder; dossier 42 role",
  "reversal": "ModListWidget (staff filter)",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/znvuexovlhpqbb",
  "role": "Grid/compact layout toggle (12x12 icon)",
  "evidence": "extends acxpejxooarfcg; strings large-menu-24x24/compact-menu-24x24",
  "reversal": "LayoutToggleWidget",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzccivjzzflgzg/vahllbxkllsmdw/zztlgylsyeluwt",
  "role": "Keybind capture popup option list (toggleKeybind / done)",
  "evidence": "extends vkuniijbqhcvof; strings toggleKeybind, done",
  "reversal": "-",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzmwfojdxldbqb/qrqxczmjrulwhu",
  "role": "Reduced-debug-info notice popup",
  "evidence": "class; strings reducedDebugInfoTitle/Body; nested class implements wlqmpowqqreyyo",
  "reversal": "-",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/qzmwfojdxldbqb/qrqxczmjrulwhu$ildxcacyokasui",
  "role": "Nested helper of qrqxczmjrulwhu",
  "evidence": "nested class; super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/rxytddzcxmgitg/axulntptmkxtgj",
  "role": "Confirmation popup screen (cancel/title/lineOne)",
  "evidence": "extends zgwgfzqpddrsea; strings cancel/title/lineOne",
  "reversal": "LcuiPopupScreen",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/rxytddzcxmgitg/gcohccaeupkzvx",
  "role": "Main-menu popup with chevron and consumer callback",
  "evidence": "extends jdckpogjqxxuxe; strings icons/chevron.png, cancel/title/lineOne, gui.",
  "reversal": "LcuiPopupScreen",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/rxytddzcxmgitg/kobjapvpocvhut",
  "role": "World options popup (host/close world, allow cheats, game mode, save)",
  "evidence": "extends racskmracrxcjw; strings hostWorld/closeWorld/worldOptions/allowCheats/gameMode/save",
  "reversal": "WorldOptionsPopup",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/rxytddzcxmgitg/kobjapvpocvhut$1",
  "role": "Nested helper of kobjapvpocvhut",
  "evidence": "nested class; super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/tzrytpbucmgzuy",
  "role": "UI support class",
  "evidence": "super zukxqbcgtkwgft",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/ubtagthjidcbcf/wbdlkkrfxfqobi",
  "role": "Minimap screen (zoom, waypoint add, coordinates, gui.minimap)",
  "evidence": "extends zgwgfzqpddrsea; strings addWaypoint, %.2f, mapCenter, gui.minimap, minimize/maximize icons",
  "reversal": "MinimapScreen",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/ubtagthjidcbcf/zxxwzbiqzbvcce",
  "role": "Minimap widget/option row (gui.minimap)",
  "evidence": "extends onqgcrwiwomgxr; string gui.minimap; nested anonymous widget",
  "reversal": "MinimapOptionWidget",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/ubtagthjidcbcf/zxxwzbiqzbvcce$1",
  "role": "Nested helper of zxxwzbiqzbvcce",
  "evidence": "nested class; super zulnlxhglmgilh",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/ukksqzlmwgxgzr/hficphvjemkuho",
  "role": "Colour registry entry",
  "evidence": "no super; paired with ndjipdjpltyqmb",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/ukksqzlmwgxgzr/ivwokbpxsyopvj",
  "role": "Colour value holder",
  "evidence": "no super; paired with ndjipdjpltyqmb",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/ukksqzlmwgxgzr/ndjipdjpltyqmb",
  "role": "Colour registry map (string -> colour) for UI themes",
  "evidence": "extends Object2ObjectOpenHashMap; nested record xzaajrxyrqhrld(string, color)",
  "reversal": "-",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/ukksqzlmwgxgzr/ndjipdjpltyqmb$xzaajrxyrqhrld",
  "role": "Nested helper of ndjipdjpltyqmb",
  "evidence": "nested class; super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/yfbsjidcqxzexi/aamjzsgmdndayh",
  "role": "Main menu render contract",
  "evidence": "interface; implemented by oysoywalorekzy/ktenpbcoezprky",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/yfbsjidcqxzexi/ktenpbcoezprky",
  "role": "Main menu render contract",
  "evidence": "interface; implemented by pxnsyfrhvgskax",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/yfbsjidcqxzexi/oysoywalorekzy",
  "role": "Main menu background/logo renderer (splash, logo-128x117, missingno fallback)",
  "evidence": "class; strings backgrounds/splash.png, logo-128x117.png, Unable to load logo",
  "reversal": "MainMenuRenderer",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/yfbsjidcqxzexi/sddkmtsiznmkev",
  "role": "Font/render service interface",
  "evidence": "interface; implemented by nelvhugjtbeosi",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/ylomvktiaalxcc/ofsoiwipofpssj",
  "role": "UI service interface",
  "evidence": "interface",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/zycvaqyuzugjab/mmdleummaoootb",
  "role": "UI service interface",
  "evidence": "interface",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/bhpewoijxhvutg/zycvaqyuzugjab/wrpvnjndezrmjx",
  "role": "UI service interface",
  "evidence": "interface",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/muykmylajrcgzz/berwvweoizffyj",
  "role": "Generic value option type (pack entries)",
  "evidence": "bound by xenxqulujmxjms/noxwrllkmluzpx etc.",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/muykmylajrcgzz/cxjsbftrypfunq",
  "role": "Searchable list option type",
  "evidence": "bound by htbyqeumlbobqz",
  "reversal": "MultiSelectOption",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/muykmylajrcgzz/gtdvhbkvwhuvpu",
  "role": "Settings page category enum (GENERAL/PERFORMANCE/CONTROLS)",
  "evidence": "enum; dossier 52 settings tab rail",
  "reversal": "SettingsPage (subset)",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/muykmylajrcgzz/gzexorphvgcbmi",
  "role": "ClientOption base: id, default, value, codec, children, change consumers",
  "evidence": "interface set nlsjhkzigxdwde/sumuegengdknbr/nebqwvucdvxyqq/acicqrptkgfhhc/yczowkfdmbvtvz; dossier 42 section 5",
  "reversal": "ClientOption",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/muykmylajrcgzz/hkajgsnmrxghae",
  "role": "Resource-pack option type",
  "evidence": "bound by euftjhpdupnjlb/clctsmiopkwrkl widgets",
  "reversal": "PackOption",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/muykmylajrcgzz/jpzzxdiuvnslhv",
  "role": "List option type (allowed values carousel)",
  "evidence": "bound by trhrefvqmkaxdo; dossier 42 list carousel",
  "reversal": "ListOption",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/muykmylajrcgzz/lnmkfvnctptioq",
  "role": "Group/section option type (children, collapsible)",
  "evidence": "bound by swckecqglyhydi/mmrbwxrkpfosrc",
  "reversal": "GroupOption",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/muykmylajrcgzz/mptyhmccliabmt",
  "role": "Enum option type (arrows cycle enum values)",
  "evidence": "extends option model; bound by cgzlzntgbawazr/yklagzgbsyivgz widgets",
  "reversal": "EnumOption",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/muykmylajrcgzz/plidiellqmgeic",
  "role": "On/off list option type",
  "evidence": "bound by wizceltyvcyapc",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/muykmylajrcgzz/rghasejmfutemn",
  "role": "Modifier-keybind option type (key combo)",
  "evidence": "bound by mlhrzoylcrlewc; builds fajrokncsieayj(alt,shift,ctrl,modifier,key)",
  "reversal": "ModifierKeybindOption",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/muykmylajrcgzz/rkhwupwpylwpdw",
  "role": "Option type displayed by vpilounmtjmkod",
  "evidence": "bound by vpilounmtjmkod",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/muykmylajrcgzz/thjyejlokuuhmu",
  "role": "Day/night option type",
  "evidence": "bound by asbpsqjxjkvtpt",
  "reversal": "ToggleGroupOption",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/muykmylajrcgzz/tywpacxvzklnav",
  "role": "Colour option type (ARGB + chroma children)",
  "evidence": "bound by kqtzwpaftqaocc; dossier 108 section 5",
  "reversal": "ColorOption",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/muykmylajrcgzz/wdsjuweixzradp",
  "role": "Single keybind option type",
  "evidence": "bound by mdeqcdkcmgtqip",
  "reversal": "SimpleKeybindOption",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/muykmylajrcgzz/wufoihhfnbgyvf",
  "role": "Day/night toggle option type",
  "evidence": "bound by asbpsqjxjkvtpt",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/muykmylajrcgzz/xbypqowvbvnpmq",
  "role": "Option registry/factory: registers option metadata and builds option instances",
  "evidence": "extends acjtghpbeqrpuh; subclasses nxamsouglqyran; referenced by every widget signature",
  "reversal": "OptionFactory / OptionRegistry",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/muykmylajrcgzz/xhplxvmxynmqhn",
  "role": "Object/enum carousel option type (devices)",
  "evidence": "bound by jdfrhmonplaxzl",
  "reversal": "NamedEnumOption",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/muykmylajrcgzz/yfatypbqllqzre",
  "role": "Number option type with NumberRule",
  "evidence": "bound by vliztcnosjptts/wlkjijimawzsht; dossier 108 section 4",
  "reversal": "NumberOption",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/muykmylajrcgzz/zfbtsccfreahhv",
  "role": "Auto-text hotkey option type",
  "evidence": "bound by spxulthbbpqbxa",
  "reversal": "AutoTextHotkeyOption",
  "confidence": "medium"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/adqgroibudgrny",
  "role": "Phosphor icon enum (icon ids such as PI_AI01_SOLID)",
  "evidence": "enum with nested enum SOLID; used by profile editor and notifications",
  "reversal": "PhosphorIconLegacy",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/adqgroibudgrny$ekxzfzrvwnkdxf",
  "role": "Shared UI support class",
  "evidence": "super Enum",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/aopesjzajozdgs",
  "role": "Shared UI support class",
  "evidence": "super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/cdldgxvkrjiklp/dfoniwqvcqmfjw",
  "role": "Shared UI support class",
  "evidence": "super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/cdldgxvkrjiklp/fgtrzjvekulwgu/acznxvkezuddvp",
  "role": "Shared UI support class",
  "evidence": "super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/cdldgxvkrjiklp/fgtrzjvekulwgu/hrubveztqejgvl",
  "role": "Shared UI support class",
  "evidence": "super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/cdldgxvkrjiklp/fgtrzjvekulwgu/immbpuanlulwko",
  "role": "Shared UI support class",
  "evidence": "super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/cdldgxvkrjiklp/fgtrzjvekulwgu/mzcwfnruksvttt",
  "role": "Shared UI support class",
  "evidence": "super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/cdldgxvkrjiklp/fgtrzjvekulwgu/olciajqyzdxrso",
  "role": "Shared UI support class",
  "evidence": "super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/cdldgxvkrjiklp/fgtrzjvekulwgu/qlxlhexwvyrako",
  "role": "Shared UI support class",
  "evidence": "super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/cdldgxvkrjiklp/fgtrzjvekulwgu/sfhhkmoejbdcar",
  "role": "Shared UI support class",
  "evidence": "super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/cdldgxvkrjiklp/fgtrzjvekulwgu/uvxwrbcgbivgen",
  "role": "Shared UI support class",
  "evidence": "super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/cdldgxvkrjiklp/vtologzleyhdol",
  "role": "Shared UI support class",
  "evidence": "super Record",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/dvrqlycmoiurbq",
  "role": "Resolution and UI-scale provider (display/logical height, scale factor)",
  "evidence": "read by the 1.8.9 screen adapter; dossier 97 section 2",
  "reversal": "GuiResolution",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/fdsxvfpbucknby",
  "role": "Shared UI support class",
  "evidence": "super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/ggrjetzxpdqfgc/tmulzdnnoxehif",
  "role": "Shared UI support class",
  "evidence": "super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/ggrjetzxpdqfgc/tmulzdnnoxehif$bpnyhyevozxzso",
  "role": "Shared UI support class",
  "evidence": "super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/hwlvbzukbwyzzc",
  "role": "Coordinate wrapper: raw x/y plus per-space scale (pixel, GUI, mouse, render)",
  "evidence": "nested spaces xwaedvoezzaokd/jwrfjzbrxnwvrj/seyehkvefyjkep/ahaawxrxgnocgw/ywejlsakcyvtoo; dossier 97 section 2",
  "reversal": "MousePosition / GuiResolution coordinate spaces",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/hwlvbzukbwyzzc$ahaawxrxgnocgw",
  "role": "Shared UI support class",
  "evidence": "super hwlvbzukbwyzzc",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/hwlvbzukbwyzzc$jwrfjzbrxnwvrj",
  "role": "Shared UI support class",
  "evidence": "super hwlvbzukbwyzzc",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/hwlvbzukbwyzzc$seyehkvefyjkep",
  "role": "Shared UI support class",
  "evidence": "super hwlvbzukbwyzzc",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/hwlvbzukbwyzzc$xwaedvoezzaokd",
  "role": "Shared UI support class",
  "evidence": "super hwlvbzukbwyzzc",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/hwlvbzukbwyzzc$ywejlsakcyvtoo",
  "role": "Shared UI support class",
  "evidence": "super hwlvbzukbwyzzc",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/jffkdndbsimhup",
  "role": "Cursor manager (request/apply cursor type once per frame)",
  "evidence": "implements qzdzeaizbrcmwo; nested fpebpmmtmnwutu; dossier 97 cursor section",
  "reversal": "CursorManager",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/jffkdndbsimhup$ljedowkwjkxdgf",
  "role": "Shared UI support class",
  "evidence": "super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/lzybnbyeiczbzz",
  "role": "Shared UI support class",
  "evidence": "super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/motqoohtgoigty",
  "role": "Shared UI support class",
  "evidence": "super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/penjjvosmquucc/jkyluhzjuxblpx",
  "role": "Shared UI support class",
  "evidence": "super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/penjjvosmquucc/kftilxnslekfwu",
  "role": "Shared UI support class",
  "evidence": "super ntfvqilrdqsiwk",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/penjjvosmquucc/kftilxnslekfwu$zhiodlaqvtirxz",
  "role": "Shared UI support class",
  "evidence": "super Enum",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/pquyvgkvvqpasx",
  "role": "Keyboard/mouse state bridge (isKeyDown, button state)",
  "evidence": "nested classes expose isKeyDown; implemented by sxkiuvpuvpkhzn",
  "reversal": "KeyboardBridge / MouseHelperBridge",
  "confidence": "high"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/pquyvgkvvqpasx$jaxhsqdilpzwbv",
  "role": "Shared UI support class",
  "evidence": "super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/pquyvgkvvqpasx$zlcfkfunbngnsm",
  "role": "Shared UI support class",
  "evidence": "super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/qvlysccmeavphs/pnztrkhdbgzpje",
  "role": "Shared UI support class",
  "evidence": "super ntfvqilrdqsiwk",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/qvlysccmeavphs/qsdxastcukyftc",
  "role": "Shared UI support class",
  "evidence": "super ntfvqilrdqsiwk",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/qvlysccmeavphs/qsdxastcukyftc$ulcubjasutrvdb",
  "role": "Shared UI support class",
  "evidence": "super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/sxkiuvpuvpkhzn",
  "role": "Shared UI support class",
  "evidence": "super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/txkhntiqpjzupn",
  "role": "Shared UI support class",
  "evidence": "super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/txkhntiqpjzupn$wcrpsucbvmjnxz",
  "role": "Shared UI support class",
  "evidence": "super Enum",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/vujxauaqdcctjn/abuzhjdbnjcpcd",
  "role": "Shared UI support class",
  "evidence": "super Object",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/vujxauaqdcctjn/ydbbooizgmogqu",
  "role": "Shared UI support class",
  "evidence": "super ntfvqilrdqsiwk",
  "reversal": "-",
  "confidence": "low"
 },
 {
  "obf": "com/moonsworth/lunar/client/ui/vxakzfxwsooatv",
  "role": "Shared UI support class",
  "evidence": "super Object",
  "reversal": "-",
  "confidence": "low"
 }
]
```
