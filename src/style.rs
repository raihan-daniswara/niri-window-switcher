pub const MAX_WS_COLS: i32 = 3;
pub const MAX_WIN_COLS: i32 = 3;

pub const CSS: &str = r#"
window.switcher-backdrop {
    background-color: rgba(12, 14, 20, 0.58);
}

.switcher-panel {
    background-color: rgba(24, 27, 36, 0.92);
    border: 1px solid rgba(255, 255, 255, 0.14);
    border-radius: 22px;
    padding: 20px;
    box-shadow: 0 24px 60px rgba(0, 0, 0, 0.55);
}

.switcher-topbar {
    margin-bottom: 12px;
}

.switcher-title {
    color: rgba(236, 239, 244, 0.95);
    font-size: 14px;
    font-weight: 700;
}


.ws-card {
    background-color: rgba(34, 39, 52, 0.86);
    border: 1.5px solid rgba(255, 255, 255, 0.12);
    border-radius: 16px;
    padding: 12px;
    min-width: 340px;
    min-height: 230px;
    transition: border-color 140ms ease, background-color 140ms ease;
}

.ws-card.ws-active {
    border-color: rgba(136, 192, 208, 0.72);
    background-color: rgba(40, 47, 64, 0.92);
}

.ws-card.drop-hover {
    border: 2px solid #88c0d0;
    background-color: rgba(136, 192, 208, 0.18);
}

.ws-header {
    margin-bottom: 8px;
}

.ws-label {
    color: rgba(236, 239, 244, 0.92);
    font-size: 12.5px;
    font-weight: 700;
}

.ws-badge {
    background-color: rgba(255, 255, 255, 0.09);
    color: rgba(216, 222, 233, 0.8);
    border-radius: 999px;
    padding: 2px 8px;
    font-size: 11px;
    font-weight: 600;
}

.ws-empty {
    color: rgba(216, 222, 233, 0.42);
    font-size: 12px;
    font-style: italic;
}

.win-card {
    background-color: rgba(46, 52, 68, 0.92);
    border: 1.5px solid rgba(255, 255, 255, 0.1);
    border-radius: 12px;
    padding: 10px 8px;
    min-width: 96px;
    min-height: 84px;
    transition: border-color 120ms ease, background-color 120ms ease;
}

.win-card:hover {
    background-color: rgba(62, 70, 92, 0.95);
    border-color: rgba(255, 255, 255, 0.28);
}

.win-card.win-focused {
    border-color: rgba(163, 190, 140, 0.75);
}

.win-card.win-selected {
    background-color: rgba(136, 192, 208, 0.24);
    border: 2px solid #88c0d0;
}

.win-card.drop-hover-win {
    border: 2px solid #ebcb8b;
    background-color: rgba(235, 203, 139, 0.22);
}

.win-label {
    color: rgba(236, 239, 244, 0.92);
    font-size: 11px;
    font-weight: 500;
}

scrollbar slider {
    background-color: rgba(255, 255, 255, 0.22);
    border-radius: 999px;
    min-width: 5px;
    min-height: 5px;
}

scrollbar slider:hover {
    background-color: rgba(255, 255, 255, 0.38);
}
"#;
