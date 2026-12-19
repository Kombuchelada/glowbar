# syntax=docker/dockerfile:1
# Builds Glowbar for Linux and packs it as a .deb, an .rpm, an Arch package and an AppImage.
# scripts/linux-packages.sh runs it, with the repository root as the build context
# (Dockerfile.dockerignore says how little of it is sent).

# AlmaLinux 8 has glibc 2.28, from 2018. A binary built against it runs on that and every
# later one, so the same binary goes in all four packages.
FROM almalinux:8 AS build
ARG RUST_TOOLCHAIN
RUN dnf install -y gcc && dnf clean all
RUN curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs \
    | sh -s -- -y --profile minimal --default-toolchain "$RUST_TOOLCHAIN"
ENV PATH=/root/.cargo/bin:$PATH
WORKDIR /src
COPY linux/Cargo.toml linux/Cargo.lock ./
COPY linux/src src
# The window's typeface and icons, built into the program.
COPY linux/fonts fonts
# Cargo.toml names the example, so cargo wants its file even though it isn't built here.
COPY linux/examples examples
# Only the downloaded crates are kept between builds. A kept target directory would hand
# back a binary linked on whatever image built it last.
RUN --mount=type=cache,target=/root/.cargo/registry,sharing=locked \
    cargo build --release --locked && cp target/release/glowbar /glowbar

FROM debian:trixie-slim AS pack
ARG TARGETARCH
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl desktop-file-utils file zsync \
    && rm -rf /var/lib/apt/lists/*

# Pinned releases, each checked against its SHA-256.
ARG NFPM_VERSION=2.49.2
ARG NFPM_SHA256_AMD64=494554fc9105c0bcea5c5e8e6cb9b4ac155ff5b22f27501c9e9e8d8803ca1c15
ARG NFPM_SHA256_ARM64=c8fbda66464c76d0dff238ac6edbca5d818c14b333a10611f7dd9a492b7cefde
ARG APPIMAGETOOL_VERSION=1.9.1
ARG APPIMAGETOOL_SHA256_AMD64=ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
ARG APPIMAGETOOL_SHA256_ARM64=f0837e7448a0c1e4e650a93bb3e85802546e60654ef287576f46c71c126a9158
# The small program at the front of every AppImage, which mounts the rest and runs it.
ARG APPIMAGE_RUNTIME_VERSION=20251108
ARG APPIMAGE_RUNTIME_SHA256_AMD64=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
ARG APPIMAGE_RUNTIME_SHA256_ARM64=00cbdfcf917cc6c0ff6d3347d59e0ca1f7f45a6df1a428a0d6d8a78664d87444
RUN set -eu; \
    case "$TARGETARCH" in \
      amd64) nfpm_arch=x86_64 machine=x86_64 nfpm_sha=$NFPM_SHA256_AMD64 tool_sha=$APPIMAGETOOL_SHA256_AMD64 runtime_sha=$APPIMAGE_RUNTIME_SHA256_AMD64 ;; \
      arm64) nfpm_arch=arm64 machine=aarch64 nfpm_sha=$NFPM_SHA256_ARM64 tool_sha=$APPIMAGETOOL_SHA256_ARM64 runtime_sha=$APPIMAGE_RUNTIME_SHA256_ARM64 ;; \
      *) echo "No packages are built for $TARGETARCH" >&2; exit 1 ;; \
    esac; \
    cd /opt; \
    curl -fsSL -o nfpm.tar.gz "https://github.com/goreleaser/nfpm/releases/download/v${NFPM_VERSION}/nfpm_${NFPM_VERSION}_Linux_${nfpm_arch}.tar.gz"; \
    curl -fsSL -o appimagetool.AppImage "https://github.com/AppImage/appimagetool/releases/download/${APPIMAGETOOL_VERSION}/appimagetool-${machine}.AppImage"; \
    curl -fsSL -o appimage-runtime "https://github.com/AppImage/type2-runtime/releases/download/${APPIMAGE_RUNTIME_VERSION}/runtime-${machine}"; \
    printf '%s  %s\n' "$nfpm_sha" nfpm.tar.gz "$tool_sha" appimagetool.AppImage "$runtime_sha" appimage-runtime | sha256sum --check --strict; \
    tar -xzf nfpm.tar.gz -C /usr/local/bin nfpm; \
    # appimagetool is an AppImage itself. Unpacked, it runs without FUSE, which a build has none of.
    chmod +x appimagetool.AppImage; \
    ./appimagetool.AppImage --appimage-extract > /dev/null; \
    mv squashfs-root appimagetool; \
    ln -s /opt/appimagetool/AppRun /usr/local/bin/appimagetool; \
    rm nfpm.tar.gz appimagetool.AppImage
ENV APPIMAGE_RUNTIME=/opt/appimage-runtime

WORKDIR /repo
COPY LICENSE ./
COPY linux/applications linux/applications
COPY linux/autostart linux/autostart
COPY linux/icons linux/icons
COPY linux/packaging linux/packaging
COPY linux/systemd linux/systemd
COPY linux/udev linux/udev
COPY --from=build /glowbar /glowbar
ARG VERSION
RUN linux/packaging/pack.sh /glowbar "$VERSION" /out

# What `docker build --output` copies out: the packages and nothing else.
FROM scratch
COPY --from=pack /out/ /
