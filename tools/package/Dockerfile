# Builds releases. Debian 12 has an old C library, so the program runs on most systems.
# Clang and the Vulkan headers are for DLSS in the Linux build (tools/package.sh with DLSS_SDK set).
FROM rust:1.97.1-bookworm
RUN apt-get update \
 && apt-get install -y --no-install-recommends pkg-config libasound2-dev libudev-dev \
    libwayland-dev libxkbcommon-dev gcc-mingw-w64-x86-64 g++-mingw-w64-x86-64 python3 zip \
    libclang-dev libvulkan-dev \
 && rm -rf /var/lib/apt/lists/* \
 && rustup target add x86_64-pc-windows-gnu
