# Arch / CachyOS packages

Two PKGBUILDs live here:

| File | Builds | Use |
| --- | --- | --- |
| `PKGBUILD` | both binaries from this repository's source | main package, what CI builds and tests |
| `aur/render-night-bin/PKGBUILD` | the prebuilt release AppImage | AUR candidate, **not published** |

## Build from the checkout

`makepkg` refuses to run as root, so use your normal user:

```bash
packaging/arch/build-arch-package.sh
sudo pacman -U target/arch/render-night-*-x86_64.pkg.tar.zst
```

The script makes a tarball from `HEAD` with `git archive`, so the built binary
reports the same commit SHA as the checkout. It then runs
`makepkg --cleanbuild` in `packaging/arch/` and writes the package to
`target/arch/`.

Check the package before installing:

```bash
packaging/arch/verify-arch-package.sh target/arch/render-night-*.pkg.tar.zst
```

The helper fails unless the filename version, `.PKGINFO` version, dependencies,
payload, binary version and git SHA all match.

## Versions

`Cargo.toml` carries `0.1.0`, so `pkgver` is `0.1.0` and the file is
`render-night-0.1.0-1-x86_64.pkg.tar.zst`. A Cargo version with a hyphen uses
`_` in `pkgver` because pacman versions cannot contain `-`. When the workspace
version changes, update `pkgver` in `PKGBUILD`; the build helper checks the two
agree.
