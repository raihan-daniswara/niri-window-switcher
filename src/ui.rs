use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::rc::Rc;
use std::thread;
use std::time::{Duration, Instant};

use gtk4::prelude::*;
use gtk4::{
    gdk, glib, pango, Application, ApplicationWindow, Box as GtkBox, CssProvider, DragSource,
    DropTarget, EventControllerKey, GestureClick, Grid, IconLookupFlags, IconTheme, Image,
    Justification, Label, Orientation, PickFlags, PolicyType, Revealer, RevealerTransitionType,
    ScrolledWindow, TextDirection, WidgetPaintable, STYLE_PROVIDER_PRIORITY_APPLICATION,
};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};

use crate::icons::{self, DesktopEntry};
use crate::niri::{self, NiriWindow, NiriWorkspace};
use crate::style::{CSS, MAX_WIN_COLS, MAX_WS_COLS};

const CLOSE_ANIM_MS: u64 = 160;

struct SwitcherState {
    window: ApplicationWindow,
    revealer: Revealer,
    panel: GtkBox,
    ws_grid: Grid,
    desktop_index: HashMap<String, DesktopEntry>,
    workspaces: Vec<NiriWorkspace>,
    windows_by_id: HashMap<u64, NiriWindow>,
    /// Visual order across workspaces: [ws1_w1, ws1_w2, ..., ws2_w1, ...]
    visual_win_ids: Vec<u64>,
    /// Non-empty workspaces with their ordered window IDs
    ws_win_groups: Vec<Vec<u64>>,
    /// Persistent focus history updated by Niri event-stream
    mru_history: Vec<u64>,
    win_widgets: HashMap<u64, GtkBox>,
    selected_win_id: Option<u64>,
    is_dragging: bool,
    is_closing: bool,
    hide_source: Option<glib::SourceId>,
    shown_at: Option<Instant>,
}

impl SwitcherState {
    fn is_active_open(&self) -> bool {
        self.window.is_visible() && !self.is_closing
    }

    fn record_focus(&mut self, win_id: u64) {
        self.mru_history.retain(|&id| id != win_id);
        self.mru_history.insert(0, win_id);
        if self.mru_history.len() > 64 {
            self.mru_history.truncate(64);
        }
    }

    fn clear_grid(&mut self) {
        while let Some(child) = self.ws_grid.first_child() {
            self.ws_grid.remove(&child);
        }
        self.win_widgets.clear();
    }

    fn update_selection_visuals(&self) {
        for widget in self.win_widgets.values() {
            widget.remove_css_class("win-selected");
        }
        if let Some(sel_id) = self.selected_win_id {
            if let Some(card) = self.win_widgets.get(&sel_id) {
                card.add_css_class("win-selected");
            }
        }
    }

    fn step_visual(&mut self, delta: isize) {
        let len = self.visual_win_ids.len() as isize;
        if len == 0 {
            return;
        }
        let cur_idx = self
            .selected_win_id
            .and_then(|id| self.visual_win_ids.iter().position(|&x| x == id))
            .unwrap_or(0) as isize;
        let next = (cur_idx + delta).rem_euclid(len) as usize;
        self.selected_win_id = Some(self.visual_win_ids[next]);
        self.update_selection_visuals();
    }

    fn step_workspace(&mut self, delta: isize) {
        let len = self.ws_win_groups.len() as isize;
        if len == 0 {
            return;
        }
        let cur_ws = self
            .selected_win_id
            .and_then(|id| self.ws_win_groups.iter().position(|g| g.contains(&id)))
            .unwrap_or(0) as isize;
        let next_ws = (cur_ws + delta).rem_euclid(len) as usize;
        if let Some(&first_win) = self.ws_win_groups[next_ws].first() {
            self.selected_win_id = Some(first_win);
            self.update_selection_visuals();
        }
    }

    fn find_workspace(&self, ws_id: u64) -> Option<NiriWorkspace> {
        self.workspaces.iter().find(|w| w.id == ws_id).cloned()
    }
}

