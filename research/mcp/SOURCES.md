# MCP 1.8.9 mappings (development reference only)

Source files kept here so agents can map obfuscated 1.8.9 names (`ave`, `bcy`, `h`, `a`, ...)
to SRG + MCP readable names while researching hooks. **Research reference only** — do not copy
Minecraft source/decompiled code or these mapping files into shipped binaries; our crates only
reference original Rust code and observed obfuscated names.

| File | Origin |
|---|---|
| `mcp_stable-22-1.8.9/fields.csv` | MCP stable_22 for 1.8.9 (MCPBot export, via https://github.com/anzz1/mcp-mappings/tree/master/mcp_stable-22-1.8.9) |
| `mcp_stable-22-1.8.9/methods.csv` | same |
| `mcp_stable-22-1.8.9/params.csv` | same |
| `1.8.9/joined.srg` | ForgeGradle MCP 1.8.9 cache on the dev machine (`%USERPROFILE%\.gradle\caches\minecraft\de\oceanlabs\mcp\mcp\1.8.9\joined.srg`); obfuscated → SRG mappings |
| `resolve.ps1` | Small PowerShell helper joining the three files: `.\research\mcp\resolve.ps1 ave h` |

Usage examples:

```powershell
.\research\mcp\resolve.ps1 ave              # class + all members
.\research\mcp\resolve.ps1 ave h            # ave.h()V -> net.minecraft.client.Minecraft.updateDisplay
.\research\mcp\resolve.ps1 bcy a            # NetHandlerPlayClient methods
.\research\mcp\resolve.ps1 pk               # Entity fields/methods
```

MCP mappings are the work of the MCP/MCPBot authors (and MCP stable 22 maintainers); this
mirror is kept for development lookup only. Local Lunar/launcher copies of ForgeGradle caches
are not committed.
