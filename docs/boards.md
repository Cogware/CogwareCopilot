# Supporting another board

The editor sets a board up from **Cluster > Set up a board…**. What it knows
about a board is data, in three sizes. Pick the smallest that fits.

| The board is | It needs | Made in |
| --- | --- | --- |
| A Pi Zero 2 W, Pi 3 or CM3 with the CAN controller on SPI0, wired differently | a board file | **Boards… > Copy as a new board** |
| A Pi-class board that needs its own kernel | a package installed by card | a folder with `setup.json` |
| Anything else: an ESP32, an STM32, a board with no card slot | a package installed by flashing | a folder with `setup.json` |

Your boards are kept in `~/.config/copilot/boards/` (`COPILOT_BOARDS` names
another folder). **Boards…** adds a file or a package folder to it, and shows
why a package that cannot be used was refused.

## A board file

One JSON file, comments allowed:

```jsonc
{
  "name": "Bench Pi 3",
  "pins": [26, 19, 13, 6],   // the GPIO each of the rig's pins 1, 2, 3… is on
  "lamps": "low",            // a lamp lights with its pin low, or "high"
}
```

It boots the kernel the editor carries for the Pi Zero 2 W. The card maker
adds the panel's size and whether the board stands alone, so neither is
written here. GPIO 8 to 11, 14, 15 and 48 to 53 are the CAN controller's, the
console's and the card's, and are refused.

## A package

A folder. Its name is the board's id; `setup.json` inside it says how the
board is installed, and everything else in the folder is the package's own.

| Field | Meaning |
| --- | --- |
| `name` | What the board is called in the list. |
| `install` | `"card"` or `"flash"`. |
| `display` | `[width, height]` of a panel that is part of the board. A scene of another size is refused before anything is written. Optional. |
| `flash` | For `"flash"`: the program to run and its arguments, each a string. |
| `port` | `"serial"` to ask which serial port the board is on, `"none"` not to. Left out, it is asked when the command names `{port}`. |
| `before` | A sentence shown before the command runs: which button to hold, what to unplug. Optional. |

A field the editor does not know is an error, so a misspelling is not a
setting quietly ignored.

### Installed by card

The folder holds `kernel8.img`, `config.txt` and, if the firmware reads one,
`board.json`. The editor adds the Raspberry Pi boot files, the panel's mode
and the car's rig and scenes, and writes the card as it does for a built-in
board.

### Installed by flashing

The editor copies the car's files into a fresh folder, fills the places in
the command and runs it. The command is shown, with the `before` sentence,
and runs only once **Flash** is pressed. Its last line of output is shown when
it succeeds, and the end of what it printed when it fails.

| Place | Filled with |
| --- | --- |
| `{board}` | The package's folder. |
| `{port}` | The serial port chosen. |
| `{car}` | A folder holding the rig and every scene, picture and font beside it. It is removed afterwards. |
| `{rig}` | The rig's file name inside `{car}`. |
| `{display}` | Which of the rig's displays this board is. |
| `{node}` | That display's address on the bus, in decimal. |
| `{role}` | `standalone` or `client`. |

The command is one program. A board that needs two steps, or that packs the
scenes into an image first, puts them in a script in its folder and runs
that; `docs/board-examples/esp32-round-gauge/` does. How the firmware gets
the scenes is the package's to decide: baked into the image, written to a
partition, or left out because the board takes them over the bus from
**Cluster > Upload…**.

`copilot-edit --flash [--port PORT] --board FOLDER [--display NAME]
[--role standalone|client] CAR.rig` runs the same with no window.

## The firmware side

A board's firmware draws with the `copilot` crate, which is `no_std` and
knows nothing of the board. It needs one `impl copilot::Surface` for the
panel (see `backends.md`) and a source for its readings. Nothing in the crate
assumes a card: a scene is text handed to `copilot::scene::parse`, wherever
the firmware keeps it.

`docs/board-examples/` has a package of each kind to start from. None carries
firmware.
