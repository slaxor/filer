# Installing filer

Every release on <https://git.int.m11s.de/slaxor/filer/releases> carries:

| System | File | Install with |
| --- | --- | --- |
| Debian, Ubuntu | `filer_<version>_amd64.deb` (or `arm64`) | `sudo apt install ./filer_<version>_amd64.deb` |
| Fedora, openSUSE | `filer-<version>-1.x86_64.rpm` (or `aarch64`) | `sudo dnf install ./filer-<version>-1.x86_64.rpm` |
| Arch | `filer-<version>-1-x86_64.pkg.tar.zst` (or `aarch64`) | `sudo pacman -U ./filer-<version>-1-x86_64.pkg.tar.zst` |
| Windows | `filer-<version>-windows-x64-setup.exe` | run it |
| anything else | `filer-v<version>-<target>.tar.gz` / `.zip` | unpack, run `filer` |

`SHA256SUMS` lists the checksums: `sha256sum --check --ignore-missing SHA256SUMS`.

The Windows installer is not signed, so SmartScreen asks once ("More
info", "Run anyway").

There is no ready-made macOS build. With Rust installed
(<https://rustup.rs>):

```sh
cargo install --locked --git https://git.int.m11s.de/slaxor/filer filer-gui
```

## Nix

Run it without installing:

```sh
nix run git+https://git.int.m11s.de/slaxor/filer
```

Install it into your profile:

```sh
nix profile install git+https://git.int.m11s.de/slaxor/filer
```

Or take it into a NixOS or Home Manager flake:

```nix
{
  inputs.filer.url = "git+https://git.int.m11s.de/slaxor/filer";

  # NixOS
  environment.systemPackages = [ inputs.filer.packages.x86_64-linux.default ];
  # Home Manager
  home.packages = [ inputs.filer.packages.x86_64-linux.default ];
}
```

## In the browser

<https://riscos.m11s.de> runs it on the desktop, next to drawplus, zap
and stich. It shows the browser's files (local storage, a few MB) under
`/home` and, once set up in the page's Shared space form, the shared
space under `/shared`:

- **in:** Menu → Upload..., into the window's directory
- **out:** Menu → File → Download, for selected files
- **open:** a double click starts the application for the file on the
  desktop and hands it the file

Build it locally with `just web` (in `nix develop`) and serve `target/web`
with any static web server, e.g. `python3 -m http.server --directory
target/web`. Opening files in other applications needs the desktop page.
