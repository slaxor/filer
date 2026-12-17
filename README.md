# filer

A file manager with the look and habits of the RISC OS Filer, on the
[wimp](https://git.int.m11s.de/slaxor/wimp) toolkit shared with zap,
drawplus and stich: one window per directory, icons you select, drag
and double-click. Natively it manages the filesystem; in the browser,
on the desktop at <https://riscos.m11s.de>, the browser's files under
`/home` and the shared space under `/shared`.

## Use

```sh
filer [directory...]
```

| Mouse | |
|---|---|
| Select | pick an icon alone; between icons, pick none |
| Adjust | add an icon to the selection or take it away |
| double click | open: a directory in a new window, a file in its application |
| drag | copy the selection into a directory icon or another Filer window |
| Shift drag | move it there instead |
| Menu | the window menu |

The window menu: Display (large or small icons, by name or by type,
hidden names), File (open, copy, rename, delete, download), select all,
clear selection, new directory, open parent, home, upload, refresh.
Keys and menus can be changed in `~/.config/filer/keys` and `menus`
(Zap syntax, bundled ones in `lib/assets/`); `filer --help` lists every
command.

## Opening files

`~/.config/filer/runs` says which application opens which file, the
first matching line wins:

```
&aff  drawplus     a RISC OS filetype: logo,aff
.ly   stich        an extension: ode.ly
*     zap          anything else
```

Natively the application is a command, run with the file. In the
browser it is an application of the desktop page, started if it does
not run yet; the page passes it the file. The bundled rules are in
`lib/assets/runs`.

## Dragging between windows

A drop into another Filer window needs to know where the windows are.
In the browser and on X11 winit says so; on Wayland under sway, sway's
tree does (a window must have had the focus once). Other Wayland
compositors keep it to themselves: there, drag onto directory icons in
the same window.

## Not yet

Full info (sizes and dates), a rubber band to select, dragging files to
other applications' windows, dragging files in from the computer onto a
window (the page takes them into `/home`).

## Build & test

```sh
nix develop
just lint
just test
just run ~/some/directory
just web
```

## License

GPL-3.0-only, see [LICENSE](./LICENSE); trademark term and notices in
[NOTICE](./NOTICE). The bundled Spleen font is BSD-2, see
[LICENSE.spleen](./LICENSE.spleen).