fn show_animated(state_rc: &Rc<RefCell<SwitcherState>>) {
    let (window, revealer, panel) = {
        let mut st = state_rc.borrow_mut();
        if let Some(src) = st.hide_source.take() {
            src.remove();
        }
        st.is_closing = false;
        st.shown_at = Some(Instant::now());
        (st.window.clone(), st.revealer.clone(), st.panel.clone())
    };

    if !window.is_visible() {
        revealer.set_reveal_child(false);
        window.remove_css_class("panel-open");
        panel.remove_css_class("panel-open");
        window.set_visible(true);
        window.present();
    }

    glib::idle_add_local_once(move || {
        window.add_css_class("panel-open");
        panel.add_css_class("panel-open");
        revealer.set_reveal_child(true);
    });
}

fn hide_animated(state_rc: &Rc<RefCell<SwitcherState>>) {
    let (window, revealer, panel) = {
        let mut st = state_rc.borrow_mut();
        if !st.window.is_visible() || st.is_closing {
            return;
        }
        if let Some(src) = st.hide_source.take() {
            src.remove();
        }
        st.is_dragging = false;
        st.is_closing = true;
        st.shown_at = None;
        (st.window.clone(), st.revealer.clone(), st.panel.clone())
    };

    window.remove_css_class("panel-open");
    panel.remove_css_class("panel-open");
    revealer.set_reveal_child(false);

    let st_done = Rc::clone(state_rc);
    let src_id = glib::timeout_add_local_once(Duration::from_millis(CLOSE_ANIM_MS), move || {
        let mut st = st_done.borrow_mut();
        st.hide_source = None;
        if st.is_closing {
            st.is_closing = false;
            st.window.set_visible(false);
            // Release all card widgets & icon references while hidden
            st.clear_grid();
        }
    });
    state_rc.borrow_mut().hide_source = Some(src_id);
}

fn activate_selected_animated(state_rc: &Rc<RefCell<SwitcherState>>) {
    let sel_id = {
        let mut st = state_rc.borrow_mut();
        let id = st.selected_win_id;
        if let Some(wid) = id {
            st.record_focus(wid);
        }
        id
    };
    hide_animated(state_rc);
    if let Some(wid) = sel_id {
        let id_str = wid.to_string();
        niri::action(&["focus-window", "--id", &id_str]);
    }
}

fn is_alt_held() -> bool {
    gdk::Display::default()
        .and_then(|d| d.default_seat())
        .and_then(|s| s.keyboard())
        .map(|kb| kb.modifier_state().contains(gdk::ModifierType::ALT_MASK))
        .unwrap_or(false)
}

fn find_previous_window(
    visual_ids: &[u64],
    windows_by_id: &HashMap<u64, NiriWindow>,
    history: &[u64],
) -> Option<u64> {
    let focused_id = visual_ids
        .iter()
        .copied()
        .find(|id| windows_by_id.get(id).is_some_and(|w| w.is_focused));

    for &id in history {
        if Some(id) != focused_id && windows_by_id.contains_key(&id) {
            return Some(id);
        }
    }

    let by_ts = visual_ids
        .iter()
        .copied()
        .filter(|&id| Some(id) != focused_id)
        .max_by_key(|id| windows_by_id.get(id).and_then(|w| w.focus_timestamp));
    if by_ts.is_some() {
        return by_ts;
    }

    if let Some(fid) = focused_id {
        if let Some(pos) = visual_ids.iter().position(|&id| id == fid) {
            return Some(visual_ids[(pos + 1) % visual_ids.len()]);
        }
    }
    visual_ids.first().copied()
}

