# Server-specific features Lunar shows that we must match

Remember these; they are parity targets, not extras.

## HCF / factions servers (AstralMC, Hydra, Velt, etc.)
- Player nametags show the **faction name** and **DTR** (deaths till raidable) for other players.
- Faction HUD: own faction name, DTR, lives, balance, focus, rally.
- Team view / faction member markers, KOTH timers, Citadel/Hell events, conquest.
- DTR math: max DTR scales with online members; freeze/regenerate states; colours by raidable state.
- Data sources: tab list lines, sidebar scoreboard, chat messages (/f show, DTR updates), Apollo team data.

## Skyblock servers (Hypixel, etc.)
- Sidebar parser, dungeon timers, item lore, NEU/SBA-style overlays.

## Bed Wars / duels / practice
- Stats, win streaks, timers.

## Coverage map
research/103-server-gamemodes-coverage.md has the 51-mode matrix (what Lunar shows per mode,
exact option names, our status, top-25 priority). The generic parser layer is
crates/ojbs-core/src/serverdata/ (mode detection, tab-list and sidebar parsers, per-mode
extractors); HCF also has crates/ojbs-core/src/hcf.rs.

## General rule
When a server exposes information in the tab list, sidebar, chat or item lore, Lunar parses it
and re-renders it in the HUD/nametag. We do the same: parse the same text, show the same info,
same style. Never invent data the server does not send.
