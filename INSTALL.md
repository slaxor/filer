# Installing rsfiler

Every release on <https://git.int.m11s.de/slaxor/rsfiler/releases> carries:

| System | File | Install with |
| --- | --- | --- |
| Debian, Ubuntu | `filer_<version>_amd64.deb` (or `arm64`) | `sudo apt install ./filer_<version>_amd64.deb` |
| Fedora, openSUSE | `rsfiler-<version>-1.x86_64.rpm` (or `aarch64`) | `sudo dnf install ./rsfiler-<version>-1.x86_64.rpm` |
| Arch | `rsfiler-<version>-1-x86_64.pkg.tar.zst` (or `aarch64`) | `sudo pacman -U ./rsfiler-<version>-1-x86_64.pkg.tar.zst` |
| Windows | `rsfiler-<version>-windows-x64-setup.exe` | run it |
| anything else | `rsfiler-v<version>-<target>.tar.gz` / `.zip` | unpack, run `rsfiler` |

`SHA256SUMS` lists the checksums: `sha256sum --check --ignore-missing SHA256SUMS`.

The Windows installer is not signed, so SmartScreen asks once ("More
info", "Run anyway").

There is no ready-made macOS build. With Rust installed
(<https://rustup.rs>):

```sh
cargo install --locked --git https://git.int.m11s.de/slaxor/rsfiler rsfiler-gui
```

## Nix

Run it without installing:

```sh
nix run git+https://git.int.m11s.de/slaxor/rsfiler
```

Install it into your profile:

```sh
nix profile install git+https://git.int.m11s.de/slaxor/rsfiler
```

Or take it into a NixOS or Home Manager flake:

```nix
{
  inputs.rsfiler.url = "git+https://git.int.m11s.de/slaxor/rsfiler";

  # NixOS
  environment.systemPackages = [ inputs.rsfiler.packages.x86_64-linux.default ];
  # Home Manager
  home.packages = [ inputs.rsfiler.packages.x86_64-linux.default ];
}
```

## In the browser

<https://desk.m11s.de> runs it on the desktop, next to rsdraw, rstext
and rsscore. It shows the browser's files (local storage, a few MB) under
`/home` and, once set up in the page's Shared space form, the shared
space under `/shared`:

- **in:** Menu → Upload..., into the window's directory
- **out:** Menu → File → Download, for selected files
- **open:** a double click starts the application for the file on the
  desktop and hands it the file

Build it locally with `just web` (in `nix develop`) and serve `target/web`
with any static web server, e.g. `python3 -m http.server --directory
target/web`. Opening files in other applications needs the desktop page.