fn refresh_ui(state_rc: &Rc<RefCell<SwitcherState>>, initial_step: isize) {
    let mut workspaces = niri::fetch_workspaces();
    let windows = niri::fetch_windows();

    workspaces.sort_by(|a, b| {
        let oa = a.output.as_deref().unwrap_or("");
        let ob = b.output.as_deref().unwrap_or("");
        oa.cmp(ob).then_with(|| a.idx.cmp(&b.idx))
    });

    let mut grouped: HashMap<u64, Vec<NiriWindow>> =
        workspaces.iter().map(|ws| (ws.id, Vec::new())).collect();
    let mut windows_by_id = HashMap::new();

    for w in windows {
        windows_by_id.insert(w.id, w.clone());
        if let Some(ws_id) = w.workspace_id {
            if let Some(bucket) = grouped.get_mut(&ws_id) {
                bucket.push(w);
            }
        }
    }

    let (ws_grid, desktop_index) = {
        let mut st = state_rc.borrow_mut();
        st.clear_grid();
        st.workspaces = workspaces.clone();
        st.windows_by_id = windows_by_id;
        st.visual_win_ids.clear();
        st.ws_win_groups.clear();
        (st.ws_grid.clone(), st.desktop_index.clone())
    };

    for (idx, ws) in workspaces.iter().enumerate() {
        let ws_wins = niri::sort_windows(grouped.remove(&ws.id).unwrap_or_default());

        {
            let mut st = state_rc.borrow_mut();
            let mut group = Vec::with_capacity(ws_wins.len());
            for w in &ws_wins {
                if w.is_focused {
                    st.record_focus(w.id);
                }
                st.visual_win_ids.push(w.id);
                group.push(w.id);
            }
            if !group.is_empty() {
                st.ws_win_groups.push(group);
            }
        }

        let ws_card = build_workspace_card(state_rc, ws, &ws_wins, &desktop_index);
        let col = (idx as i32) % MAX_WS_COLS;
        let row = (idx as i32) / MAX_WS_COLS;
        ws_grid.attach(&ws_card, col, row, 1, 1);
    }

    let mut st = state_rc.borrow_mut();
    let len = st.visual_win_ids.len() as isize;
    if len == 0 {
        st.selected_win_id = None;
        return;
    }

    let focused_pos = st
        .visual_win_ids
        .iter()
        .position(|id| st.windows_by_id.get(id).is_some_and(|w| w.is_focused))
        .unwrap_or(0) as isize;

    if initial_step == 1 {
        st.selected_win_id =
            find_previous_window(&st.visual_win_ids, &st.windows_by_id, &st.mru_history);
    } else if initial_step == -1 {
        let idx = (focused_pos - 1).rem_euclid(len) as usize;
        st.selected_win_id = Some(st.visual_win_ids[idx]);
    } else {
        st.selected_win_id = Some(st.visual_win_ids[focused_pos as usize]);
    }
    st.update_selection_visuals();
}

fn schedule_refresh(state_rc: &Rc<RefCell<SwitcherState>>, dropped_id: u64) {
    let st_clone = Rc::clone(state_rc);
    glib::timeout_add_local_once(Duration::from_millis(60), move || {
        refresh_ui(&st_clone, 0);
        let mut st = st_clone.borrow_mut();
        st.selected_win_id = Some(dropped_id);
        st.update_selection_visuals();
    });
}

