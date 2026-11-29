QUAKE THUMBNAILS FOR WINDOWS EXPLORER
Version 0.1.0

Shows real thumbnails in Windows Explorer for these Quake files:

  .wal   Quake 2 textures
  .pcx   Quake 2 pictures (also reads 24-bit PCX)
  .lmp   Quake 1 pictures (with transparency), plus palette.lmp and
         colormap.lmp

The Quake 1 and Quake 2 palettes are built in. No game files are needed.


INSTALL
-------
Run QuakeThumbnails-Setup.exe. It installs for your user account only and
does not need administrator rights.

Then open a folder with .wal, .pcx or .lmp files and switch Explorer to
Medium, Large or Extra large icons.

Requires 64-bit Windows 10 or 11.


UNINSTALL
---------
Settings > Apps > Installed apps > Quake Thumbnails > Uninstall.


IF THUMBNAILS DO NOT APPEAR
---------------------------
 * In Folder Options > View, "Always show icons, never thumbnails" must be
   off. (Open Folder Options from the "..." menu in Explorer > Options.)
 * Restart Explorer (Task Manager > Windows Explorer > Restart) or sign
   out and back in. Windows remembers the old generic icons.
 * Another program may have registered its own handler for .pcx. This one
   is registered for your user account, which normally takes priority.

If you cannot delete or upgrade the install folder ("file in use"), Explorer
is still holding the DLL. Close Explorer windows showing Quake files and wait
a minute, restart Explorer, or sign out and back in, then try again.

CUSTOM PALETTE (OPTIONAL)
-------------------------
WAL files use the standard Quake 2 palette. For a mod that uses its own,
put a 768-byte file named q2_palette.bin in the install folder
(%LOCALAPPDATA%\QuakeThumbnails) and it replaces the built-in palette.
 
To make that file, drag the mod's pak0.pak (it reads pics/colormap.pcx) or a
256-colour .pcx onto quake-palette.exe in the install folder. Delete
q2_palette.bin to go back to the standard palette.

NOTES
-----
 * The installer is not code signed, so Windows SmartScreen may warn you.
 * Only the picture data is read from your files. Nothing is changed,
   uploaded or sent anywhere.
 * Files that are damaged or not what they claim to be are skipped and show
   the normal icon.
 * Quake and Quake II are trademarks of id Software. This project is not
   affiliated with or endorsed by id Software or Bethesda.

Feedback and bug reports: tell me the file type and, if you can, send the
file that shows a wrong or blank thumbnail.

Created by Yves Allaire (2026)
Built with help from Claude (Anthropic)
MIT licensed

