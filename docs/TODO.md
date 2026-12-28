# To do

What is still open, grouped by the feature it belongs to. Each entry names the
decision that has to be made before it can be built.

## Menus

- **Whether a host wants a change list** rather than polling `value()` by name,
  the way damage works. Polling is enough for a handful of settings.
- **Scrolling a long menu by touch.** The window follows the selection, so a
  finger reaches a row past the bottom only by pressing the last one on show.
- **Reordering menus in the editor.** Rows move within a menu; the menus
  themselves stay in the order the rig file lists them.

## Tell-tales and settings

- **Who saves a config blob.** `cogware_can::config::encode` packs the whole
  table into the blob `xfer` carries, and nothing here calls it. The core
  crate cannot write a file, so it is a host's, but a display has no obvious
  moment to decide the change is meant.
- **The editor's tell-tale list.** The driver has a switch per bound lamp.
  Picking one when authoring is still typing the name, where a gauge has a
  picker.

## GPIO

- **Which display reports a lamp.** Nothing stops two screens claiming
  `TURN_LEFT` on a pin each. The rig could check it, and the question is
  whether that is an error or a legitimate pair of feeds off one circuit.
