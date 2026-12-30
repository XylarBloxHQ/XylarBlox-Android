# XylarBlox Android engine

The engine XylarBlox uses to run Roblox's Android app on Linux. It contains no
part of Roblox.

Report problems to [XylarBlox](https://github.com/XylarBloxHQ/XylarBlox/issues).

## Building

`.github/workflows/engine.yml` lists the packages an Ubuntu 24.04 machine needs.
Then run:

```sh
git submodule update --init --recursive
packaging/appimage/build-appimage.sh --outdir dist/appimage
```

## Downloads

Use the [latest published release](https://github.com/XylarBloxHQ/XylarBlox-Android/releases/latest)
for the x86_64 and aarch64 AppImages, their update metadata, the complete
source archive with submodules and SHA256SUMS. The XylarBlox launcher
downloads the matching engine and verifies its checksum before installation.
Roblox is installed separately.

## GameMode

The optional GameMode CPU affinity check was inspired by [Nightcap by CoderDayton](https://github.com/CoderDayton/nightcap/blob/f77701a305b70bae3253eb6dbcde78b9df353dba/docs/PERFORMANCE.md). Set `XYLARBLOX_ANDROID_GAMEMODE=auto` to withdraw the request if registration leaves fewer logical CPUs available.

## License

Copyright 2026 the XylarBlox Android contributors.
XylarBlox Android is distributed under the [GNU GPL version 3 or later](LICENSE).
See [NOTICE](NOTICE) and [third-party notices](THIRD-PARTY-NOTICES.md)
for attribution and the terms of individual components.
