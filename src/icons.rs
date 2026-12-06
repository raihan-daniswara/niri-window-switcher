use std::collections::HashMap;

use gtk4::prelude::*;
use gtk4::{gdk, gio, IconTheme};

#[derive(Clone)]
pub struct DesktopEntry {
    pub name: String,
    pub icon: Option<gio::Icon>,
}

pub fn build_desktop_index() -> HashMap<String, DesktopEntry> {
    let mut index = HashMap::new();
    for app in gio::AppInfo::all() {
        let Ok(desktop) = app.downcast::<gio::DesktopAppInfo>() else {
            continue;
        };
        let name = desktop.name().to_string();
        let icon = desktop.icon();
        let mut keys = Vec::new();

        if let Some(id) = desktop.id() {
            let id_str = id.to_string();
            let base = id_str.strip_suffix(".desktop").unwrap_or(&id_str);
            keys.push(base.to_lowercase());
            if let Some(tail) = base.rsplit('.').next() {
                keys.push(tail.to_lowercase());
            }
        }
        if let Some(wm_class) = desktop.startup_wm_class() {
            keys.push(wm_class.to_lowercase());
        }
        if !name.is_empty() {
            keys.push(name.to_lowercase());
        }

        for k in keys {
            if !k.is_empty() && !index.contains_key(&k) {
                index.insert(
                    k,
                    DesktopEntry {
                        name: name.clone(),
                        icon: icon.clone(),
                    },
                );
            }
        }
    }
    index
}

pub fn resolve_app_meta(
    app_id: Option<&str>,
    desktop_index: &HashMap<String, DesktopEntry>,
) -> (String, gio::Icon) {
    let raw_id = app_id.unwrap_or("app").trim();
    let lower = raw_id.to_lowercase();

    let mut candidates = vec![lower.clone()];
    if let Some(tail) = lower.rsplit('.').next() {
        if tail != lower {
            candidates.push(tail.to_string());
        }
    }
    if let Some(head) = lower.split('-').next() {
        if head != lower {
            candidates.push(head.to_string());
        }
    }

    for key in &candidates {
        if let Some(entry) = desktop_index.get(key) {
            let short = entry
                .name
                .split_whitespace()
                .next()
                .map(|s| s.to_lowercase())
                .unwrap_or_else(|| key.clone());
            let icon = entry
                .icon
                .clone()
                .unwrap_or_else(|| gio::ThemedIcon::new("application-x-executable").upcast());
            return (short, icon);
        }
    }

    if let Some(display) = gdk::Display::default() {
        let theme = IconTheme::for_display(&display);
        for key in &candidates {
            if theme.has_icon(key) {
                return (key.clone(), gio::ThemedIcon::new(key).upcast());
            }
        }
    }

    let fallback_name = candidates
        .last()
        .cloned()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "app".to_string());
    (
        fallback_name,
        gio::ThemedIcon::new("application-x-executable").upcast(),
    )
}

pub fn format_window_label(app_name: &str, title: Option<&str>) -> String {
    let clean = title.unwrap_or("").trim();
    if clean.is_empty() {
        return app_name.to_string();
    }
    if clean.to_lowercase().starts_with(&app_name.to_lowercase()) {
        clean.to_string()
    } else {
        format!("{app_name}: {clean}")
    }
}
