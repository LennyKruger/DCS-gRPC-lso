# Fonts embedded in the debrief PNGs

`src/draw/theme.rs` compiles these files into `lso.exe` (`include_bytes!`), so the PNGs look the
same on every server, whatever fonts Windows has installed. They are the two typefaces of the ESF
website (Ouija Board, greenie board).

| File | Source | Licence |
|---|---|---|
| `Orbitron-Bold.ttf`, `Orbitron-Black.ttf` | `Orbitron Bold.ttf` and `Orbitron Black.ttf` from <https://github.com/theleagueof/orbitron>, unmodified (only the file name changed) | SIL OFL 1.1, Reserved Font Name "Orbitron", see `OFL-Orbitron.txt` |
| `Manrope-Medium.ttf`, `Manrope-Bold.ttf` | `ofl/manrope/Manrope[wght].ttf` from <https://github.com/google/fonts>, static instances at weights 500 and 700 made with `fontTools varLib.instancer` 4.69.1 | SIL OFL 1.1, no Reserved Font Name, see `OFL-Manrope.txt` |

Orbitron covers little beyond ASCII (no `·`, `¼ ½ ¾`, `±`, arrows or Cyrillic): the renderer uses it for fixed
uppercase labels and grade symbols, and Manrope for everything else, pilot names included.
