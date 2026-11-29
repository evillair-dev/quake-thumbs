# Quake Thumbnails for Windows Explorer

Shows thumbnails in Explorer for:

| Format | What you see |
|---|---|
| `.wal` (Quake 2) | The largest mip, through the Quake 2 palette |
| `.pcx` (Quake 2) | The image, using the palette stored inside the file (also reads 24-bit PCX) |
| `.lmp` (Quake 1) | Pictures (palette index 255 transparent), a swatch grid for a raw `palette.lmp`, a 256x64 strip for a raw `colormap.lmp` |

Windows hands a thumbnail provider only the file's bytes, not its name, so the
format is detected from content.

## Status

* The decoders (`quake-formats`) are covered by 31 unit tests, including
  truncated, oversized, hostile-PAK and random input.
* WAL, PCX, palette.lmp, colormap.lmp and Q1 pic lumps have been confirmed
  in Explorer on real Quake files.

## Build (on Windows)

1. Install Rust with the MSVC toolchain (`rustup default stable-x86_64-pc-windows-msvc`).
2. Build and test:

   ```
   cargo test -p quake-formats
   cargo build --release -p quake-thumb-dll -p quake-palette
   ```
   This produces `target\release\quake_thumb.dll` (the Explorer provider) and
   `target\release\quake-palette.exe` (optional custom-palette tool).

   The build embeds `quake-formats/assets/q1_palette.lmp` and `q2_palette.bin`; both must be present.

## Palettes

The standard Quake 1 and Quake 2 palettes are built in, so WAL and LMP files
work with no setup. PCX files carry their own palette.

For a mod with its own palette, place a 768-byte `q2_palette.bin` next to the
DLL and it replaces the built-in Quake 2 palette for WAL files. Create it with
`quake-palette.exe`: drag a `pak0.pak` (reads `pics/colormap.pcx`) or any
256-colour `.pcx` onto it, or run `quake-palette.exe <pak or pcx> [output.bin]`.

## Install

* Easiest: put `quake_thumb.dll` and `installer\install.bat` in a permanent folder and run `install.bat`.
* Or compile `installer\QuakeThumbnails.iss` with Inno Setup 6.3+ for a normal installer with an uninstaller.

Registration is per user (HKCU) and needs no admin rights. To remove it, run `uninstall.bat` (or `regsvr32 /u quake_thumb.dll`).

## If thumbnails don't appear

* Folder Options > View: "Always show icons, never thumbnails" must be off.
* Restart Explorer or sign out and back in. Windows caches thumbnails, and
  previously cached generic icons can stick around.
* Another program may have registered its own handler for `.pcx`. This one is
  registered under your user account, which takes priority.

## Security

Thumbnail providers parse files you may not trust. Explorer runs them in a
separate process, the decoders are entirely safe Rust, every size is validated
against the input, images are capped at 8192 pixels per side and files at
32 MB, and decoder panics are caught. The only `unsafe` code is in the DLL,
for the Win32 calls and the bitmap buffer copy.

## Layout

* `quake-formats/` decoders, palettes, thumbnail scaling (no dependencies)
* `quake-thumb-dll/` COM thumbnail provider and registration
* `quake-palette/` optional tool that makes a custom palette override from `pak0.pak` or a PCX
* `installer/` Inno Setup script and batch helpers
