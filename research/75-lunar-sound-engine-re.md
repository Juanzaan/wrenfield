# 75 - Lunar Sound Engine RE

Status: complete pass over the sound engine, sound data and sound settings.
Every claim is tagged **[LOCAL]** (read directly from a shipped artifact on this
machine), **[INFERRED]** (reasoned from code shape, not executed) or
**[PRIOR]** (already established in another dossier, cited by number).

Sources used:

| Source | Path |
|---|---|
| Reversal tree (named classes) | `%TEMP%\swarm\web\Lunar-Client-Reversal\src` |
| Game jar extract | `%TEMP%\lc-jar-x` |
| Legacy jar extract | `%TEMP%\lunar-legacy` |
| Decompiled jar tree | `%TEMP%\lunar-re` |
| Live install | `%USERPROFILE%\.lunarclient` |
| Prior dossiers | `research/17`, `22`, `37`, `43`, `46`, `51`, `62` |

Scratch decompiles for this pass live in `%TEMP%\swarm\sound\decomp*`.

---

## 1. Architecture

Lunar does not replace Minecraft's audio stack. It **wraps** the 1.8.9
`SoundHandler`/`SoundManager` pair (both recompiled against every supported MC
version) with a bridge API, adds MP3/WAV codecs to paulscode's SoundSystem, and
routes its own `lunar:` sounds around the vanilla registry. **[LOCAL]**

```
server  S29PacketSoundEffect { name, x*8, y*8, z*8, volume, pitchByte }
   |
   v
NetHandlerPlayClient.handleSoundEffect -> PositionedSoundRecord
   |
   v
SoundHandler.playSound(ISound)  --(event-sound mixin fires Lunar SoundEvent)-->
   |                               can be cancelled / volume wrapped
   v
SoundRegistry: ResourceLocation -> SoundEventAccessorComposite (from sounds.json)
   |
   v
SoundManager.playSound(ISound)
   |     normalized volume = clamp(sound.vol * entry.vol,0,1) * categoryVolume
   |     normalized pitch  = clamp(sound.pitch * entry.pitch, 0.5, 2.0)
   v
paulscode SoundSystem (LWJGL/OpenAL) -> Source -> speakers

Lunar-only branch:
SoundHandlerBridge.bridge$playSound / bridge$play / bridge$playLunarMusic
   |  domain == "lunar"  -> straight to SoundSystem.newStreamingSource(...)
   |  otherwise         -> PositionedSoundRecord -> vanilla path
   v
SoundManagerBridge (setPlayingSoundVolume / pause / resume / reload flags)
```

### 1.1 The classes that matter

| Class | Role |
|---|---|
| `net.minecraft.client.audio.SoundHandler` | loads every domain's `sounds.json`, owns `SoundRegistry`, plays/stops sounds |
| `net.minecraft.client.audio.SoundManager` | paulscode wrapper, volume/pitch normalisation, category volumes, listener |
| `net.minecraft.client.audio.SoundRegistry` | `Map<ResourceLocation, SoundEventAccessorComposite>` |
| `net.minecraft.client.audio.SoundEventAccessorComposite` | weighted random pick from one event's pool, applies event pitch/volume |
| `net.minecraft.client.audio.SoundPoolEntry` | `(location, pitch, volume, streaming)` tuple |
| `net.minecraft.client.audio.MusicTicker` | vanilla background music scheduler |
| `com.moonsworth.lunar.bridge.SoundHandlerBridge` | Lunar API surface for the handler |
| `com.moonsworth.lunar.bridge.SoundManagerBridge` | Lunar API surface for the manager |
| `com.moonsworth.lunar.bridge.SoundSource` | 10 volume categories (vanilla has 9, adds `VOICE`) |
| `com.moonsworth.lunar.bridge.SoundAttenuationType` | `NONE`, `LINEAR` |

### 1.2 The mixins

`mixins.lunar_lib-audio_legacy.json` **[LOCAL]**

```json
{"minVersion":"0.8","package":"com.moonsworth.lunar.ugvuviwfqymzue.vsppifuzcwozxe.yxzyqmjdavkwqx","target":"CLIENT","required":true,"compatibilityLevel":"JAVA_17","priority":100,"mixinPriority":200,"mixins":["strmxkieeyfqyx","wtlhspwujrwgew","gothzqovihahkp.aimtjcearushvq","gothzqovihahkp.iclcchozjyqwmn"],"injectors":{"defaultRequire":1}}
```

`mixins.lunar_event-sound_legacy.json` **[LOCAL]**

```json
{"minVersion":"0.8","package":"com.moonsworth.lunar.kfeiifpfknxmjy.djkzwgtaevgnjy.kpgwqzmxtkbgaj","target":"CLIENT","required":true,"compatibilityLevel":"JAVA_17","priority":100,"mixinPriority":200,"mixins":["amzonmbqoikpsq.sfhlvbrwcoeggd.zcqjmrdcvlrrvt","gobueczahiudaj.yutonqvcsnlcho"],"injectors":{"defaultRequire":1}}
```

The audio library is declared in `META-INF/lunar/genesis/lunar_lib-audio.json`
as `lunar_lib-audio`, `ichorStage: PRE_INIT`, `genesis: true`, valid for every
version from `v1_7` to `v26_4_1`. `lunar_lib-ogg`, `lunar_lib-media` and
`lunar_lib-wasapi` are separate genesis libraries with no mixins. **[LOCAL]**

| Obfuscated class | Decompiled role |
|---|---|
| `sdsukkdgmnlytv` | `@Mixin(SoundHandler.class)` implements the SoundHandler bridge |
| `ktqmolteulkrpm` | `@Mixin(SoundManager.class)` implements the SoundManager bridge |
| `strmxkieeyfqyx` | `@Mixin(SoundManager.class)` registers MP3 codecs, clears loader on unload |
| `wtlhspwujrwgew` | `@Mixin(SourceLWJGLOpenAL.class)` hands the OpenAL channel to the MP3 codec |
| `aimtjcearushvq` | `@Mixin(targets="vavi.sound.LimitedInputStream")` allows short reads at EOF |
| `iclcchozjyqwmn` | `@Mixin(targets="javazoom.spi.mpeg.sampled.file.MpegAudioFileReader")` clamps the ID3v1 lookup buffer |
| `zcqjmrdcvlrrvt` | `@Mixin(SoundHandler.class)` fires a cancellable Lunar sound event on play/delayed play |
| `yutonqvcsnlcho` | `@Mixin(PositionedSound.class)` wraps `getVolume()` so the Sound Changer can scale it |

### 1.3 Categories

Vanilla `SoundCategory` (`net/minecraft/client/audio/SoundCategory.java`) **[LOCAL]**

```java
MASTER("master", 0), MUSIC("music", 1), RECORDS("record", 2), WEATHER("weather", 3),
BLOCKS("block", 4), MOBS("hostile", 5), ANIMALS("neutral", 6), PLAYERS("player", 7),
AMBIENT("ambient", 8);
```

Lunar `SoundSource` (`com/moonsworth/lunar/bridge/SoundSource.java`) **[LOCAL]**

```java
MASTER("master"), MUSIC("music"), RECORDS("record"), WEATHER("weather"),
BLOCKS("block"), HOSTILE("hostile"), NEUTRAL("neutral"), PLAYERS("player"),
AMBIENT("ambient"), VOICE("voice");
```

`VOICE` is the only addition. It maps to `SoundCategory.VOICE` on 1.12+ and to
`null` on 1.8 (no voice category in that version) **[LOCAL]**
(`sdsukkdgmnlytv.lunar$soundSourceToCategory`, lines 212-226).

---

## 2. Sound registration and the id map

### 2.1 Vanilla registration (sound packs)

`SoundHandler.onResourceManagerReload` clears the registry and, for every
resource domain, loads **every** `sounds.json` on the classpath:

```java
for (String s : resourceManager.getResourceDomains()) {
    for (IResource iresource : resourceManager.getAllResources(new ResourceLocation(s, "sounds.json"))) {
        Map<String, SoundList> map = this.getSoundMap(iresource.getInputStream());
        for (Entry<String, SoundList> entry : map.entrySet()) {
            this.loadSoundResource(new ResourceLocation(s, entry.getKey()), entry.getValue());
        }
    }
}
```

`SoundList.SoundEntry` carries `name`, `volume = 1.0F`, `pitch = 1.0F`,
`weight = 1`, `type = FILE`, `streaming = false`; `type` is `file` or `event`
(`SoundList.java` lines 41-135). A `sounds.json` entry can point at an OGG file
or at another sound event, with `replace` to override earlier packs. This is the
whole "sound pack" mechanism: a resource pack with `assets/<domain>/sounds.json`
plus OGG files. **[LOCAL]**

Lunar's own OGGs are **not** in a `sounds.json`. There is no
`assets/lunar/sounds.json` in the jar. They are played directly (section 3.2),
which is why they never appear in the registry and why the Sound Changer UI
treats them as a pinned list rather than registry entries. **[LOCAL]**

### 2.2 `sound_id_map.json` - schema

Path: `assets/lunar/sound/sound_id_map.json` (73,138 bytes, SHA-256
`49968A20992FBCC1D3C5A4E7759EEA25682EC02D254B9367F8B70FFFC3DE1996`). **[LOCAL]**

Schema: one JSON object, **every key is a sound event id**, every value is an
array of alternative sound event ids that mean the same thing:

```json
{
  "minecraft:ambient.cave": ["minecraft:ambient.cave.cave"],
  "minecraft:ambient.cave.cave": ["minecraft:ambient.cave"],
  "minecraft:ambient.weather.thunder": ["minecraft:entity.lightning.thunder", "minecraft:entity.lightning_bolt.thunder"],
  "minecraft:block.cloth.break": ["minecraft:dig.cloth", "minecraft:block.wool.break"],
  "minecraft:block.growing_plant.crop": ["minecraft:mob.sheep.shear", "minecraft:entity.mooshroom.shear", "minecraft:entity.snow_golem.shear"]
}
```

Measured shape:

| Metric | Value |
|---|---|
| Keys | 896 |
| Namespaces | `minecraft` only (896) |
| Alias edges | 1176 |
| Keys with 1 alias | 621 |
| Keys with 2 aliases | 270 |
| Keys with 3 aliases | 5 |
| Reciprocal edges | 876 of 1176 |
| Most-referenced alias | `minecraft:random.bow` (16), `minecraft:mob.slime.small` (16), `minecraft:step.stone` (15) |

It is a **legacy <-> modern vanilla id equivalence table** for 1.8.9. Both
directions are listed where known: `minecraft:gui.button.press` ->
`minecraft:ui.button.click` and back. The five three-alias keys are the shear
group (`block.growing_plant.crop`, `entity.bogged.shear`,
`entity.copper_golem.shear`), `block.note_block.imitate.ender_dragon` and
`entity.wind_charge.throw`. The `copper_golem` entry shows the map is maintained
against a recent (post-1.21) Minecraft version. **[LOCAL]**

The complete 896-entry dump is Appendix C.

### 2.3 Where `sound_id_map.json` is consumed

Exactly one class reads it: `com.moonsworth.lunar.client.util.wwgobogmmxjjjs.ixeovkyjwepmep`
(decompiled from `%TEMP%\lunar-legacy\...\ixeovkyjwepmep.class`; the string
`assets/lunar/sound/sound_id_map.json` appears in no other class in the install).
**[LOCAL]**

Loader:

```java
private static void fugsthkyxpwdsq() {
   HashMap var0 = new HashMap();   // forward: id -> aliases
   HashMap var1 = new HashMap();   // reverse: every member -> every other member
   InputStream var2 = ixeovkyjwepmep.class.getClassLoader()
      .getResourceAsStream("assets/lunar/sound/sound_id_map.json");
   ...
   JsonObject var4 = (JsonObject)new Gson().fromJson(var3, JsonObject.class);
   for (Entry var6 : var4.entrySet()) {
      ArrayList var7 = new ArrayList();
      ((JsonElement)var6.getValue()).getAsJsonArray().forEach(var1x -> var7.add(var1x.getAsString()));
      var0.put((String)var6.getKey(), var7);
      ArrayList var8 = new ArrayList(var7);
      var8.add((String)var6.getKey());
      for (String var10 : var8) {
         Set var11 = var1.computeIfAbsent(var10, var0x -> new HashSet());
         var8.stream().filter(var1x -> !var1x.equals(var10)).forEach(var11::add);
      }
   }
}
```

Consequences:

- `cncmnvgwefwhyw` is the literal key -> alias list.
- `kzimlfkfyuqpoj` is a **symmetric equivalence group**: for `a -> [b]` and
  `b -> [a]`, both `a` and `b` get the set `{the other}`; for a 3-alias group
  each member gets the other three. This is what lets the UI say "this sound was
  picked on another version as X".
- Resolution (`jshucdnmddvrsb`): if the id is registered, use it; otherwise walk
  its aliases in order and return the first registered one; otherwise `null`.

```java
public static String jshucdnmddvrsb(String var0) {
   Set var1 = jxydasoakzsfrq().khrgnlbcakdnzi();   // registered sound ids
   if (var1.contains(var0)) return var0;
   for (String var3 : bprfaxalgbfhzv().getOrDefault(var0, List.of())) {
      if (var1.contains(var3)) return var3;
   }
   return null;
}
```

The registered-id set comes from `SoundHandlerBridge.bridge$getAllRegisteredSounds()`
(the vanilla `SoundRegistry` key set), cached until its size changes
(`ixeovkyjwepmep` lines 229-239). **[LOCAL]**

Why this exists: a player can pick a sound on a modern Lunar version, then join
on 1.8.9 where the event id does not exist. The map resolves it to the closest
1.8 sound, and the UI marks it with an info icon + `soundConverted` text.

### 2.4 The sound option type

`com.moonsworth.lunar.client.muykmylajrcgzz.cxjsbftrypfunq` (decompiled). **[LOCAL]**

```java
public class cxjsbftrypfunq extends lntuesvegpadjf<String> {
   public static final String iszuayplvevavh = "none";
   public static final String shsfkfutmxrilj = "file:";
   public static final String bfkutqoanfjzgp = "custom:";
   private final wufoihhfnbgyvf gvtlsoyaqtspfg;   // child "volume" slider
   @Nullable private final Supplier<File> uvabfvrtrjupmr;  // custom sound dir
   private final List<String> abzetwktihiasp;      // pinned sound ids
```

- Value is a string: `none`, `file:<name>`, `custom:<name>` or a resource id
  (`minecraft:...`, `lunar:...`).
- A `volume` child slider is created with default `25`, range `0..100`
  (`pmrdxqrufzltxy.volume = 25`).
- `ovcxoggfzcdujl(v)` is true for `file:`/`custom:` prefixes.
- `qzhgxxmrxnmcqv(v)` strips the prefix.
- `ceauqrwdjxgose(v)` returns `~/.lunarclient/sounds` for `file:`, the mod's
  own dir for `custom:`, else `null`.
- `ecmrdmbnaitvwu()` produces the JSON `choices` array, and the builder's JSON
  adds `volume` from the child slider.

