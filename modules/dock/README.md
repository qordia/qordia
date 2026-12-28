# @qordia/dock

Qordia's dock, a module: a bar that floats, or lies along the edge the user drags it to. It opens the
desk's apps, from a menu by category too, which the user can pin, shows their windows and the user channel each is on, and runs the
buttons the desk's modules contribute. A desk without a `modules` list gets it. See [docs/modules.md](../../docs/modules.md).

Each open window's entry has `data-app` set to its app's id, and each channel choice has
`data-channel` set to the channel's id (empty for none). The FDC3 conformance harness presses them.
