@echo off
rem TRANSLATOR EXPERIMENT 2: on top of the 32 gather programs already unpinned in PLAY_ARC.cmd, this
rem adds 6 more eligible programs found in the 2026-12-01 timing (one console wave, no shared memory,
rem no barrier): CS_EstimateStartPosition x2 (deec5fb8, 418f3fdf; ~290 ms total in diag) and the
rem runtime texture compressors CS_CompressBC1/BC3/BC7 x4 (542cf11d, 4e296b18, 95988cc1, ba2ea928;
rem these run during texture streaming, so unpinning them may also ease the upload stalls). Only
rem these 6 recompile (per-program cache key), a minute or two. Frame generation forced OFF; read fps
rem (F3) at the same spot as PLAY_ARC.cmd and watch for any new artifact. Smaller gain expected than
rem the gather (these are ~5% of its GPU cost). If it helps and looks right, these 6 join PLAY_ARC.cmd.
setlocal
cd /d "%~dp0"
echo.
echo  Experience translator 2 : delester 6 shaders de plus (raymarch start + compression de textures)
echo  Recompilation de 6 shaders seulement. Generation d'images coupee. Lis les fps (F3).
echo.
pause
powershell -NoProfile -ExecutionPolicy Bypass -Command "& '%~dp0scripts\play-intel.ps1' -Exe 'F:\emu\XboxGame\game_scarlett_master.exe' -SeriesS -Dlss off %FG% -More @{VICTORY_LEAVE_OUT='02384a60fda6f2d0,731a39171b568298,1f1fbd86759b3da2,71883e40620a567a,17af85f170e66f30,477b52e73ddeb6f2,8b437ab61d8008fe,04be1ad677ff1627,f0c7efd2aceb2aaa,7972997d15fd9e69,fac83bab0f42512e,f5257487f2945fdb,bd8e842330d28b30,7523e84989803fc7,2ee026ab4e20bbd5'; VICTORY_LIBRARY_MAP='0'; VICTORY_INPLACE='1'; VICTORY_LEVELS_ON_DEMAND='1'; VICTORY_POKE='0x71b6331:1'; VICTORY_JOIN_PARTS='1'; VICTORY_TEXTURE_POOL='0'; VICTORY_TEXTURE_ROOM_PERCENT='75'; VICTORY_CARD_AWAKE='0'; VICTORY_XESS_DIR='F:\VIctory-NVIDIA\intel-sdk\xess\bin'; VICTORY_DRAINED_FORMS='dropped'; VICTORY_WC_BAR='1'; VICTORY_UNPIN_SHADERS='c7feccae4e01e454,bc6ca78d5425c179,8bbcbda6008eaa37,915ed81ea580a276,7c1419b5888b6d38,2862e80ae0bfbd1f,df3aef23e6df0b24,90f66a7ce8cd6085,0184869d6e47e5fa,bba90b2f0ff2eada,ce30cb330ef34306,919bafe017d59512,b4939788e50c1ed7,9c6637ef8c1f1d96,b3077d23eaff71b8,037ba4fa5aecbf89,84eafa50504bc9ef,8a7b68076089f7a8,776d835da5ffa646,87df99711607dd60,85f8e9aba7fde2a6,db18772fff8e2c62,481d8caa494c661c,a76402b7158613cf,dd1a1a8167ae636e,26cf79a814c4a7c8,e5008781a83e9e6d,5d31643ffcd84085,c33149466b5352ed,756fa3f4e4b4e935,ede59e0c382bd4d9,0a4eca09cad151c0,542cf11d9113c8ad,4e296b1885c37b29,95988cc1e16f1d89,ba2ea928faffd2b0,418f3fdf020b9eda,deec5fb86d9cc5f3'; VICTORY_PAIR_MEET='1'; VICTORY_EXIT_DRAIN='0'; VICTORY_BVH_BUILDER='0'; VICTORY_RT_RESOLVE='0'; VICTORY_DEPTH_TWINS='nostencil'; VICTORY_MESH_OUTPUT_STRICT='1'; VICTORY_AMBIENT='1'; VICTORY_HANG_REMOVE_S='120'; VICTORY_XEFG='0'; VICTORY_UNPIN_TEST='more'}"
exit /b %errorlevel%