The `ecmrdmbnaitvwu` cache is invalidated when the sound folder or the registry
changes. Default value is `"none"` and the widget kind is `DROPDOWN`.

### 2.5 The sound picker UI

`htbyqeumlbobqz` extends the dropdown widget. Constants from the class:
row height `12.0F`, search box `84.0F` wide, icon sizes 7/4/5/6/8 px, and a
max list height derived from `12.0F` rows. It has preview, open-folder and
refresh buttons. Search matches a sound if the id contains the query **or any
alias group member contains it**:

```java
private boolean yqcdvbsdqnvyek(String var1, String var2) {
   return var1.toLowerCase().contains(var2)
      || ixeovkyjwepmep.ourxbimwuvmeub(var1).stream().anyMatch(var1x -> var1x.contains(var2));
}
```

Group headers are `soundGroupCustom` ("Custom"), `soundGroupShared` ("Shared")
and `soundGroupMinecraft` ("Minecraft"). A selected-but-missing sound gets a
warning icon and `soundMissing` + `soundPlaysDefault`/`soundPlaysNothing`; a
converted sound gets an info icon and `soundConverted` with the original id.
**[LOCAL]**

### 2.6 The sound directories

| Directory | Constant | Used for |
|---|---|---|
| `~/.lunarclient/sounds` | `LunarConstants.field6` / `yuwbictomkpqsz...resolve("sounds")` | shared `file:` sounds, any mod can pick them |
| per-mod custom folder | supplied by the mod (`Supplier<File>`) | `custom:` sounds |
| `<profile>/killsounds` | `KillSounds.method14()` | kill sound files (mp3/wav only) |

Limits: **1 MiB** per sound file (`1048576L`), extensions **mp3, wav, ogg**
for sound options; kill sounds filter to **mp3, wav**. Missing-file chat
messages are throttled to one per **10 s**. Path validation resolves the
canonical parent and requires the file to live directly in the configured
folder. **[LOCAL]**

---

## 3. Playback

### 3.1 The SoundHandler bridge

`com.moonsworth.lunar.bridge.SoundHandlerBridge` (Reversal tree) **[LOCAL]**

```java
void bridge$playSound(ResourceLocationBridge id, boolean ignoreVolume, float volume);
default void method1(ResourceLocationBridge id) {
   this.bridge$playSound(id, false, "lunar".equals(id.bridge$getDomain()) ? 1.0F : 0.25F);
}
void bridge$play(ResourceLocationBridge id, SoundSource source, float volume, float pitch,
                 boolean repeat, int repeatDelay, AttenuationTypeBridge att, double x, double y, double z);
void bridge$playLunarMusic(ResourceLocationBridge id);
void bridge$stopPlayingLunarMusic();
void bridge$setLunarMusicVolume(float v);
Object bridge$playMp3FromURL(String url, float volume, boolean attenuation, boolean streaming);
boolean bridge$isSoundPlaying(Object handle);
void bridge$destroySound(Object handle);
void bridge$setVolume(Object handle, float v);
void bridge$setSoundLocation(Object handle, double x, double y, double z);
Set<ResourceLocationBridge> bridge$getAllRegisteredSounds();
SoundManagerBridge bridge$getSoundEngine();
void bridge$reload();
boolean bridge$shouldIgnoreVolumeSettings();
int bridge$getPlayingSoundCount();
String bridge$getDebugString();
```

The one-shot helper plays Lunar sounds at full volume and everything else at
`0.25` - matching `PositionedSoundRecord.create(sound, pitch)` which also
defaults volume to `0.25F`.

### 3.2 Lunar-domain sounds bypass the registry

`sdsukkdgmnlytv.bridge$playSound` (lines 72-103): **[LOCAL]**

```java
public Object bridge$playSound(fqdfmzespimhyp var1, boolean var2, float var3) {
   Minecraft var4 = Minecraft.getMinecraft();
   if (!var4.isCallingFromMinecraftThread()) {
      ((kewlwgzrxblseh)var4).bridge$submit(() -> this.bridge$playSound(var1, var2, var3));
      return null;
   } else if (var1.bridge$getDomain().equals("lunar")) {
      if (!this.sndManager.loaded) return null;
      Vector3D var6 = this.sndManager.sndSystem.getListenerData().position;
      return this.lunar$playLunarSound(var1, dyflekukxosuns.MASTER, var3, 1.0F, false, 0,
         gpltqydvottjts.NONE, var6.x, var6.y, var6.z);
   } else {
      PositionedSoundRecord var5 = ...; // version-specific factory
      this.lunar$ignoreVolumeSettings = var2;
      this.playSound(var5);
      this.lunar$ignoreVolumeSettings = false;
      return ...; // channel handle from playingSounds inverse
   }
}
```

`lunar$playLunarSound` (lines 147-187):

- channel name is a random UUID;
- always a **streaming** source (`newStreamingSource`);
- rolloff: `LINEAR ? Math.max(volume, 1.0F) * 16.0F : SoundSystemConfig.getDefaultRolloff()`;
- attenuation int: `NONE -> 0`, `LINEAR -> 2`;
- `setPitch(channel, pitch)`, `setVolume(channel, volume)`, `play(channel)`;
- volume is `source == MASTER ? volume : volume * categoryVolume`;
- a non-zero repeat delay logs "Delay is unsupported with lunar sounds!";
- one-shot channels are tracked in `lunar$playedSources` and destroyed after
  they have been stopped for at least **1000 ms**.

Because the source is created at the listener position for `bridge$playSound`,
one-shot Lunar sounds are non-positional. `bridge$play` passes real coordinates
for positional uses.

### 3.3 Codecs

Vanilla 1.8.9 only wires `ogg -> CodecJOrbis`:

```java
SoundSystemConfig.addLibrary(LibraryLWJGLOpenAL.class);
SoundSystemConfig.setCodec("ogg", CodecJOrbis.class);
```

Lunar adds two codecs and hands the OpenAL channel to the MP3 codec
(`strmxkieeyfqyx`, `wtlhspwujrwgew`) **[LOCAL]**:

```java
SoundSystemConfig.setCodec("staticmp3", dfqaazewsdwbpz.class);
SoundSystemConfig.setCodec("mp3", agrzkhhbllhlcn.class);
```

`bridge$playMp3FromURL(url, volume, attenuation, streaming)`:

- `streaming == true`: `newStreamingSource(false, uuid, url, url + ".mp3", false,
  0,0,0, attenuationInt, 16.0F)` then pitch 1, volume, play.
- `streaming == false`: schedules `newSource(...)` on an executor and uses the
  pseudo-extension `url + ".staticmp3"` so paulscode picks the static MP3 codec.
- Throws if not on the Minecraft thread; returns the channel UUID.

MP3 decoding is the bundled `javazoom` JLayer tree; `vavi-sound` provides extra
sampled-audio formats (WAV and friends) and is patched so `LimitedInputStream`
does not throw on a short read at EOF. **[LOCAL]**

### 3.4 The SoundManager bridge

`com.moonsworth.lunar.bridge.SoundManagerBridge` **[LOCAL]**

```java
void bridge$setPlayingSoundVolume(ResourceLocationBridge id, float volume);
@VersionGate(max = 5) void bridge$setReloadingBlocking(boolean flag);
@VersionGate(max = 5) boolean bridge$isReloadingBlocking();
void bridge$pause();
void bridge$resume();
```

`ktqmolteulkrpm.bridge$setPlayingSoundVolume` iterates `playingSounds`, filters
by sound location, and calls `sndSystem.setVolume(channel, volume)` on every
match. `bridge$pause`/`bridge$resume` are the vanilla pause/resume loops.

The volume-bypass injection is the important one:

```java
@Inject(method = {"getNormalizedVolume$v1_7"}, at = {@At("HEAD")}, cancellable = true)
private void lunar$ignoreVolumeSettings$v1_8(ISound s, SoundPoolEntry e, SoundCategory c, CallbackInfoReturnable<Float> cir) {
   if (((hbjquauvumqety)this.sndHandler).bridge$shouldIgnoreVolumeSettings()) {
      cir.setReturnValue(s.getVolume());
   }
}
```

and the 1.12 equivalent on `getClampedVolume$v1_12`. So `ignoreVolume=true`
skips both the pool-entry volume and the category multiplier; the Lunar path
has already applied its own category volume. **[LOCAL]**

### 3.5 Volume and pitch math

Vanilla (`SoundManager.java` lines 419-430): **[LOCAL]**

```java
private float getNormalizedPitch(ISound sound, SoundPoolEntry entry) {
    return (float)MathHelper.clamp_double((double)sound.getPitch() * entry.getPitch(), 0.5D, 2.0D);
}
private float getNormalizedVolume(ISound sound, SoundPoolEntry entry, SoundCategory category) {
    return (float)MathHelper.clamp_double((double)sound.getVolume() * entry.getVolume(), 0.0D, 1.0D)
         * this.getSoundCategoryVolume(category);
}
private float getSoundCategoryVolume(SoundCategory category) {
    return category != null && category != SoundCategory.MASTER
        ? this.options.getSoundLevel(category) : 1.0F;
}
```

`MASTER` is not multiplied here: it is applied once as
`sndSystem.setMasterVolume(...)` (line 133) and updated on category changes
(lines 158-184). Pitch is hard-clamped to **[0.5, 2.0]**; Lunar's direct path
does **not** clamp.

The Lunar general volume is a second multiplier on top of the per-sound volume:

```java
// ixeovkyjwepmep.asrpvxkongbfpr
float var1 = option.udqoegmmbwqlga().get() / 100.0F;         // per-sound volume
float var2 = general.lunarSoundsVolume / 100.0F;              // general setting
return var1 * var2;
```

### 3.6 Positional sound

Vanilla positional path:

- `PositionedSound` defaults `attenuationType = LINEAR`, `volume = 1.0F`,
  `pitch = 1.0F`, position `0,0,0` (`PositionedSound.java` lines 8-17).
- `PositionedSoundRecord.create(id)` -> volume 1.0, pitch 1.0, `NONE`, origin;
  `create(id, pitch)` -> volume 0.25; `create(id, x, y, z)` -> volume 4.0,
  `LINEAR`.
- `SoundManager.setListener` sets the listener position at eye height and the
  orientation from yaw/pitch every frame (lines 497-519).
- Server sound packets carry fixed-point coordinates (`x*8`) and pitch as a
  byte divided by 63 (`S29PacketSoundEffect.java` lines 12-30, 74-98).

Lunar side: `SoundAttenuationType` is just `NONE, LINEAR`, converted to the
vanilla `AttenuationType` ordinals in `bridge$play`. The direct Lunar path
computes its own rolloff (section 3.2) and always uses a streaming source.

### 3.7 Voice / replay audio

`com.moonsworth.lunar.client.audio.ogg` is a pure-Java OGG page muxer, not a
decoder. `OggPage` writes the capture pattern `OggS` (bytes 79 103 103 83),
version 0, header flags where bit 1 = continued, bit 2 = BOS, bit 4 = EOS,
little-endian granule position, serial, sequence, CRC-32 (poly `0x04C11DB7`,
constant `79764919`), page-segment count and the lacing table (255-byte
segments). The jar ships a second copy of the same code under
`...util.hxcwhhhdwpayja.lszxucvwzmgyip.bxevwephvnezip`, called from
`sahtozggkntqgj` in the same package (the voice/replay recording path)
**[INFERRED]**. **[LOCAL]** for the code itself.

`AudioSampleFormat` maps the recording layout to OpenAL constants:
`MONO8 = 4352`, `MONO16 = 4353`, `STEREO8 = 4354`, `STEREO16 = 4355`.
`MusicTrack` is the replay music record (name + two strings). `vavi-sound`
supplies sampled-audio decoding beyond OGG/MP3 and is patched for short reads
at EOF. `lunar_lib-wasapi` is declared as a genesis library with no mixins.
**[LOCAL]**

---

## 4. Music system

Two independent layers:

1. **Vanilla** `MusicTicker` with fixed delay ranges. **[LOCAL]**

```java
MENU  (minecraft:music.menu, 20, 600)
GAME  (minecraft:music.game, 12000, 24000)
CREATIVE (minecraft:music.game.creative, 1200, 3600)
CREDITS (minecraft:music.game.end.credits, MAX, MAX)
NETHER (minecraft:music.game.nether, 1200, 3600)
END_BOSS (minecraft:music.game.end.dragon, 0, 0)
END (minecraft:music.game.end, 6000, 24000)
```

2. **Lunar event music** through the bridge:

- `bridge$playLunarMusic(id)` opens a looping streaming source at volume
  **0.1F**, pitch 1.0.
- `bridge$setLunarMusicVolume(v)` sets `v * 0.1F`.
- `bridge$stopPlayingLunarMusic()` stops the tracked channel.
- `bridge$stopVanillaMusic()` stops `MusicTicker.currentMusic` directly.

Menu and seasonal players use this. The Christmas music player
(`rndfrzbzkbwofh`) rotates five tracks with hard-coded durations in seconds
(166, 237, 119, 139, 114) and cancels vanilla `music` sounds while it is
playing. Its volume is `configured / 10` and defaults to 0.5 when unset. **[LOCAL]**

```
lunar:sound/jingle_through_the_snow.ogg   166 s
lunar:sound/twelve_days_of_christmas.ogg  237 s
lunar:sound/we_wish_you.ogg               119 s
lunar:sound/jingle_bells.ogg              139 s
lunar:sound/silent_night.ogg              114 s
```

### 4.1 Jams / music library

`StyngrSong` (`com/moonsworth/lunar/client/audio/music/StyngrSong.java`) is the
serialized track record: **[LOCAL]**

```java
@SerializedName("id") int id;
@SerializedName("styngrId") UUID styngrId;
@SerializedName("name") String name;
@SerializedName("image") String image;
@SerializedName("song") String song;
@SerializedName("artist") String artist;
@SerializedName("album") String album;
@SerializedName("lyrics") String lyrics;
@SerializedName("durationMillis") long durationMillis;
@SerializedName("copyrightSafe") boolean copyrightSafe;
@SerializedName("genres") String[] genres;
```

The live `~/.lunarclient/settings/game/jams.json` is an array of these records
with cover art on `musicassets.lunarclientprod.com`. Playback goes through the
emote/jam session manager (`jdqsdivcadrhqo`): it calls `bridge$playMp3FromURL`
for the jam, tracks the channel per player UUID, updates volume per player
(own vs others), and calls `bridge$destroySound` on stop/disconnect. Music
files are served from `rewind.lunarclientcdn.com/music/` **[PRIOR: 37 §5]**.

---

## 5. Sound assets

`assets/lunar/sound` in the installed jar: **15 files, 11,045,718 bytes**.
**[LOCAL]**

