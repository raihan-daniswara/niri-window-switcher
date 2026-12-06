# Niri Window Switcher

Workspace-based Alt-Tab window switcher for the [Niri](https://github.com/YaLTeR/niri) Wayland compositor, built in Rust with GTK4 and `gtk4-layer-shell`.

## Features

- **Workspace grid**: up to 3 workspaces per row, unlimited rows with vertical scrolling.
- **Per-workspace window cards**: application icon + short taskbar title, independently scrollable.
- **Drag & drop**: drag a window card into another workspace to move it, or drop it onto another window card to reorder columns via Niri IPC.
- **Keyboard navigation**: `Alt+Tab` / `Alt+Shift+Tab` or `Alt+Arrow` keys to cycle; releasing `Alt` focuses the selected window and closes the overlay.
- **Instant daemon**: listens on `$XDG_RUNTIME_DIR/niri-window-switcher.sock` for zero-latency toggling.

## Niri Keybinds

```kdl
binds {
    Alt+Tab { spawn "niri-window-switcher" "next"; }
    Alt+Shift+Tab { spawn "niri-window-switcher" "prev"; }
}
```

## NixOS Flake Usage

1. Generate `Cargo.lock` once before pushing (`cargo generate-lockfile`).
2. Add the repository to your `/etc/nixos/flake.nix` inputs:

```nix
niri-window-switcher.url = "github:raihan-daniswara/niri-window-switcher";
```

3. Import `inputs.niri-window-switcher.homeManagerModules.default` in your Home Manager config and rebuild.
