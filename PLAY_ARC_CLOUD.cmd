@echo off
rem TEST nuages: PLAY_ARC.cmd + la forme exacte (drained) pour les programmes de nuages qui lisent
rem d'autres lanes (groupes de 64 coupes en deux waves de 32 sur l'Arc: la forme rapide approxime).
rem  1 = CS_CloudMultiScatteringCache (normal + TimeSliced): la lumiere qui rebondit dans les nuages
rem  2 = le 1 + CS_SkyView, CS_SkyRadianceCache, CS_ReconstructRaymarchClassified (Full, NoAlpha)
rem  3 = reference (comme PLAY_ARC.cmd)
rem Intel Arc A770 + 16 GB RAM: Series S profile (720p inside), the title's own upscaling (no DLSS:
rem NVIDIA-only), no frame generation (AMD FSR 3 frame generation needs DLSS for the upscaling: beside
rem the title's own FidelityFX the title stops at the start, streamline.rs; set PLAY_ARC_FG=1 to try it
rem anyway), and the settings measured on this PC:
rem  - VICTORY_LEAVE_OUT: the fork's two passes, then two compute passes that took three quarters of
rem    the Arc's time in the opening cutscene (same picture without them), then three compute programs
rem    the Arc's compiler takes 5 to 8 minutes each to make (the device was removed behind them),
rem    then 04be1ad677ff1627 (a full-screen compute cascade, 40x23 then 80x45 groups at 1280x720):
rem    the list it was in stood at 28 of 40 for 300 s when the device was removed (diag, DRED),
rem    earlier also mesh 7523e84989803fc7 (into a 256x256 depth target, shadows): the card page-faulted at
rem    0x800090d20000 in a DISPATCHMESH of that batch (diag, DRED) and the device was removed;
rem    then the seven shadow meshes that page-faulted the card (f0c7efd2aceb2aaa and six more), also
rem    into a plain 512x384 depth target; besides, on Intel the code leaves out every mesh draw
rem    into a depth texture of several slices, which page-faulted the card: draw.rs, VICTORY_MESH_INTO_SLICES).
rem    then compute 804b342cb4b9d1e9, ab5455fc6abb804f and 922e1d0ee1e19a85 (indirect dispatches):
rem    the card ran them at 99 % for minutes and never ended (live breadcrumbs, diag).
rem  - VICTORY_LIBRARY_MAP=0: the pipeline library read into memory, not mapped (pages of it read as
rem    zeros under memory pressure after a save).
rem  - VICTORY_INPLACE=1: some title memory read by the card in place (about 400 MB less RAM).
rem  - VICTORY_LEVELS_ON_DEMAND=1: texture levels as they are needed (less memory, softer at first).
rem  - VICTORY_POKE: the title's main-loop tick, so it does not end itself in very long frames
rem    ("GPU Loc Sig" fatal error otherwise; run.rs now applies it in release builds too).
rem  - VICTORY_JOIN_PARTS=1 (launcher: 8; was 4 here): parts not joined. With 4 the title froze for good
rem    after several minutes: the submitting thread stood in a settle (relay_wait) behind a joined
rem    job, the relay waiting for a fence the card never got (diag stacks). With 8 a host list's
rem    Close failed with E_OUTOFMEMORY after 3.5 minutes of the cutscene on 16 GB.
rem  - VICTORY_TEXTURE_POOL=0, VICTORY_TEXTURE_ROOM_PERCENT=75: the card's memory went to 16,894 MB
rem    against a budget of 15,192 (3,679 MB of it free texture blocks) and the driver answered
rem    E_OUTOFMEMORY; no blocks held ahead, and textures stop at three quarters of the budget.
rem  - VICTORY_CARD_AWAKE=0 (launcher: 1): no counting group kept running on a compute queue to
rem    hold NVIDIA's clocks up; on the Arc it only takes card time from the title's work.
rem  - VICTORY_PAIR_MEET=1, VICTORY_EXIT_DRAIN=0, no loop limit: the halves of a console wave meet
rem    by a bounded LDS wait (no freeze, ~150 ms on the GPU; some tile programs approximate:
rem    white tiles on faces). The exit drain kept them exact but cost 3 s a frame (GPU timing).
rem    Before: without the loop limit the tile lighting program be6ce5d849d51127
rem    spun 2 to 4.5 s per dispatch (GPU timing). The barrier hang it caused at 4096 is gone with the
rem    exit drain (lower.rs). Before the drain: at 4096 a loop with group barriers in it
rem    was cut for some threads and not others, which waited at the barrier for good (the tile
rem    lighting programs, card at 99 % until closed). Was (emit/mod.rs reads it in release builds):
rem    a pass froze the title for good, the card at 100 % for over 15 minutes and never reset;
rem    a translated loop now leaves after 4096 rounds per lane. Changing it retranslates every
rem    shader: run victory warm again with the same value.
rem  - Ray tracing off for good: VICTORY_BVH_BUILDER=0 (no structure builds) and VICTORY_RT_RESOLVE=0
rem    (the ray-tracing resolve shaders neither made nor run), set here over whatever the F1 menu
rem    saved. The screen probes' ray activation stays: it traces nothing without the builder, and
rem    left out it gave surfaces a magenta cast at no frame-rate gain (the fork's measurement).
rem  - VICTORY_DEPTH_TWINS=nostencil (new mode, resource.rs): no colour twins for depth formats with
rem    a stencil plane. Their copy through a buffer (COPYTEXTUREREGION) never ended on the Arc: the
rem    card at 100 % for minutes, the title frozen (device-removed data, twice the same place). With
rem    VICTORY_DEPTH_TWINS=0 the freeze went but the picture broke; one-plane twins stay.
rem  - Alias copies (a texture written as R32_UINT, read as R9G9B9E5) go through a compute program
rem    in the next prelude on Intel (texture.rs): any copy from that texture never ended on the Arc.
rem  - VICTORY_HANG_REMOVE_S=120: if the card's fence stands still for 2 minutes the device is
rem    removed and the game closes, instead of a picture frozen for good.
rem  - VICTORY_MESH_OUTPUT_STRICT=1: mesh programs whose outputs pass D3D12's 32 KiB are left out (the
rem    Intel driver is suspected of turning them into stray triangles over the screen).
rem  - VICTORY_AMBIENT=1 (launcher: 0.8): all of the indirect light estimate, the scene was too dark.
rem  - VICTORY_XESS (F1 menu, on unless 0): Intel XeSS Super Resolution (libxess.dll of the XeSS SDK 3.0.2 in intel-sdk) does
rem    the title's upscaling in place of its own FidelityFX (xess.rs); without the DLL, the title's own.
rem  - VICTORY_DRAINED_FORMS=0: the 8-10 fps session of 08:00; the drained forms grew frames to 1-3 fps.
rem    (Tried: VICTORY_WINDOWS_BAR_MB=4096, windows of title memory in the card's memory (ReBAR),
rem    one buffer and no copy in the PC's memory: 16 GB of RAM ran out (25 GB private, 5.4 GB of it
rem    shared with the card, 3.3 GB of windows), the card had 4.5 GB free.
rem  - Sending ahead stays on (the launcher's VICTORY_RELAY=2): with VICTORY_RELAY=0 and
rem    VICTORY_LATE_WAIT=0 the cutscene ran at 0.46 fps instead of 1.4-3.
setlocal
cd /d "%~dp0"
set "FG=-NoFrameGenReady"
if "%PLAY_ARC_FG%"=="1" set "FG=-FrameGen -FgType fsr"
echo.
echo  1 = nuages: diffusion multiple exacte   2 = le 1 + ciel et reconstruction exacts   3 = reference
choice /c 123 /n /m " Ton choix (1-3) : "
set "PICK=%errorlevel%"
set "DRAIN=none"
if "%PICK%"=="1" set "DRAIN=8b9483919d8d5e99,a64f464c720ebaed"
if "%PICK%"=="2" set "DRAIN=8b9483919d8d5e99,a64f464c720ebaed,26b8bbb2e7ae4dc6,9938c251a313fe28,d9978c76c746d809,982f3cccd5c04294"
powershell -NoProfile -ExecutionPolicy Bypass -Command "& '%~dp0scripts\play-intel.ps1' -Exe 'F:\emu\XboxGame\game_scarlett_master.exe' -SeriesS -Dlss off %FG% -More @{VICTORY_DRAINED_SHADERS='%DRAIN%'; VICTORY_CLOUD_TEST='%PICK%'; VICTORY_LEAVE_OUT='02384a60fda6f2d0,731a39171b568298,1f1fbd86759b3da2,71883e40620a567a,17af85f170e66f30,477b52e73ddeb6f2,8b437ab61d8008fe,04be1ad677ff1627,f0c7efd2aceb2aaa,7972997d15fd9e69,fac83bab0f42512e,f5257487f2945fdb,bd8e842330d28b30,7523e84989803fc7,2ee026ab4e20bbd5'; VICTORY_LIBRARY_MAP='0'; VICTORY_INPLACE='1'; VICTORY_LEVELS_ON_DEMAND='1'; VICTORY_POKE='0x71b6331:1'; VICTORY_JOIN_PARTS='1'; VICTORY_TEXTURE_POOL='0'; VICTORY_TEXTURE_ROOM_PERCENT='75'; VICTORY_CARD_AWAKE='0'; VICTORY_XESS_DIR='F:\VIctory-NVIDIA\intel-sdk\xess\bin'; VICTORY_DRAINED_FORMS='dropped'; VICTORY_WC_BAR='1'; VICTORY_UNPIN_SHADERS='c7feccae4e01e454,bc6ca78d5425c179,8bbcbda6008eaa37,915ed81ea580a276,7c1419b5888b6d38,2862e80ae0bfbd1f,df3aef23e6df0b24,90f66a7ce8cd6085,0184869d6e47e5fa,bba90b2f0ff2eada,ce30cb330ef34306,919bafe017d59512,b4939788e50c1ed7,9c6637ef8c1f1d96,b3077d23eaff71b8,037ba4fa5aecbf89,84eafa50504bc9ef,8a7b68076089f7a8,776d835da5ffa646,87df99711607dd60,85f8e9aba7fde2a6,db18772fff8e2c62,481d8caa494c661c,a76402b7158613cf,dd1a1a8167ae636e,26cf79a814c4a7c8,e5008781a83e9e6d,5d31643ffcd84085,c33149466b5352ed,756fa3f4e4b4e935,ede59e0c382bd4d9,0a4eca09cad151c0'; VICTORY_PAIR_MEET='1'; VICTORY_EXIT_DRAIN='0'; VICTORY_BVH_BUILDER='0'; VICTORY_RT_RESOLVE='0'; VICTORY_DEPTH_TWINS='nostencil'; VICTORY_MESH_OUTPUT_STRICT='1'; VICTORY_AMBIENT='1'; VICTORY_HANG_REMOVE_S='120'}"
exit /b %errorlevel%
