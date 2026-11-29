@echo off
rem Registers the Quake thumbnail provider for the current user (no admin needed).
rem Run from the folder that contains quake_thumb.dll.
regsvr32 /s "%~dp0quake_thumb.dll"
if errorlevel 1 (
    echo Registration failed. Make sure you are using the 64-bit DLL on 64-bit Windows.
    exit /b 1
)
echo Registered. Restart Explorer or sign out and back in to refresh thumbnails.
