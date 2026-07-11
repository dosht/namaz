# namaz

A keyboard-driven terminal UI for Islamic prayer times — lazygit-style navigation,
btop-style countdown gauge. Works fully offline.

```
┌ Cities [1] ──────────────┐┌ Today [2] ───────────────────────────────────────┐
│▌Istanbul  TR             ││Istanbul, TR                                       │
│ London  GB               ││Friday, 26 June 2026   10 Muharram 1448 AH         │
│ Mecca  SA                ││✦ Day of Ashura — today                            │
│                          ││   ☾  Fajr                                 03:26   │
│                          ││ • ☼  Sunrise                              05:34   │
│                          ││ → ☀  Dhuhr                                13:07   │
│                          ││   ⛅ Asr                                   17:08   │
│                          ││   ☾  Maghrib                              20:41   │
│                          ││   ✦  Isha                                 22:39   │
│                          ││Next: Dhuhr in 00h 04m                             │
│                          ││████████████████████████████████ 99% ████████████ │
└──────────────────────────┘└───────────────────────────────────────────────────┘
```

## Features

- **Prayer times** computed offline (PrayTimes.org solar algorithm) — no internet needed.
- **Auto-detect location** on first run via IP geolocation.
- **Multiple cities** — add as many as you like; each uses its own timezone.
- **Fuzzy city search** over a built-in database of ~34,000 world cities (GeoNames,
  population-ranked).
- **Month view** — full month of prayer times with the Hijri date alongside.
- **Hijri calendar** with notable events (Ramadan, the two Eids, Ashura, Mawlid,
  Isra & Mi'raj, Arafah, Islamic New Year, …).
- **Countdown to next prayer** with an htop/btop-style progress gauge that shifts
  green → gold → red as the window fills.
- **Calculation methods**: MWL, ISNA, Egypt, Makkah, Karachi, Tehran.
- **Asr school**: Standard (Shafi/Maliki/Hanbali) or Hanafi.
- Config (cities + preferences) persisted to `~/.config/namaz/config.json`.

## Build & run

```sh
cargo run --release
```

The binary is `target/release/namaz`.

## Install

To call `namaz` from any terminal, install it onto your `PATH`:

```sh
cargo install --path .
```

This builds a release binary into `~/.cargo/bin/namaz`.

### Launching from a desktop app launcher

GUI launchers (walker/rofi/wofi on Wayland, etc.) start apps from a session
environment that does **not** source your shell rc, so `~/.cargo/bin` is
usually absent from their `PATH` and the entry silently fails. Symlink the
binary onto a directory that is already on the session `PATH` — commonly
`~/.local/bin`:

```sh
ln -sfn ~/.cargo/bin/namaz ~/.local/bin/namaz
```

Then add a `.desktop` entry that opens it in a terminal:

```ini
[Desktop Entry]
Name=Namaz
Comment=Prayer times TUI
Exec=xdg-terminal-exec -e namaz
Terminal=false
Type=Application
```

## Keybindings (lazygit / vim style)

| Key            | Action                                   |
|----------------|------------------------------------------|
| `j` / `k`      | move selection (↓ / ↑)                   |
| `h` / `l`      | switch focus, or prev/next month         |
| `Tab`          | toggle focus (cities ↔ content)          |
| `1` / `2`      | Today view / Month view                  |
| `/` or `a`     | fuzzy-search & add a city                |
| `d` / `x`      | remove selected city                     |
| `M`            | cycle calculation method                 |
| `A`            | toggle Asr school                        |
| `r`            | re-detect location                       |
| `[` / `]`      | previous / next month                    |
| `?`            | help overlay                             |
| `q` / `Ctrl-C` | quit                                     |

In search: type to filter, `↑`/`↓` (or `Ctrl-j`/`Ctrl-k`) to move,
`Enter` to add, `Esc` to cancel.

## How it works

- `src/prayer.rs` — solar-position math (Julian date → declination + equation of
  time → hour angles) yielding the five prayers plus sunrise.
- `src/hijri.rs` — tabular (Kuwaiti) Gregorian↔Hijri conversion and event lookup.
- `src/cities.rs` — embedded city DB + fuzzy matcher.
- `src/location.rs` — best-effort IP geolocation.
- `src/app.rs` — state, timezone-aware "now", next-prayer/progress computation.
- `src/ui.rs` — ratatui rendering. `src/main.rs` — terminal + event loop.

Prayer times are accurate to the minute; Hijri dates are arithmetic and may differ
±1 day from local moon-sighting authorities.
