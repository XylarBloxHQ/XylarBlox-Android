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