| File | Bytes | Consumer |
|---|---|---|
| `friend_message.ogg` | 20,829 | friend-message notification |
| `heartbeat.ogg` | 11,868 | low-health heartbeat (`DAMAGE_TINT` -> `heartbeatAudio`) |
| `transition.ogg` | 20,015 | menu open/close transition |
| `voice_up.ogg` | 10,819 | voice-chat volume up |
| `voice_down.ogg` | 10,301 | voice-chat volume down |
| `spray/spraySound1.ogg` | 9,335 | spray placement |
| `spray/spraySound2.ogg` | 10,085 | spray placement |
| `spray/spraySound3.ogg` | 10,077 | spray placement |
| `spray/spraySound4.ogg` | 10,923 | spray placement |
| `jingle_bells.ogg` | 1,786,856 | Christmas music |
| `jingle_through_the_snow.ogg` | 2,108,545 | Christmas music |
| `silent_night.ogg` | 1,534,821 | Christmas music |
| `twelve_days_of_christmas.ogg` | 3,153,475 | Christmas music |
| `we_wish_you.ogg` | 2,274,631 | Christmas music |
| `sound_id_map.json` | 73,138 | Sound Changer/alias resolution |

Plus `assets/lunar/sound_mod/sound_mappings.json` (29,683 bytes) for display
names. There is no `sounds.json`; none of these are registry entries.

The live `~/.lunarclient/sounds` directory and the profile `killsounds`
directory are both empty on this install. **[LOCAL]**

---

## 6. Feature sounds

### 6.1 Kill Sounds

Module id `KILL_SOUNDS` ("Kill Sounds"), class
`com.moonsworth.lunar.client.mod.combat.killsounds.KillSounds`. Mode is off by
default (`super(false)`). **[LOCAL]**

Six sound slots (`KillSoundType`): `PLAYER_KILL`, `MELEE_KILL`, `BOW_KILL`,
`ROD_KILL`, `THROWABLE_KILL`, `BEDWARS_WIN`; default type is `PLAYER_KILL`.

Per-slot settings (`KillSoundSettings`): `volume = 100` (0-100), `fileName`,
nullable linked `KillSoundEntry`, `isEnabled`.

Kill sound files: `<profile>/killsounds`, extensions **mp3, wav**, watched by a
`DirectoryWatcher` that refreshes the dropdown list. Playback:

```java
Path path5 = this.method14().toPath().resolve(killsounds3.getFileName());
float value6 = killsounds3.getVolume() / 100.0F;
Ref.method3().bridge$getSoundHandler().bridge$playMp3FromURL(path5.toUri().toString(), value6, false, false);
```

i.e. a non-streaming static MP3/WAV source with no attenuation. **[LOCAL]**

Detection pipeline (`KillSoundTracker`):

| Trigger | How it becomes a kill |
|---|---|
| `EventProjectileSpawn` | remembers projectile entity ids fired by the local player (or spawned within **3.0 blocks**) |
| `EventProjectileHit` | if the projectile is tracked and hit an entity, emits `ARROW`; otherwise resolves by projectile type |
| `EventProjectileRemove` | same, emits `ARROW`/`ROD`/`THROWABLE` |
| `EventAttack` | melee hit on an entity with `hurtTime == 0` emits `MELEE` |
| `TypedChatMessage` | parses the death message for the victim name |
| `EventTitle` | on Bed Wars, title containing `VICTORY!` plays `BEDWARS_WIN` |

A 15-second Guava cache maps player names to `KillEvent`; the chat path looks up
the name, invalidates it, and plays the matching type or falls back to
`PLAYER_KILL`. For throwables with no hit event it expands the projectile box by
1 block and checks intersections with player boxes.

Two chat parsers run:

- `DeathMessageKillParser`: a `death.*` translatable component with >= 2
  arguments; arg 1 is the victim, arg 2 the killer; matches the local player's
  name against the killer.
- `ChatPatternKillMessageParser`: loads `kill-sound-chat-patterns.json` from the
  multiver data dir (`LunarConstants.field12` / `yuwbictomkpqsz.zrxelvxjnntkah`).

`KillSoundFilter` fields are `name`, `patterns`, `type`, `gameTypes`, matched
against the Hypixel flag and the current game type. `type` is `HYPIXEL`,
`OTHER` or `ALL`; a filter applies when `type == ALL || type == HYPIXEL == isHypixel`
and `gameTypes` is empty or contains the current game type. Each pattern
substitutes `<username>` with `Pattern.quote(localName)` and `<target>` with the
named group `(?<target>\b[a-zA-Z0-9_-]{3,16}\b)`. Compiled patterns are cached
for 5 minutes.

### 6.2 UI and menu sounds

- Button click: `gui.button.press` on 1.8-style versions, `ui.button.click` on
  modern versions, with a **50 ms** debounce (`guqxwzteavxnzn`). **[LOCAL]**
- Menu transition: `lunar:sound/transition.ogg` via `bridge$playSound`, volume
  1.0 because the domain is `lunar`.
- Success/failure callbacks in the main menu: `entity.firework_rocket.blast`
  (or version-specific fireworks id) and `entity.villager.hurt`.

### 6.3 Other Lunar sounds

| Sound | Trigger | Setting |
|---|---|---|
| `heartbeat.ogg` | low health, faster as health drops | `DAMAGE_TINT` -> `heartbeatAudio` + volume |
| `friend_message.ogg` | friend message/notification | friends feature |
| `voice_up.ogg` / `voice_down.ogg` | voice chat volume | voice settings |
| `spraySound1..4.ogg` | spray placed; chosen by `spray.hashCode() & 3` | cosmetic |
| Christmas OGGs | seasonal menu music | music player |
| Jam MP3s | emote "jam" music | own/others volume |

Spray selection is from dossier 51 §6.1 **[PRIOR]**, confirmed against the live
jar strings.

---

## 7. Sound settings Lunar exposes

### 7.1 Vanilla categories

Nine categories (`MASTER`, `MUSIC`, `RECORDS`, `WEATHER`, `BLOCKS`, `MOBS`,
`ANIMALS`, `PLAYERS`, `AMBIENT`), each persisted as
`soundCategory_<name>:<float>` in `options.txt`, default **1.0**
(`GameSettings.java` lines 1041-1045, 1169-1171, 1189-1197). **[LOCAL]**

### 7.2 Lunar settings

| Setting | Type / range | Default | Where |
|---|---|---|---|
| `lunarSoundsVolume` | int 0-100 | **100** | General settings |
| per-sound `volume` | int 0-100 | **25** (option builder); kill slots default 100 | each sound option |
| Better Sounds per-sound volume | int 0-100 | **100** per registered sound | `sound_settings.txt` |
| kill slot volume | int 0-100 | **100** | `KILL_SOUNDS.json` / feature config |
| `sound_settings.txt` | JSON, `version: 44`, `coreVersion: 4` | empty object | profile settings |

`lunarSoundsVolume` is registered as an integer option with
`.piupzoeqgpepoe(100)` and `.gjvgxrmhgirypm(0, 100)` (`sgoqurayaastem` lines
220-223). The per-sound child slider is `0..100` with builder default 25
(`cxjsbftrypfunq` lines 55-57, 144).

### 7.3 Named sound settings seen in the language file

`lunarSoundsVolume`, `soundsVolume`, `volume`, `heartbeatAudio`,
`chatPingSound`, `chatTabSound`, `chatPopupsSound`, `fishingSoundIndicator`,
`backpackOpeningSound`, `outbidAlertSound`, `outbidAlertSoundInOtherGames`,
`stopBonzoStaffSounds`, `stopRatSounds`, `voiceActivationSound`,
`speakerVolume`, `playerKillSound`, `meleeKillSound`, `bowKillSound`,
`rodKillSound`, `throwableKillSound`, `bedwarsWinSound`, `chimeSound`,
`attackIndicatorPlaySoundVanilla`, `attackIndicatorPlaySoundCustom`,
`fallingHitSound`, `etherwarpValidSound`, `etherwarpInvalidSound`,
`breakAlertSound`, `muteAlertSound`, `playThunderSound`, `muteVacuumSounds`,
`skyblockSeaCreatureAlertSound`, `replayGameSounds`, `jams` own/others volume.
**[LOCAL]** (`lang/lunar/en_US.json`)

---

## 8. Delta vs our repo

What we already have:

- `crates/ojbs-core/src/chat_patterns.rs` parses `kill-sound-chat-patterns.json`
  (`PatternKind::KillSound`, group `type`/`gameTypes`, template placeholders).
- `crates/ojbs-core/src/modules.rs` lists `killsounds`, `soundchanger`,
  `audiosubtitles`, `mumblelink`.
- `crates/ojbs-core/src/apollo/common.rs` and `pingmarker.rs` model Apollo
  `Sound` / `SimpleResourceLocationSound` protobufs.
- `crates/ojbs-render/src/gecko.rs` parses `sound_effects` into
  `InstructionKind::Sound` but nothing consumes it.
- `crates/ojbs-launch/assets/lunar-config/.../sound_settings.txt`,
  `KILL_SOUNDS.json`, `SOUND_CHANGER.json` exist as defaults.
- The Java helper has **no** sound code (`playSound`/SoundHandler absent).

What is missing:

| Capability | Lunar | Ours | Add where |
|---|---|---|---|
| Play a registered sound | `bridge$playSound` / `bridge$play` | none | Java helper reflection: `Minecraft.getMinecraft().getSoundHandler().playSound(PositionedSoundRecord...)` |
| Play a local file | `playMp3FromURL` | none | Java helper: paulscode `newSource`/`newStreamingSource` with `staticmp3` codec, or Java Sound `Clip` for wav |
| Positional sound | `PositionedSoundRecord` + listener | none | helper `playSoundAt(id, x,y,z, vol, pitch)` with `AttenuationType.LINEAR` |
| Enumerate registry | `bridge$getAllRegisteredSounds` | none | helper `getAllRegisteredSounds()` via `SoundRegistry` map |
| Per-sound volume | `setPlayingSoundVolume` + `getVolume()` wrap | none | helper walks `SoundManager.playingSounds` and calls `sndSystem.setVolume` |
| Sound id alias map | `sound_id_map.json` | none | `crates/ojbs-core/src/sound.rs` loader + resolver |
| Sound option model | `{value, volume}` with `none`/`file:`/`custom:`/resource | none | `ojbs-core` config struct + serde |
| Kill sound triggers | chat + death + projectile + title | patterns only | `ojbs-core` event model + helper play |
| Better Sounds UI | per registered sound slider | module name only | HUD/settings panel + `sound_settings.txt` persistence |
| Music system | vanilla + jams + Christmas | none | new `ojbs-audio` or `ojbs-render` mixer |
| Gecko sound markers | dispatched | parsed only | `ojbs-render` callback into sound layer |

---

## Appendix A - `sound_mappings.json` schema

Path `assets/lunar/sound_mod/sound_mappings.json`, SHA-256
`435FBD4257CF01AC3E3648D729A47C0F97196B8EA3706CB850ECCDC43225CB0C`. **[LOCAL]**

```text
{
  "modern": {
    "name_mappings":     { "<sound id>": "<display name>" },   // 276
    "category_mappings": { "<category>": { "pretty_name": "...",
                                           "sub_mappings": { "<sub>": { "pretty_name": "..." } } } } // 6
  },
  "legacy": { same shape, 74 names / 5 categories }
}
```

Modern categories: `music_disc`, `item`, `ui`, `ambient`, `block`, `entity`.
Legacy categories: `mob`, `item`, `note`, `step`, `dig`. The `Soundchanger`
loader reads `modern` or `legacy` depending on the Minecraft version, flattens
`sub_mappings` into dotted paths (`block.wooden_button`), and uses the result to
label the sound list.

---

## Appendix B - `kill-sound-chat-patterns.json` (complete)

Path in install: `%USERPROFILE%\.lunarclient\offline\multiver\kill-sound-chat-patterns.json`
(963 bytes). SHA-256 of the multiver-full copy:
`E5B6BEBF829C3EC5F0E3E447CC84C338AF49B2A59111B9FEF47673362A93AA41`. **[LOCAL]**

```json
[
  {
    "name": "MINECRAFT_DEFAULTS",
    "patterns": [
      "^<target> was (killed|slain|shot|squashed|smashed|fireballed|impaled|skewered|pummelled|blown up|doomed to fall|stung to death|frozen to death|fell too far and was finished|roasted in dragon's breath) by \\b<username>\\b",
      "^<target> .* (whilst fighting|whilst trying to escape|whilst trying to hurt) \\b<username>\\b",
      "^<target> (died because of|walked into the danger zone due to|didn't want to live in the same world as|tried to swim in lava to escape|was shot by a skull from|fell too far and was finished by) \\b<username>\\b",
      "^<target> went off with a bang due to a firework fired from .{1,50} by \\b<username>\\b"
    ],
    "type": "ALL",
    "gameTypes": []
  },
  {
    "name": "HYPIXEL_GAMEMODES",
    "patterns": ["^<target>.* (was|by|of|to|on|for|with|from|while) .*\\b<username>\\b"],
    "type": "HYPIXEL",
    "gameTypes": ["BEDWARS", "SKYWARS", "DUELS"]
  }
]
```

---

## Appendix C - `sound_id_map.json` complete entry dump

Generated from the shipped JSON, one entry per line: `key => alias1, alias2`.
896 entries, 1176 alias edges.

