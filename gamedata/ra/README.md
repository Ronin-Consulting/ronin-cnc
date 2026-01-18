# Red Alert Game Data

This directory must contain the original Red Alert data files (`.MIX` format) to run the game. These files are not included in the repository due to their size and licensing.

## Required MIX Files

These files are loaded at startup and the game will not function without them:

| File | Description |
|------|-------------|
| `REDALERT.MIX` | Core game data (rules, art definitions) |
| `LOCAL.MIX` | Localized game data (cached) |
| `CONQUER.MIX` | Main game assets - units, structures, UI (cached) |
| `GENERAL.MIX` | General game assets - terrain, animations (never cached) |
| `HIRES.MIX` | High-resolution UI graphics (cached) |
| `LORES.MIX` | Low-resolution UI graphics (cached) |
| `NCHIRES.MIX` | Non-cached hi-res assets including VQ palettes |
| `SOUNDS.MIX` | Sound effects (cached) |
| `SPEECH.MIX` | Voice lines (never cached) |
| `SCORES.MIX` | Music tracks |
| `RUSSIAN.MIX` | Soviet faction audio (cached) |
| `ALLIES.MIX` | Allied faction audio (cached) |

## Theater MIX Files

At least one theater file is required for maps to render:

| File | Description |
|------|-------------|
| `TEMPERAT.MIX` | Temperate terrain tileset |
| `SNOW.MIX` | Snow terrain tileset |
| `INTERIOR.MIX` | Interior terrain tileset |

## Movie Files (Optional)

The game checks for these in order; at least one is needed for cinematics:

| File | Description |
|------|-------------|
| `MOVIES1.MIX` | FMV cinematics (Allied disc) |
| `MOVIES2.MIX` | FMV cinematics (Soviet disc) |

## CD Image Files (Optional)

These large archives contain duplicates of the above; the game can extract from them:

| File | Description |
|------|-------------|
| `MAIN1.MIX` | CD1 main archive |
| `MAIN2.MIX` | CD2 main archive |

## Expansion Pack Files (Optional)

| File | Description |
|------|-------------|
| `EXPAND.MIX` | Counterstrike expansion data |
| `EXPAND2.MIX` | Aftermath expansion data |
| `HIRES1.MIX` | Aftermath hi-res graphics |
| `LORES1.MIX` | Aftermath lo-res graphics |

## Other Files

| File | Description |
|------|-------------|
| `REDALERT.INI` | Game configuration (generated at runtime) |
| `EDITOR.MIX` | Map editor assets |
| `EDHI.MIX` | Map editor hi-res graphics |
| `EDLO.MIX` | Map editor lo-res graphics |

## Where to Get These Files

The Red Alert data files can be obtained from a legal copy of Command & Conquer: Red Alert. EA released Red Alert as freeware in 2008. The files can typically be found in the game's installation directory.
