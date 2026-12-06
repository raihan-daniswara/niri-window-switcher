pub const MAX_WS_COLS: i32 = 3;
pub const MAX_WIN_COLS: i32 = 3;

// Material You 3 Expressive Motion + Obsidian Monochrome Palette (Zero Borders, Zero Shadows)
// Uses opacity + Revealer instead of container CSS transform: scale() so Pango/Cairo never gets
// a singular matrix or triggers pixman_region32_init_rect warnings.
pub const CSS: &str = r#"
window.switcher-backdrop {
    background-color: rgba(0, 0, 0, 0.0);
    border: none;
    transition: background-color 180ms cubic-bezier(0.2, 0.0, 0.0, 1.0);
}

window.switcher-backdrop.panel-open {
    background-color: rgba(0, 0, 0, 0.64);
}

.switcher-panel {
    background-color: #090909;
    border: none;
    border-radius: 28px;
    padding: 22px;
    box-shadow: none;
    opacity: 0;
    transition: opacity 180ms cubic-bezier(0.2, 0.0, 0.0, 1.0);
}

.switcher-panel.panel-open {
    opacity: 1;
}

.switcher-topbar {
    margin-bottom: 14px;
    padding-left: 4px;
    padding-right: 4px;
}

.switcher-title {
    color: #f3f3f3;
    font-size: 14.5px;
    font-weight: 700;
    letter-spacing: 0.2px;
}

/* Workspace Cards — Material 3 Tonal Surfaces, Zero Border & Shadow */
.ws-card {
    background-color: #131313;
    border: none;
    border-radius: 22px;
    padding: 14px;
    min-width: 344px;
    min-height: 234px;
    box-shadow: none;
    transition: background-color 200ms cubic-bezier(0.2, 0.0, 0.0, 1.0);
}

.ws-card.ws-active {
    background-color: #1c1c1c;
}

.ws-card.drop-hover {
    background-color: #292929;
}

.ws-header {
    margin-bottom: 10px;
}

.ws-label {
    color: #b5b5b5;
    font-size: 12.5px;
    font-weight: 700;
    transition: color 180ms cubic-bezier(0.2, 0.0, 0.0, 1.0);
}

.ws-card.ws-active .ws-label {
    color: #f5f5f5;
}

.ws-badge {
    background-color: #222222;
    color: #a8a8a8;
    border: none;
    border-radius: 999px;
    padding: 3px 10px;
    font-size: 11px;
    font-weight: 600;
    transition:
        background-color 180ms cubic-bezier(0.2, 0.0, 0.0, 1.0),
        color 180ms cubic-bezier(0.2, 0.0, 0.0, 1.0);
}

.ws-card.ws-active .ws-badge {
    background-color: #ebebeb;
    color: #0b0b0b;
}

.ws-empty {
    color: #555555;
    font-size: 12px;
    font-weight: 500;
}

/* Window Cards — Active = White, Next/Selected = Gray, Zero Border & Shadow */
.win-card {
    background-color: #1b1b1b;
    border: none;
    border-radius: 16px;
    padding: 11px 9px;
    min-width: 96px;
    min-height: 86px;
    box-shadow: none;
    transition:
        background-color 180ms cubic-bezier(0.2, 0.0, 0.0, 1.0),
        opacity 160ms cubic-bezier(0.2, 0.0, 0.0, 1.0);
}

.win-card:hover {
    background-color: #282828;
}

/* Active window in Niri -> bright white card */
.win-card.win-focused {
    background-color: #f0f0f0;
}

.win-card.win-focused:hover {
    background-color: #ffffff;
}

/* Next / selected target in switcher -> gray card */
.win-card.win-selected {
    background-color: #3a3a3a;
}

.win-card.win-selected:hover {
    background-color: #454545;
}

/* Active window when also selected stays bright white */
.win-card.win-focused.win-selected {
    background-color: #ffffff;
}

/* Animated Drag & Drop States (opacity + tonal shift, white text) */
.win-card.win-dragging {
    background-color: #222222;
    opacity: 0.45;
}

.win-card.drop-hover-win {
    background-color: #484848;
}

.win-label {
    color: #c8c8c8;
    font-size: 11px;
    font-weight: 500;
    transition: color 160ms cubic-bezier(0.2, 0.0, 0.0, 1.0);
}

.win-card.win-focused .win-label,
.win-card.win-focused.win-selected .win-label {
    color: #0c0c0c;
    font-weight: 700;
}

.win-card.win-selected .win-label {
    color: #ffffff;
    font-weight: 600;
}

.win-card.win-dragging .win-label,
.win-card.drop-hover-win .win-label {
    color: #ffffff;
}

scrollbar {
    background-color: transparent;
    border: none;
}

scrollbar slider {
    background-color: rgba(255, 255, 255, 0.18);
    border: none;
    border-radius: 999px;
    min-width: 5px;
    min-height: 5px;
    transition: background-color 160ms ease;
}

scrollbar slider:hover {
    background-color: rgba(255, 255, 255, 0.38);
}
"#;