# NVIDIA DLSS

On NVIDIA RTX cards, Options › Picture › Edge smoothing offers DLSS next to SMAA and TAA. The game
uses it as DLAA: DLSS smooths the scene at the size it is drawn in, and the game's own upscaler
(`enlarge.wesl`) enlarges it as with the other choices. DLSS's own enlarging is not used, because
the engine's depth blur, ambient occlusion and contact shadows do not yet work with a smaller
picture. DLSS costs a little more than TAA (about 18 against 22 pictures a second at 3840x2160 on
Ultra on a GeForce RTX 3060) and keeps hair, chains and feathers the calmest.

DLSS is a cargo feature, off by default. Builds without it, and the macOS package, offer SMAA
and TAA only.

## Building with DLSS

1. Get the NVIDIA DLSS SDK 310.9.1 from <https://github.com/NVIDIA/DLSS>. Accepting its licence
   (`LICENSE.txt` in the SDK) is up to whoever builds.
2. Install clang (libclang) and the Vulkan headers.
3. Build:

   ```bash
   DLSS_SDK=/path/to/DLSS VULKAN_SDK=/usr cargo build --release -p devilish_game --features dlss
   ```

4. Copy `$DLSS_SDK/lib/Linux_x86_64/rel/libnvidia-ngx-dlss.so.310.9.1` next to the program. NGX
   looks for it there, and also in `$DLSS_SDK` while that is set.

On Windows the build needs MSVC, LLVM (for libclang) and the Vulkan headers in `VULKAN_SDK`, and
`nvngx_dlss.dll` from `lib/Windows_x86_64/rel/` goes next to `devilish.exe`.

The release workflow (`.github/workflows/release.yml`) does all of this for the Linux and Windows
packages: it fetches the SDK from NVIDIA's repository, and `tools/package/assemble.py` copies the
library, NVIDIA's licence, the notices from section 9.5 of the programming guide and
`tools/package/dlss/README.txt` to `docs/NVIDIA-DLSS/`. macOS has no DLSS.

## What the code does

- `upscale.rs` sets the project id before the engine starts, reads at startup whether DLSS works
  and adds or removes it on the camera. When the camera jumps, it starts DLSS and TAA over, so
  nothing of the old view smears into the new one.
- `optics::smoothing` falls back to SMAA when DLSS is chosen but not available, and always uses
  SMAA for probes. Film mode uses DLSS when it is chosen, else SMAA: the marketing media are
  filmed with DLSS (`docs/MEDIA.md`).
- `patches/dlss_wgpu` is dlss_wgpu 6.0.1 with one fix: it shuts NGX down again when DLSS turns out
  to be missing. Without it the game crashed on exit on such machines. See `patches/README.md`.

## Licence duties

The SDK's licence asks for the following, and the game does it:

- NVIDIA's marks on the first screen and in the credits: "Uses NVIDIA DLSS" on the title screen and
  a line in the credits, in builds with DLSS only.
- The library is passed on only inside the game, under terms at least as protective as NVIDIA's,
  and apart from the game's own licence: `docs/NVIDIA-DLSS/README.txt` and `LICENSE.txt` in the
  package.
- The notices of the third-party code inside the library: `docs/NVIDIA-DLSS/NOTICES.txt`.
- The SDK is not made part of anything open source. It is not in this repository; only the
  build reads it.
- NVIDIA wants to be told before a commercial release. Devilish is noncommercial.

The NVIDIA logo as a picture is not in the game: the SDK does not ship it, and NVIDIA's marks are
shown as text instead. If NVIDIA asks for the picture, get it from NVIDIA and put it on the title
screen and in the credits.