`	ext
minecraft:ambient.cave => minecraft:ambient.cave.cave
minecraft:ambient.cave.cave => minecraft:ambient.cave
minecraft:ambient.weather.rain => minecraft:weather.rain
minecraft:ambient.weather.thunder => minecraft:entity.lightning.thunder, minecraft:entity.lightning_bolt.thunder
minecraft:block.anvil.break => minecraft:dig.stone
minecraft:block.anvil.destroy => minecraft:random.anvil_break
minecraft:block.anvil.fall => minecraft:step.stone
minecraft:block.anvil.hit => minecraft:step.stone
minecraft:block.anvil.land => minecraft:random.anvil_land
minecraft:block.anvil.place => minecraft:random.anvil_land
minecraft:block.anvil.step => minecraft:step.stone
minecraft:block.anvil.use => minecraft:random.anvil_use
minecraft:block.cave_vines.fall => minecraft:block.vine.step
minecraft:block.cave_vines.hit => minecraft:block.vine.step
minecraft:block.cave_vines.pick_berries => minecraft:item.sweet_berries.pick_from_bush
minecraft:block.cave_vines.step => minecraft:block.vine.step
minecraft:block.chest.close => minecraft:random.chestclosed
minecraft:block.chest.open => minecraft:random.chestopen
minecraft:block.cloth.break => minecraft:dig.cloth, minecraft:block.wool.break
minecraft:block.cloth.fall => minecraft:dig.cloth, minecraft:block.wool.fall
minecraft:block.cloth.hit => minecraft:step.cloth, minecraft:block.wool.hit
minecraft:block.cloth.place => minecraft:step.cloth, minecraft:block.wool.place
minecraft:block.cloth.step => minecraft:step.cloth, minecraft:block.wool.step
minecraft:block.comparator.click => minecraft:random.click
minecraft:block.dispenser.dispense => minecraft:gui.button.press
minecraft:block.dispenser.fail => minecraft:gui.button.press
minecraft:block.dispenser.launch => minecraft:random.bow
minecraft:block.end_gateway.spawn => minecraft:random.explode
minecraft:block.ender_chest.close => minecraft:block.enderchest.close
minecraft:block.ender_chest.open => minecraft:block.enderchest.open
minecraft:block.enderchest.close => minecraft:block.ender_chest.close
minecraft:block.enderchest.open => minecraft:block.ender_chest.open
minecraft:block.fire.ambient => minecraft:fire.fire
minecraft:block.fire.extinguish => minecraft:random.fizz
minecraft:block.glass.break => minecraft:dig.glass
minecraft:block.glass.fall => minecraft:step.stone
minecraft:block.glass.hit => minecraft:step.stone
minecraft:block.glass.place => minecraft:dig.stone
minecraft:block.glass.step => minecraft:step.stone
minecraft:block.grass.break => minecraft:dig.grass
minecraft:block.grass.fall => minecraft:step.grass
minecraft:block.grass.hit => minecraft:step.grass
minecraft:block.grass.place => minecraft:dig.grass
minecraft:block.grass.step => minecraft:step.grass
minecraft:block.gravel.break => minecraft:dig.gravel
minecraft:block.gravel.fall => minecraft:step.gravel
minecraft:block.gravel.hit => minecraft:step.gravel
minecraft:block.gravel.place => minecraft:dig.gravel
minecraft:block.gravel.step => minecraft:step.gravel
minecraft:block.growing_plant.crop => minecraft:mob.sheep.shear, minecraft:entity.mooshroom.shear, minecraft:entity.snow_golem.shear
minecraft:block.hanging_sign.waxed_interact_fail => minecraft:block.sign.waxed_interact_fail
minecraft:block.ladder.break => minecraft:dig.wood
minecraft:block.ladder.fall => minecraft:step.ladder
minecraft:block.ladder.hit => minecraft:step.ladder
minecraft:block.ladder.place => minecraft:dig.wood
minecraft:block.ladder.step => minecraft:step.ladder
minecraft:block.lava.ambient => minecraft:liquid.lava
minecraft:block.lava.extinguish => minecraft:random.fizz
minecraft:block.lava.pop => minecraft:liquid.lavapop
minecraft:block.lever.click => minecraft:random.click
minecraft:block.lily_pad.place => minecraft:block.waterlily.place
minecraft:block.lodestone.break => minecraft:dig.stone, minecraft:entity.armorstand.place
minecraft:block.lodestone.fall => minecraft:step.stone, minecraft:block.stone.fall
minecraft:block.lodestone.hit => minecraft:step.stone, minecraft:block.stone.hit
minecraft:block.lodestone.step => minecraft:step.stone, minecraft:block.stone.step
minecraft:block.metal.break => minecraft:dig.stone
minecraft:block.metal.fall => minecraft:step.stone
minecraft:block.metal.hit => minecraft:step.stone
minecraft:block.metal.place => minecraft:dig.stone
minecraft:block.metal.step => minecraft:step.stone
minecraft:block.metal_pressureplate.click_off => minecraft:random.click, minecraft:ui.button.click
minecraft:block.metal_pressureplate.click_on => minecraft:random.click, minecraft:ui.button.click
minecraft:block.note.basedrum => minecraft:note.bd, minecraft:block.note_block.basedrum
minecraft:block.note.bass => minecraft:note.bassattack, minecraft:block.note_block.bass
minecraft:block.note.bell => minecraft:block.note_block.bell
minecraft:block.note.chime => minecraft:block.note_block.chime
minecraft:block.note.flute => minecraft:block.note_block.flute
minecraft:block.note.guitar => minecraft:block.note_block.guitar
minecraft:block.note.harp => minecraft:note.harp, minecraft:block.note_block.harp
minecraft:block.note.hat => minecraft:note.hat, minecraft:block.note_block.hat
minecraft:block.note.pling => minecraft:note.pling, minecraft:block.note_block.pling
minecraft:block.note.snare => minecraft:note.snare, minecraft:block.note_block.snare
minecraft:block.note.xylophone => minecraft:block.note_block.xylophone
minecraft:block.note_block.basedrum => minecraft:note.bd, minecraft:block.note.basedrum
minecraft:block.note_block.bass => minecraft:note.bassattack, minecraft:block.note.bass
minecraft:block.note_block.bell => minecraft:block.note.bell
minecraft:block.note_block.chime => minecraft:block.note.chime
minecraft:block.note_block.flute => minecraft:block.note.flute
minecraft:block.note_block.guitar => minecraft:block.note.guitar
minecraft:block.note_block.harp => minecraft:note.harp, minecraft:block.note.harp
minecraft:block.note_block.hat => minecraft:note.hat, minecraft:block.note.hat
minecraft:block.note_block.imitate.creeper => minecraft:game.tnt.primed, minecraft:entity.parrot.imitate.creeper
minecraft:block.note_block.imitate.ender_dragon => minecraft:mob.enderdragon.growl, minecraft:entity.parrot.imitate.enderdragon, minecraft:entity.parrot.imitate.ender_dragon
minecraft:block.note_block.imitate.piglin => minecraft:entity.parrot.imitate.piglin
minecraft:block.note_block.imitate.skeleton => minecraft:mob.skeleton.say, minecraft:entity.parrot.imitate.skeleton
minecraft:block.note_block.imitate.wither_skeleton => minecraft:entity.parrot.imitate.wither_skeleton
minecraft:block.note_block.imitate.zombie => minecraft:mob.zombie.say, minecraft:entity.parrot.imitate.zombie
minecraft:block.note_block.pling => minecraft:note.pling, minecraft:block.note.pling
minecraft:block.note_block.snare => minecraft:note.snare, minecraft:block.note.snare
minecraft:block.note_block.xylophone => minecraft:block.note.xylophone
minecraft:block.piston.contract => minecraft:tile.piston.in
minecraft:block.piston.extend => minecraft:tile.piston.out
minecraft:block.poplar_leaves.break => minecraft:block.leaf_litter.break
minecraft:block.poplar_leaves.fall => minecraft:block.leaf_litter.fall
minecraft:block.poplar_leaves.hit => minecraft:block.leaf_litter.hit
minecraft:block.poplar_leaves.place => minecraft:block.leaf_litter.place
minecraft:block.poplar_leaves.step => minecraft:block.leaf_litter.step
minecraft:block.portal.ambient => minecraft:portal.portal
minecraft:block.portal.travel => minecraft:portal.travel
minecraft:block.portal.trigger => minecraft:portal.trigger
minecraft:block.redstone_torch.burnout => minecraft:random.fizz
minecraft:block.sand.break => minecraft:dig.sand
minecraft:block.sand.fall => minecraft:step.sand
minecraft:block.sand.hit => minecraft:step.sand
minecraft:block.sand.place => minecraft:dig.sand
minecraft:block.sand.step => minecraft:step.sand
minecraft:block.sculk.fall => minecraft:block.sculk_sensor.fall
minecraft:block.sculk.hit => minecraft:block.sculk_sensor.hit
minecraft:block.sculk.step => minecraft:block.sculk_sensor.step
minecraft:block.sculk_catalyst.bloom => minecraft:particle.soul_escape
minecraft:block.sculk_shrieker.fall => minecraft:block.sculk_sensor.fall
minecraft:block.sculk_shrieker.hit => minecraft:block.sculk_sensor.hit
minecraft:block.sculk_shrieker.step => minecraft:block.sculk_sensor.step
minecraft:block.sculk_vein.fall => minecraft:block.sculk_sensor.fall
minecraft:block.sculk_vein.hit => minecraft:block.sculk_sensor.hit
minecraft:block.sculk_vein.step => minecraft:block.sculk_sensor.step
minecraft:block.shelf.break => minecraft:block.chiseled_bookshelf.break
minecraft:block.shelf.fall => minecraft:block.chiseled_bookshelf.fall
minecraft:block.shelf.hit => minecraft:block.chiseled_bookshelf.hit
minecraft:block.shelf.place => minecraft:block.chiseled_bookshelf.place
minecraft:block.shelf.step => minecraft:block.chiseled_bookshelf.step
minecraft:block.slime.break => minecraft:mob.slime.big, minecraft:block.slime_block.break
minecraft:block.slime.fall => minecraft:mob.slime.small, minecraft:block.slime_block.fall
minecraft:block.slime.hit => minecraft:mob.slime.small, minecraft:block.slime_block.hit
minecraft:block.slime.place => minecraft:mob.slime.big, minecraft:block.slime_block.place
minecraft:block.slime.step => minecraft:mob.slime.small, minecraft:block.slime_block.step
minecraft:block.slime_block.break => minecraft:mob.slime.big, minecraft:block.slime.break
minecraft:block.slime_block.fall => minecraft:mob.slime.small, minecraft:block.slime.fall
minecraft:block.slime_block.hit => minecraft:mob.slime.small, minecraft:block.slime.hit
minecraft:block.slime_block.place => minecraft:mob.slime.big, minecraft:block.slime.place
minecraft:block.slime_block.step => minecraft:mob.slime.small, minecraft:block.slime.step
minecraft:block.sniffer.egg_crack => minecraft:block.sniffer_egg.crack
minecraft:block.sniffer.egg_hatch => minecraft:block.sniffer_egg.hatch
minecraft:block.sniffer_egg.crack => minecraft:block.sniffer.egg_crack
minecraft:block.sniffer_egg.hatch => minecraft:block.sniffer.egg_hatch
minecraft:block.snow.break => minecraft:dig.snow
minecraft:block.snow.fall => minecraft:dig.snow
minecraft:block.snow.hit => minecraft:step.snow
minecraft:block.snow.place => minecraft:step.snow
minecraft:block.snow.step => minecraft:step.snow
minecraft:block.spawner.fall => minecraft:block.spawner.hit
minecraft:block.stone.break => minecraft:dig.stone
minecraft:block.stone.fall => minecraft:step.stone
minecraft:block.stone.hit => minecraft:step.stone
minecraft:block.stone.place => minecraft:dig.stone
minecraft:block.stone.step => minecraft:step.stone
minecraft:block.stone_button.click_off => minecraft:random.click
minecraft:block.stone_button.click_on => minecraft:random.click
minecraft:block.stone_pressureplate.click_off => minecraft:gui.button.press, minecraft:ui.button.click
minecraft:block.stone_pressureplate.click_on => minecraft:gui.button.press, minecraft:ui.button.click
minecraft:block.sweet_berry_bush.pick_berries => minecraft:item.sweet_berries.pick_from_bush
minecraft:block.trial_spawner.ambient_charged => minecraft:block.trial_spawner.ambient_ominous
minecraft:block.trial_spawner.ambient_ominous => minecraft:block.trial_spawner.ambient_charged
minecraft:block.trial_spawner.charge_activate => minecraft:block.trial_spawner.ominous_activate
minecraft:block.trial_spawner.ominous_activate => minecraft:block.trial_spawner.charge_activate
minecraft:block.tripwire.attach => minecraft:gui.button.press
minecraft:block.tripwire.click_off => minecraft:random.click
minecraft:block.tripwire.click_on => minecraft:random.click
minecraft:block.tripwire.detach => minecraft:random.bowhit
minecraft:block.vine.fall => minecraft:block.vine.step
minecraft:block.vine.hit => minecraft:step.grass, minecraft:block.grass.hit
minecraft:block.water.ambient => minecraft:liquid.water
minecraft:block.waterlily.place => minecraft:block.lily_pad.place
minecraft:block.wet_sponge.dries => minecraft:random.fizz, minecraft:block.lava.extinguish
minecraft:block.wood.break => minecraft:dig.wood
minecraft:block.wood.fall => minecraft:step.wood
minecraft:block.wood.hit => minecraft:step.wood
minecraft:block.wood.place => minecraft:dig.wood
minecraft:block.wood.step => minecraft:step.wood
minecraft:block.wood_button.click_off => minecraft:random.wood_click, minecraft:block.wooden_button.click_off
minecraft:block.wood_button.click_on => minecraft:random.wood_click, minecraft:block.wooden_button.click_on
minecraft:block.wood_pressureplate.click_off => minecraft:random.click, minecraft:ui.button.click
minecraft:block.wood_pressureplate.click_on => minecraft:random.click, minecraft:ui.button.click
minecraft:block.wooden_button.click_off => minecraft:random.wood_click, minecraft:block.wood_button.click_off
minecraft:block.wooden_button.click_on => minecraft:random.wood_click, minecraft:block.wood_button.click_on
minecraft:block.wooden_door.close => minecraft:random.door_close
minecraft:block.wooden_door.open => minecraft:random.door_open
minecraft:block.wool.break => minecraft:dig.cloth, minecraft:block.cloth.break
minecraft:block.wool.fall => minecraft:dig.cloth, minecraft:block.cloth.fall
minecraft:block.wool.hit => minecraft:step.cloth, minecraft:block.cloth.hit
minecraft:block.wool.place => minecraft:step.cloth, minecraft:block.cloth.place
minecraft:block.wool.step => minecraft:step.cloth, minecraft:block.cloth.step
minecraft:creeper.primed => minecraft:entity.creeper.primed
minecraft:dig.cloth => minecraft:block.cloth.break, minecraft:block.wool.break
minecraft:dig.glass => minecraft:block.glass.break
minecraft:dig.grass => minecraft:block.grass.break
minecraft:dig.gravel => minecraft:block.gravel.break
minecraft:dig.sand => minecraft:block.sand.break
minecraft:dig.snow => minecraft:block.snow.break
minecraft:dig.stone => minecraft:block.stone.break
minecraft:dig.wood => minecraft:block.wood.break
minecraft:entity.armadillo.unroll => minecraft:entity.armadillo.unroll_finish
minecraft:entity.armadillo.unroll_finish => minecraft:entity.armadillo.unroll
minecraft:entity.armor_stand.break => minecraft:entity.armorstand.break
minecraft:entity.armor_stand.fall => minecraft:dig.wood, minecraft:entity.armorstand.fall
minecraft:entity.armor_stand.hit => minecraft:entity.armorstand.hit
minecraft:entity.armor_stand.place => minecraft:dig.stone, minecraft:entity.armorstand.place
minecraft:entity.armorstand.break => minecraft:entity.armor_stand.break
minecraft:entity.armorstand.fall => minecraft:dig.wood, minecraft:entity.armor_stand.fall
minecraft:entity.armorstand.hit => minecraft:entity.armor_stand.hit
minecraft:entity.armorstand.place => minecraft:dig.stone, minecraft:entity.armor_stand.place
minecraft:entity.arrow.hit => minecraft:random.bowhit
minecraft:entity.arrow.hit_player => minecraft:random.successful_hit
minecraft:entity.arrow.shoot => minecraft:random.bow
minecraft:entity.axolotl.swim => minecraft:entity.dolphin.swim
minecraft:entity.baby_cat.purr => minecraft:mob.cat.purr, minecraft:entity.cat.purr
minecraft:entity.bat.ambient => minecraft:mob.bat.idle
minecraft:entity.bat.death => minecraft:mob.bat.death
minecraft:entity.bat.hurt => minecraft:mob.bat.hurt
minecraft:entity.bat.loop => minecraft:mob.bat.loop
minecraft:entity.bat.takeoff => minecraft:mob.bat.takeoff
minecraft:entity.blaze.ambient => minecraft:mob.blaze.breathe
minecraft:entity.blaze.burn => minecraft:fire.fire
minecraft:entity.blaze.death => minecraft:mob.blaze.death
minecraft:entity.blaze.hurt => minecraft:mob.blaze.hit
minecraft:entity.blaze.shoot => minecraft:mob.ghast.fireball
minecraft:entity.bobber.retrieve => minecraft:entity.fishing_bobber.retrieve
minecraft:entity.bobber.splash => minecraft:random.splash, minecraft:entity.fishing_bobber.splash
minecraft:entity.bobber.throw => minecraft:entity.fishing_bobber.throw
minecraft:entity.bogged.shear => minecraft:mob.sheep.shear, minecraft:entity.mooshroom.shear, minecraft:entity.snow_golem.shear
minecraft:entity.camel.saddle => minecraft:mob.horse.leather, minecraft:entity.horse.saddle
minecraft:entity.cat.ambient => minecraft:mob.cat.meow
minecraft:entity.cat.death => minecraft:mob.cat.hitt
minecraft:entity.cat.hiss => minecraft:mob.cat.hiss
minecraft:entity.cat.hurt => minecraft:mob.cat.hitt
minecraft:entity.cat.purr => minecraft:mob.cat.purr
minecraft:entity.cat.purreow => minecraft:mob.cat.purreow
minecraft:entity.cat_royal.beg_for_food => minecraft:entity.cat.beg_for_food
minecraft:entity.cat_royal.eat => minecraft:entity.cat.eat
minecraft:entity.cat_royal.purr => minecraft:mob.cat.purr, minecraft:entity.cat.purr
minecraft:entity.chicken.ambient => minecraft:mob.chicken.say
minecraft:entity.chicken.death => minecraft:mob.chicken.hurt
minecraft:entity.chicken.egg => minecraft:mob.chicken.plop
minecraft:entity.chicken.hurt => minecraft:mob.chicken.hurt
minecraft:entity.chicken.step => minecraft:mob.chicken.step
minecraft:entity.copper_golem.shear => minecraft:mob.sheep.shear, minecraft:entity.mooshroom.shear, minecraft:entity.snow_golem.shear
minecraft:entity.cow.ambient => minecraft:mob.cow.say
minecraft:entity.cow.death => minecraft:mob.cow.hurt
minecraft:entity.cow.hurt => minecraft:mob.cow.hurt
minecraft:entity.cow.step => minecraft:mob.cow.step
minecraft:entity.cow_moody.step => minecraft:mob.cow.step, minecraft:entity.cow.step
minecraft:entity.creeper.death => minecraft:mob.creeper.death
minecraft:entity.creeper.hurt => minecraft:mob.creeper.say
minecraft:entity.creeper.primed => minecraft:creeper.primed
minecraft:entity.donkey.ambient => minecraft:mob.horse.donkey.idle
minecraft:entity.donkey.angry => minecraft:mob.horse.donkey.angry
minecraft:entity.donkey.chest => minecraft:mob.chicken.plop
minecraft:entity.donkey.death => minecraft:mob.horse.donkey.death
minecraft:entity.donkey.eat => minecraft:entity.horse.eat
minecraft:entity.donkey.hurt => minecraft:mob.horse.donkey.hit
minecraft:entity.donkey.jump => minecraft:mob.horse.jump, minecraft:entity.horse.jump
minecraft:entity.dragon_fireball.explode => minecraft:random.explode, minecraft:entity.enderdragon_fireball.explode
minecraft:entity.egg.throw => minecraft:random.bow
minecraft:entity.elder_guardian.ambient => minecraft:mob.guardian.elder.idle
minecraft:entity.elder_guardian.ambient_land => minecraft:mob.guardian.land.idle
minecraft:entity.elder_guardian.curse => minecraft:mob.guardian.curse
minecraft:entity.elder_guardian.death => minecraft:mob.guardian.elder.death
minecraft:entity.elder_guardian.death_land => minecraft:mob.guardian.land.death
minecraft:entity.elder_guardian.flop => minecraft:mob.guardian.flop
minecraft:entity.elder_guardian.hurt => minecraft:mob.guardian.elder.hit
minecraft:entity.elder_guardian.hurt_land => minecraft:mob.guardian.land.hit
minecraft:entity.ender_dragon.ambient => minecraft:mob.enderdragon.growl, minecraft:entity.enderdragon.ambient
minecraft:entity.ender_dragon.death => minecraft:mob.enderdragon.end, minecraft:entity.enderdragon.death
minecraft:entity.ender_dragon.flap => minecraft:mob.enderdragon.wings, minecraft:entity.enderdragon.flap
minecraft:entity.ender_dragon.growl => minecraft:mob.enderdragon.growl, minecraft:entity.enderdragon.growl
minecraft:entity.ender_dragon.hurt => minecraft:mob.enderdragon.hit, minecraft:entity.enderdragon.hurt
minecraft:entity.ender_dragon.shoot => minecraft:mob.ghast.fireball, minecraft:entity.enderdragon.shoot
minecraft:entity.ender_eye.death => minecraft:entity.endereye.death
minecraft:entity.ender_eye.launch => minecraft:entity.endereye.launch
minecraft:entity.ender_pearl.throw => minecraft:random.bow, minecraft:entity.enderpearl.throw
minecraft:entity.enderdragon.ambient => minecraft:mob.enderdragon.growl, minecraft:entity.ender_dragon.ambient
minecraft:entity.enderdragon.death => minecraft:mob.enderdragon.end, minecraft:entity.ender_dragon.death
minecraft:entity.enderdragon.flap => minecraft:mob.enderdragon.wings, minecraft:entity.ender_dragon.flap
minecraft:entity.enderdragon.growl => minecraft:mob.enderdragon.growl, minecraft:entity.ender_dragon.growl
minecraft:entity.enderdragon.hurt => minecraft:mob.enderdragon.hit, minecraft:entity.ender_dragon.hurt
minecraft:entity.enderdragon.shoot => minecraft:mob.ghast.fireball, minecraft:entity.ender_dragon.shoot
minecraft:entity.enderdragon_fireball.explode => minecraft:random.explode, minecraft:entity.dragon_fireball.explode
minecraft:entity.endereye.death => minecraft:entity.ender_eye.death
minecraft:entity.endereye.launch => minecraft:entity.ender_eye.launch
minecraft:entity.enderman.ambient => minecraft:mob.endermen.idle, minecraft:entity.endermen.ambient
minecraft:entity.enderman.death => minecraft:mob.endermen.death, minecraft:entity.endermen.death
minecraft:entity.enderman.hurt => minecraft:mob.endermen.hit, minecraft:entity.endermen.hurt
minecraft:entity.enderman.scream => minecraft:mob.endermen.scream, minecraft:entity.endermen.scream
minecraft:entity.enderman.stare => minecraft:mob.endermen.stare, minecraft:entity.endermen.stare
minecraft:entity.enderman.teleport => minecraft:mob.endermen.portal, minecraft:entity.endermen.teleport
minecraft:entity.endermen.ambient => minecraft:mob.endermen.idle, minecraft:entity.enderman.ambient
minecraft:entity.endermen.death => minecraft:mob.endermen.death, minecraft:entity.enderman.death
minecraft:entity.endermen.hurt => minecraft:mob.endermen.hit, minecraft:entity.enderman.hurt
minecraft:entity.endermen.scream => minecraft:mob.endermen.scream, minecraft:entity.enderman.scream
minecraft:entity.endermen.stare => minecraft:mob.endermen.stare, minecraft:entity.enderman.stare
minecraft:entity.endermen.teleport => minecraft:mob.endermen.portal, minecraft:entity.enderman.teleport
minecraft:entity.endermite.ambient => minecraft:mob.silverfish.say
minecraft:entity.endermite.death => minecraft:mob.silverfish.kill
minecraft:entity.endermite.hurt => minecraft:mob.silverfish.hit
minecraft:entity.endermite.step => minecraft:mob.silverfish.step
minecraft:entity.enderpearl.throw => minecraft:random.bow, minecraft:entity.ender_pearl.throw
minecraft:entity.evocation_fangs.attack => minecraft:entity.evoker_fangs.attack
minecraft:entity.evocation_illager.ambient => minecraft:entity.evoker.ambient
minecraft:entity.evocation_illager.cast_spell => minecraft:entity.evoker.cast_spell
minecraft:entity.evocation_illager.death => minecraft:entity.evoker.death
minecraft:entity.evocation_illager.hurt => minecraft:entity.evoker.hurt
minecraft:entity.evocation_illager.prepare_attack => minecraft:entity.evoker.prepare_attack
minecraft:entity.evocation_illager.prepare_summon => minecraft:entity.evoker.prepare_summon
minecraft:entity.evocation_illager.prepare_wololo => minecraft:entity.evoker.prepare_wololo
minecraft:entity.evoker.ambient => minecraft:entity.evocation_illager.ambient
minecraft:entity.evoker.cast_spell => minecraft:entity.evocation_illager.cast_spell
minecraft:entity.evoker.death => minecraft:entity.evocation_illager.death
minecraft:entity.evoker.hurt => minecraft:entity.evocation_illager.hurt
minecraft:entity.evoker.prepare_attack => minecraft:entity.evocation_illager.prepare_attack
minecraft:entity.evoker.prepare_summon => minecraft:entity.evocation_illager.prepare_summon
minecraft:entity.evoker.prepare_wololo => minecraft:entity.evocation_illager.prepare_wololo
minecraft:entity.evoker_fangs.attack => minecraft:entity.evocation_fangs.attack
minecraft:entity.experience_bottle.throw => minecraft:random.bow
minecraft:entity.experience_orb.pickup => minecraft:random.orb
minecraft:entity.firework.blast => minecraft:fireworks.blast, minecraft:entity.firework_rocket.blast
minecraft:entity.firework.blast_far => minecraft:fireworks.blast_far, minecraft:entity.firework_rocket.blast_far
minecraft:entity.firework.large_blast => minecraft:fireworks.largeBlast, minecraft:entity.firework_rocket.large_blast
minecraft:entity.firework.large_blast_far => minecraft:fireworks.largeBlast_far, minecraft:entity.firework_rocket.large_blast_far
minecraft:entity.firework.launch => minecraft:fireworks.launch, minecraft:entity.firework_rocket.launch
minecraft:entity.firework.shoot => minecraft:random.bow, minecraft:entity.firework_rocket.shoot
minecraft:entity.firework.twinkle => minecraft:fireworks.twinkle, minecraft:entity.firework_rocket.twinkle
minecraft:entity.firework.twinkle_far => minecraft:fireworks.twinkle_far, minecraft:entity.firework_rocket.twinkle_far
minecraft:entity.firework_rocket.blast => minecraft:fireworks.blast, minecraft:entity.firework.blast
minecraft:entity.firework_rocket.blast_far => minecraft:fireworks.blast_far, minecraft:entity.firework.blast_far
minecraft:entity.firework_rocket.large_blast => minecraft:fireworks.largeBlast, minecraft:entity.firework.large_blast
minecraft:entity.firework_rocket.large_blast_far => minecraft:fireworks.largeBlast_far, minecraft:entity.firework.large_blast_far
minecraft:entity.firework_rocket.launch => minecraft:fireworks.launch, minecraft:entity.firework.launch
minecraft:entity.firework_rocket.shoot => minecraft:random.bow, minecraft:entity.firework.shoot
minecraft:entity.firework_rocket.twinkle => minecraft:fireworks.twinkle, minecraft:entity.firework.twinkle
minecraft:entity.firework_rocket.twinkle_far => minecraft:fireworks.twinkle_far, minecraft:entity.firework.twinkle_far
minecraft:entity.fishing_bobber.retrieve => minecraft:entity.bobber.retrieve
minecraft:entity.fishing_bobber.splash => minecraft:random.splash, minecraft:entity.bobber.splash
minecraft:entity.fishing_bobber.throw => minecraft:entity.bobber.throw
minecraft:entity.fox.teleport => minecraft:mob.endermen.portal, minecraft:entity.endermen.teleport
minecraft:entity.generic.big_fall => minecraft:game.neutral.hurt.fall.big
minecraft:entity.generic.burn => minecraft:random.fizz
minecraft:entity.generic.death => minecraft:game.neutral.die
minecraft:entity.generic.drink => minecraft:random.drink
minecraft:entity.generic.eat => minecraft:random.eat
minecraft:entity.generic.explode => minecraft:random.explode
minecraft:entity.generic.extinguish_fire => minecraft:random.fizz
minecraft:entity.generic.hurt => minecraft:game.neutral.hurt
minecraft:entity.generic.small_fall => minecraft:game.neutral.hurt.fall.small
minecraft:entity.generic.splash => minecraft:game.neutral.swim.splash
minecraft:entity.generic.swim => minecraft:game.neutral.swim
minecraft:entity.ghast.ambient => minecraft:mob.ghast.moan
minecraft:entity.ghast.death => minecraft:mob.ghast.death
minecraft:entity.ghast.hurt => minecraft:mob.ghast.scream
minecraft:entity.ghast.scream => minecraft:mob.ghast.affectionate_scream
minecraft:entity.ghast.shoot => minecraft:mob.ghast.fireball
minecraft:entity.ghast.warn => minecraft:mob.ghast.charge
minecraft:entity.glow_item_frame.add_item => minecraft:entity.itemframe.add_item, minecraft:entity.item_frame.add_item
minecraft:entity.glow_item_frame.break => minecraft:entity.itemframe.break, minecraft:entity.item_frame.break
minecraft:entity.glow_item_frame.place => minecraft:entity.itemframe.place, minecraft:entity.item_frame.place
minecraft:entity.glow_item_frame.remove_item => minecraft:entity.itemframe.remove_item, minecraft:entity.item_frame.remove_item
minecraft:entity.glow_item_frame.rotate_item => minecraft:entity.itemframe.rotate_item, minecraft:entity.item_frame.rotate_item
minecraft:entity.guardian.ambient => minecraft:mob.guardian.idle
minecraft:entity.guardian.ambient_land => minecraft:mob.guardian.land.idle
minecraft:entity.guardian.attack => minecraft:mob.guardian.attack
minecraft:entity.guardian.death => minecraft:mob.guardian.death
minecraft:entity.guardian.death_land => minecraft:mob.guardian.land.death
minecraft:entity.guardian.flop => minecraft:mob.guardian.flop
minecraft:entity.guardian.hurt => minecraft:mob.guardian.hit
minecraft:entity.guardian.hurt_land => minecraft:mob.guardian.land.hit
minecraft:entity.horse.ambient => minecraft:mob.horse.idle
minecraft:entity.horse.angry => minecraft:mob.horse.angry
minecraft:entity.horse.armor => minecraft:mob.horse.armor
minecraft:entity.horse.breathe => minecraft:mob.horse.breathe
minecraft:entity.horse.death => minecraft:mob.horse.death
minecraft:entity.horse.gallop => minecraft:mob.horse.gallop
minecraft:entity.horse.hurt => minecraft:mob.horse.hit
minecraft:entity.horse.jump => minecraft:mob.horse.jump
minecraft:entity.horse.land => minecraft:mob.horse.land
minecraft:entity.horse.saddle => minecraft:mob.horse.leather
minecraft:entity.horse.step => minecraft:mob.horse.soft
minecraft:entity.horse.step_wood => minecraft:mob.horse.wood
minecraft:entity.hostile.big_fall => minecraft:game.hostile.hurt.fall.big
minecraft:entity.hostile.death => minecraft:game.hostile.die
minecraft:entity.hostile.hurt => minecraft:game.hostile.hurt
minecraft:entity.hostile.small_fall => minecraft:game.hostile.hurt.fall.small
minecraft:entity.hostile.splash => minecraft:game.hostile.swim.splash
minecraft:entity.hostile.swim => minecraft:game.hostile.swim
minecraft:entity.illusion_illager.ambient => minecraft:entity.illusioner.ambient
minecraft:entity.illusion_illager.cast_spell => minecraft:entity.illusioner.cast_spell
minecraft:entity.illusion_illager.death => minecraft:entity.illusioner.death
minecraft:entity.illusion_illager.hurt => minecraft:entity.illusioner.hurt
minecraft:entity.illusion_illager.mirror_move => minecraft:entity.illusioner.mirror_move
minecraft:entity.illusion_illager.prepare_blindness => minecraft:entity.illusioner.prepare_blindness
minecraft:entity.illusion_illager.prepare_mirror => minecraft:entity.illusioner.prepare_mirror
minecraft:entity.illusioner.ambient => minecraft:entity.illusion_illager.ambient
minecraft:entity.illusioner.cast_spell => minecraft:entity.illusion_illager.cast_spell
minecraft:entity.illusioner.death => minecraft:entity.illusion_illager.death
minecraft:entity.illusioner.hurt => minecraft:entity.illusion_illager.hurt
minecraft:entity.illusioner.mirror_move => minecraft:entity.illusion_illager.mirror_move
minecraft:entity.illusioner.prepare_blindness => minecraft:entity.illusion_illager.prepare_blindness
minecraft:entity.illusioner.prepare_mirror => minecraft:entity.illusion_illager.prepare_mirror
minecraft:entity.iron_golem.attack => minecraft:mob.irongolem.throw, minecraft:entity.irongolem.attack
minecraft:entity.iron_golem.death => minecraft:mob.irongolem.death, minecraft:entity.irongolem.death
minecraft:entity.iron_golem.hurt => minecraft:mob.irongolem.hit, minecraft:entity.irongolem.hurt
minecraft:entity.iron_golem.step => minecraft:mob.irongolem.walk, minecraft:entity.irongolem.step
minecraft:entity.irongolem.attack => minecraft:mob.irongolem.throw, minecraft:entity.iron_golem.attack
minecraft:entity.irongolem.death => minecraft:mob.irongolem.death, minecraft:entity.iron_golem.death
minecraft:entity.irongolem.hurt => minecraft:mob.irongolem.hit, minecraft:entity.iron_golem.hurt
minecraft:entity.irongolem.step => minecraft:mob.irongolem.walk, minecraft:entity.iron_golem.step
minecraft:entity.item.break => minecraft:random.break
minecraft:entity.item.pickup => minecraft:random.pop
minecraft:entity.item_frame.add_item => minecraft:entity.itemframe.add_item
minecraft:entity.item_frame.break => minecraft:entity.itemframe.break
minecraft:entity.item_frame.place => minecraft:entity.itemframe.place
minecraft:entity.item_frame.remove_item => minecraft:entity.itemframe.remove_item
minecraft:entity.item_frame.rotate_item => minecraft:entity.itemframe.rotate_item
minecraft:entity.itemframe.add_item => minecraft:entity.item_frame.add_item
minecraft:entity.itemframe.break => minecraft:entity.item_frame.break
minecraft:entity.itemframe.place => minecraft:entity.item_frame.place
minecraft:entity.itemframe.remove_item => minecraft:entity.item_frame.remove_item
minecraft:entity.itemframe.rotate_item => minecraft:entity.item_frame.rotate_item
minecraft:entity.leash_knot.break => minecraft:entity.leashknot.break, minecraft:item.lead.untied
minecraft:entity.leash_knot.place => minecraft:entity.leashknot.place, minecraft:item.lead.tied
minecraft:entity.leashknot.break => minecraft:entity.leash_knot.break, minecraft:item.lead.untied
minecraft:entity.leashknot.place => minecraft:entity.leash_knot.place, minecraft:item.lead.tied
minecraft:entity.lightning.impact => minecraft:random.explode, minecraft:entity.lightning_bolt.impact
minecraft:entity.lightning.thunder => minecraft:ambient.weather.thunder, minecraft:entity.lightning_bolt.thunder
minecraft:entity.lightning_bolt.impact => minecraft:random.explode, minecraft:entity.lightning.impact
minecraft:entity.lightning_bolt.thunder => minecraft:ambient.weather.thunder, minecraft:entity.lightning.thunder
minecraft:entity.lingering_potion.throw => minecraft:random.bow, minecraft:entity.lingeringpotion.throw
minecraft:entity.lingeringpotion.throw => minecraft:random.bow, minecraft:entity.lingering_potion.throw
minecraft:entity.llama.chest => minecraft:mob.chicken.plop
minecraft:entity.magma_cube.death => minecraft:mob.slime.big, minecraft:entity.magmacube.death
minecraft:entity.magma_cube.death_small => minecraft:mob.slime.small, minecraft:entity.small_magmacube.death
minecraft:entity.magma_cube.hurt => minecraft:mob.slime.big, minecraft:entity.magmacube.hurt
minecraft:entity.magma_cube.hurt_small => minecraft:mob.slime.small, minecraft:entity.small_magmacube.hurt
minecraft:entity.magma_cube.jump => minecraft:mob.magmacube.jump, minecraft:entity.magmacube.jump
minecraft:entity.magma_cube.squish => minecraft:mob.magmacube.big, minecraft:entity.magmacube.squish
minecraft:entity.magma_cube.squish_small => minecraft:mob.magmacube.small, minecraft:entity.small_magmacube.squish
minecraft:entity.magmacube.death => minecraft:mob.slime.big, minecraft:entity.magma_cube.death
minecraft:entity.magmacube.hurt => minecraft:mob.slime.big, minecraft:entity.magma_cube.hurt
minecraft:entity.magmacube.jump => minecraft:mob.magmacube.jump, minecraft:entity.magma_cube.jump
minecraft:entity.magmacube.squish => minecraft:mob.magmacube.big, minecraft:entity.magma_cube.squish
minecraft:entity.minecart.inside => minecraft:minecart.inside
minecraft:entity.minecart.riding => minecraft:minecart.base
minecraft:entity.mooshroom.shear => minecraft:mob.sheep.shear
minecraft:entity.mule.ambient => minecraft:mob.horse.donkey.idle
minecraft:entity.mule.angry => minecraft:mob.horse.donkey.angry, minecraft:entity.donkey.angry
minecraft:entity.mule.chest => minecraft:mob.chicken.plop
minecraft:entity.mule.death => minecraft:mob.horse.donkey.death
minecraft:entity.mule.eat => minecraft:entity.horse.eat
minecraft:entity.mule.hurt => minecraft:mob.horse.donkey.hit
minecraft:entity.mule.jump => minecraft:mob.horse.jump, minecraft:entity.horse.jump
minecraft:entity.parrot.imitate.blaze => minecraft:mob.blaze.breathe
minecraft:entity.parrot.imitate.creeper => minecraft:game.tnt.primed
minecraft:entity.parrot.imitate.elder_guardian => minecraft:mob.guardian.land.idle
minecraft:entity.parrot.imitate.ender_dragon => minecraft:mob.enderdragon.growl, minecraft:entity.parrot.imitate.enderdragon
minecraft:entity.parrot.imitate.enderdragon => minecraft:mob.enderdragon.growl, minecraft:entity.parrot.imitate.ender_dragon
minecraft:entity.parrot.imitate.enderman => minecraft:mob.endermen.idle, minecraft:entity.enderman.ambient
minecraft:entity.parrot.imitate.endermite => minecraft:mob.silverfish.say
minecraft:entity.parrot.imitate.evocation_illager => minecraft:entity.evoker.ambient
minecraft:entity.parrot.imitate.evoker => minecraft:entity.evocation_illager.cast_spell
minecraft:entity.parrot.imitate.ghast => minecraft:mob.ghast.moan
minecraft:entity.parrot.imitate.guardian => minecraft:mob.guardian.idle, minecraft:entity.guardian.ambient
minecraft:entity.parrot.imitate.illusion_illager => minecraft:entity.parrot.imitate.illusioner
minecraft:entity.parrot.imitate.illusioner => minecraft:entity.parrot.imitate.illusion_illager
minecraft:entity.parrot.imitate.magma_cube => minecraft:mob.magmacube.big, minecraft:entity.parrot.imitate.magmacube
minecraft:entity.parrot.imitate.magmacube => minecraft:mob.magmacube.big, minecraft:entity.parrot.imitate.magma_cube
minecraft:entity.parrot.imitate.polar_bear => minecraft:entity.polar_bear.ambient
minecraft:entity.parrot.imitate.silverfish => minecraft:mob.silverfish.say
minecraft:entity.parrot.imitate.skeleton => minecraft:mob.skeleton.say
minecraft:entity.parrot.imitate.slime => minecraft:mob.slime.big
minecraft:entity.parrot.imitate.spider => minecraft:mob.spider.say
minecraft:entity.parrot.imitate.vindication_illager => minecraft:entity.parrot.imitate.vindicator
minecraft:entity.parrot.imitate.vindicator => minecraft:entity.parrot.imitate.vindication_illager
minecraft:entity.parrot.imitate.wither => minecraft:mob.wither.idle
minecraft:entity.parrot.imitate.wolf => minecraft:mob.wolf.bark, minecraft:entity.wolf.ambient
minecraft:entity.parrot.imitate.zombie => minecraft:mob.zombie.say
minecraft:entity.parrot.imitate.zombie_horse => minecraft:mob.horse.zombie.idle, minecraft:entity.zombie_horse.ambient
minecraft:entity.parrot.imitate.zombie_pigman => minecraft:mob.zombiepig.zpig, minecraft:entity.zombified_piglin.ambient
minecraft:entity.pig.ambient => minecraft:mob.pig.say
minecraft:entity.pig.death => minecraft:mob.pig.death
minecraft:entity.pig.hurt => minecraft:mob.pig.say
minecraft:entity.pig.saddle => minecraft:mob.horse.leather
minecraft:entity.pig.step => minecraft:mob.pig.step
minecraft:entity.player.big_fall => minecraft:game.player.hurt.fall.big
minecraft:entity.player.burp => minecraft:random.burp
minecraft:entity.player.death => minecraft:game.player.die
minecraft:entity.player.hurt => minecraft:game.player.hurt
minecraft:entity.player.levelup => minecraft:random.levelup
minecraft:entity.player.small_fall => minecraft:game.player.hurt.fall.small
minecraft:entity.player.splash => minecraft:game.player.swim.splash
minecraft:entity.player.swim => minecraft:game.player.swim
minecraft:entity.player.teleport => minecraft:mob.endermen.portal, minecraft:entity.shulker.teleport
minecraft:entity.polar_bear.ambient_baby => minecraft:entity.polar_bear.baby_ambient
minecraft:entity.polar_bear.baby_ambient => minecraft:entity.polar_bear.ambient_baby
minecraft:entity.rabbit.ambient => minecraft:mob.rabbit.idle
minecraft:entity.rabbit.death => minecraft:mob.rabbit.death
minecraft:entity.rabbit.hurt => minecraft:mob.rabbit.hurt
minecraft:entity.rabbit.jump => minecraft:mob.rabbit.hop
minecraft:entity.sheep.ambient => minecraft:mob.sheep.say
minecraft:entity.sheep.death => minecraft:mob.sheep.say
minecraft:entity.sheep.hurt => minecraft:mob.sheep.say
minecraft:entity.sheep.shear => minecraft:mob.sheep.shear
minecraft:entity.sheep.step => minecraft:mob.sheep.step
minecraft:entity.shulker.teleport => minecraft:mob.endermen.portal
minecraft:entity.silverfish.ambient => minecraft:mob.silverfish.say
minecraft:entity.silverfish.death => minecraft:mob.silverfish.kill
minecraft:entity.silverfish.hurt => minecraft:mob.silverfish.hit
minecraft:entity.silverfish.step => minecraft:mob.silverfish.step
minecraft:entity.skeleton.ambient => minecraft:mob.skeleton.say
minecraft:entity.skeleton.death => minecraft:mob.skeleton.death
minecraft:entity.skeleton.hurt => minecraft:mob.skeleton.hurt
minecraft:entity.skeleton.shoot => minecraft:random.bow
minecraft:entity.skeleton.step => minecraft:mob.skeleton.step
minecraft:entity.skeleton_horse.ambient => minecraft:mob.horse.skeleton.idle
minecraft:entity.skeleton_horse.death => minecraft:mob.horse.skeleton.death
minecraft:entity.skeleton_horse.hurt => minecraft:mob.horse.skeleton.hit
minecraft:entity.slime.attack => minecraft:mob.slime.attack
minecraft:entity.slime.death => minecraft:mob.slime.big
minecraft:entity.slime.death_small => minecraft:mob.slime.small, minecraft:entity.small_slime.death
minecraft:entity.slime.hurt => minecraft:mob.slime.big
minecraft:entity.slime.hurt_small => minecraft:mob.slime.small, minecraft:entity.small_slime.hurt
minecraft:entity.slime.jump => minecraft:mob.slime.big
minecraft:entity.slime.jump_small => minecraft:mob.slime.small, minecraft:entity.small_slime.hurt
minecraft:entity.slime.squish => minecraft:mob.slime.big
minecraft:entity.slime.squish_small => minecraft:mob.slime.small, minecraft:entity.small_slime.hurt
minecraft:entity.small_magmacube.death => minecraft:mob.slime.small, minecraft:entity.magma_cube.death_small
minecraft:entity.small_magmacube.hurt => minecraft:mob.slime.small, minecraft:entity.magma_cube.hurt_small
minecraft:entity.small_magmacube.squish => minecraft:mob.magmacube.small, minecraft:entity.magma_cube.squish_small
minecraft:entity.small_slime.death => minecraft:mob.slime.small, minecraft:entity.slime.death_small
minecraft:entity.small_slime.hurt => minecraft:mob.slime.small, minecraft:entity.slime.hurt_small
minecraft:entity.small_slime.jump => minecraft:entity.slime.jump_small
minecraft:entity.small_slime.squish => minecraft:entity.slime.squish_small
minecraft:entity.snow_golem.ambient => minecraft:entity.snowman.ambient
minecraft:entity.snow_golem.death => minecraft:entity.snowman.death
minecraft:entity.snow_golem.hurt => minecraft:entity.snowman.hurt
minecraft:entity.snow_golem.shear => minecraft:mob.sheep.shear, minecraft:entity.mooshroom.shear
minecraft:entity.snow_golem.shoot => minecraft:random.bow, minecraft:entity.snowman.shoot
minecraft:entity.snowball.throw => minecraft:random.bow
minecraft:entity.snowman.ambient => minecraft:entity.snow_golem.ambient
minecraft:entity.snowman.death => minecraft:entity.snow_golem.death
minecraft:entity.snowman.hurt => minecraft:entity.snow_golem.hurt
minecraft:entity.snowman.shoot => minecraft:random.bow, minecraft:entity.snow_golem.shoot
minecraft:entity.spider.ambient => minecraft:mob.spider.say
minecraft:entity.spider.death => minecraft:mob.spider.death
minecraft:entity.spider.hurt => minecraft:mob.spider.say
minecraft:entity.spider.step => minecraft:mob.spider.step
minecraft:entity.splash_potion.break => minecraft:game.potion.smash
minecraft:entity.splash_potion.throw => minecraft:random.bow
minecraft:entity.strider.saddle => minecraft:mob.horse.leather, minecraft:entity.horse.saddle
minecraft:entity.tadpole.flop => minecraft:entity.cod.flop
minecraft:entity.tnt.primed => minecraft:game.tnt.primed
minecraft:entity.villager.ambient => minecraft:mob.villager.idle
minecraft:entity.villager.celebrate => minecraft:mob.villager.yes, minecraft:entity.villager.yes
minecraft:entity.villager.death => minecraft:mob.villager.death
minecraft:entity.villager.hurt => minecraft:mob.villager.hit
minecraft:entity.villager.no => minecraft:mob.villager.no
minecraft:entity.villager.trade => minecraft:mob.villager.haggle, minecraft:entity.villager.trading
minecraft:entity.villager.trading => minecraft:mob.villager.haggle, minecraft:entity.villager.trade
minecraft:entity.villager.work_cleric => minecraft:block.brewing_stand.brew
minecraft:entity.villager.yes => minecraft:mob.villager.yes
minecraft:entity.vindication_illager.ambient => minecraft:entity.vindicator.ambient
minecraft:entity.vindication_illager.death => minecraft:entity.vindicator.death
minecraft:entity.vindication_illager.hurt => minecraft:entity.vindicator.hurt
minecraft:entity.vindicator.ambient => minecraft:entity.vindication_illager.ambient
minecraft:entity.vindicator.death => minecraft:entity.vindication_illager.death
minecraft:entity.vindicator.hurt => minecraft:entity.vindication_illager.hurt
minecraft:entity.wind_charge.throw => minecraft:random.bow, minecraft:entity.enderpearl.throw, minecraft:entity.ender_pearl.throw
minecraft:entity.wither.ambient => minecraft:mob.wither.idle
minecraft:entity.wither.break_block => minecraft:mob.zombie.woodbreak
minecraft:entity.wither.death => minecraft:mob.wither.death
minecraft:entity.wither.hurt => minecraft:mob.wither.hurt
minecraft:entity.wither.shoot => minecraft:mob.wither.shoot
minecraft:entity.wither.spawn => minecraft:mob.wither.spawn
minecraft:entity.wolf.ambient => minecraft:mob.wolf.bark
minecraft:entity.wolf.death => minecraft:mob.wolf.death
minecraft:entity.wolf.growl => minecraft:mob.wolf.growl
minecraft:entity.wolf.howl => minecraft:mob.wolf.howl
minecraft:entity.wolf.hurt => minecraft:mob.wolf.hurt
minecraft:entity.wolf.pant => minecraft:mob.wolf.panting
minecraft:entity.wolf.shake => minecraft:mob.wolf.shake
minecraft:entity.wolf.step => minecraft:mob.wolf.step
minecraft:entity.wolf.whine => minecraft:mob.wolf.whine
minecraft:entity.wolf_whine.whine => minecraft:entity.wolf_puglin.whine
minecraft:entity.zombie.ambient => minecraft:mob.zombie.say
minecraft:entity.zombie.attack_door_wood => minecraft:mob.zombie.wood, minecraft:entity.zombie.attack_wooden_door
minecraft:entity.zombie.attack_iron_door => minecraft:mob.zombie.metal
minecraft:entity.zombie.attack_wooden_door => minecraft:mob.zombie.wood, minecraft:entity.zombie.attack_door_wood
minecraft:entity.zombie.break_door_wood => minecraft:mob.zombie.woodbreak, minecraft:entity.zombie.break_wooden_door
minecraft:entity.zombie.break_wooden_door => minecraft:mob.zombie.woodbreak, minecraft:entity.zombie.break_door_wood
minecraft:entity.zombie.death => minecraft:mob.zombie.death
minecraft:entity.zombie.hurt => minecraft:mob.zombie.hurt
minecraft:entity.zombie.infect => minecraft:mob.zombie.infect
minecraft:entity.zombie.step => minecraft:mob.zombie.step
minecraft:entity.zombie_horse.ambient => minecraft:mob.horse.zombie.idle
minecraft:entity.zombie_horse.death => minecraft:mob.horse.zombie.death
minecraft:entity.zombie_horse.eat => minecraft:entity.horse.eat
minecraft:entity.zombie_horse.hurt => minecraft:mob.horse.zombie.hit
minecraft:entity.zombie_pig.ambient => minecraft:mob.zombiepig.zpig, minecraft:entity.zombified_piglin.ambient
minecraft:entity.zombie_pig.angry => minecraft:mob.zombiepig.zpigangry, minecraft:entity.zombified_piglin.angry
minecraft:entity.zombie_pig.death => minecraft:mob.zombiepig.zpigdeath, minecraft:entity.zombified_piglin.death
minecraft:entity.zombie_pig.hurt => minecraft:mob.zombiepig.zpighurt, minecraft:entity.zombified_piglin.hurt
minecraft:entity.zombie_villager.converted => minecraft:mob.zombie.unfect
minecraft:entity.zombie_villager.cure => minecraft:mob.zombie.remedy
minecraft:entity.zombie_villager.step => minecraft:mob.zombie.step
minecraft:entity.zombified_piglin.ambient => minecraft:mob.zombiepig.zpig, minecraft:entity.zombie_pig.ambient
minecraft:entity.zombified_piglin.angry => minecraft:mob.zombiepig.zpigangry, minecraft:entity.zombie_pig.angry
minecraft:entity.zombified_piglin.death => minecraft:mob.zombiepig.zpigdeath, minecraft:entity.zombie_pig.death
minecraft:entity.zombified_piglin.hurt => minecraft:mob.zombiepig.zpighurt, minecraft:entity.zombie_pig.hurt
minecraft:fire.fire => minecraft:block.fire.ambient
minecraft:fire.ignite => minecraft:item.flintandsteel.use
minecraft:fireworks.blast => minecraft:entity.firework.blast, minecraft:entity.firework_rocket.blast
minecraft:fireworks.blast_far => minecraft:entity.firework.blast_far, minecraft:entity.firework_rocket.blast_far
minecraft:fireworks.largeBlast => minecraft:entity.firework.large_blast, minecraft:entity.firework_rocket.large_blast
minecraft:fireworks.largeBlast_far => minecraft:entity.firework.large_blast_far, minecraft:entity.firework_rocket.large_blast_far
minecraft:fireworks.launch => minecraft:entity.firework.launch, minecraft:entity.firework_rocket.launch
minecraft:fireworks.twinkle => minecraft:entity.firework.twinkle, minecraft:entity.firework_rocket.twinkle
minecraft:fireworks.twinkle_far => minecraft:entity.firework.twinkle_far, minecraft:entity.firework_rocket.twinkle_far
minecraft:game.hostile.die => minecraft:entity.hostile.death
minecraft:game.hostile.hurt => minecraft:entity.hostile.hurt
minecraft:game.hostile.hurt.fall.big => minecraft:entity.hostile.big_fall
minecraft:game.hostile.hurt.fall.small => minecraft:entity.hostile.small_fall
minecraft:game.hostile.swim => minecraft:entity.hostile.swim
minecraft:game.hostile.swim.splash => minecraft:entity.hostile.splash
minecraft:game.neutral.die => minecraft:entity.generic.death
minecraft:game.neutral.hurt => minecraft:entity.generic.hurt
minecraft:game.neutral.hurt.fall.big => minecraft:entity.generic.big_fall
minecraft:game.neutral.hurt.fall.small => minecraft:entity.generic.small_fall
minecraft:game.neutral.swim => minecraft:entity.generic.swim
minecraft:game.neutral.swim.splash => minecraft:entity.generic.splash
minecraft:game.player.die => minecraft:entity.player.death
minecraft:game.player.hurt => minecraft:entity.player.hurt
minecraft:game.player.hurt.fall.big => minecraft:entity.player.big_fall
minecraft:game.player.hurt.fall.small => minecraft:entity.player.small_fall
minecraft:game.player.swim => minecraft:entity.player.swim
minecraft:game.player.swim.splash => minecraft:entity.player.splash
minecraft:game.potion.smash => minecraft:entity.splash_potion.break
minecraft:game.tnt.primed => minecraft:entity.tnt.primed
minecraft:gui.button.press => minecraft:ui.button.click
minecraft:item.armor.unequip_nautilus => minecraft:item.armor.unequip_wolf
minecraft:item.brush.brush_sand_completed => minecraft:item.brush.brushing.sand.complete
minecraft:item.brush.brushing => minecraft:item.brush.brushing.sand
minecraft:item.brush.brushing.sand => minecraft:item.brush.brushing
minecraft:item.brush.brushing.sand.complete => minecraft:item.brush.brush_sand_completed
minecraft:item.bucket.empty_axolotl => minecraft:item.bucket.empty_fish
minecraft:item.chorus_fruit.teleport => minecraft:mob.endermen.portal
minecraft:item.crossbow.hit => minecraft:random.bowhit, minecraft:entity.arrow.hit
minecraft:item.fireCharge.use => minecraft:mob.ghast.fireball, minecraft:item.firecharge.use
minecraft:item.firecharge.use => minecraft:mob.ghast.fireball, minecraft:item.fireCharge.use
minecraft:item.flintandsteel.use => minecraft:fire.ignite
minecraft:item.lead.tied => minecraft:entity.leashknot.place, minecraft:entity.leash_knot.place
minecraft:item.lead.untied => minecraft:entity.leashknot.break, minecraft:entity.leash_knot.break
minecraft:item.shears.snip => minecraft:mob.sheep.shear, minecraft:entity.sheep.shear
minecraft:item.shield.break => minecraft:random.break
minecraft:item.sweet_berries.pick_from_bush => minecraft:block.sweet_berry_bush.pick_berries
minecraft:liquid.lava => minecraft:block.lava.ambient
minecraft:liquid.lavapop => minecraft:block.lava.pop
minecraft:liquid.water => minecraft:block.water.ambient
minecraft:minecart.base => minecraft:entity.minecart.riding
minecraft:minecart.inside => minecraft:entity.minecart.inside
minecraft:mob.bat.death => minecraft:entity.bat.death
minecraft:mob.bat.hurt => minecraft:entity.bat.hurt
minecraft:mob.bat.idle => minecraft:entity.bat.ambient
minecraft:mob.bat.loop => minecraft:entity.bat.loop
minecraft:mob.bat.takeoff => minecraft:entity.bat.takeoff
minecraft:mob.blaze.breathe => minecraft:entity.blaze.ambient
minecraft:mob.blaze.death => minecraft:entity.blaze.death
minecraft:mob.blaze.hit => minecraft:entity.blaze.hurt
minecraft:mob.cat.hiss => minecraft:entity.cat.hiss
minecraft:mob.cat.hitt => minecraft:entity.cat.hurt
minecraft:mob.cat.meow => minecraft:entity.cat.ambient
minecraft:mob.cat.purr => minecraft:entity.cat.purr
minecraft:mob.cat.purreow => minecraft:entity.cat.purreow
minecraft:mob.chicken.hurt => minecraft:entity.chicken.hurt
minecraft:mob.chicken.plop => minecraft:entity.chicken.egg
minecraft:mob.chicken.say => minecraft:entity.chicken.ambient
minecraft:mob.chicken.step => minecraft:entity.chicken.step
minecraft:mob.cow.hurt => minecraft:entity.cow.hurt
minecraft:mob.cow.say => minecraft:entity.cow.ambient
minecraft:mob.cow.step => minecraft:entity.cow.step
minecraft:mob.creeper.death => minecraft:entity.creeper.death
minecraft:mob.creeper.say => minecraft:entity.creeper.hurt
minecraft:mob.enderdragon.end => minecraft:entity.enderdragon.death, minecraft:entity.ender_dragon.death
minecraft:mob.enderdragon.growl => minecraft:entity.enderdragon.growl, minecraft:entity.ender_dragon.growl
minecraft:mob.enderdragon.hit => minecraft:entity.enderdragon.hurt, minecraft:entity.ender_dragon.hurt
minecraft:mob.enderdragon.wings => minecraft:entity.enderdragon.flap, minecraft:entity.ender_dragon.flap
minecraft:mob.endermen.death => minecraft:entity.endermen.death, minecraft:entity.enderman.death
minecraft:mob.endermen.hit => minecraft:entity.endermen.hurt, minecraft:entity.enderman.hurt
minecraft:mob.endermen.idle => minecraft:entity.endermen.ambient, minecraft:entity.enderman.ambient
minecraft:mob.endermen.portal => minecraft:entity.endermen.teleport, minecraft:entity.enderman.teleport
minecraft:mob.endermen.scream => minecraft:entity.endermen.scream, minecraft:entity.enderman.scream
minecraft:mob.endermen.stare => minecraft:entity.endermen.stare, minecraft:entity.enderman.stare
minecraft:mob.ghast.affectionate_scream => minecraft:entity.ghast.scream
minecraft:mob.ghast.charge => minecraft:entity.ghast.warn
minecraft:mob.ghast.death => minecraft:entity.ghast.death
minecraft:mob.ghast.fireball => minecraft:entity.ghast.shoot
minecraft:mob.ghast.moan => minecraft:entity.ghast.ambient
minecraft:mob.ghast.scream => minecraft:entity.ghast.hurt
minecraft:mob.guardian.attack => minecraft:entity.guardian.attack
minecraft:mob.guardian.curse => minecraft:entity.elder_guardian.curse
minecraft:mob.guardian.death => minecraft:entity.guardian.death
minecraft:mob.guardian.elder.death => minecraft:entity.elder_guardian.death
minecraft:mob.guardian.elder.hit => minecraft:entity.elder_guardian.hurt
minecraft:mob.guardian.elder.idle => minecraft:entity.elder_guardian.ambient
minecraft:mob.guardian.flop => minecraft:entity.guardian.flop
minecraft:mob.guardian.hit => minecraft:entity.guardian.hurt
minecraft:mob.guardian.idle => minecraft:entity.guardian.ambient
minecraft:mob.guardian.land.death => minecraft:entity.guardian.death_land
minecraft:mob.guardian.land.hit => minecraft:entity.guardian.hurt_land
minecraft:mob.guardian.land.idle => minecraft:entity.guardian.ambient_land
minecraft:mob.horse.angry => minecraft:entity.horse.angry
minecraft:mob.horse.armor => minecraft:entity.horse.armor
minecraft:mob.horse.breathe => minecraft:entity.horse.breathe
minecraft:mob.horse.death => minecraft:entity.horse.death
minecraft:mob.horse.donkey.angry => minecraft:entity.donkey.angry
minecraft:mob.horse.donkey.death => minecraft:entity.donkey.death
minecraft:mob.horse.donkey.hit => minecraft:entity.donkey.hurt
minecraft:mob.horse.donkey.idle => minecraft:entity.donkey.ambient
minecraft:mob.horse.gallop => minecraft:entity.horse.gallop
minecraft:mob.horse.hit => minecraft:entity.horse.hurt
minecraft:mob.horse.idle => minecraft:entity.horse.ambient
minecraft:mob.horse.jump => minecraft:entity.horse.jump
minecraft:mob.horse.land => minecraft:entity.horse.land
minecraft:mob.horse.leather => minecraft:entity.horse.saddle
minecraft:mob.horse.skeleton.death => minecraft:entity.skeleton_horse.death
minecraft:mob.horse.skeleton.hit => minecraft:entity.skeleton_horse.hurt
minecraft:mob.horse.skeleton.idle => minecraft:entity.skeleton_horse.ambient
minecraft:mob.horse.soft => minecraft:entity.horse.step
minecraft:mob.horse.wood => minecraft:entity.horse.step_wood
minecraft:mob.horse.zombie.death => minecraft:entity.zombie_horse.death
minecraft:mob.horse.zombie.hit => minecraft:entity.zombie_horse.hurt
minecraft:mob.horse.zombie.idle => minecraft:entity.zombie_horse.ambient
minecraft:mob.irongolem.death => minecraft:entity.irongolem.death, minecraft:entity.iron_golem.death
minecraft:mob.irongolem.hit => minecraft:entity.irongolem.hurt, minecraft:entity.iron_golem.hurt
minecraft:mob.irongolem.throw => minecraft:entity.irongolem.attack, minecraft:entity.iron_golem.attack
minecraft:mob.irongolem.walk => minecraft:entity.irongolem.step, minecraft:entity.iron_golem.step
minecraft:mob.magmacube.big => minecraft:entity.magmacube.squish, minecraft:entity.magma_cube.squish
minecraft:mob.magmacube.jump => minecraft:entity.magmacube.jump, minecraft:entity.magma_cube.jump
minecraft:mob.magmacube.small => minecraft:entity.small_magmacube.squish, minecraft:entity.magma_cube.squish_small
minecraft:mob.pig.death => minecraft:entity.pig.death
minecraft:mob.pig.say => minecraft:entity.pig.ambient
minecraft:mob.pig.step => minecraft:entity.pig.step
minecraft:mob.rabbit.death => minecraft:entity.rabbit.death
minecraft:mob.rabbit.hop => minecraft:entity.rabbit.jump
minecraft:mob.rabbit.hurt => minecraft:entity.rabbit.hurt
minecraft:mob.rabbit.idle => minecraft:entity.rabbit.ambient
minecraft:mob.sheep.say => minecraft:entity.sheep.ambient
minecraft:mob.sheep.shear => minecraft:entity.sheep.shear
minecraft:mob.sheep.step => minecraft:entity.sheep.step
minecraft:mob.silverfish.hit => minecraft:entity.silverfish.hurt
minecraft:mob.silverfish.kill => minecraft:entity.silverfish.death
minecraft:mob.silverfish.say => minecraft:entity.silverfish.ambient
minecraft:mob.silverfish.step => minecraft:entity.silverfish.step
minecraft:mob.skeleton.death => minecraft:entity.skeleton.death
minecraft:mob.skeleton.hurt => minecraft:entity.skeleton.hurt
minecraft:mob.skeleton.say => minecraft:entity.skeleton.ambient
minecraft:mob.skeleton.step => minecraft:entity.skeleton.step
minecraft:mob.slime.attack => minecraft:entity.slime.attack
minecraft:mob.slime.big => minecraft:entity.slime.squish
minecraft:mob.slime.small => minecraft:entity.small_slime.death, minecraft:entity.slime.death_small
minecraft:mob.spider.death => minecraft:entity.spider.death
minecraft:mob.spider.say => minecraft:entity.spider.ambient
minecraft:mob.spider.step => minecraft:entity.spider.step
minecraft:mob.villager.death => minecraft:entity.villager.death
minecraft:mob.villager.haggle => minecraft:entity.villager.trading, minecraft:entity.villager.trade
minecraft:mob.villager.hit => minecraft:entity.villager.hurt
minecraft:mob.villager.idle => minecraft:entity.villager.ambient
minecraft:mob.villager.no => minecraft:entity.villager.no
minecraft:mob.villager.yes => minecraft:entity.villager.yes
minecraft:mob.wither.death => minecraft:entity.wither.death
minecraft:mob.wither.hurt => minecraft:entity.wither.hurt
minecraft:mob.wither.idle => minecraft:entity.wither.ambient
minecraft:mob.wither.shoot => minecraft:entity.wither.shoot
minecraft:mob.wither.spawn => minecraft:entity.wither.spawn
minecraft:mob.wolf.bark => minecraft:entity.wolf.ambient
minecraft:mob.wolf.death => minecraft:entity.wolf.death
minecraft:mob.wolf.growl => minecraft:entity.wolf.growl
minecraft:mob.wolf.howl => minecraft:entity.wolf.howl
minecraft:mob.wolf.hurt => minecraft:entity.wolf.hurt
minecraft:mob.wolf.panting => minecraft:entity.wolf.pant
minecraft:mob.wolf.shake => minecraft:entity.wolf.shake
minecraft:mob.wolf.step => minecraft:entity.wolf.step
minecraft:mob.wolf.whine => minecraft:entity.wolf.whine
minecraft:mob.zombie.death => minecraft:entity.zombie.death
minecraft:mob.zombie.hurt => minecraft:entity.zombie.hurt
minecraft:mob.zombie.infect => minecraft:entity.zombie.infect
minecraft:mob.zombie.metal => minecraft:entity.zombie.attack_iron_door
minecraft:mob.zombie.remedy => minecraft:entity.zombie_villager.cure
minecraft:mob.zombie.say => minecraft:entity.zombie.ambient
minecraft:mob.zombie.step => minecraft:entity.zombie.step
minecraft:mob.zombie.unfect => minecraft:entity.zombie_villager.converted
minecraft:mob.zombie.wood => minecraft:entity.zombie.attack_door_wood, minecraft:entity.zombie.attack_wooden_door
minecraft:mob.zombie.woodbreak => minecraft:entity.zombie.break_door_wood, minecraft:entity.zombie.break_wooden_door
minecraft:mob.zombiepig.zpig => minecraft:entity.zombie_pig.ambient, minecraft:entity.zombified_piglin.ambient
minecraft:mob.zombiepig.zpigangry => minecraft:entity.zombie_pig.angry, minecraft:entity.zombified_piglin.angry
minecraft:mob.zombiepig.zpigdeath => minecraft:entity.zombie_pig.death, minecraft:entity.zombified_piglin.death
minecraft:mob.zombiepig.zpighurt => minecraft:entity.zombie_pig.hurt, minecraft:entity.zombified_piglin.hurt
minecraft:music.creative => minecraft:music.game.creative
minecraft:music.credits => minecraft:music.game.end.credits
minecraft:music.dragon => minecraft:music.game.end.dragon
minecraft:music.end => minecraft:music.game.end
minecraft:music.game.creative => minecraft:music.creative
minecraft:music.game.end => minecraft:music.end
minecraft:music.game.end.credits => minecraft:music.credits
minecraft:music.game.end.dragon => minecraft:music.dragon
minecraft:music.game.nether => minecraft:music.nether, minecraft:music.nether.nether_wastes
minecraft:music.nether => minecraft:music.game.nether, minecraft:music.nether.nether_wastes
minecraft:music.nether.nether_wastes => minecraft:music.game.nether, minecraft:music.nether
minecraft:music.overworld.forest => minecraft:music.overworld.jungle_and_forest
minecraft:music.overworld.jungle_and_forest => minecraft:music.overworld.forest
minecraft:music_disc.11 => minecraft:records.11, minecraft:record.11
minecraft:music_disc.13 => minecraft:records.13, minecraft:record.13
minecraft:music_disc.blocks => minecraft:records.blocks, minecraft:record.blocks
minecraft:music_disc.cat => minecraft:records.cat, minecraft:record.cat
minecraft:music_disc.chirp => minecraft:records.chirp, minecraft:record.chirp
minecraft:music_disc.far => minecraft:records.far, minecraft:record.far
minecraft:music_disc.mall => minecraft:records.mall, minecraft:record.mall
minecraft:music_disc.mellohi => minecraft:records.mellohi, minecraft:record.mellohi
minecraft:music_disc.stal => minecraft:records.stal, minecraft:record.stal
minecraft:music_disc.strad => minecraft:records.strad, minecraft:record.strad
minecraft:music_disc.wait => minecraft:records.wait, minecraft:record.wait
minecraft:music_disc.ward => minecraft:records.ward, minecraft:record.ward
minecraft:note.bass => minecraft:block.note.bass, minecraft:block.note_block.bass
minecraft:note.bassattack => minecraft:block.note.bass, minecraft:block.note_block.bass
minecraft:note.bd => minecraft:block.note.basedrum, minecraft:block.note_block.basedrum
minecraft:note.harp => minecraft:block.note.harp, minecraft:block.note_block.harp
minecraft:note.hat => minecraft:block.note.hat, minecraft:block.note_block.hat
minecraft:note.pling => minecraft:block.note.pling, minecraft:block.note_block.pling
minecraft:note.snare => minecraft:block.note.snare, minecraft:block.note_block.snare
minecraft:portal.portal => minecraft:block.portal.ambient
minecraft:portal.travel => minecraft:block.portal.travel
minecraft:portal.trigger => minecraft:block.portal.trigger
minecraft:random.anvil_break => minecraft:block.anvil.destroy
minecraft:random.anvil_land => minecraft:block.anvil.land
minecraft:random.anvil_use => minecraft:block.anvil.use
minecraft:random.bow => minecraft:entity.arrow.shoot
minecraft:random.bowhit => minecraft:entity.arrow.hit
minecraft:random.break => minecraft:entity.item.break
minecraft:random.burp => minecraft:entity.player.burp
minecraft:random.chestclosed => minecraft:block.chest.close
minecraft:random.chestopen => minecraft:block.chest.open
minecraft:random.click => minecraft:ui.button.click
minecraft:random.door_close => minecraft:block.wooden_door.close
minecraft:random.door_open => minecraft:block.wooden_door.open
minecraft:random.drink => minecraft:entity.generic.drink
minecraft:random.eat => minecraft:entity.generic.eat
minecraft:random.explode => minecraft:entity.generic.explode
minecraft:random.fizz => minecraft:entity.generic.burn
minecraft:random.levelup => minecraft:entity.player.levelup
minecraft:random.orb => minecraft:entity.experience_orb.pickup
minecraft:random.pop => minecraft:entity.item.pickup
minecraft:random.splash => minecraft:entity.bobber.splash, minecraft:entity.fishing_bobber.splash
minecraft:random.successful_hit => minecraft:entity.arrow.hit_player
minecraft:random.wood_click => minecraft:block.wood_button.click_on, minecraft:block.wooden_button.click_on
minecraft:record.11 => minecraft:records.11, minecraft:music_disc.11
minecraft:record.13 => minecraft:records.13, minecraft:music_disc.13
minecraft:record.blocks => minecraft:records.blocks, minecraft:music_disc.blocks
minecraft:record.cat => minecraft:records.cat, minecraft:music_disc.cat
minecraft:record.chirp => minecraft:records.chirp, minecraft:music_disc.chirp
minecraft:record.far => minecraft:records.far, minecraft:music_disc.far
minecraft:record.mall => minecraft:records.mall, minecraft:music_disc.mall
minecraft:record.mellohi => minecraft:records.mellohi, minecraft:music_disc.mellohi
minecraft:record.stal => minecraft:records.stal, minecraft:music_disc.stal
minecraft:record.strad => minecraft:records.strad, minecraft:music_disc.strad
minecraft:record.wait => minecraft:records.wait, minecraft:music_disc.wait
minecraft:record.ward => minecraft:records.ward, minecraft:music_disc.ward
minecraft:records.11 => minecraft:record.11, minecraft:music_disc.11
minecraft:records.13 => minecraft:record.13, minecraft:music_disc.13
minecraft:records.blocks => minecraft:record.blocks, minecraft:music_disc.blocks
minecraft:records.cat => minecraft:record.cat, minecraft:music_disc.cat
minecraft:records.chirp => minecraft:record.chirp, minecraft:music_disc.chirp
minecraft:records.far => minecraft:record.far, minecraft:music_disc.far
minecraft:records.mall => minecraft:record.mall, minecraft:music_disc.mall
minecraft:records.mellohi => minecraft:record.mellohi, minecraft:music_disc.mellohi
minecraft:records.stal => minecraft:record.stal, minecraft:music_disc.stal
minecraft:records.strad => minecraft:record.strad, minecraft:music_disc.strad
minecraft:records.wait => minecraft:record.wait, minecraft:music_disc.wait
minecraft:records.ward => minecraft:record.ward, minecraft:music_disc.ward
minecraft:step.cloth => minecraft:block.cloth.step, minecraft:block.wool.step
minecraft:step.grass => minecraft:block.grass.step
minecraft:step.gravel => minecraft:block.gravel.step
minecraft:step.ladder => minecraft:block.ladder.step
minecraft:step.sand => minecraft:block.sand.step
minecraft:step.snow => minecraft:block.snow.step
minecraft:step.stone => minecraft:block.stone.step
minecraft:step.wood => minecraft:block.wood.step
minecraft:tile.piston.in => minecraft:block.piston.contract
minecraft:tile.piston.out => minecraft:block.piston.extend
minecraft:ui.button.click => minecraft:gui.button.press
minecraft:weather.rain => minecraft:ambient.weather.rain
`

