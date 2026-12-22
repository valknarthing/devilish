# Credits

Everything not listed here was made for this project and is licensed under the
[PolyForm Noncommercial License 1.0.0](../LICENSE.md), see [NOTICE.md](../NOTICE.md).

| What | Source | Licence |
|---|---|---|
| Character sheets in `images/` | supplied by the project owner | project |
| Cleaned pictures, models, textures, rigs and clips in `art/` and `assets/models/` | generated with Meshy from the sheets, see `art/manifest.json` | made on a paid Meshy plan, which gives the rights to the results to the project; licensed with the project |
| Engine | [Bevy](https://bevyengine.org) | MIT or Apache-2.0 |
| Arena textures `marble_01`, `marble_rock_02`, `dark_rock` in `art/textures/` and `assets/arenas/` | [Poly Haven](https://polyhaven.com) | CC0 |
| Arena textures `medieval_blocks_02`, `snow_02`, `monastery_stone_floor`, `volcanic_rock_tiles`, `diagonal_parquet`, `decrepit_wallpaper`, `velour_velvet`, `bark_brown_02`, `rocks_ground_05` | [Poly Haven](https://polyhaven.com) | CC0 |
| Weapons, shield, candle holder, cups and branches in `art/raw/props/` and `assets/arenas/`: `antique_estoc`, `ornate_medieval_mace`, `ornate_war_hammer`, `wooden_axe_03`, `kite_shield`, `brass_candleholders`, `brass_goblets`, `dry_branches_medium_01` | [Poly Haven](https://polyhaven.com) | CC0 |
| Statue in the Shattered Firmament, and the gate, altar, throne, dancers, ossuary pillar, skull, dead tree and demon of the other arenas | generated with Meshy from a text, see `art/manifest.json` | as above |
| Font New Rocker | `assets/fonts/`, licence text beside it | SIL Open Font License 1.1 |
| Font Barlow Condensed | `assets/fonts/`, licence text beside it | SIL Open Font License 1.1 |
| Interface graphics | made for this project, `tools/build_ui.py` | project |
| Music and stingers | generated for this project with [MusicGen](https://huggingface.co/facebook/musicgen-large) by Meta, `tools/audio/music.py` | the model is CC-BY-NC 4.0: no sale of the game with this music |
| Sound effects | generated for this project with [Stable Audio Open 1.0](https://huggingface.co/stabilityai/stable-audio-open-1.0) by Stability AI, `tools/audio/sfx.py` | Stability AI Community License: free use below 1 million USD revenue a year |
| Voice of the announcer | designed and spoken for this project with [ElevenLabs](https://elevenlabs.io), `tools/audio/voice.py` | made on a paid ElevenLabs plan with commercial rights; licensed with the project |
| Older sounds and the fallback music | made for this project, `tools/build_audio.py` | project |
| Instruments of the music | FluidR3 GM sound font by Frank Wen | MIT |
| Method for enlarging the picture in `assets/shaders/enlarge.wesl` | after [FidelityFX Super Resolution 1.0](https://github.com/GPUOpen-Effects/FidelityFX-FSR) (EASU) by AMD, Copyright (c) 2021 Advanced Micro Devices, Inc., rewritten for this project | MIT, text at the end of the shader |
| Sound playback | [bevy_kira_audio](https://github.com/NiklasEi/bevy_kira_audio) | MIT or Apache-2.0 |
| NVIDIA DLSS, in builds with the `dlss` feature and the Linux package: the library `libnvidia-ngx-dlss.so` beside the program and the SDK it is built with | [NVIDIA DLSS SDK 310.9.1](https://github.com/NVIDIA/DLSS), NVIDIA Corporation. NVIDIA and DLSS are trademarks of NVIDIA Corporation. See `docs/DLSS.md` | NVIDIA RTX SDKs licence, not ours: the terms, the licence text and the notices of the code inside are in `docs/NVIDIA-DLSS/` of the package |
| DLSS binding for wgpu, in `patches/dlss_wgpu/` with one fix | [dlss_wgpu 6.0.1](https://crates.io/crates/dlss_wgpu) | MIT or Apache-2.0, texts in the folder |
