# Patched dependencies

## dlss_wgpu

Version 6.0.1 from crates.io (MIT OR Apache-2.0, licences in the folder), used by Bevy's `dlss`
feature. One change, in `src/sdk.rs`: when NGX starts but DLSS is missing (no runtime library
next to the program, or a card without DLSS), the crate returned without shutting NGX down. The
program then crashed when it closed. The patch shuts NGX down on those paths.

Remove the patch once a release of dlss_wgpu that Bevy uses does the same.
