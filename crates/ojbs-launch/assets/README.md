# ojbs-launch assets

## `lunar-ui/`

Local-only, Lunar-derived UI placeholders, copied from killywilly's own Lunar
Client installation for private development. These files are **not** for public
distribution and must be replaced with original or properly licensed assets
before any public release.

Layout mirrors the Lunar install so the origin of every file stays obvious:

```text
lunar-ui/
  ui/assets/                                  <- %USERPROFILE%\.lunarclient\ui\<sha>\assets\
    DMSans-Regular.ttf
    DMSans-Medium.ttf
    DMSans-SemiBold.ttf
    DMSans-Bold.ttf
  resources/app.asar/dist/assets/              <- %LOCALAPPDATA%\Programs\Lunar Client\resources\app.asar
    home-container.bmp                        <- home-container.png, converted to 24-bpp BMP
                                                  (GDI LoadImageW cannot decode PNG)
```

- Fonts are loaded at runtime with `AddFontResourceExW(..., FR_PRIVATE, ...)`.
- `home-container.bmp` is drawn with GDI (`LoadImageW` + `StretchBlt`).
- Nothing here is read from the Lunar install at runtime: the files are local
  copies, and the Lunar launcher remains read-only.
