# glossyshot

Turns plain screenshots into polished images: backgrounds, rounded corners, shadows, window frames, 3D tilt and
multi-shot layouts. It runs on your own machine and uploads nothing.

![A dashboard screenshot in a macOS window, tilted on a berry background](docs/images/tilt.png)

```sh
glossyshot dashboard.png --background berry --frame macos --tilt tilt_left --size 16:9 -o tilt.png
```

## Install

macOS and Linux:

```sh
curl -fsSL https://raw.githubusercontent.com/johnrich85/glossyshot/main/install.sh | sh
```

It checks the download's SHA256 checksum and installs to `~/.local/bin`, so no root is needed.

- **Windows:** download the `.exe` from the [latest release](https://github.com/johnrich85/glossyshot/releases/latest).
- **From source, with Rust installed:** `cargo install --locked --git https://github.com/johnrich85/glossyshot glossyshot-cli`

## Use

```sh
glossyshot app.png                                         # sensible defaults, saved as app-styled.png
glossyshot app.png --background "#0f172a" --pattern dots   # your own colour, with a pattern
glossyshot app.png --size 16:9 --position bleed_corner     # fixed shape, running off the corner
glossyshot front.png left.png right.png --frame browser    # three screenshots, fanned out
glossyshot --help                                          # every option
```

![Three app screenshots in browser windows, fanned out on a lagoon background](docs/images/fan.png)

### Save a look

```sh
glossyshot --background berry --frame macos --save-profile blog   # save it, no image needed
glossyshot app.png --profile blog                                 # use it
glossyshot app.png --profile blog --tilt tilt_left                # use it, but change one thing
```

A profile called `default` is used whenever you don't name one, and `--profile none` ignores it. Profiles are small JSON files in
`~/.config/glossyshot/profiles` (`%APPDATA%\glossyshot\profiles` on Windows), so you can edit, copy and share them.

For exact values, pass a whole scene as JSON with `--scene`.

**AI agents:** [skills/glossyshot/SKILL.md](skills/glossyshot/SKILL.md) teaches an agent to install and use it.

## Development

Written in Rust. Everything builds in Docker, so you don't need Rust installed.

```sh
bin/build                  # builds dist/glossyshot (Linux)
dist/glossyshot --help
bin/check                  # formatting, lints, tests
```

### Layout

| Path | What |
|---|---|
| `crates/glossyshot-core` | Scene model and renderer. No I/O |
| `crates/glossyshot-cli` | The `glossyshot` command |
| `skills/glossyshot/` | The agent skill |
| `install.sh` | Installs a released `glossyshot` on macOS or Linux |

## Licence

[MIT](LICENSE). Made by John Richardson: [john-richardson.net](https://john-richardson.net)
