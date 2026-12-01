@echo off
rem FPS test: PLAY_ARC.cmd with ONE performance lever changed, picked from a menu. Frame generation is
rem forced OFF so the number is the real rendered fps (F3, or the log's "host: N fps" line) and not
rem multiplied by generated frames. Read fps at the SAME spot with choice 6 (reference) first, then
rem each lever. VICTORY_FPS_TEST names the choice in the log's first line.
rem The levers:
rem  - Choice 1 drops the 6 drained shadow programs. They were meant for the white tiles but do NOT
rem    fix them, so they may cost fps for nothing. No recompile (their fast form is already cached).
rem  - VICTORY_WINDOWS_BAR_MB=4096: windows of title memory placed in the card's memory (ReBAR, on
rem    this PC), fewer CPU copies and less RAM. It falls back when the card is >80% full. No recompile.
rem    (Watch RAM: an earlier try with heavy draining ran 16 GB out; the current config drains little.)
rem  - VICTORY_WC_BAR=1: the same for big write-combined buffers, dropping many of our ~540 hash/compare
rem    passes a frame. Keeps small read-backs safe (WC_NO_BACK_MIN_KB). No recompile.
rem  - VICTORY_WAVE_PIN=lanes: unpins the compute programs that need no shared memory and no cross-lane
rem    ops from the forced 32-lane waves (247/745 offline), so the Arc picks their width. ONE recompile
rem    of those programs (a few minutes the first time), then cached.
setlocal
cd /d "%~dp0"
set "CUR=1d44a723bdebbf27,466ec41d3f9d24c0,56f3bf2d9388e5a7,abd7a22106898c66,b4b0427232707598,bfad8c6743ac5977"
echo.
echo  Test FPS - un levier a la fois (generation d'images coupee, lis les fps avec F3)
echo.
echo   1  Sans les 6 shaders draines inutiles        (pas de recompilation)
echo   2  Memoire fenetres en VRAM (WINDOWS_BAR)     (pas de recompilation)
echo   3  Gros tampons en VRAM (WC_BAR)              (pas de recompilation)
echo   4  Liberer les vagues (WAVE_PIN=lanes)        (recompile une fois, qq minutes)
echo   5  Tout ensemble (1 + 2 + 3 + 4)
echo   6  Reference : comme PLAY_ARC.cmd, sans generation d'images
echo.
choice /c 123456 /n /m " Ton choix (1-6) : "
set "PICK=%errorlevel%"
set "DRAIN=%CUR%"
set "EXTRA="
if "%PICK%"=="1" set "DRAIN="
if "%PICK%"=="2" set "EXTRA=; VICTORY_WINDOWS_BAR_MB='4096'"
if "%PICK%"=="3" set "EXTRA=; VICTORY_WC_BAR='1'"
if "%PICK%"=="4" set "EXTRA=; VICTORY_WAVE_PIN='lanes'"
if "%PICK%"=="5" set "DRAIN=" & set "EXTRA=; VICTORY_WINDOWS_BAR_MB='4096'; VICTORY_WC_BAR='1'; VICTORY_WAVE_PIN='lanes'"
powershell -NoProfile -ExecutionPolicy Bypass -Command "& '%~dp0scripts\play-intel.ps1' -Exe 'F:\emu\XboxGame\game_scarlett_master.exe' -SeriesS -Dlss off %FG% -More @{VICTORY_LEAVE_OUT='02384a60fda6f2d0,731a39171b568298,1f1fbd86759b3da2,71883e40620a567a,17af85f170e66f30,477b52e73ddeb6f2,8b437ab61d8008fe,04be1ad677ff1627,f0c7efd2aceb2aaa,7972997d15fd9e69,fac83bab0f42512e,f5257487f2945fdb,bd8e842330d28b30,7523e84989803fc7,2ee026ab4e20bbd5'; VICTORY_LIBRARY_MAP='0'; VICTORY_INPLACE='1'; VICTORY_LEVELS_ON_DEMAND='1'; VICTORY_POKE='0x71b6331:1'; VICTORY_JOIN_PARTS='1'; VICTORY_TEXTURE_POOL='0'; VICTORY_TEXTURE_ROOM_PERCENT='75'; VICTORY_CARD_AWAKE='0'; VICTORY_XESS_DIR='F:\VIctory-NVIDIA\intel-sdk\xess\bin'; VICTORY_DRAINED_FORMS='dropped'; VICTORY_DRAINED_SHADERS='%DRAIN%'; VICTORY_PAIR_MEET='1'; VICTORY_EXIT_DRAIN='0'; VICTORY_BVH_BUILDER='0'; VICTORY_RT_RESOLVE='0'; VICTORY_DEPTH_TWINS='nostencil'; VICTORY_MESH_OUTPUT_STRICT='1'; VICTORY_AMBIENT='1'; VICTORY_HANG_REMOVE_S='120'; VICTORY_XEFG='0'; VICTORY_FPS_TEST='%PICK%'%EXTRA%}"
exit /b %errorlevel%
