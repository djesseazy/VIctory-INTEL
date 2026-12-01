@echo off
rem Test for the stray multicoloured triangles, third round: PLAY_ARC.cmd with ONE test switched on,
rem picked from a menu. None of these switches is in the shader cache key: no shader is translated
rem again. Frame generation is forced OFF so a stray triangle is not repeated over generated frames.
rem VICTORY_TRI_TEST names the choice in the log's first line.
rem Round 1 (2026-11-30 19:12): VICTORY_RELAY=1, VICTORY_INPLACE=0 and VICTORY_WC_NO_BACK=0 together:
rem   the triangles stayed (not title memory read too early or stale).
rem Round 2: VICTORY_MESH_TEST=skip (no mesh draw): no triangles; keep:01234567 and keep:89abcdef:
rem   triangles in both. Mesh draws make them, not one shader alone.
rem This round, how the mesh draws get their arguments (they are indirect: about 3,500 a frame):
rem  - VICTORY_INDIRECT_BATCH (launcher: 2): records read in batches; at 2 a dispatch does not end the
rem    batch before the title waits for it, so a draw may read arguments a dispatch has not written
rem    yet. 1: every dispatch ends the batch. 0: each execution clamped on its own (draw.rs).
rem  - VICTORY_INDIRECT_WINDOW (launcher: 1): windows guess which records come next; 0: no guess.
rem  - VICTORY_CARD_STEPS (launcher: 2): work planned and done on the card; 0: as before.
setlocal
cd /d "%~dp0"
echo.
echo  Test des triangles multicolores, 3e tour (la generation d'images est coupee pour ce test)
echo.
echo   1  Les 3 reglages des dessins indirects corriges ensemble (plus lent)
echo   2  INDIRECT_BATCH=1 seulement
echo   3  INDIRECT_BATCH=0 et INDIRECT_WINDOW=0 seulement
echo   4  CARD_STEPS=0 seulement
echo   5  Reference : comme PLAY_ARC.cmd, sans generation d'images
echo.
choice /c 12345 /n /m " Ton choix (1-5) : "
set "PICK=%errorlevel%"
set "EXTRA="
set "LEAVE="
if "%PICK%"=="1" set "EXTRA=; VICTORY_INDIRECT_BATCH='0'; VICTORY_INDIRECT_WINDOW='0'; VICTORY_CARD_STEPS='0'"
if "%PICK%"=="2" set "EXTRA=; VICTORY_INDIRECT_BATCH='1'"
if "%PICK%"=="3" set "EXTRA=; VICTORY_INDIRECT_BATCH='0'; VICTORY_INDIRECT_WINDOW='0'"
if "%PICK%"=="4" set "EXTRA=; VICTORY_CARD_STEPS='0'"
powershell -NoProfile -ExecutionPolicy Bypass -Command "& '%~dp0scripts\play-intel.ps1' -Exe 'F:\emu\XboxGame\game_scarlett_master.exe' -SeriesS -Dlss off -NoFrameGenReady -More @{VICTORY_LEAVE_OUT='02384a60fda6f2d0,731a39171b568298,1f1fbd86759b3da2,71883e40620a567a,17af85f170e66f30,477b52e73ddeb6f2,8b437ab61d8008fe,04be1ad677ff1627,f0c7efd2aceb2aaa,7972997d15fd9e69,fac83bab0f42512e,f5257487f2945fdb,bd8e842330d28b30,7523e84989803fc7,2ee026ab4e20bbd5%LEAVE%'; VICTORY_LIBRARY_MAP='0'; VICTORY_INPLACE='1'; VICTORY_LEVELS_ON_DEMAND='1'; VICTORY_POKE='0x71b6331:1'; VICTORY_JOIN_PARTS='1'; VICTORY_TEXTURE_POOL='0'; VICTORY_TEXTURE_ROOM_PERCENT='75'; VICTORY_CARD_AWAKE='0'; VICTORY_XESS_DIR='F:\VIctory-NVIDIA\intel-sdk\xess\bin'; VICTORY_DRAINED_FORMS='dropped'; VICTORY_DRAINED_SHADERS='1d44a723bdebbf27,466ec41d3f9d24c0,56f3bf2d9388e5a7,abd7a22106898c66,b4b0427232707598,bfad8c6743ac5977'; VICTORY_PAIR_MEET='1'; VICTORY_EXIT_DRAIN='0'; VICTORY_BVH_BUILDER='0'; VICTORY_RT_RESOLVE='0'; VICTORY_DEPTH_TWINS='nostencil'; VICTORY_MESH_OUTPUT_STRICT='1'; VICTORY_AMBIENT='1'; VICTORY_HANG_REMOVE_S='120'; VICTORY_XEFG='0'; VICTORY_TRI_TEST='3-%PICK%'%EXTRA%}"
exit /b %errorlevel%
