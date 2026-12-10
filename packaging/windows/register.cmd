@echo off
rem Tell Explorer about lumen, for this user only.
rem
rem     register.cmd
rem
rem Everything goes under HKCU\Software\Classes, so there is no
rem elevation prompt and nothing is written for other accounts.
rem unregister.cmd takes it all back out. install.cmd runs this for
rem you; it is here on its own for the copy you unpacked and kept
rem where it landed.
rem
rem Two document types, the pair notes section 120 settled on:
rem
rem   lumen.gcd   the edit sidecar. It gets the extension outright,
rem                  since nothing else claims .gcd, and its own icon:
rem                  two of the app tile's cards on a document, so a
rem                  folder of frames does not read as a folder of
rem                  application tiles.
rem   lumen.photo the frames themselves. This one is offered, not
rem                  taken: it joins each raw extension's
rem                  OpenWithProgids, which puts lumen in the Open
rem                  with list and leaves whatever already opens a
rem                  .cr3 alone. Someone who wants it as the default
rem                  picks it there once, and Windows records that
rem                  choice where a script is not allowed to.
rem
rem The app's own icon is read out of lumen-ui.exe, which carries it
rem as a resource; only the sidecar needs an .ico on disk beside it.
setlocal

rem Run from the unpacked archive the binaries are in bin\; run from an
rem installed copy they are beside this script.
set "app="
if exist "%~dp0bin\lumen-ui.exe" set "app=%~dp0bin\lumen-ui.exe"
if not defined app if exist "%~dp0lumen-ui.exe" set "app=%~dp0lumen-ui.exe"
if not defined app (
    echo register.cmd: no lumen-ui.exe beside this script or in bin\ below it.
    exit /b 1
)
for %%I in ("%app%") do set "dir=%%~dpI"
set "sidecar_icon=%dir%application-x-lumen-edit.ico"

echo registering lumen for %USERNAME%
echo   %app%

rem The application, so "Open with" shows a name rather than the file.
set "classes=HKCU\Software\Classes"
reg add "%classes%\Applications\lumen-ui.exe" /v FriendlyAppName /d "lumen" /f >nul
reg add "%classes%\Applications\lumen-ui.exe\shell\open\command" /ve /d "\"%app%\" \"%%1\"" /f >nul

rem The sidecar: its own type, its own icon, and the extension.
reg add "%classes%\lumen.gcd" /ve /d "lumen edit sidecar" /f >nul
reg add "%classes%\lumen.gcd\shell\open\command" /ve /d "\"%app%\" \"%%1\"" /f >nul
if exist "%sidecar_icon%" (
    reg add "%classes%\lumen.gcd\DefaultIcon" /ve /d "\"%sidecar_icon%\"" /f >nul
) else (
    echo   note: %sidecar_icon% is missing, so sidecars keep the generic icon
)
reg add "%classes%\.gcd" /ve /d "lumen.gcd" /f >nul
reg add "%classes%\.gcd\OpenWithProgids" /v "lumen.gcd" /t REG_NONE /f >nul
echo   .gcd

rem The frames: offered on each raw extension, never taken. The list is
rem the browser's, crates/lumen-ui/src/files.rs.
reg add "%classes%\lumen.photo" /ve /d "lumen photo" /f >nul
reg add "%classes%\lumen.photo\DefaultIcon" /ve /d "\"%app%\",0" /f >nul
reg add "%classes%\lumen.photo\shell\open\command" /ve /d "\"%app%\" \"%%1\"" /f >nul
for %%E in (.cr3 .cr2 .dng .nef .arw .raf .orf .rw2 .pef .3fr .srw .ori) do (
    reg add "%classes%\%%E\OpenWithProgids" /v "lumen.photo" /t REG_NONE /f >nul
    echo   %%E ^(offered^)
)

rem Explorer caches associations, and the call that tells it to look
rem again (SHChangeNotify) is not one a batch file can make. install.ps1
rem makes it after running this, in its own process; run by hand, the
rem entries work at once and Explorer's icons catch up at the next
rem sign-out. We used to make the call from a PowerShell started here,
rem which is a pattern antivirus heuristics flag.

echo done. unregister.cmd undoes this.