---

## 9. Build order (top 6, S/M/L)

1. **[S] Java sound bridge.** Add `playSound(String id, float volume, float pitch)`,
   `playSoundAt(String id, double x, double y, double z, float volume, float pitch)`,
   `playFile(Path file, float volume)` and `getRegisteredSounds()` to the Java
   helper via reflection on `SoundHandler`/`SoundManager`. This is the one thing
   every other sound feature needs.
2. **[S] Sound catalog + id map in `ojbs-core`.** New `sound.rs`: bundled Lunar
   sound ids, the 1 MiB / mp3-wav-ogg rules, and a `sound_id_map.json` loader
   with the same symmetric-group resolution as `ixeovkyjwepmep`.
3. **[M] Sound option model.** `SoundOption { value: String, volume: u8 }` with
   `none`/`file:`/`custom:`/resource parsing, defaults (`none`, 25) and
   `sound_settings.txt` (v44) persistence.
4. **[M] Kill Sounds pipeline.** Reuse `chat_patterns` kill groups and add the
   15 s kill cache, projectile tracking, title hook, six slots and per-slot
   volume; play through the helper's mp3/wav path.
5. **[M] Better Sounds.** Enumerate the live `SoundRegistry`, show a searchable
   list grouped Custom/Shared/Minecraft, and apply per-sound volume through the
   helper's `setPlayingSoundVolume`.
6. **[L] Music + mixer.** Native OGG/MP3 decode, streaming menu music, jams and
   seasonal tracks, positional listener, and dispatch of Gecko
   `InstructionKind::Sound` markers.
