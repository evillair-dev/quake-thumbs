@echo off
rem Removes the Quake thumbnail provider registration for the current user.
regsvr32 /u /s "%~dp0quake_thumb.dll"
echo Unregistered. You can now delete this folder.
