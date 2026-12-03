@echo off
rem Test for the white tiles on faces, on top of PLAY_ARC.cmd as it is now (the 15 fps setup: the 32
rem gather programs unpinned, WC_BAR). Each choice drains (exact form) ONE group of the programs that
rem still run in the approximate 32-lane form; the group that makes the tiles go is the culprit.
rem Only the drained programs recompile (a per-program cache key): seconds to a minute or two.
rem Frame generation is forced OFF so the picture is clean. VICTORY_TILE_TEST names the choice in
rem the log's first line. Draining costs frames, so only the culprit group will be kept.
rem Groups:
rem  1 cluster lights d3e5 (CS_ClusterLightsWorldSpace): the per-tile light list, top suspect.
rem  2 irradiance cache 0a5d,a53a,be14: indirect light on skin.
rem  3 sun shadow cascades 191e,20b7,922e,ab54,be6c,ce79,d7db,f133 (be6c spun once: may be slower).
rem  4 hair masks + decals 0a5e,c418,e4a9.
rem  5 the 6 character/hair shadow programs drained before (1d44,466e,56f3,abd7,b4b0,bfad),
rem    already shown NOT to remove the tiles: a control.
rem  6 reference: nothing drained.
setlocal
cd /d "%~dp0"
echo.
echo  Test des tuiles blanches sur les visages (generation d'images coupee)
echo  Va dans un endroit avec des personnages proches, regarde les visages et les cheveux.
echo.
echo   1  Lumieres groupees (cluster lights)   -- suspect principal
echo   2  Cache d'irradiance
echo   3  Ombres du soleil (peut etre plus lent)
echo   4  Masques des cheveux et decalques
echo   5  Les 6 anciens (temoin : ne devrait rien changer)
echo   6  Reference : rien de draine
echo.
choice /c 123456 /n /m " Ton choix (1-6) : "
set "PICK=%errorlevel%"
set "DRAIN="
if "%PICK%"=="1" set "DRAIN=d3e5b737ea7cc150"
if "%PICK%"=="2" set "DRAIN=0a5d4f9047b3dce4,a53a7977fe762268,be14e72d86362031"
if "%PICK%"=="3" set "DRAIN=191ecaed66eea3b1,20b78ee12ecdb57d,922e1d0ee1e19a85,ab5455fc6abb804f,be6ce5d849d51127,ce79e9eba7ae0348,d7db57731ada919b,f133e35efed2a48a"
if "%PICK%"=="4" set "DRAIN=0a5ecfee6b79e13b,c4183d3cbee28e8e,e4a9f58e3acfcf7b"
if "%PICK%"=="5" set "DRAIN=1d44a723bdebbf27,466ec41d3f9d24c0,56f3bf2d9388e5a7,abd7a22106898c66,b4b0427232707598,bfad8c6743ac5977"
powershell -NoProfile -ExecutionPolicy Bypass -Command "& '%~dp0scripts\play-intel.ps1' -Exe 'F:\emu\XboxGame\game_scarlett_master.exe' -SeriesS -Dlss off %FG% -More @{VICTORY_LEAVE_OUT='02384a60fda6f2d0,731a39171b568298,1f1fbd86759b3da2,71883e40620a567a,17af85f170e66f30,477b52e73ddeb6f2,8b437ab61d8008fe,04be1ad677ff1627,f0c7efd2aceb2aaa,7972997d15fd9e69,fac83bab0f42512e,f5257487f2945fdb,bd8e842330d28b30,7523e84989803fc7,2ee026ab4e20bbd5'; VICTORY_LIBRARY_MAP='0'; VICTORY_INPLACE='1'; VICTORY_LEVELS_ON_DEMAND='1'; VICTORY_POKE='0x71b6331:1'; VICTORY_JOIN_PARTS='1'; VICTORY_TEXTURE_POOL='0'; VICTORY_TEXTURE_ROOM_PERCENT='75'; VICTORY_CARD_AWAKE='0'; VICTORY_XESS_DIR='F:\VIctory-NVIDIA\intel-sdk\xess\bin'; VICTORY_DRAINED_FORMS='dropped'; VICTORY_WC_BAR='1'; VICTORY_UNPIN_SHADERS='c7feccae4e01e454,bc6ca78d5425c179,8bbcbda6008eaa37,915ed81ea580a276,7c1419b5888b6d38,2862e80ae0bfbd1f,df3aef23e6df0b24,90f66a7ce8cd6085,0184869d6e47e5fa,bba90b2f0ff2eada,ce30cb330ef34306,919bafe017d59512,b4939788e50c1ed7,9c6637ef8c1f1d96,b3077d23eaff71b8,037ba4fa5aecbf89,84eafa50504bc9ef,8a7b68076089f7a8,776d835da5ffa646,87df99711607dd60,85f8e9aba7fde2a6,db18772fff8e2c62,481d8caa494c661c,a76402b7158613cf,dd1a1a8167ae636e,26cf79a814c4a7c8,e5008781a83e9e6d,5d31643ffcd84085,c33149466b5352ed,756fa3f4e4b4e935,ede59e0c382bd4d9,0a4eca09cad151c0'; VICTORY_PAIR_MEET='1'; VICTORY_EXIT_DRAIN='0'; VICTORY_BVH_BUILDER='0'; VICTORY_RT_RESOLVE='0'; VICTORY_DEPTH_TWINS='nostencil'; VICTORY_MESH_OUTPUT_STRICT='1'; VICTORY_AMBIENT='1'; VICTORY_HANG_REMOVE_S='120'; VICTORY_DRAINED_SHADERS='%DRAIN%'; VICTORY_XEFG='0'; VICTORY_TILE_TEST='%PICK%'}"
exit /b %errorlevel%
