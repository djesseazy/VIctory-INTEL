@echo off
rem Test for the white tiles on faces. Each choice drains a different group of the approximate
rem compute programs. Only the newly drained programs recompile (a per-program cache key,
rem shader_cache.rs) - a few seconds, not the full >10 min. Frame generation is forced OFF so the
rem picture is clean. VICTORY_TILE_TEST names the choice in the log's first line.
rem The 6 currently drained (character and hair shadows: 1d44, 466e, 56f3, abd7, b4b0, bfad) did NOT
rem remove the tiles, so each choice below KEEPS those 6 and adds one more group, except choice 5
rem which removes them to check the fps they cost for nothing.
rem Groups (by what the programs do):
rem  - Cluster lights d3e5 (CS_ClusterLightsWorldSpace): per-tile light list. Top suspect for white
rem    tiles (a wrong list over-lights a tile).
rem  - Irradiance cache 0a5d,a53a,be14 (Integrate/Shade/ShadeSecondary): indirect light on skin.
rem  - Cascades shadows 191e,20b7,922e,ab54,be6c,ce79,d7db,f133 (CS_ShadowRenderTiledCascades*):
rem    the sun's shadow tiles. be6c spun in the past, so this choice may be slower.
rem  - Hair masks + decals 0a5e,c418,e4a9 (GenerateShadowMasks_HairOnly, ProjDecalResolve).
setlocal
cd /d "%~dp0"
set "CUR=1d44a723bdebbf27,466ec41d3f9d24c0,56f3bf2d9388e5a7,abd7a22106898c66,b4b0427232707598,bfad8c6743ac5977"
echo.
echo  Test des tuiles blanches sur les visages (generation d'images coupee)
echo.
echo   1  + lumieres groupees (cluster lights)   -- suspect principal
echo   2  + cache d'irradiance
echo   3  + ombres Cascades (peut etre plus lent)
echo   4  + masques cheveux et decalques
echo   5  SANS les 6 actuels (test fps : les tuiles empirent-elles ?)
echo   6  Reference : les 6 actuels, sans generation d'images
echo.
choice /c 123456 /n /m " Ton choix (1-6) : "
set "PICK=%errorlevel%"
if "%PICK%"=="1" set "DRAIN=%CUR%,d3e5b737ea7cc150"
if "%PICK%"=="2" set "DRAIN=%CUR%,0a5d4f9047b3dce4,a53a7977fe762268,be14e72d86362031"
if "%PICK%"=="3" set "DRAIN=%CUR%,191ecaed66eea3b1,20b78ee12ecdb57d,922e1d0ee1e19a85,ab5455fc6abb804f,be6ce5d849d51127,ce79e9eba7ae0348,d7db57731ada919b,f133e35efed2a48a"
if "%PICK%"=="4" set "DRAIN=%CUR%,0a5ecfee6b79e13b,c4183d3cbee28e8e,e4a9f58e3acfcf7b"
if "%PICK%"=="5" set "DRAIN="
if "%PICK%"=="6" set "DRAIN=%CUR%"
powershell -NoProfile -ExecutionPolicy Bypass -Command "& '%~dp0scripts\play-intel.ps1' -Exe 'F:\emu\XboxGame\game_scarlett_master.exe' -SeriesS -Dlss off %FG% -More @{VICTORY_LEAVE_OUT='02384a60fda6f2d0,731a39171b568298,1f1fbd86759b3da2,71883e40620a567a,17af85f170e66f30,477b52e73ddeb6f2,8b437ab61d8008fe,04be1ad677ff1627,f0c7efd2aceb2aaa,7972997d15fd9e69,fac83bab0f42512e,f5257487f2945fdb,bd8e842330d28b30,7523e84989803fc7,2ee026ab4e20bbd5'; VICTORY_LIBRARY_MAP='0'; VICTORY_INPLACE='1'; VICTORY_LEVELS_ON_DEMAND='1'; VICTORY_POKE='0x71b6331:1'; VICTORY_JOIN_PARTS='1'; VICTORY_TEXTURE_POOL='0'; VICTORY_TEXTURE_ROOM_PERCENT='75'; VICTORY_CARD_AWAKE='0'; VICTORY_XESS_DIR='F:\VIctory-NVIDIA\intel-sdk\xess\bin'; VICTORY_DRAINED_FORMS='dropped'; VICTORY_DRAINED_SHADERS='%DRAIN%'; VICTORY_PAIR_MEET='1'; VICTORY_EXIT_DRAIN='0'; VICTORY_BVH_BUILDER='0'; VICTORY_RT_RESOLVE='0'; VICTORY_DEPTH_TWINS='nostencil'; VICTORY_MESH_OUTPUT_STRICT='1'; VICTORY_AMBIENT='1'; VICTORY_HANG_REMOVE_S='120'; VICTORY_XEFG='0'; VICTORY_TILE_TEST='%PICK%'}"
exit /b %errorlevel%