fn build_workspace_card(
    state_rc: &Rc<RefCell<SwitcherState>>,
    ws: &NiriWorkspace,
    ws_wins: &[NiriWindow],
    desktop_index: &HashMap<String, DesktopEntry>,
) -> GtkBox {
    let ws_box = GtkBox::new(Orientation::Vertical, 6);
    ws_box.add_css_class("ws-card");
    if ws.is_active || ws.is_focused {
        ws_box.add_css_class("ws-active");
    }

    let header = GtkBox::new(Orientation::Horizontal, 8);
    header.add_css_class("ws-header");

    let label_text = match &ws.name {
        Some(name) if !name.is_empty() => format!("Workspace {} · {}", ws.idx, name),
        _ => format!("Workspace {}", ws.idx),
    };
    let lbl = Label::new(Some(&label_text));
    lbl.add_css_class("ws-label");
    lbl.set_halign(gtk4::Align::Start);
    lbl.set_hexpand(true);

    let badge = Label::new(Some(&format!("{} app", ws_wins.len())));
    badge.add_css_class("ws-badge");

    header.append(&lbl);
    header.append(&badge);
    ws_box.append(&header);

    let hdr_click = GestureClick::new();
    let st_hdr = Rc::clone(state_rc);
    let ws_for_click = ws.clone();
    hdr_click.connect_released(move |_, _, _, _| {
        hide_animated(&st_hdr);
        if let Some(output) = ws_for_click.output.as_deref() {
            niri::action(&["focus-monitor", output]);
        }
        let idx_str = ws_for_click.idx.to_string();
        niri::action(&["focus-workspace", &idx_str]);
    });
    header.add_controller(hdr_click);

    let inner_scroll = ScrolledWindow::new();
    inner_scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
    inner_scroll.set_vexpand(true);
    inner_scroll.set_min_content_height(175);
    inner_scroll.set_max_content_height(220);
    ws_box.append(&inner_scroll);

    if ws_wins.is_empty() {
        let empty = Label::new(Some("Drop aplikasi ke sini"));
        empty.add_css_class("ws-empty");
        empty.set_valign(gtk4::Align::Center);
        empty.set_halign(gtk4::Align::Center);
        inner_scroll.set_child(Some(&empty));
    } else {
        let win_grid = Grid::new();
        win_grid.set_column_spacing(10);
        win_grid.set_row_spacing(10);
        win_grid.set_column_homogeneous(true);
        win_grid.set_margin_top(4);
        win_grid.set_margin_bottom(4);
        win_grid.set_margin_start(2);
        win_grid.set_margin_end(2);

        for (i, w) in ws_wins.iter().enumerate() {
            let card = build_window_card(state_rc, w, ws, desktop_index);
            win_grid.attach(&card, (i as i32) % MAX_WIN_COLS, (i as i32) / MAX_WIN_COLS, 1, 1);
        }
        inner_scroll.set_child(Some(&win_grid));
    }

    let drop = DropTarget::new(String::static_type(), gdk::DragAction::MOVE);
    let box_enter = ws_box.clone();
    drop.connect_enter(move |_, _, _| {
        box_enter.add_css_class("drop-hover");
        gdk::DragAction::MOVE
    });
    let box_leave = ws_box.clone();
    drop.connect_leave(move |_| {
        box_leave.remove_css_class("drop-hover");
    });
    let box_drop = ws_box.clone();
    let st_drop = Rc::clone(state_rc);
    let target_ws = ws.clone();
    drop.connect_drop(move |_, val, _, _| {
        box_drop.remove_css_class("drop-hover");
        let Ok(src_str) = val.get::<String>() else {
            return false;
        };
        let Ok(src_id) = src_str.parse::<u64>() else {
            return false;
        };

        let (same_ws, src_output) = {
            let st = st_drop.borrow();
            let Some(src_win) = st.windows_by_id.get(&src_id) else {
                return false;
            };
            let src_ws = src_win.workspace_id.and_then(|id| st.find_workspace(id));
            let same = src_ws.as_ref().is_some_and(|w| w.id == target_ws.id);
            let out = src_ws.and_then(|w| w.output);
            (same, out)
        };

        if same_ws {
            return true;
        }

        let id_str = src_id.to_string();
        if let (Some(t_out), Some(s_out)) = (target_ws.output.as_deref(), src_output.as_deref()) {
            if t_out != s_out {
                niri::action(&["move-window-to-monitor", "--id", &id_str, t_out]);
            }
        }
        let ws_idx_str = target_ws.idx.to_string();
        niri::action(&[
            "move-window-to-workspace",
            "--window-id",
            &id_str,
            "--focus",
            "false",
            &ws_idx_str,
        ]);
        schedule_refresh(&st_drop, src_id);
        true
    });
    ws_box.add_controller(drop);

    ws_box
}

