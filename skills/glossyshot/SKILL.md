---
name: glossyshot
description: Turn plain screenshots into polished images (gradient background, shadow, rounded corners, browser or macOS window frame, 3D tilt, multi-shot layouts) with the local `glossyshot` command. Use when a screenshot is going into a README, docs, blog post, changelog, landing page, slide or social post, or when asked to make a screenshot look better.
---

# glossyshot

`glossyshot` styles screenshots that already exist. It doesn't capture them: take the screenshot first with your
browser tool, Playwright or the operating system. It runs locally and uploads nothing.

## Install

Check with `glossyshot --version`. If it's missing, ask the user before installing it:

- macOS and Linux: `curl -fsSL https://john-richardson.net/tools/screenshot-beautifier/install.sh | sh`
  (installs to `~/.local/bin`; no root needed)
- Windows (PowerShell): `irm https://github.com/johnrich85/glossyshot/releases/latest/download/glossyshot-windows-x86_64.exe -OutFile glossyshot.exe`

## Use

```sh
glossyshot app.png                                                  # good defaults, saves app-styled.png
glossyshot app.png --background berry --frame browser -o hero.png   # choose the look and the file
glossyshot front.png back.png                                       # 2 images overlap
glossyshot main.png left.png right.png                              # 3 images fan out, first in front
```

It takes PNG, JPEG or WebP and writes a PNG. On success it prints the saved path and exits 0. On failure it
prints the reason to stderr and exits 1, or 2 for a mistyped flag. An existing output file is overwritten.

## Options

Leave out anything you don't need: the defaults are chosen to look good.

| Flag | Values (default first) |
|---|---|
| `--background`, `-b` | `dusk` `berry` `lagoon` `apricot` `meadow` `abyss` `winter_woods` `peach_sea` `blue_red` `piggy_pink` `cool_blues` `transparent`, or a hex colour like `"#0f172a"` (quote it) |
| `--frame`, `-f` | `none` `macos` `browser` |
| `--size` | `fit` `1:1` `4:3` `16:9` `3:4` |
| `--radius` | `medium` `none` `small` `large`, or px |
| `--shadow` | `float` `none` `tight` `crisp` `hard` |
| `--shadow-weight` | `medium` `low` `high` |
| `--shadow-light` | `top` `top_left` `top_right` `left` `right` `bottom` `bottom_left` `bottom_right` (where the light comes from) |
| `--pattern` | `none` `dots` `grid` `lines` `crosses` |
| `--finish` | `default` `sheen` `grain` |
| `--tilt` | `flat` `tilt_left` `tilt_right` `lean_back` `angle_left` `angle_right` (one image only) |
| `--position` | `center` `bleed_right` `bleed_corner` (one image only) |

`--tilt` and `--position` are errors with two or three images.

## Saved looks

If the user wants the same look again, save it under a name, then use the name:

```sh
glossyshot --background berry --frame macos --save-profile blog   # no image needed
glossyshot app.png --profile blog                                 # or -p blog
glossyshot app.png -p blog --tilt tilt_left                       # change one thing
```

A profile called `default` applies whenever `--profile` isn't given. In a script or build, use `-p none` or name a profile, so
the result doesn't depend on whose machine it runs on. Ask before replacing a profile that already exists.

## Exact values

Pass JSON. It overrides the profile, and flags override it:

```sh
glossyshot app.png --scene '{"canvas":{"size":{"width":1200,"height":630}}}' -o og.png
```

## Getting a good result

1. Capture only what matters, at 2x scale if you can. Images are scaled down so the longest side is at most
   1600px (1200px with 2 or 3 images), so a tight crop stays more readable than a full page.
2. Close cookie banners and hide personal data before capturing.
3. Render, then open the PNG and look at it before handing it over.
4. Keep one background, frame and shadow across a set of images so they match. A profile makes that easy.

Starting points: docs and READMEs `--background "#f1f5f9" --shadow tight`; websites `--frame browser`; desktop
apps `--frame macos`; social posts `--size 16:9 --background lagoon`; a hero image `--tilt angle_left`.