fn build_window_card(
    state_rc: &Rc<RefCell<SwitcherState>>,
    win: &NiriWindow,
    ws: &NiriWorkspace,
    desktop_index: &HashMap<String, DesktopEntry>,
) -> GtkBox {
    let win_id = win.id;
    let (app_name, icon) = icons::resolve_app_meta(win.app_id.as_deref(), desktop_index);
    let label_str = icons::format_window_label(&app_name, win.title.as_deref());

    let card = GtkBox::new(Orientation::Vertical, 6);
    card.add_css_class("win-card");
    if win.is_focused {
        card.add_css_class("win-focused");
    }
    card.set_halign(gtk4::Align::Fill);
    card.set_valign(gtk4::Align::Start);

    let tooltip = format!(
        "{}\n{}",
        win.app_id.as_deref().unwrap_or(""),
        win.title.as_deref().unwrap_or("")
    );
    card.set_tooltip_text(Some(tooltip.trim()));

    let img = Image::from_gicon(&icon);
    img.set_pixel_size(34);
    img.set_halign(gtk4::Align::Center);

    let lbl = Label::new(Some(&label_str));
    lbl.add_css_class("win-label");
    lbl.set_ellipsize(pango::EllipsizeMode::End);
    lbl.set_lines(2);
    lbl.set_max_width_chars(14);
    lbl.set_wrap(true);
    lbl.set_wrap_mode(pango::WrapMode::WordChar);
    lbl.set_justify(Justification::Center);

    card.append(&img);
    card.append(&lbl);

    state_rc.borrow_mut().win_widgets.insert(win_id, card.clone());

    let click = GestureClick::new();
    let st_click = Rc::clone(state_rc);
    click.connect_released(move |_, _, _, _| {
        st_click.borrow_mut().record_focus(win_id);
        hide_animated(&st_click);
        let id_str = win_id.to_string();
        niri::action(&["focus-window", "--id", &id_str]);
    });
    card.add_controller(click);

    let drag = DragSource::new();
    drag.set_actions(gdk::DragAction::MOVE);
    drag.connect_prepare(move |_, _, _| {
        Some(gdk::ContentProvider::for_value(&win_id.to_string().to_value()))
    });
    let drag_icon = icon.clone();
    let card_drag_begin = card.clone();
    let st_drag_begin = Rc::clone(state_rc);
    drag.connect_drag_begin(move |src, _| {
        st_drag_begin.borrow_mut().is_dragging = true;
        let paintable = WidgetPaintable::new(Some(&card_drag_begin));
        let w = card_drag_begin.width().max(96);
        let h = card_drag_begin.height().max(84);
        if w > 0 && h > 0 {
            src.set_icon(Some(&paintable), w / 2, h / 2);
        } else if let Some(display) = gdk::Display::default() {
            let theme = IconTheme::for_display(&display);
            let fallback = theme.lookup_by_gicon(
                &drag_icon,
                44,
                1,
                TextDirection::None,
                IconLookupFlags::empty(),
            );
            src.set_icon(Some(&fallback), 22, 22);
        }
        card_drag_begin.add_css_class("win-dragging");
    });
    let card_drag_end = card.clone();
    let st_drag_end = Rc::clone(state_rc);
    drag.connect_drag_end(move |_, _, _| {
        card_drag_end.remove_css_class("win-dragging");
        st_drag_end.borrow_mut().is_dragging = false;
    });
    card.add_controller(drag);

    let drop = DropTarget::new(String::static_type(), gdk::DragAction::MOVE);
    let card_enter = card.clone();
    drop.connect_enter(move |_, _, _| {
        card_enter.add_css_class("drop-hover-win");
        gdk::DragAction::MOVE
    });
    let card_leave = card.clone();
    drop.connect_leave(move |_| {
        card_leave.remove_css_class("drop-hover-win");
    });
    let card_drop = card.clone();
    let st_drop = Rc::clone(state_rc);
    let target_win = win.clone();
    let target_ws = ws.clone();
    drop.connect_drop(move |_, val, _, _| {
        card_drop.remove_css_class("drop-hover-win");
        let Ok(src_str) = val.get::<String>() else {
            return false;
        };
        let Ok(src_id) = src_str.parse::<u64>() else {
            return false;
        };
        if src_id == target_win.id {
            return true;
        }

        let (same_ws, src_output) = {
            let st = st_drop.borrow();
            let Some(src_win) = st.windows_by_id.get(&src_id) else {
                return false;
            };
            let src_ws = src_win.workspace_id.and_then(|id| st.find_workspace(id));
            let same = src_ws.as_ref().is_some_and(|w| w.id == target_ws.id);
            let out = src_ws.and_then(|w| w.output);
            (same, out)
        };

        let id_str = src_id.to_string();
        if !same_ws {
            if let (Some(t_out), Some(s_out)) = (target_ws.output.as_deref(), src_output.as_deref())
            {
                if t_out != s_out {
                    niri::action(&["move-window-to-monitor", "--id", &id_str, t_out]);
                }
            }
            let ws_idx_str = target_ws.idx.to_string();
            niri::action(&[
                "move-window-to-workspace",
                "--window-id",
                &id_str,
                "--focus",
                "false",
                &ws_idx_str,
            ]);
        }

        if let Some((dst_col, _)) = target_win.layout.pos_in_scrolling_layout {
            let col_str = dst_col.to_string();
            niri::action(&["focus-window", "--id", &id_str]);
            niri::action(&["move-column-to-index", &col_str]);
        }

        schedule_refresh(&st_drop, src_id);
        true
    });
    card.add_controller(drop);

    card
}

fn handle_command(state_rc: &Rc<RefCell<SwitcherState>>, cmd: &str) {
    let active_open = state_rc.borrow().is_active_open();
    match cmd {
        "hide" => hide_animated(state_rc),
        "toggle" | "next" => {
            if active_open {
                state_rc.borrow_mut().step_visual(1);
            } else {
                refresh_ui(state_rc, 1);
                show_animated(state_rc);
            }
        }
        "prev" => {
            if active_open {
                state_rc.borrow_mut().step_visual(-1);
            } else {
                refresh_ui(state_rc, -1);
                show_animated(state_rc);
            }
        }
        _ => {}
    }
}

pub fn run_daemon(sock_path: PathBuf) {
    let app = Application::builder()
        .application_id("dev.local.NiriWindowSwitcher")
        .build();

    app.connect_activate(move |app| {
        if let Some(display) = gdk::Display::default() {
            let provider = CssProvider::new();
            provider.load_from_data(CSS);
            gtk4::style_context_add_provider_for_display(
                &display,
                &provider,
                STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }

        let window = ApplicationWindow::builder()
            .application(app)
            .title("Niri Window Switcher")
            .decorated(false)
            .build();
        window.add_css_class("switcher-backdrop");

        window.init_layer_shell();
        window.set_namespace(Some("niri-window-switcher"));
        window.set_layer(Layer::Overlay);
        window.set_keyboard_mode(KeyboardMode::Exclusive);
        for edge in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
            window.set_anchor(edge, true);
        }

        let outer_center = GtkBox::new(Orientation::Vertical, 0);
        outer_center.set_halign(gtk4::Align::Center);
        outer_center.set_valign(gtk4::Align::Center);
        window.set_child(Some(&outer_center));

        let revealer = Revealer::new();
        revealer.set_transition_type(RevealerTransitionType::Crossfade);
        revealer.set_transition_duration(180);
        revealer.set_reveal_child(false);
        outer_center.append(&revealer);

        let panel = GtkBox::new(Orientation::Vertical, 8);
        panel.add_css_class("switcher-panel");
        revealer.set_child(Some(&panel));

        let topbar = GtkBox::new(Orientation::Horizontal, 12);
        topbar.add_css_class("switcher-topbar");

        let title_lbl = Label::new(Some("Niri Window Switcher"));
        title_lbl.add_css_class("switcher-title");
        title_lbl.set_hexpand(true);
        title_lbl.set_halign(gtk4::Align::Start);

        topbar.append(&title_lbl);
        panel.append(&topbar);

        let ws_scroll = ScrolledWindow::new();
        ws_scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
        ws_scroll.set_propagate_natural_width(true);
        ws_scroll.set_propagate_natural_height(true);
        ws_scroll.set_max_content_height(680);
        panel.append(&ws_scroll);

        let ws_grid = Grid::new();
        ws_grid.set_column_spacing(16);
        ws_grid.set_row_spacing(16);
        ws_grid.set_margin_top(6);
        ws_grid.set_margin_bottom(6);
        ws_grid.set_margin_start(6);
        ws_grid.set_margin_end(6);
        ws_scroll.set_child(Some(&ws_grid));

        let state_rc = Rc::new(RefCell::new(SwitcherState {
            window: window.clone(),
            revealer,
            panel,
            ws_grid,
            desktop_index: icons::build_desktop_index(),
            workspaces: Vec::new(),
            windows_by_id: HashMap::new(),
            visual_win_ids: Vec::new(),
            ws_win_groups: Vec::new(),
            mru_history: Vec::new(),
            win_widgets: HashMap::new(),
            selected_win_id: None,
            is_dragging: false,
            is_closing: false,
            hide_source: None,
            shown_at: None,
        }));

        let backdrop_click = GestureClick::new();
        let st_bg = Rc::clone(&state_rc);
        let win_bg = window.clone();
        let center_bg = outer_center.clone();
        backdrop_click.connect_pressed(move |_, _, x, y| {
            if let Some(picked) = win_bg.pick(x, y, PickFlags::DEFAULT) {
                if picked == win_bg || picked == center_bg {
                    hide_animated(&st_bg);
                }
            }
        });
        window.add_controller(backdrop_click);

        let key_ctrl = EventControllerKey::new();
        let st_key = Rc::clone(&state_rc);
        key_ctrl.connect_key_pressed(move |_, keyval, _, mods| {
            let shift = mods.contains(gdk::ModifierType::SHIFT_MASK);
            match keyval {
                gdk::Key::Return | gdk::Key::KP_Enter | gdk::Key::space => {
                    activate_selected_animated(&st_key);
                    glib::Propagation::Stop
                }
                gdk::Key::ISO_Left_Tab => {
                    st_key.borrow_mut().step_visual(-1);
                    glib::Propagation::Stop
                }
                gdk::Key::Tab => {
                    st_key.borrow_mut().step_visual(if shift { -1 } else { 1 });
                    glib::Propagation::Stop
                }
                gdk::Key::Right => {
                    st_key.borrow_mut().step_visual(1);
                    glib::Propagation::Stop
                }
                gdk::Key::Left => {
                    st_key.borrow_mut().step_visual(-1);
                    glib::Propagation::Stop
                }
                gdk::Key::Down => {
                    st_key.borrow_mut().step_workspace(1);
                    glib::Propagation::Stop
                }
                gdk::Key::Up => {
                    st_key.borrow_mut().step_workspace(-1);
                    glib::Propagation::Stop
                }
                _ => glib::Propagation::Proceed,
            }
        });

        let st_rel = Rc::clone(&state_rc);
        key_ctrl.connect_key_released(move |_, keyval, _, _| {
            if matches!(keyval, gdk::Key::Alt_L | gdk::Key::Alt_R) {
                let active = {
                    let st = st_rel.borrow();
                    st.is_active_open() && !st.is_dragging
                };
                if active {
                    activate_selected_animated(&st_rel);
                }
            }
        });
        window.add_controller(key_ctrl);

        let st_watch = Rc::clone(&state_rc);
        glib::timeout_add_local(Duration::from_millis(50), move || {
            let should_close = {
                let st = st_watch.borrow();
                if st.is_active_open() && !st.is_dragging {
                    if let Some(shown) = st.shown_at {
                        shown.elapsed() >= Duration::from_millis(120) && !is_alt_held()
                    } else {
                        false
                    }
                } else {
                    false
                }
            };
            if should_close {
                activate_selected_animated(&st_watch);
            }
            glib::ControlFlow::Continue
        });

        let (focus_tx, focus_rx) = async_channel::unbounded::<u64>();
        niri::spawn_focus_watcher(focus_tx);
        let st_focus = Rc::clone(&state_rc);
        glib::spawn_future_local(async move {
            while let Ok(win_id) = focus_rx.recv().await {
                let mut st = st_focus.borrow_mut();
                if !st.is_active_open() {
                    st.record_focus(win_id);
                }
            }
        });

        window.set_visible(false);
        let _hold = app.hold();
        std::mem::forget(_hold);

        let (tx, rx) = async_channel::unbounded::<String>();
        let path = sock_path.clone();
        if path.exists() {
            let _ = fs::remove_file(&path);
        }
        if let Ok(listener) = UnixListener::bind(&path) {
            thread::spawn(move || {
                for stream in listener.incoming().flatten() {
                    let mut s = stream;
                    let mut buf = String::new();
                    if s.read_to_string(&mut buf).is_ok() {
                        let cmd = buf.trim().to_string();
                        if !cmd.is_empty() {
                            let _ = tx.send_blocking(cmd);
                        }
                    }
                }
            });
        }

        let st_ipc = Rc::clone(&state_rc);
        glib::spawn_future_local(async move {
            while let Ok(cmd) = rx.recv().await {
                handle_command(&st_ipc, &cmd);
            }
        });
    });

    app.run_with_args::<&str>(&[]);
}