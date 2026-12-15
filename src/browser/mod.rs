pub mod events;
pub mod tab;

use crate::browser::events::BrowserEvent;
use crate::browser::tab::TabManager;
use crate::config::BrowserConfig;
use crate::protocol::InternalPages;
use crate::shield::ShieldEngine;
use crate::storage::StorageEngine;
use crate::ui::CHROME_HTML;
use log::{info, warn};
use std::sync::{Arc, Mutex};
use tao::{
    dpi::LogicalSize,
    event_loop::{EventLoopProxy, EventLoopWindowTarget},
    window::{Window, WindowBuilder},
};
use wry::{http, PageLoadEvent, WebView, WebViewBuilder};

#[cfg(target_os = "linux")]
use gtk::prelude::*;
#[cfg(target_os = "linux")]
use tao::platform::unix::WindowExtUnix;
#[cfg(target_os = "linux")]
use wry::WebViewBuilderExtUnix;

#[cfg(target_os = "windows")]
use muda::{CheckMenuItem, ContextMenu, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
#[cfg(target_os = "windows")]
use tao::platform::windows::{WindowBuilderExtWindows, WindowExtWindows};
#[cfg(target_os = "windows")]
use webview2_com::{
    take_pwstr, ContainsFullScreenElementChangedEventHandler, ContextMenuRequestedEventHandler,
    CustomItemSelectedEventHandler,
    Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND, ICoreWebView2, ICoreWebView2_11,
        ICoreWebView2_2, ICoreWebView2ContextMenuItem, ICoreWebView2Environment9,
    },
};
#[cfg(target_os = "windows")]
use windows_core::{Interface, BOOL, PCWSTR, PWSTR};
#[cfg(target_os = "windows")]
use wry::WebViewExtWindows;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub const TOOLBAR_HEIGHT: f64 = 82.0;

pub struct ContentSlot {
    pub webview: WebView,
    pub active_url: Arc<Mutex<String>>,
    pub pending_browser_nav: Arc<Mutex<Option<String>>>,
    pub owner_tab_id: Arc<Mutex<Option<usize>>>,
    #[cfg(target_os = "linux")]
    pub stack_name: String,
}

pub struct BrowserWindow {
    pub window: Window,
    pub proxy: EventLoopProxy<BrowserEvent>,
    pub toolbar_webview: WebView,
    pub shared_content: ContentSlot,
    pub dedicated_webviews: HashMap<usize, ContentSlot>,
    #[cfg(target_os = "linux")]
    pub content_stack: gtk::Stack,
    pub next_slot_id: usize,
    pub tab_manager: TabManager,
    pub shield: Arc<Mutex<ShieldEngine>>,
    pub storage: StorageEngine,
    pub config: BrowserConfig,
    pub zoom_level: f64,
    pub is_fullscreen: bool,
    pub is_content_fullscreen: bool,
    pub decorations_enabled: bool,
    pub show_window_controls: bool,
    pub show_tab_close_buttons: bool,
    pub current_language: crate::i18n::Language,
    pub shared_lang: Arc<Mutex<crate::i18n::Language>>,
    pub secret_token: Arc<String>,
    pub shortcut_token: Arc<String>,
    pub shortcuts_script: String,
    pub web_context: wry::WebContext,
    pub pending_credential_prompt: Option<(String, String, String)>,
}

impl BrowserWindow {
    pub fn is_internal_url(raw: &str) -> bool {
        let lower = raw.trim().to_ascii_lowercase();
        if lower.starts_with("golek://") {
            return true;
        }
        for prefix in ["http://golek.localhost", "https://golek.localhost"] {
            if let Some(rest) = lower.strip_prefix(prefix) {
                if rest.is_empty()
                    || rest.starts_with('/')
                    || rest.starts_with('?')
                    || rest.starts_with('#')
                {
                    return true;
                }
            }
        }
        false
    }

    pub fn extract_internal_page(uri: &str) -> &str {
        let trimmed = uri.trim();
        let after_host = if let Some(rest) = trimmed
            .strip_prefix("http://golek.localhost")
            .or_else(|| trimmed.strip_prefix("https://golek.localhost"))
            .or_else(|| trimmed.strip_prefix("golek://localhost"))
            .or_else(|| trimmed.strip_prefix("golek://"))
        {
            rest.trim_start_matches('/')
        } else {
            ""
        };
        let page = after_host.split(['/', '?', '#']).next().unwrap_or("");
        if page.is_empty() {
            "newtab"
        } else {
            page
        }
    }

    pub fn normalize_internal_url(url: &str) -> String {
        let trimmed = url.trim();
        if Self::is_internal_url(trimmed) && !trimmed.to_ascii_lowercase().starts_with("golek://") {
            let page = Self::extract_internal_page(trimmed);
            format!("golek://{}", page)
        } else {
            trimmed.to_string()
        }
    }

    pub fn to_webview_url(url: &str) -> String {
        #[cfg(target_os = "windows")]
        {
            let trimmed = url.trim();
            if trimmed.to_ascii_lowercase().starts_with("golek://") {
                let page = Self::extract_internal_page(trimmed);
                return format!("http://golek.localhost/{}", page);
            }
            trimmed.to_string()
        }
        #[cfg(not(target_os = "windows"))]
        {
            url.trim().to_string()
        }
    }

    pub fn default_user_agent() -> &'static str {
        #[cfg(target_os = "windows")]
        {
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
        }
        #[cfg(target_os = "macos")]
        {
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
        }
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        {
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
        }
    }

    pub fn generate_random_hex_token() -> Result<String, getrandom::Error> {
        let mut buf = [0u8; 16];
        getrandom::getrandom(&mut buf)?;
        Ok(buf.iter().map(|b| format!("{:02x}", b)).collect())
    }

    pub fn is_allowed_external_url(raw: &str) -> bool {
        let trimmed = raw.trim();
        let Ok(parsed) = url::Url::parse(trimmed) else {
            return false;
        };
        if parsed.scheme() != "http" && parsed.scheme() != "https" {
            return false;
        }
        let Some(host) = parsed.host() else {
            return false;
        };
        match host {
            url::Host::Domain(domain) => {
                let d = domain.trim_end_matches('.').to_ascii_lowercase();
                !d.is_empty() && d != "localhost" && !d.ends_with(".localhost")
            }
            url::Host::Ipv4(ip) => !ip.is_loopback() && !ip.is_unspecified(),
            url::Host::Ipv6(ip) => {
                if ip.is_loopback() || ip.is_unspecified() {
                    return false;
                }
                if let Some(v4) = ip.to_ipv4_mapped() {
                    if v4.is_loopback() || v4.is_unspecified() {
                        return false;
                    }
                }
                true
            }
        }
    }

    pub fn resolve_new_tab_request(
        target_url: &str,
        current_url: &str,
        shield: &Arc<Mutex<ShieldEngine>>,
    ) -> Option<String> {
        let trimmed = target_url.trim();
        if Self::is_internal_url(current_url) && Self::is_internal_url(trimmed) {
            return Some(Self::normalize_internal_url(trimmed));
        }
        if !Self::is_allowed_external_url(trimmed) {
            warn!(
                "Security: blocked unauthorized new-tab request to {} from {}",
                target_url, current_url
            );
            return None;
        }
        let source_url = if current_url.is_empty() {
            trimmed
        } else {
            current_url
        };
        let mut s = shield.lock().unwrap_or_else(|e| e.into_inner());
        if s.should_block(trimmed, source_url, "document") {
            warn!("Golek Shield blocked new-tab navigation to: {}", trimmed);
            None
        } else {
            Some(trimmed.to_string())
        }
    }

    pub fn sanitize_download_filename(raw: &str) -> String {
        let stripped: String = raw
            .chars()
            .filter(|c| *c != '\0' && !c.is_control())
            .collect();
        let base = stripped
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or("")
            .trim()
            .trim_start_matches('.')
            .trim_end_matches(['.', ' ']);
        let sanitized: String = base
            .chars()
            .map(|c| match c {
                '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
                _ => c,
            })
            .collect();
        let final_name = if sanitized.is_empty() {
            "downloaded_file".to_string()
        } else if sanitized.len() > 200 {
            sanitized.chars().take(200).collect()
        } else {
            sanitized
        };
        final_name
    }

    pub fn is_dangerous_download(filename: &str, url: &str) -> bool {
        const DANGEROUS_EXTS: &[&str] = &[
            "exe", "msi", "msp", "bat", "cmd", "com", "scr", "pif", "vbs", "vbe",
            "js", "jse", "wsf", "wsh", "ps1", "psm1", "hta", "cpl", "reg", "inf",
            "lnk", "sh", "bash", "zsh", "csh", "ksh", "run", "bin", "appimage",
            "deb", "rpm", "apk", "dmg", "pkg", "jar", "py", "pyc", "rb", "pl",
            "elf", "so", "dll", "sys", "drv", "desktop",
        ];

        let has_dangerous_ext = |candidate: &str| -> bool {
            Path::new(candidate)
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase())
                .is_some_and(|ext| DANGEROUS_EXTS.contains(&ext.as_str()))
        };

        if has_dangerous_ext(filename) {
            return true;
        }

        if let Ok(parsed) = url::Url::parse(url.trim()) {
            if let Some(last_seg) = parsed.path_segments().and_then(|mut s| s.next_back()) {
                if has_dangerous_ext(last_seg) {
                    return true;
                }
            }
        }
        false
    }

    fn active_slot(&self) -> &ContentSlot {
        self.dedicated_webviews
            .get(&self.tab_manager.active_id())
            .unwrap_or(&self.shared_content)
    }

    fn slot_for_tab(&self, tab_id: usize) -> &ContentSlot {
        self.dedicated_webviews
            .get(&tab_id)
            .unwrap_or(&self.shared_content)
    }

    fn load_slot_url(slot: &ContentSlot, url: &str) {
        let target = Self::to_webview_url(url);
        *slot
            .pending_browser_nav
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(target.clone());
        if let Err(e) = slot.webview.load_url(&target) {
            warn!("Failed to load URL {}: {}", target, e);
        }
    }

    fn load_content_url(&self, url: &str) {
        Self::load_slot_url(self.active_slot(), url);
    }

    fn show_active_webview(&self) {
        #[cfg(target_os = "linux")]
        {
            self.content_stack
                .set_visible_child_name(&self.active_slot().stack_name);
        }
        #[cfg(not(target_os = "linux"))]
        {
            let active_id = self.tab_manager.active_id();
            let active_is_dedicated = self.dedicated_webviews.contains_key(&active_id);
            let _ = self.shared_content.webview.set_visible(!active_is_dedicated);
            for (id, slot) in &self.dedicated_webviews {
                let _ = slot.webview.set_visible(*id == active_id);
            }
            self.update_webview_bounds();
        }
    }

    fn stop_slot_media(slot: &ContentSlot) {
        let _ = slot.webview.evaluate_script(
            "document.querySelectorAll('video,audio').forEach(function(m){try{m.pause();m.src='';m.load();}catch(_){}});",
        );
    }

    fn activate_tab_view(&mut self, tab_id: usize) {
        self.show_active_webview();
        self.sync_content_fullscreen_from_active_webview();
        if self.dedicated_webviews.contains_key(&tab_id) {
            // Unload shared_content so a previously active non-keep-alive tab cannot keep playing audio hidden behind a dedicated tab.
            Self::stop_slot_media(&self.shared_content);
            Self::load_slot_url(&self.shared_content, "golek://newtab");
        } else if let Some(tab) = self.tab_manager.tab_by_id_mut(tab_id) {
            tab.restoring_history = true;
            let tab_url = tab.url.clone();
            Self::load_slot_url(&self.shared_content, &tab_url);
        }
    }

    fn render_pending_credential_prompt_on_slot(
        &self,
        slot: &ContentSlot,
        domain: &str,
        username: &str,
        password: &str,
    ) {
        let Ok(d_json) = serde_json::to_string(domain) else { return };
        let Ok(u_json) = serde_json::to_string(username) else { return };
        let Ok(p_json) = serde_json::to_string(password) else { return };
        let script = format!(
            "if (window.__golekRenderSavePrompt) {{ window.__golekRenderSavePrompt({}, {}, {}); }}",
            d_json, u_json, p_json
        );
        let _ = slot.webview.evaluate_script(&script);
    }

    fn reapply_pending_credential_prompt(&self, loaded_url: &str, dedicated_tab_id: Option<usize>) {
        let Some((ref domain, ref username, ref password)) = self.pending_credential_prompt else {
            return;
        };
        let loaded_host = StorageEngine::normalize_credential_domain(loaded_url);
        if loaded_host.is_empty()
            || (loaded_host != *domain && !loaded_host.ends_with(&format!(".{}", domain)))
        {
            return;
        }
        let slot = match dedicated_tab_id {
            Some(tid) => self.slot_for_tab(tid),
            None => &self.shared_content,
        };
        self.render_pending_credential_prompt_on_slot(slot, domain, username, password);
    }

    fn offer_autofill_for_slot(&self, slot: &ContentSlot, url: &str) {
        if Self::is_internal_url(url) {
            return;
        }
        let req_host = StorageEngine::normalize_credential_domain(url);
        if req_host.is_empty() {
            return;
        }
        let slot_url = slot.active_url.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let tab_url = self
            .tab_manager
            .active_tab()
            .map(|t| t.url.clone())
            .unwrap_or_default();
        let slot_host = StorageEngine::normalize_credential_domain(&slot_url);
        let tab_host = StorageEngine::normalize_credential_domain(&tab_url);
        if req_host != slot_host && req_host != tab_host {
            return;
        }
        if let Ok(matches) = self.storage.find_credentials_for_host(&req_host) {
            if !matches.is_empty() {
                let json_creds: Vec<serde_json::Value> = matches
                    .into_iter()
                    .map(|c| {
                        serde_json::json!({
                            "domain": c.domain,
                            "username": c.username,
                            "password": c.password,
                        })
                    })
                    .collect();
                if let Ok(arr_json) = serde_json::to_string(&json_creds) {
                    let script = format!(
                        "if (window.__golekOfferAutofill) {{ window.__golekOfferAutofill({}); }}",
                        arr_json
                    );
                    let _ = slot.webview.evaluate_script(&script);
                }
            }
        }
    }

    fn drop_dedicated_slot(&mut self, tab_id: usize) {
        if let Some(slot) = self.dedicated_webviews.remove(&tab_id) {
            Self::stop_slot_media(&slot);
            #[cfg(not(target_os = "linux"))]
            {
                let _ = slot.webview.set_visible(false);
            }
            Self::load_slot_url(&slot, "golek://newtab");
            #[cfg(target_os = "linux")]
            {
                if let Some(child) = self.content_stack.child_by_name(&slot.stack_name) {
                    self.content_stack.remove(&child);
                }
            }
            drop(slot);
        }
    }

    fn cleanup_removed_dedicated_tabs(&mut self) {
        let stale_ids: Vec<usize> = self
            .dedicated_webviews
            .keys()
            .copied()
            .filter(|id| {
                self.tab_manager
                    .tab_by_id(*id)
                    .map(|t| !t.keep_alive)
                    .unwrap_or(true)
            })
            .collect();
        for id in stale_ids {
            self.drop_dedicated_slot(id);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn build_content_slot_raw(
        window: &Window,
        #[cfg(target_os = "linux")] content_stack: &gtk::Stack,
        web_context: &mut wry::WebContext,
        proxy: &EventLoopProxy<BrowserEvent>,
        shield: &Arc<Mutex<ShieldEngine>>,
        storage: &StorageEngine,
        shared_lang: &Arc<Mutex<crate::i18n::Language>>,
        secret_token: &Arc<String>,
        shortcut_token: &Arc<String>,
        shortcuts_script: &str,
        incognito: bool,
        initial_url: &str,
        owner_tab_id: Option<usize>,
        slot_id: usize,
        visible: bool,
    ) -> Result<ContentSlot, Box<dyn std::error::Error>> {
        let initial_webview_url = Self::to_webview_url(initial_url);
        let active_url = Arc::new(Mutex::new(String::new()));
        let pending_browser_nav = Arc::new(Mutex::new(Some(initial_webview_url.clone())));
        let owner_tab = Arc::new(Mutex::new(owner_tab_id));

        let proxy_load = proxy.clone();
        let active_url_load = active_url.clone();
        let owner_load = owner_tab.clone();
        let on_page_load = move |event: PageLoadEvent, url: String| match event {
            PageLoadEvent::Started => {
                let mut active = active_url_load.lock().unwrap_or_else(|e| e.into_inner());
                if Self::is_internal_url(&active) && !Self::is_internal_url(&url) {
                    active.clear();
                }
            }
            PageLoadEvent::Finished => {
                let normalized = Self::normalize_internal_url(&url);
                *active_url_load.lock().unwrap_or_else(|e| e.into_inner()) = normalized.clone();
                let owner = *owner_load.lock().unwrap_or_else(|e| e.into_inner());
                let ev = match owner {
                    Some(tid) => BrowserEvent::TabPageLoaded(tid, normalized),
                    None => BrowserEvent::PageLoaded(normalized),
                };
                let _ = proxy_load.send_event(ev);
            }
        };

        let proxy_title = proxy.clone();
        let owner_title = owner_tab.clone();
        let on_title = move |title: String| {
            let owner = *owner_title.lock().unwrap_or_else(|e| e.into_inner());
            let ev = match owner {
                Some(tid) => BrowserEvent::TabTitleChanged(tid, title),
                None => BrowserEvent::TitleChanged(title),
            };
            let _ = proxy_title.send_event(ev);
        };

        let token_nav = secret_token.clone();
        let shortcut_nav = shortcut_token.clone();
        let shield_for_nav = shield.clone();
        let proxy_nav = proxy.clone();
        let active_url_nav = active_url.clone();
        let pending_nav = pending_browser_nav.clone();
        let on_navigate = move |url: String| -> bool {
            let trimmed = url.trim();
            let trimmed_lower = trimmed.to_ascii_lowercase();
            let current_url = active_url_nav.lock().unwrap_or_else(|e| e.into_inner()).clone();
            let is_internal = Self::is_internal_url(&current_url);

            if trimmed_lower.starts_with("golek-action://") {
                if !is_internal {
                    warn!("Security: blocked unauthorized golek-action:// navigation from external page: {}", current_url);
                    return false;
                }
                let action_raw = &trimmed["golek-action://".len()..];
                if let Ok(decoded) = percent_encoding::percent_decode_str(action_raw).decode_utf8() {
                    Self::dispatch_content_ipc_str_with_shortcut(
                        &decoded,
                        &proxy_nav,
                        is_internal,
                        &token_nav,
                        &shortcut_nav,
                    );
                }
                return false;
            }

            let is_browser_initiated = {
                let mut pending = pending_nav.lock().unwrap_or_else(|e| e.into_inner());
                let matched = pending.as_deref().is_some_and(|p| {
                    p == trimmed || p.trim_end_matches('/') == trimmed.trim_end_matches('/')
                });
                if matched {
                    *pending = None;
                }
                matched
            };

            if is_browser_initiated {
                if !(trimmed_lower.starts_with("http://")
                    || trimmed_lower.starts_with("https://")
                    || trimmed_lower.starts_with("golek://")
                    || trimmed_lower.starts_with("file://"))
                {
                    warn!("Security: blocked unsafe browser-initiated scheme navigation to {}", url);
                    return false;
                }
            } else if is_internal {
                if !(trimmed_lower.starts_with("http://")
                    || trimmed_lower.starts_with("https://")
                    || trimmed_lower.starts_with("golek://"))
                {
                    warn!("Security: blocked disallowed scheme navigation from internal page: {}", url);
                    return false;
                }
            } else if !Self::is_allowed_external_url(trimmed) {
                warn!("Security: blocked unauthorized navigation to {} from external page {}", url, current_url);
                return false;
            }

            if Self::is_internal_url(trimmed) || trimmed_lower.starts_with("file://") {
                return true;
            }

            let source_url = if current_url.is_empty() { trimmed } else { &current_url };
            let mut s = shield_for_nav.lock().unwrap_or_else(|e| e.into_inner());
            if s.should_block(trimmed, source_url, "document") {
                warn!("Golek Shield blocked navigation to: {}", url);
                false
            } else {
                true
            }
        };

        let proxy_dl_start = proxy.clone();
        let shield_for_dl = shield.clone();
        let active_url_dl = active_url.clone();
        let on_dl_start = move |url: String, path: &mut PathBuf| -> bool {
            let url_lower = url.trim().to_ascii_lowercase();
            if !(url_lower.starts_with("http://")
                || url_lower.starts_with("https://")
                || url_lower.starts_with("blob:"))
            {
                warn!("Security: blocked download from disallowed URL scheme: {}", url);
                return false;
            }

            let source_url = active_url_dl.lock().unwrap_or_else(|e| e.into_inner()).clone();
            let source_ref = if source_url.is_empty() { url.as_str() } else { source_url.as_str() };
            {
                let mut s = shield_for_dl.lock().unwrap_or_else(|e| e.into_inner());
                if s.should_block(&url, source_ref, "other") {
                    warn!("Golek Shield blocked download from: {}", url);
                    return false;
                }
            }

            let raw_filename = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("downloaded_file");
            let filename = Self::sanitize_download_filename(raw_filename);

            if Self::is_dangerous_download(&filename, &url) {
                warn!("Security: blocked dangerous executable/script download '{}' from {}", filename, url);
                return false;
            }

            let download_dir = dirs::download_dir().unwrap_or_else(|| {
                dirs::home_dir().map(|h| h.join("Downloads")).unwrap_or_else(std::env::temp_dir)
            });
            let _ = std::fs::create_dir_all(&download_dir);

            let mut target_path = download_dir.join(&filename);
            if target_path.exists() || target_path.symlink_metadata().is_ok() {
                let p = Path::new(&filename);
                let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("download");
                let ext = p.extension().and_then(|e| e.to_str()).map(|e| format!(".{}", e)).unwrap_or_default();
                let mut counter = 1;
                while target_path.exists() || target_path.symlink_metadata().is_ok() {
                    target_path = download_dir.join(format!("{} ({}){}", stem, counter, ext));
                    counter += 1;
                }
            }
            *path = target_path.clone();
            let _ = proxy_dl_start.send_event(BrowserEvent::DownloadStarted(url, path.clone()));
            true
        };

        let proxy_dl_comp = proxy.clone();
        let on_dl_comp = move |url: String, path: Option<PathBuf>, success: bool| {
            let _ = proxy_dl_comp.send_event(BrowserEvent::DownloadCompleted(url, path, success));
        };

        let proxy_new_win = proxy.clone();
        let shield_for_new_win = shield.clone();
        let active_url_new_win = active_url.clone();
        let on_new_window = move |url: String, _features: wry::NewWindowFeatures| -> wry::NewWindowResponse {
            let current_url = active_url_new_win.lock().unwrap_or_else(|e| e.into_inner()).clone();
            if let Some(target_url) = Self::resolve_new_tab_request(&url, &current_url, &shield_for_new_win) {
                let _ = proxy_new_win.send_event(BrowserEvent::NewTab(target_url));
            }
            wry::NewWindowResponse::Deny
        };

        let blocked_counter = shield.lock().unwrap_or_else(|e| e.into_inner()).blocked_counter();
        let storage_for_protocol = storage.clone();
        let proxy_content_ipc = proxy.clone();
        let shared_lang_for_proto = shared_lang.clone();
        let token_ipc = secret_token.clone();
        let shortcut_ipc = shortcut_token.clone();
        let token_proto = secret_token.clone();

        let content_builder = WebViewBuilder::new_with_web_context(web_context)
            .with_user_agent(Self::default_user_agent())
            .with_url(&initial_webview_url)
            .with_devtools(!incognito)
            .with_initialization_script(shortcuts_script)
            .with_ipc_handler(move |req: wry::http::Request<String>| {
                let req_uri = req.uri().to_string();
                let is_internal = Self::is_internal_url(&req_uri);
                Self::dispatch_content_ipc_str_with_shortcut(
                    req.body(),
                    &proxy_content_ipc,
                    is_internal,
                    &token_ipc,
                    &shortcut_ipc,
                );
            })
            .with_on_page_load_handler(on_page_load)
            .with_document_title_changed_handler(on_title)
            .with_navigation_handler(on_navigate)
            .with_new_window_req_handler(on_new_window)
            .with_download_started_handler(on_dl_start)
            .with_download_completed_handler(on_dl_comp)
            .with_custom_protocol("golek".into(), move |_id, req| {
                use std::sync::atomic::Ordering;
                let uri = req.uri().to_string();
                let current_lang = *shared_lang_for_proto.lock().unwrap_or_else(|e| e.into_inner());
                let page = Self::extract_internal_page(&uri);
                let csp_nonce = match Self::generate_random_hex_token() {
                    Ok(n) => n,
                    Err(e) => {
                        warn!("Failed to generate CSP nonce: {}", e);
                        return http::Response::builder()
                            .status(500)
                            .body(Vec::new())
                            .unwrap_or_else(|_| http::Response::new(Vec::new()))
                            .map(Into::into);
                    }
                };
                let body = match page {
                    "history" => InternalPages::render_history_with_nonce(&storage_for_protocol, current_lang, &token_proto, &csp_nonce),
                    "bookmarks" => InternalPages::render_bookmarks_with_nonce(&storage_for_protocol, current_lang, &token_proto, &csp_nonce),
                    "downloads" => InternalPages::render_downloads_with_nonce(&storage_for_protocol, current_lang, &token_proto, &csp_nonce),
                    "passwords" => InternalPages::render_passwords_with_nonce(&storage_for_protocol, current_lang, &token_proto, &csp_nonce),
                    "settings" => InternalPages::render_settings_with_nonce(current_lang, &token_proto, &csp_nonce),
                    _ => InternalPages::render_newtab_with_nonce(blocked_counter.load(Ordering::Relaxed), current_lang, &token_proto, &csp_nonce),
                };
                let csp_header = format!(
                    "default-src 'none'; script-src 'nonce-{}'; style-src 'unsafe-inline'; img-src data:; frame-ancestors 'none'; base-uri 'none'; form-action https://www.google.com;",
                    csp_nonce
                );

                http::Response::builder()
                    .header("content-type", "text/html; charset=utf-8")
                    .header("Content-Security-Policy", csp_header)
                    .header("X-Frame-Options", "DENY")
                    .header("X-Content-Type-Options", "nosniff")
                    .status(200)
                    .body(body.as_bytes().to_vec())
                    .unwrap_or_else(|_| http::Response::new(Vec::new()))
                    .map(Into::into)
            });

        #[cfg(target_os = "linux")]
        {
            let _ = window;
            let stack_name = format!("slot_{}", slot_id);
            let child_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
            content_stack.add_named(&child_box, &stack_name);
            child_box.show_all();
            let webview = content_builder.build_gtk(&child_box)?;
            if visible {
                content_stack.set_visible_child_name(&stack_name);
            }
            Ok(ContentSlot {
                webview,
                active_url,
                pending_browser_nav,
                owner_tab_id: owner_tab,
                stack_name,
            })
        }

        #[cfg(not(target_os = "linux"))]
        {
            let _ = slot_id;
            let logical = window
                .inner_size()
                .to_logical::<f64>(window.scale_factor());
            let width = logical.width.max(1.0);
            let height = logical.height.max(TOOLBAR_HEIGHT + 1.0);
            let content_bounds = wry::Rect {
                position: wry::dpi::LogicalPosition::new(0.0, TOOLBAR_HEIGHT).into(),
                size: wry::dpi::LogicalSize::new(width, (height - TOOLBAR_HEIGHT).max(1.0)).into(),
            };
            let webview = content_builder
                .with_bounds(content_bounds)
                .with_visible(visible)
                .build_as_child(window)?;
            #[cfg(target_os = "windows")]
            {
                Self::install_windows_context_menu_new_tab(
                    &webview,
                    proxy.clone(),
                    shield.clone(),
                    active_url.clone(),
                    shared_lang.clone(),
                );
                Self::install_windows_fullscreen_handler(&webview, proxy.clone());
            }
            Ok(ContentSlot {
                webview,
                active_url,
                pending_browser_nav,
                owner_tab_id: owner_tab,
            })
        }
    }

    #[cfg(target_os = "windows")]
    fn install_windows_context_menu_new_tab(
        webview: &WebView,
        proxy: EventLoopProxy<BrowserEvent>,
        shield: Arc<Mutex<ShieldEngine>>,
        active_url: Arc<Mutex<String>>,
        shared_lang: Arc<Mutex<crate::i18n::Language>>,
    ) {
        let core_webview: ICoreWebView2 = webview.webview();
        let pending_link_uri: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));

        // SAFETY: `core_webview` is a valid ICoreWebView2 COM interface owned by `webview` on the main UI thread.
        // We register ContextMenuRequested once per WebView and reuse one CreateContextMenuItem per language
        // (3 total) to stay well below WebView2's 1,000 custom item quota per environment.
        let setup_res: windows_core::Result<()> = (|| unsafe {
            let webview2: ICoreWebView2_2 = core_webview.cast()?;
            let env9: ICoreWebView2Environment9 = webview2.Environment()?.cast()?;
            let webview11: ICoreWebView2_11 = core_webview.cast()?;

            let create_lang_item = |lang: crate::i18n::Language| -> windows_core::Result<ICoreWebView2ContextMenuItem> {
                let wide: Vec<u16> = lang
                    .open_link_in_new_tab()
                    .encode_utf16()
                    .chain(std::iter::once(0))
                    .collect();
                let item = env9.CreateContextMenuItem(
                    PCWSTR::from_raw(wide.as_ptr()),
                    None,
                    COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND,
                )?;
                let proxy_sel = proxy.clone();
                let shield_sel = shield.clone();
                let active_url_sel = active_url.clone();
                let pending_sel = pending_link_uri.clone();
                let mut sel_token: i64 = 0;
                let selected_handler = CustomItemSelectedEventHandler::create(Box::new(move |_sender, _args| {
                    let link = pending_sel.lock().unwrap_or_else(|e| e.into_inner()).take();
                    if let Some(raw_url) = link {
                        let current_url = active_url_sel.lock().unwrap_or_else(|e| e.into_inner()).clone();
                        if let Some(target_url) = Self::resolve_new_tab_request(&raw_url, &current_url, &shield_sel) {
                            let _ = proxy_sel.send_event(BrowserEvent::NewTab(target_url));
                        }
                    }
                    Ok(())
                }));
                item.add_CustomItemSelected(&selected_handler, &mut sel_token)?;
                Ok(item)
            };

            let item_en = create_lang_item(crate::i18n::Language::English)?;
            let item_id = create_lang_item(crate::i18n::Language::Indonesian)?;
            let item_jv = create_lang_item(crate::i18n::Language::Javanese)?;

            let pending_req = pending_link_uri.clone();
            let lang_req = shared_lang.clone();
            let mut menu_token: i64 = 0;
            let menu_handler = ContextMenuRequestedEventHandler::create(Box::new(move |_sender, args| {
                let Some(args) = args else {
                    return Ok(());
                };
                let target = args.ContextMenuTarget()?;
                let mut has_link = BOOL::default();
                target.HasLinkUri(&mut has_link)?;
                if has_link.as_bool() {
                    let mut raw_uri = PWSTR::null();
                    target.LinkUri(&mut raw_uri)?;
                    let link_uri = take_pwstr(raw_uri);
                    let trimmed = link_uri.trim().to_string();
                    if !trimmed.is_empty() {
                        *pending_req.lock().unwrap_or_else(|e| e.into_inner()) = Some(trimmed);
                        let lang = *lang_req.lock().unwrap_or_else(|e| e.into_inner());
                        let item = match lang {
                            crate::i18n::Language::English => &item_en,
                            crate::i18n::Language::Indonesian => &item_id,
                            crate::i18n::Language::Javanese => &item_jv,
                        };
                        let items = args.MenuItems()?;
                        items.InsertValueAtIndex(0, item)?;
                    } else {
                        *pending_req.lock().unwrap_or_else(|e| e.into_inner()) = None;
                    }
                } else {
                    *pending_req.lock().unwrap_or_else(|e| e.into_inner()) = None;
                }
                Ok(())
            }));

            webview11.add_ContextMenuRequested(&menu_handler, &mut menu_token)?;
            Ok(())
        })();

        if let Err(e) = setup_res {
            warn!("Failed to install WebView2 context menu handler: {}", e);
        }
    }

    #[cfg(target_os = "windows")]
    fn install_windows_fullscreen_handler(
        webview: &WebView,
        proxy: EventLoopProxy<BrowserEvent>,
    ) {
        let core_webview: ICoreWebView2 = webview.webview();
        // SAFETY: `core_webview` is a valid ICoreWebView2 COM interface owned by `webview` on the main UI thread.
        let mut fs_token: i64 = 0;
        let fs_handler = ContainsFullScreenElementChangedEventHandler::create(Box::new(
            move |sender, _args| {
                if let Some(wv) = sender {
                    let mut is_fs = BOOL::default();
                    // SAFETY: `wv` is a valid ICoreWebView2 COM interface passed by WebView2.
                    if unsafe { wv.ContainsFullScreenElement(&mut is_fs) }.is_ok() {
                        let _ = proxy
                            .send_event(BrowserEvent::SetContentFullscreen(is_fs.as_bool()));
                    }
                }
                Ok(())
            },
        ));
        let setup_res: windows_core::Result<()> = unsafe {
            core_webview.add_ContainsFullScreenElementChanged(&fs_handler, &mut fs_token)
        };

        if let Err(e) = setup_res {
            warn!("Failed to install WebView2 fullscreen handler: {}", e);
        }
    }

    fn spawn_content_slot(
        &mut self,
        initial_url: &str,
        owner_tab_id: Option<usize>,
        visible: bool,
    ) -> Result<ContentSlot, Box<dyn std::error::Error>> {
        let slot_id = self.next_slot_id;
        self.next_slot_id += 1;
        Self::build_content_slot_raw(
            &self.window,
            #[cfg(target_os = "linux")]
            &self.content_stack,
            &mut self.web_context,
            &self.proxy,
            &self.shield,
            &self.storage,
            &self.shared_lang,
            &self.secret_token,
            &self.shortcut_token,
            &self.shortcuts_script,
            self.config.incognito,
            initial_url,
            owner_tab_id,
            slot_id,
            visible,
        )
    }

    pub fn update_webview_bounds(&self) {
        #[cfg(not(target_os = "linux"))]
        {
            let logical = self
                .window
                .inner_size()
                .to_logical::<f64>(self.window.scale_factor());
            let width = logical.width.max(1.0);
            let height = logical.height.max(TOOLBAR_HEIGHT + 1.0);

            let toolbar_bounds = wry::Rect {
                position: wry::dpi::LogicalPosition::new(0.0, 0.0).into(),
                size: wry::dpi::LogicalSize::new(width, TOOLBAR_HEIGHT).into(),
            };
            let (content_y, content_height) = if self.is_content_fullscreen {
                (0.0, height.max(1.0))
            } else {
                (TOOLBAR_HEIGHT, (height - TOOLBAR_HEIGHT).max(1.0))
            };
            let content_bounds = wry::Rect {
                position: wry::dpi::LogicalPosition::new(0.0, content_y).into(),
                size: wry::dpi::LogicalSize::new(width, content_height).into(),
            };
            let _ = self.toolbar_webview.set_bounds(toolbar_bounds);
            let _ = self.shared_content.webview.set_bounds(content_bounds);
            for slot in self.dedicated_webviews.values() {
                let _ = slot.webview.set_bounds(content_bounds);
            }
        }
    }

    fn apply_fullscreen_state(&self) {
        let should_be_fullscreen = self.is_fullscreen || self.is_content_fullscreen;
        let mode = if should_be_fullscreen {
            Some(tao::window::Fullscreen::Borderless(None))
        } else {
            None
        };
        self.window.set_fullscreen(mode);
        #[cfg(not(target_os = "linux"))]
        {
            let _ = self
                .toolbar_webview
                .set_visible(!self.is_content_fullscreen);
        }
        self.update_webview_bounds();
    }

    fn sync_content_fullscreen_from_active_webview(&mut self) {
        #[cfg(target_os = "windows")]
        {
            let core_webview: ICoreWebView2 = self.active_slot().webview.webview();
            let mut is_fs = BOOL::default();
            // SAFETY: `core_webview` is a valid ICoreWebView2 COM interface on the UI thread.
            let active_fs = unsafe { core_webview.ContainsFullScreenElement(&mut is_fs) }.is_ok()
                && is_fs.as_bool();
            if self.is_content_fullscreen != active_fs {
                self.is_content_fullscreen = active_fs;
                self.apply_fullscreen_state();
            }
        }
    }
    /// Decodes the embedded PNG application icon into a cross-platform `tao::window::Icon`.
    fn load_window_icon() -> Option<tao::window::Icon> {
        const ICON_BYTES: &[u8] = include_bytes!("../../assets/golek.png");
        let mut decoder = png::Decoder::new(std::io::Cursor::new(ICON_BYTES));
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::ALPHA);
        let mut reader = match decoder.read_info() {
            Ok(r) => r,
            Err(e) => {
                warn!("Failed to read embedded window icon PNG header: {}", e);
                return None;
            }
        };
        let mut buf = vec![0; reader.output_buffer_size()];
        let info = match reader.next_frame(&mut buf) {
            Ok(i) => i,
            Err(e) => {
                warn!("Failed to decode embedded window icon PNG frame: {}", e);
                return None;
            }
        };
        let bytes = &buf[..info.buffer_size()];
        let rgba = match info.color_type {
            png::ColorType::Rgba => bytes.to_vec(),
            png::ColorType::Rgb => {
                let mut out = Vec::with_capacity((bytes.len() / 3) * 4);
                for chunk in bytes.chunks_exact(3) {
                    out.extend_from_slice(&[chunk[0], chunk[1], chunk[2], 255]);
                }
                out
            }
            png::ColorType::GrayscaleAlpha => {
                let mut out = Vec::with_capacity(bytes.len() * 2);
                for chunk in bytes.chunks_exact(2) {
                    out.extend_from_slice(&[chunk[0], chunk[0], chunk[0], chunk[1]]);
                }
                out
            }
            png::ColorType::Grayscale => {
                let mut out = Vec::with_capacity(bytes.len() * 4);
                for &g in bytes {
                    out.extend_from_slice(&[g, g, g, 255]);
                }
                out
            }
            other => {
                warn!("Unsupported window icon PNG color type: {:?}", other);
                return None;
            }
        };
        match tao::window::Icon::from_rgba(rgba, info.width, info.height) {
            Ok(icon) => Some(icon),
            Err(e) => {
                warn!("Failed to construct window icon from RGBA: {}", e);
                None
            }
        }
    }

    pub fn new(
        event_loop: &EventLoopWindowTarget<BrowserEvent>,
        proxy: EventLoopProxy<BrowserEvent>,
        config: BrowserConfig,
        shield: Arc<Mutex<ShieldEngine>>,
        storage: StorageEngine,
        initial_target_url: Option<String>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let window_icon = Self::load_window_icon();
        let window_builder = WindowBuilder::new()
            .with_title("Golek Browser")
            .with_inner_size(LogicalSize::new(1280.0, 800.0))
            .with_min_inner_size(LogicalSize::new(450.0, 350.0))
            .with_decorations(config.decorations_visible)
            .with_window_icon(window_icon.clone());
        #[cfg(target_os = "windows")]
        let window_builder = window_builder.with_taskbar_icon(window_icon);
        let window = window_builder.build(event_loop)?;

        let initial_url = initial_target_url.unwrap_or_else(|| config.homepage.clone());
        info!("Launching Golek Browser webview with initial homepage: {}", initial_url);
        let current_language = crate::i18n::Language::from_code(&config.language);
        let shared_lang = Arc::new(Mutex::new(current_language));

        #[cfg(target_os = "windows")]
        {
            let proxy_menu = proxy.clone();
            MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
                let id = event.id.0.as_str();
                match id {
                    "new_tab" => {
                        let _ = proxy_menu.send_event(BrowserEvent::NewTab("golek://newtab".into()));
                    }
                    "reopen_closed_tab" => {
                        let _ = proxy_menu.send_event(BrowserEvent::ReopenClosedTab);
                    }
                    "history" => {
                        let _ = proxy_menu.send_event(BrowserEvent::Navigate("golek://history".into()));
                    }
                    "bookmarks" => {
                        let _ = proxy_menu.send_event(BrowserEvent::Navigate("golek://bookmarks".into()));
                    }
                    "downloads" => {
                        let _ = proxy_menu.send_event(BrowserEvent::Navigate("golek://downloads".into()));
                    }
                    "passwords" => {
                        let _ = proxy_menu.send_event(BrowserEvent::Navigate("golek://passwords".into()));
                    }
                    "import" | "settings" => {
                        let _ = proxy_menu.send_event(BrowserEvent::Navigate("golek://settings".into()));
                    }
                    "google_login" => {
                        let _ = proxy_menu.send_event(BrowserEvent::OpenGoogleLogin);
                    }
                    "gemini" => {
                        let _ = proxy_menu.send_event(BrowserEvent::OpenGemini);
                    }
                    "toggle_window_controls" => {
                        let _ = proxy_menu.send_event(BrowserEvent::ToggleWindowControls);
                    }
                    "toggle_tab_close" => {
                        let _ = proxy_menu.send_event(BrowserEvent::ToggleTabCloseButtons);
                    }
                    "toggle_decorations" => {
                        let _ = proxy_menu.send_event(BrowserEvent::ToggleDecorations);
                    }
                    "lang:en" => {
                        let _ = proxy_menu.send_event(BrowserEvent::SetLanguage("en".into()));
                    }
                    "lang:id" => {
                        let _ = proxy_menu.send_event(BrowserEvent::SetLanguage("id".into()));
                    }
                    "lang:jv" => {
                        let _ = proxy_menu.send_event(BrowserEvent::SetLanguage("jv".into()));
                    }
                    "exit" => {
                        let _ = proxy_menu.send_event(BrowserEvent::CloseWindow);
                    }
                    "shield_toggle" => {
                        let _ = proxy_menu.send_event(BrowserEvent::ToggleShield(None));
                    }
                    "tab_reload" => {
                        let _ = proxy_menu.send_event(BrowserEvent::Reload);
                    }
                    _ => {
                        if let Some(tab_id) = id.strip_prefix("tab_dup:").and_then(|s| s.parse::<usize>().ok()) {
                            let _ = proxy_menu.send_event(BrowserEvent::DuplicateTab(tab_id));
                        } else if let Some(tab_id) = id.strip_prefix("tab_pin:").and_then(|s| s.parse::<usize>().ok()) {
                            let _ = proxy_menu.send_event(BrowserEvent::PinTab(tab_id));
                        } else if let Some(tab_id) = id.strip_prefix("tab_keep_alive:").and_then(|s| s.parse::<usize>().ok()) {
                            let _ = proxy_menu.send_event(BrowserEvent::ToggleKeepAlive(tab_id));
                        } else if let Some(tab_id) = id.strip_prefix("tab_close:").and_then(|s| s.parse::<usize>().ok()) {
                            let _ = proxy_menu.send_event(BrowserEvent::CloseTab(tab_id));
                        } else if let Some(tab_id) = id.strip_prefix("tab_close_others:").and_then(|s| s.parse::<usize>().ok()) {
                            let _ = proxy_menu.send_event(BrowserEvent::CloseOtherTabs(tab_id));
                        } else if let Some(tab_id) = id.strip_prefix("tab_close_right:").and_then(|s| s.parse::<usize>().ok()) {
                            let _ = proxy_menu.send_event(BrowserEvent::CloseTabsToRight(tab_id));
                        }
                    }
                }
            }));
        }

        // --- Toolbar Webview Builder ---
        let proxy_ipc = proxy.clone();
        let toolbar_builder = WebViewBuilder::new()
            .with_html(CHROME_HTML)
            .with_ipc_handler(move |req: wry::http::Request<String>| {
                #[derive(serde::Deserialize)]
                #[allow(dead_code)]
                struct IpcPayload {
                    action: String,
                    url: Option<String>,
                    target: Option<String>,
                    prompt: Option<String>,
                    id: Option<usize>,
                    from_id: Option<usize>,
                    to_id: Option<usize>,
                    index: Option<usize>,
                    enabled: Option<bool>,
                    x: Option<i32>,
                    y: Option<i32>,
                }

                let msg = req.body();
                if let Ok(payload) = serde_json::from_str::<IpcPayload>(msg) {
                    match payload.action.as_str() {
                        "navigate" => {
                            if let Some(url) = payload.url {
                                let _ = proxy_ipc.send_event(BrowserEvent::Navigate(url));
                            }
                        }
                        "go_back" => {
                            let _ = proxy_ipc.send_event(BrowserEvent::GoBack);
                        }
                        "go_forward" => {
                            let _ = proxy_ipc.send_event(BrowserEvent::GoForward);
                        }
                        "reload" => {
                            let _ = proxy_ipc.send_event(BrowserEvent::Reload);
                        }
                        "new_tab" => {
                            let url = payload.url.unwrap_or_else(|| "golek://newtab".to_string());
                            let _ = proxy_ipc.send_event(BrowserEvent::NewTab(url));
                        }
                        "close_tab" => {
                            if let Some(id) = payload.id {
                                let _ = proxy_ipc.send_event(BrowserEvent::CloseTab(id));
                            }
                        }
                        "switch_tab" => {
                            if let Some(id) = payload.id {
                                let _ = proxy_ipc.send_event(BrowserEvent::SwitchTab(id));
                            }
                        }
                        "toggle_shield" => {
                            let _ = proxy_ipc.send_event(BrowserEvent::ToggleShield(payload.enabled));
                        }
                        "toggle_bookmark" => {
                            let _ = proxy_ipc.send_event(BrowserEvent::ToggleBookmark);
                        }
                        "clear_history" => {
                            let _ = proxy_ipc.send_event(BrowserEvent::ClearHistory);
                        }
                        "delete_bookmark" => {
                            if let Some(id) = payload.id {
                                let _ = proxy_ipc.send_event(BrowserEvent::DeleteBookmark(id as i64));
                            }
                        }
                        "duplicate_tab" => {
                            if let Some(id) = payload.id {
                                let _ = proxy_ipc.send_event(BrowserEvent::DuplicateTab(id));
                            }
                        }
                        "pin_tab" => {
                            if let Some(id) = payload.id {
                                let _ = proxy_ipc.send_event(BrowserEvent::PinTab(id));
                            }
                        }
                        "close_other_tabs" => {
                            if let Some(id) = payload.id {
                                let _ = proxy_ipc.send_event(BrowserEvent::CloseOtherTabs(id));
                            }
                        }
                        "reorder_tabs" => {
                            if let (Some(f), Some(t)) = (payload.from_id, payload.to_id) {
                                let _ = proxy_ipc.send_event(BrowserEvent::ReorderTabs(f, t));
                            }
                        }
                        "next_tab" => {
                            let _ = proxy_ipc.send_event(BrowserEvent::NextTab);
                        }
                        "prev_tab" => {
                            let _ = proxy_ipc.send_event(BrowserEvent::PrevTab);
                        }
                        "switch_tab_index" => {
                            if let Some(idx) = payload.index {
                                let _ = proxy_ipc.send_event(BrowserEvent::SwitchTabIndex(idx));
                            }
                        }
                        "open_menu" => {
                            let _ = proxy_ipc.send_event(BrowserEvent::OpenMenu);
                        }
                        "open_shield_menu" => {
                            let _ = proxy_ipc.send_event(BrowserEvent::OpenShieldMenu);
                        }
                        "open_tab_context" => {
                            let coords = payload.x.and_then(|x| payload.y.map(|y| (x, y)));
                            if let Some(id) = payload.id {
                                let _ = proxy_ipc.send_event(BrowserEvent::OpenTabContextMenu(id, coords));
                            }
                        }
                        "minimize_window" => {
                            let _ = proxy_ipc.send_event(BrowserEvent::MinimizeWindow);
                        }
                        "maximize_window" => {
                            let _ = proxy_ipc.send_event(BrowserEvent::MaximizeWindow);
                        }
                        "close_window" => {
                            let _ = proxy_ipc.send_event(BrowserEvent::CloseWindow);
                        }
                        "drag_window" => {
                            let _ = proxy_ipc.send_event(BrowserEvent::DragWindow);
                        }
                        "toggle_fullscreen" => {
                            let _ = proxy_ipc.send_event(BrowserEvent::ToggleFullscreen);
                        }
                        "import_data" => {
                            let target = payload.target.unwrap_or_else(|| "google-chrome".to_string());
                            let _ = proxy_ipc.send_event(BrowserEvent::ImportData(target));
                        }
                        "open_gemini" => {
                            let _ = proxy_ipc.send_event(BrowserEvent::OpenGemini);
                        }
                        "summarize_page" => {
                            let _ = proxy_ipc.send_event(BrowserEvent::SummarizePage);
                        }
                        "google_login" => {
                            let _ = proxy_ipc.send_event(BrowserEvent::OpenGoogleLogin);
                        }
                        "toggle_window_controls" => {
                            let _ = proxy_ipc.send_event(BrowserEvent::ToggleWindowControls);
                        }
                        "toggle_tab_close" => {
                            let _ = proxy_ipc.send_event(BrowserEvent::ToggleTabCloseButtons);
                        }
                        "close_tabs_to_right" => {
                            if let Some(id) = payload.id {
                                let _ = proxy_ipc.send_event(BrowserEvent::CloseTabsToRight(id));
                            }
                        }
                        "reopen_closed_tab" => {
                            let _ = proxy_ipc.send_event(BrowserEvent::ReopenClosedTab);
                        }
                        "open_tab_bar_context" => {
                            let coords = payload.x.and_then(|x| payload.y.map(|y| (x, y)));
                            let _ = proxy_ipc.send_event(BrowserEvent::OpenTabBarContextMenu(coords));
                        }
                        "set_language" => {
                            if let Some(target) = payload.target {
                                let _ = proxy_ipc.send_event(BrowserEvent::SetLanguage(target));
                            }
                        }
                        _ => {}
                    }
                }
            });

        // --- Content Webview Tokens & Initialization Script ---
        let secret_token = Self::generate_random_hex_token()
            .map_err(|e| format!("Failed to generate cryptographic session token: {}", e))?;
        let shortcut_token = Self::generate_random_hex_token()
            .map_err(|e| format!("Failed to generate cryptographic shortcut token: {}", e))?;
        let secret_token = Arc::new(secret_token);
        let shortcut_token = Arc::new(shortcut_token);

        let shortcuts_script = r#"
            (function() {
                const _ipcToken = "__SHORTCUT_TOKEN__";
                const nativeIpcPost = (window.ipc && typeof window.ipc.postMessage === 'function')
                    ? window.ipc.postMessage.bind(window.ipc)
                    : (window.webkit && window.webkit.messageHandlers && window.webkit.messageHandlers.ipc && typeof window.webkit.messageHandlers.ipc.postMessage === 'function')
                        ? window.webkit.messageHandlers.ipc.postMessage.bind(window.webkit.messageHandlers.ipc)
                        : null;
                const _stringify = JSON.stringify;
                const _create = Object.create;
                const _parseInt = parseInt;
                const _encodeURI = encodeURIComponent;

                function sendContentIpc(action, extra) {
                    if (!nativeIpcPost) return;
                    const obj = _create(null);
                    obj.action = action;
                    obj.token = _ipcToken;
                    if (extra) {
                        if (extra.index !== undefined) obj.index = extra.index;
                        if (extra.url !== undefined) obj.url = extra.url;
                    }
                    nativeIpcPost(_stringify(obj));
                }

                window.addEventListener('keydown', function(e) {
                    if (!e.isTrusted) return;
                    if (e.key === 'F11') {
                        e.preventDefault();
                        sendContentIpc('toggle_fullscreen');
                    } else if (e.ctrlKey && e.key === 'Tab') {
                        e.preventDefault();
                        if (e.shiftKey) {
                            sendContentIpc('prev_tab');
                        } else {
                            sendContentIpc('next_tab');
                        }
                    } else if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key >= '1' && e.key <= '9') {
                        e.preventDefault();
                        sendContentIpc('switch_tab_index', { index: _parseInt(e.key, 10) - 1 });
                    } else if (e.ctrlKey && e.shiftKey && !e.altKey) {
                        if (e.key === 't' || e.key === 'T') {
                            e.preventDefault();
                            sendContentIpc('reopen_closed_tab');
                        } else if (e.key === 'g' || e.key === 'G') {
                            e.preventDefault();
                            sendContentIpc('open_gemini');
                        }
                    } else if (e.ctrlKey && !e.shiftKey && !e.altKey) {
                        if (e.key === 't' || e.key === 'T') {
                            e.preventDefault();
                            sendContentIpc('new_tab');
                        } else if (e.key === 'w' || e.key === 'W') {
                            e.preventDefault();
                            sendContentIpc('close_tab');
                        } else if (e.key === 'r' || e.key === 'R') {
                            e.preventDefault();
                            sendContentIpc('reload');
                        } else if (e.key === 'h' || e.key === 'H') {
                            e.preventDefault();
                            sendContentIpc('open_history');
                        } else if (e.key === 'b' || e.key === 'B') {
                            e.preventDefault();
                            sendContentIpc('open_bookmarks');
                        } else if (e.key === 'j' || e.key === 'J') {
                            e.preventDefault();
                            sendContentIpc('open_downloads');
                        } else if (e.key === '=' || e.key === '+') {
                            e.preventDefault();
                            sendContentIpc('zoom_in');
                        } else if (e.key === '-' || e.key === '_') {
                            e.preventDefault();
                            sendContentIpc('zoom_out');
                        } else if (e.key === '0') {
                            e.preventDefault();
                            sendContentIpc('zoom_reset');
                        }
                    }
                }, true);

                function extractOpenableLink(target) {
                    if (!target || typeof target.closest !== 'function') return null;
                    const link = target.closest('a[href]');
                    if (!link) return null;
                    const href = link.href;
                    if (!href || !(href.startsWith('http://') || href.startsWith('https://'))) return null;
                    return href;
                }

                document.addEventListener('mousedown', function(e) {
                    if (!e.isTrusted || e.button !== 1) return;
                    if (extractOpenableLink(e.target)) {
                        e.preventDefault();
                    }
                }, true);

                document.addEventListener('auxclick', function(e) {
                    if (!e.isTrusted || e.button !== 1 || e.defaultPrevented) return;
                    const href = extractOpenableLink(e.target);
                    if (!href) return;
                    e.preventDefault();
                    e.stopPropagation();
                    sendContentIpc('new_tab', { url: href });
                }, true);

                document.addEventListener('click', function(e) {
                    if (!e.isTrusted || e.defaultPrevented) return;
                    if (!(e.ctrlKey || e.metaKey) || e.altKey) return;
                    const href = extractOpenableLink(e.target);
                    if (!href) return;
                    e.preventDefault();
                    e.stopPropagation();
                    sendContentIpc('new_tab', { url: href });
                }, true);

                // Floating Smart Action Bar on text selection
                let selectionBar = null;
                document.addEventListener('mouseup', function(e) {
                    if (!e.isTrusted) return;
                    const sel = window.getSelection();
                    const text = sel ? sel.toString().trim() : '';
                    if (text && text.length > 0) {
                        if (!selectionBar) {
                            selectionBar = document.createElement('div');
                            selectionBar.id = 'golek-selection-bar';
                            selectionBar.style.cssText = 'position:fixed; z-index:2147483647; background:#18191f; border:1px solid #00d2ff; border-radius:8px; padding:4px 8px; display:flex; gap:6px; box-shadow:0 8px 24px rgba(0,0,0,0.6); font-family:-apple-system,sans-serif; font-size:12px;';
                            document.body.appendChild(selectionBar);
                        }
                        selectionBar.innerHTML = `
                            <button id="golek-sel-search" style="background:#242731; border:none; color:#f0f2f5; padding:4px 8px; border-radius:5px; cursor:pointer; display:flex; align-items:center; gap:4px;"><svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="11" cy="11" r="8"/><line x1="21" y1="21" x2="16.65" y2="16.65"/></svg>Google</button>
                            <button id="golek-sel-gemini" style="background:rgba(168,85,247,0.25); border:1px solid #a855f7; color:#d8b4fe; padding:4px 8px; border-radius:5px; cursor:pointer; display:flex; align-items:center; gap:4px;"><svg width="12" height="12" viewBox="0 0 24 24" fill="currentColor"><path d="M12 2l2.4 7.6L22 12l-7.6 2.4L12 22l-2.4-7.6L2 12l7.6-2.4z"/></svg>Ask Gemini</button>
                            <button id="golek-sel-copy" style="background:#242731; border:none; color:#f0f2f5; padding:4px 8px; border-radius:5px; cursor:pointer; display:flex; align-items:center; gap:4px;"><svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="9" y="9" width="13" height="13" rx="2" ry="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/></svg>Copy</button>
                        `;
                        const rect = sel.getRangeAt(0).getBoundingClientRect();
                        selectionBar.style.top = Math.max(10, rect.top - 40) + 'px';
                        selectionBar.style.left = Math.max(10, Math.min(window.innerWidth - 220, rect.left)) + 'px';
                        selectionBar.style.display = 'flex';

                        document.getElementById('golek-sel-search').onclick = (ev) => {
                            if (!ev.isTrusted) return;
                            sendContentIpc('navigate', { url: 'https://www.google.com/search?q=' + _encodeURI(text) });
                            selectionBar.style.display = 'none';
                        };
                        document.getElementById('golek-sel-gemini').onclick = (ev) => {
                            if (!ev.isTrusted) return;
                            sendContentIpc('navigate', { url: 'https://gemini.google.com/app?q=' + _encodeURI(text) });
                            selectionBar.style.display = 'none';
                        };
                        document.getElementById('golek-sel-copy').onclick = (ev) => {
                            if (!ev.isTrusted) return;
                            navigator.clipboard.writeText(text);
                            selectionBar.style.display = 'none';
                        };
                    } else if (selectionBar) {
                        selectionBar.style.display = 'none';
                    }
                });

                // --- Credential Save Prompt & Subdomain/Domain Autofill ---
                if (location.protocol === 'http:' || location.protocol === 'https:') {
                    function findLoginFields(root) {
                        const scope = root || document;
                        const passInput = scope.querySelector('input[type="password"], input[autocomplete="current-password"], input[name*="pin" i]');
                        if (!passInput) return null;
                        const form = passInput.form || scope;
                        const candidates = Array.from(form.querySelectorAll('input[type="email"], input[type="text"], input[name*="user" i], input[name*="login" i], input[name*="email" i], input[autocomplete="username"]'));
                        const userInput = candidates.find(el => el !== passInput && el.offsetParent !== null) || candidates.find(el => el !== passInput) || null;
                        return { userInput, passInput };
                    }

                    function showSavePrompt(host, username, password) {
                        if (!nativeIpcPost) return;
                        const obj = _create(null);
                        obj.action = 'offer_save_credential';
                        obj.token = _ipcToken;
                        obj.domain = host;
                        obj.username = username;
                        obj.password = password;
                        nativeIpcPost(_stringify(obj));
                    }

                    window.__golekRenderSavePrompt = function(host, username, password) {
                        let bar = document.getElementById('golek-cred-save-bar');
                        if (bar) bar.remove();
                        bar = document.createElement('div');
                        bar.id = 'golek-cred-save-bar';
                        bar.style.cssText = 'position:fixed; top:12px; right:12px; z-index:2147483647; background:#18191f; border:1px solid #00d2ff; color:#f0f2f5; border-radius:10px; padding:10px 14px; font-family:system-ui,sans-serif; font-size:12px; box-shadow:0 10px 28px rgba(0,0,0,0.65); display:flex; align-items:center; gap:8px; max-width:460px;';
                        const label = document.createElement('span');
                        label.textContent = 'Save login for ' + host + '?';
                        label.style.fontWeight = '600';

                        const btnExact = document.createElement('button');
                        btnExact.type = 'button';
                        btnExact.textContent = 'Host Only';
                        btnExact.style.cssText = 'background:#242731; border:1px solid #383c4a; color:#f0f2f5; padding:4px 8px; border-radius:6px; cursor:pointer; font-size:11px;';

                        const btnSub = document.createElement('button');
                        btnSub.type = 'button';
                        btnSub.textContent = '+ Subdomains';
                        btnSub.style.cssText = 'background:#00d2ff; border:none; color:#050810; padding:4px 9px; border-radius:6px; cursor:pointer; font-size:11px; font-weight:700;';

                        const btnClose = document.createElement('button');
                        btnClose.type = 'button';
                        btnClose.textContent = '✕';
                        btnClose.style.cssText = 'background:transparent; border:none; color:#9aa0ad; cursor:pointer; font-size:13px; padding:0 4px;';

                        function sendSave(includeSub) {
                            if (!nativeIpcPost) return;
                            const obj = _create(null);
                            obj.action = 'save_credential';
                            obj.token = _ipcToken;
                            obj.domain = host;
                            obj.username = username;
                            obj.password = password;
                            obj.include_subdomains = includeSub;
                            nativeIpcPost(_stringify(obj));
                            bar.remove();
                        }
                        btnExact.onclick = () => sendSave(false);
                        btnSub.onclick = () => sendSave(true);
                        btnClose.onclick = () => {
                            sendContentIpc('dismiss_save_credential');
                            bar.remove();
                        };

                        bar.appendChild(label);
                        bar.appendChild(btnExact);
                        bar.appendChild(btnSub);
                        bar.appendChild(btnClose);
                        if (document.body) {
                            document.body.appendChild(bar);
                        }
                    };

                    document.addEventListener('submit', function(e) {
                        if (!e.isTrusted) return;
                        const fields = findLoginFields(e.target);
                        if (!fields || !fields.passInput.value) return;
                        const username = fields.userInput ? fields.userInput.value.trim() : '';
                        showSavePrompt(location.hostname, username, fields.passInput.value);
                    }, true);

                    document.addEventListener('keydown', function(e) {
                        if (!e.isTrusted || e.key !== 'Enter') return;
                        const target = e.target;
                        if (!target || target.tagName !== 'INPUT') return;
                        const isSecret = target.type === 'password' || /pin/i.test(target.name || '');
                        if (!isSecret || !target.value) return;
                        const fields = findLoginFields(target.form || document);
                        const username = (fields && fields.userInput) ? fields.userInput.value.trim() : '';
                        showSavePrompt(location.hostname, username, target.value);
                    }, true);

                    window.__golekOfferAutofill = function(creds) {
                        if (!Array.isArray(creds) || creds.length === 0) return;
                        const fields = findLoginFields(document);
                        if (!fields) return;
                        let pill = document.getElementById('golek-autofill-pill');
                        if (pill) pill.remove();
                        pill = document.createElement('div');
                        pill.id = 'golek-autofill-pill';
                        pill.style.cssText = 'position:fixed; bottom:16px; right:16px; z-index:2147483647; background:#18191f; border:1px solid #00d2ff; color:#f0f2f5; border-radius:10px; padding:8px 12px; font-family:system-ui,sans-serif; font-size:12px; box-shadow:0 8px 24px rgba(0,0,0,0.6); display:flex; align-items:center; gap:8px;';
                        const first = creds[0];
                        const displayUser = first.username ? first.username : 'Password / PIN';
                        const btnFill = document.createElement('button');
                        btnFill.type = 'button';
                        btnFill.textContent = 'Fill ' + displayUser + ' (' + first.domain + ')';
                        btnFill.style.cssText = 'background:#00d2ff; border:none; color:#050810; padding:4px 10px; border-radius:6px; cursor:pointer; font-size:11px; font-weight:700;';
                        function setNativeInputValue(el, val) {
                            if (!el) return;
                            el.focus();
                            const setter = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value')?.set;
                            if (setter) {
                                setter.call(el, val);
                            } else {
                                el.value = val;
                            }
                            el.dispatchEvent(new Event('input', { bubbles: true }));
                            el.dispatchEvent(new Event('change', { bubbles: true }));
                            el.dispatchEvent(new Event('blur', { bubbles: true }));
                        }

                        btnFill.onclick = () => {
                            const f = findLoginFields(document);
                            if (f) {
                                if (f.userInput && first.username) {
                                    setNativeInputValue(f.userInput, first.username);
                                }
                                setNativeInputValue(f.passInput, first.password);
                            }
                            pill.remove();
                        };
                        const btnDismiss = document.createElement('button');
                        btnDismiss.type = 'button';
                        btnDismiss.textContent = '✕';
                        btnDismiss.style.cssText = 'background:transparent; border:none; color:#9aa0ad; cursor:pointer; font-size:13px;';
                        btnDismiss.onclick = () => pill.remove();
                        pill.appendChild(btnFill);
                        pill.appendChild(btnDismiss);
                        document.body.appendChild(pill);
                    };

                    let autofillRequestedForUrl = '';
                    const triggerAutofillCheck = (force) => {
                        if (!force && autofillRequestedForUrl === location.href) return false;
                        if (findLoginFields(document)) {
                            autofillRequestedForUrl = location.href;
                            sendContentIpc('request_autofill', { url: location.href });
                            return true;
                        }
                        return false;
                    };
                    const startFormObserver = () => {
                        triggerAutofillCheck(false);
                        if (typeof MutationObserver === 'undefined' || !document.documentElement) return;
                        const obs = new MutationObserver(() => {
                            if (!document.getElementById('golek-autofill-pill')) {
                                triggerAutofillCheck(false);
                            }
                        });
                        obs.observe(document.documentElement, { childList: true, subtree: true });
                    };
                    document.addEventListener('focusin', (e) => {
                        const target = e.target;
                        if (!target || target.tagName !== 'INPUT') return;
                        if (target.type === 'password' || /pin|user|login|email/i.test(target.name || '') || target.autocomplete === 'current-password') {
                            if (!document.getElementById('golek-autofill-pill')) {
                                triggerAutofillCheck(true);
                            }
                        }
                    }, true);
                    if (document.readyState === 'loading') {
                        document.addEventListener('DOMContentLoaded', startFormObserver);
                    } else {
                        setTimeout(startFormObserver, 150);
                    }
                }
            })();
        "#.replace("__SHORTCUT_TOKEN__", &shortcut_token);

        let mut web_context = if config.incognito {
            wry::WebContext::new(None)
        } else {
            let mut session_dir = dirs::config_dir().unwrap_or_else(|| {
                dirs::home_dir().map(|h| h.join(".config")).unwrap_or_else(|| std::env::temp_dir().join("golek_config"))
            });
            session_dir.push("golek");
            session_dir.push("session");
            let _ = std::fs::create_dir_all(&session_dir);
            wry::WebContext::new(Some(session_dir))
        };

        // --- GTK Dual-Layer Packing on Linux ---
        #[cfg(target_os = "linux")]
        let (toolbar_webview, content_stack) = {
            let vbox = window
                .default_vbox()
                .ok_or_else(|| "Failed to obtain GTK default vbox from Tao window".to_string())?;

            let toolbar_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
            toolbar_box.set_size_request(-1, 82);

            let content_stack = gtk::Stack::new();
            content_stack.set_transition_type(gtk::StackTransitionType::None);

            vbox.pack_start(&toolbar_box, false, false, 0);
            vbox.pack_start(&content_stack, true, true, 0);

            toolbar_box.show_all();
            content_stack.show_all();

            let tb = toolbar_builder.build_gtk(&toolbar_box)?;
            (tb, content_stack)
        };

        #[cfg(not(target_os = "linux"))]
        let toolbar_webview = {
            let logical = window
                .inner_size()
                .to_logical::<f64>(window.scale_factor());
            let width = logical.width.max(1.0);

            let toolbar_bounds = wry::Rect {
                position: wry::dpi::LogicalPosition::new(0.0, 0.0).into(),
                size: wry::dpi::LogicalSize::new(width, TOOLBAR_HEIGHT).into(),
            };

            toolbar_builder
                .with_bounds(toolbar_bounds)
                .build_as_child(&window)?
        };

        let shared_content = Self::build_content_slot_raw(
            &window,
            #[cfg(target_os = "linux")]
            &content_stack,
            &mut web_context,
            &proxy,
            &shield,
            &storage,
            &shared_lang,
            &secret_token,
            &shortcut_token,
            &shortcuts_script,
            config.incognito,
            &initial_url,
            None,
            0,
            true,
        )?;

        let tab_manager = TabManager::new(&initial_url);

        let instance = Self {
            window,
            proxy,
            toolbar_webview,
            shared_content,
            dedicated_webviews: HashMap::new(),
            #[cfg(target_os = "linux")]
            content_stack,
            next_slot_id: 1,
            tab_manager,
            shield,
            storage,
            decorations_enabled: config.decorations_visible,
            show_window_controls: config.window_controls_visible,
            show_tab_close_buttons: config.tab_close_visible,
            config,
            zoom_level: 1.0,
            is_fullscreen: false,
            is_content_fullscreen: false,
            current_language,
            shared_lang,
            secret_token,
            shortcut_token,
            shortcuts_script,
            web_context,
            pending_credential_prompt: None,
        };

        instance.sync_toolbar_state();

        Ok(instance)
    }

    pub fn authorize_and_parse_content_ipc(
        msg: &str,
        is_internal: bool,
        secret_token: &str,
    ) -> Option<BrowserEvent> {
        Self::authorize_and_parse_content_ipc_with_tokens(msg, is_internal, secret_token, None)
    }

    pub fn authorize_and_parse_content_ipc_with_tokens(
        msg: &str,
        is_internal: bool,
        secret_token: &str,
        shortcut_token: Option<&str>,
    ) -> Option<BrowserEvent> {
        #[derive(serde::Deserialize)]
        struct ContentIpc {
            action: String,
            url: Option<String>,
            target: Option<String>,
            id: Option<i64>,
            index: Option<usize>,
            token: Option<String>,
            domain: Option<String>,
            username: Option<String>,
            password: Option<String>,
            include_subdomains: Option<bool>,
        }
        let payload = serde_json::from_str::<ContentIpc>(msg).ok()?;
        let has_valid_token = payload.token.as_deref() == Some(secret_token);
        let has_shortcut_token = shortcut_token.is_some_and(|st| payload.token.as_deref() == Some(st));
        let has_tier3_token = has_valid_token || has_shortcut_token;

        match payload.action.as_str() {
            // --- Tier 1: Privileged Admin Actions (Require BOTH is_internal == true AND has_valid_token == true) ---
            "clear_history" => {
                if !is_internal || !has_valid_token {
                    warn!("Security: rejected unauthorized clear_history (is_internal: {}, has_token: {})", is_internal, has_valid_token);
                    return None;
                }
                Some(BrowserEvent::ClearHistory)
            }
            "delete_bookmark" => {
                if !is_internal || !has_valid_token {
                    warn!("Security: rejected unauthorized delete_bookmark (is_internal: {}, has_token: {})", is_internal, has_valid_token);
                    return None;
                }
                payload.id.map(BrowserEvent::DeleteBookmark)
            }
            "delete_credential" => {
                if !is_internal || !has_valid_token {
                    warn!("Security: rejected unauthorized delete_credential (is_internal: {}, has_token: {})", is_internal, has_valid_token);
                    return None;
                }
                payload.id.map(BrowserEvent::DeleteCredential)
            }
            "save_credential" => {
                if !has_tier3_token {
                    warn!("Security: rejected unauthorized save_credential");
                    return None;
                }
                let domain = payload.domain?;
                let username = payload.username?;
                let password = payload.password?;
                Some(BrowserEvent::SaveCredential {
                    domain,
                    username,
                    password,
                    include_subdomains: payload.include_subdomains.unwrap_or(true),
                })
            }
            "request_autofill" => {
                if !has_tier3_token {
                    warn!("Security: rejected unauthenticated request_autofill IPC");
                    return None;
                }
                let url = payload.url?;
                Some(BrowserEvent::RequestAutofill { slot_id: 0, url })
            }
            "offer_save_credential" => {
                if !has_tier3_token {
                    warn!("Security: rejected unauthenticated offer_save_credential IPC");
                    return None;
                }
                let domain = payload.domain?;
                let username = payload.username.unwrap_or_default();
                let password = payload.password?;
                Some(BrowserEvent::OfferSaveCredential {
                    domain,
                    username,
                    password,
                })
            }
            "dismiss_save_credential" => {
                if !has_tier3_token {
                    return None;
                }
                Some(BrowserEvent::DismissSaveCredential)
            }
            "import_data" => {
                if !is_internal || !has_valid_token {
                    warn!("Security: rejected unauthorized import_data (is_internal: {}, has_token: {})", is_internal, has_valid_token);
                    return None;
                }
                let target = payload.target.unwrap_or_else(|| "google-chrome".to_string());
                Some(BrowserEvent::ImportData(target))
            }
            "google_login" => {
                if !is_internal || !has_valid_token {
                    warn!("Security: rejected unauthorized google_login (is_internal: {}, has_token: {})", is_internal, has_valid_token);
                    return None;
                }
                Some(BrowserEvent::OpenGoogleLogin)
            }
            "toggle_window_controls" => {
                if !is_internal || !has_valid_token {
                    warn!("Security: rejected toggle_window_controls (is_internal: {}, has_token: {})", is_internal, has_valid_token);
                    return None;
                }
                Some(BrowserEvent::ToggleWindowControls)
            }
            "toggle_tab_close" => {
                if !is_internal || !has_valid_token {
                    warn!("Security: rejected toggle_tab_close (is_internal: {}, has_token: {})", is_internal, has_valid_token);
                    return None;
                }
                Some(BrowserEvent::ToggleTabCloseButtons)
            }
            "toggle_decorations" => {
                if !is_internal || !has_valid_token {
                    warn!("Security: rejected toggle_decorations (is_internal: {}, has_token: {})", is_internal, has_valid_token);
                    return None;
                }
                Some(BrowserEvent::ToggleDecorations)
            }
            "set_language" => {
                if !is_internal || !has_valid_token {
                    warn!("Security: rejected set_language (is_internal: {}, has_token: {})", is_internal, has_valid_token);
                    return None;
                }
                payload.target.map(BrowserEvent::SetLanguage)
            }
            "minimize_window" => {
                if !is_internal || !has_valid_token { return None; }
                Some(BrowserEvent::MinimizeWindow)
            }
            "maximize_window" => {
                if !is_internal || !has_valid_token { return None; }
                Some(BrowserEvent::MaximizeWindow)
            }
            "close_window" => {
                if !is_internal || !has_valid_token { return None; }
                Some(BrowserEvent::CloseWindow)
            }

            // --- Tier 2: Navigation (Allowlist for external callers; internal callers with secret token may also target golek://) ---
            "navigate" => {
                let url = payload.url?;
                let trimmed = url.trim();
                let trimmed_lower = trimmed.to_ascii_lowercase();
                if is_internal && has_valid_token {
                    if trimmed_lower.starts_with("golek://")
                        || trimmed_lower.starts_with("http://")
                        || trimmed_lower.starts_with("https://")
                    {
                        return Some(BrowserEvent::Navigate(url));
                    }
                    warn!("Security: blocked disallowed scheme navigation '{}' even from internal caller", url);
                    return None;
                }
                if !Self::is_allowed_external_url(trimmed) {
                    warn!("Security: blocked privileged or disallowed navigation to {} from unauthenticated/external origin", url);
                    return None;
                }
                Some(BrowserEvent::Navigate(url))
            }

            // --- Tier 3: Browser UI Actions & Keyboard Shortcuts (Require valid session or shortcut token) ---
            "open_history" => {
                if !has_tier3_token {
                    warn!("Security: rejected unauthenticated open_history IPC");
                    return None;
                }
                Some(BrowserEvent::Navigate("golek://history".into()))
            }
            "open_bookmarks" => {
                if !has_tier3_token {
                    warn!("Security: rejected unauthenticated open_bookmarks IPC");
                    return None;
                }
                Some(BrowserEvent::Navigate("golek://bookmarks".into()))
            }
            "open_downloads" => {
                if !has_tier3_token {
                    warn!("Security: rejected unauthenticated open_downloads IPC");
                    return None;
                }
                Some(BrowserEvent::Navigate("golek://downloads".into()))
            }
            "new_tab" => {
                if !has_tier3_token {
                    warn!("Security: rejected unauthenticated new_tab IPC");
                    return None;
                }
                if let Some(url) = payload.url {
                    let trimmed = url.trim();
                    if !trimmed.is_empty() {
                        let trimmed_lower = trimmed.to_ascii_lowercase();
                        if is_internal && has_valid_token {
                            if trimmed_lower.starts_with("golek://")
                                || trimmed_lower.starts_with("http://")
                                || trimmed_lower.starts_with("https://")
                            {
                                return Some(BrowserEvent::NewTab(url));
                            }
                            warn!("Security: blocked disallowed scheme new_tab '{}' even from internal caller", url);
                            return None;
                        }
                        if !Self::is_allowed_external_url(trimmed) {
                            warn!("Security: blocked privileged or disallowed new_tab to {} from unauthenticated/external origin", url);
                            return None;
                        }
                        return Some(BrowserEvent::NewTab(url));
                    }
                }
                Some(BrowserEvent::NewTab("golek://newtab".into()))
            }
            "close_tab" => {
                if !has_tier3_token {
                    warn!("Security: rejected unauthenticated close_tab IPC");
                    return None;
                }
                let id = payload.id.and_then(|v| usize::try_from(v).ok()).unwrap_or(0);
                Some(BrowserEvent::CloseTab(id))
            }
            "reload" => {
                if !has_tier3_token {
                    warn!("Security: rejected unauthenticated reload IPC");
                    return None;
                }
                Some(BrowserEvent::Reload)
            }
            "zoom_in" => {
                if !has_tier3_token {
                    warn!("Security: rejected unauthenticated zoom_in IPC");
                    return None;
                }
                Some(BrowserEvent::ZoomIn)
            }
            "zoom_out" => {
                if !has_tier3_token {
                    warn!("Security: rejected unauthenticated zoom_out IPC");
                    return None;
                }
                Some(BrowserEvent::ZoomOut)
            }
            "zoom_reset" => {
                if !has_tier3_token {
                    warn!("Security: rejected unauthenticated zoom_reset IPC");
                    return None;
                }
                Some(BrowserEvent::ZoomReset)
            }
            "toggle_fullscreen" => {
                if !has_tier3_token {
                    warn!("Security: rejected unauthenticated toggle_fullscreen IPC");
                    return None;
                }
                Some(BrowserEvent::ToggleFullscreen)
            }
            "next_tab" => {
                if !has_tier3_token {
                    warn!("Security: rejected unauthenticated next_tab IPC");
                    return None;
                }
                Some(BrowserEvent::NextTab)
            }
            "prev_tab" => {
                if !has_tier3_token {
                    warn!("Security: rejected unauthenticated prev_tab IPC");
                    return None;
                }
                Some(BrowserEvent::PrevTab)
            }
            "switch_tab_index" => {
                if !has_tier3_token {
                    warn!("Security: rejected unauthenticated switch_tab_index IPC");
                    return None;
                }
                payload.index.map(BrowserEvent::SwitchTabIndex)
            }
            "reopen_closed_tab" => {
                if !has_tier3_token {
                    warn!("Security: rejected unauthenticated reopen_closed_tab IPC");
                    return None;
                }
                Some(BrowserEvent::ReopenClosedTab)
            }
            "open_gemini" => {
                if !has_tier3_token {
                    warn!("Security: rejected unauthenticated open_gemini IPC");
                    return None;
                }
                Some(BrowserEvent::OpenGemini)
            }
            _ => None,
        }
    }

    pub fn dispatch_content_ipc_str(
        msg: &str,
        proxy: &EventLoopProxy<BrowserEvent>,
        is_internal: bool,
        secret_token: &str,
    ) {
        if let Some(event) = Self::authorize_and_parse_content_ipc(msg, is_internal, secret_token) {
            let _ = proxy.send_event(event);
        }
    }

    pub fn dispatch_content_ipc_str_with_shortcut(
        msg: &str,
        proxy: &EventLoopProxy<BrowserEvent>,
        is_internal: bool,
        secret_token: &str,
        shortcut_token: &str,
    ) {
        if let Some(event) = Self::authorize_and_parse_content_ipc_with_tokens(
            msg,
            is_internal,
            secret_token,
            Some(shortcut_token),
        ) {
            let _ = proxy.send_event(event);
        }
    }

    pub fn handle_event(&mut self, event: BrowserEvent) {
        match event {
            BrowserEvent::Navigate(raw_url) => {
                let resolved = Self::resolve_url(&raw_url);
                info!("Navigating to: {}", resolved);
                if let Some(tab) = self.tab_manager.active_tab_mut() {
                    tab.restoring_history = false;
                    tab.url = resolved.clone();
                }
                self.load_content_url(&resolved);
                self.sync_toolbar_state();
            }
            BrowserEvent::PageLoaded(url) => {
                info!("Page loaded: {}", url);
                let active_id = self.tab_manager.active_id();
                if !self.dedicated_webviews.contains_key(&active_id) {
                    if let Some(tab) = self.tab_manager.active_tab_mut() {
                        tab.record_navigation(&url);
                        if let Err(e) = self.storage.record_history(&url, &tab.title) {
                            warn!("Failed to record history for {}: {}", url, e);
                        }
                    }
                }

                let cosmetic_script = {
                    let s = self.shield.lock().unwrap_or_else(|e| e.into_inner());
                    s.generate_cosmetic_script(&url)
                };
                if let Some(script) = cosmetic_script {
                    let _ = self.shared_content.webview.evaluate_script(&script);
                }

                self.reapply_pending_credential_prompt(&url, None);
                self.offer_autofill_for_slot(&self.shared_content, &url);
                self.sync_toolbar_state();
            }
            BrowserEvent::TabPageLoaded(tab_id, url) => {
                info!("Background/dedicated tab {} page loaded: {}", tab_id, url);
                let (can_back, can_fwd) = {
                    let slot = self.slot_for_tab(tab_id);
                    (
                        slot.webview.can_go_back().unwrap_or(false),
                        slot.webview.can_go_forward().unwrap_or(false),
                    )
                };
                if let Some(tab) = self.tab_manager.tab_by_id_mut(tab_id) {
                    tab.record_navigation(&url);
                    tab.can_go_back = can_back;
                    tab.can_go_forward = can_fwd;
                    if let Err(e) = self.storage.record_history(&url, &tab.title) {
                        warn!("Failed to record history for {}: {}", url, e);
                    }
                }

                let cosmetic_script = {
                    let s = self.shield.lock().unwrap_or_else(|e| e.into_inner());
                    s.generate_cosmetic_script(&url)
                };
                if let Some(script) = cosmetic_script {
                    let _ = self.slot_for_tab(tab_id).webview.evaluate_script(&script);
                }

                self.reapply_pending_credential_prompt(&url, Some(tab_id));
                self.offer_autofill_for_slot(self.slot_for_tab(tab_id), &url);
                self.sync_toolbar_state();
            }
            BrowserEvent::TitleChanged(title) => {
                let active_id = self.tab_manager.active_id();
                if !self.dedicated_webviews.contains_key(&active_id) {
                    if let Some(tab) = self.tab_manager.active_tab_mut() {
                        tab.title = title.clone();
                        let url = tab.url.clone();
                        if let Err(e) = self.storage.update_history_title(&url, &title) {
                            warn!("Failed to update history title for {}: {}", url, e);
                        }
                    }
                    let _ = self.window.set_title(&format!("{} - Golek", title));
                    self.sync_toolbar_state();
                }
            }
            BrowserEvent::TabTitleChanged(tab_id, title) => {
                if let Some(tab) = self.tab_manager.tab_by_id_mut(tab_id) {
                    tab.title = title.clone();
                    let url = tab.url.clone();
                    if let Err(e) = self.storage.update_history_title(&url, &title) {
                        warn!("Failed to update history title for {}: {}", url, e);
                    }
                }
                if tab_id == self.tab_manager.active_id() {
                    let _ = self.window.set_title(&format!("{} - Golek", title));
                }
                self.sync_toolbar_state();
            }
            BrowserEvent::ToggleKeepAlive(tab_id) => {
                let Some(now_keep_alive) = self.tab_manager.toggle_keep_alive(tab_id) else {
                    return;
                };
                if now_keep_alive {
                    if !self.dedicated_webviews.contains_key(&tab_id) {
                        if tab_id == self.tab_manager.active_id() {
                            // Promote the active shared WebView seamlessly without reloading the playing media
                            match self.spawn_content_slot("golek://newtab", None, false) {
                                Ok(fresh_shared) => {
                                    let old_shared = std::mem::replace(&mut self.shared_content, fresh_shared);
                                    *old_shared.owner_tab_id.lock().unwrap_or_else(|e| e.into_inner()) = Some(tab_id);
                                    self.dedicated_webviews.insert(tab_id, old_shared);
                                    self.show_active_webview();
                                    info!("Promoted active tab {} to dedicated background WebView (zero reload).", tab_id);
                                }
                                Err(e) => {
                                    warn!("Failed to create fresh shared WebView when promoting tab {}: {}", tab_id, e);
                                    let _ = self.tab_manager.toggle_keep_alive(tab_id);
                                }
                            }
                        } else if let Some(tab_url) = self.tab_manager.tab_by_id(tab_id).map(|t| t.url.clone()) {
                            match self.spawn_content_slot(&tab_url, Some(tab_id), false) {
                                Ok(slot) => {
                                    self.dedicated_webviews.insert(tab_id, slot);
                                    info!("Created dedicated background WebView for inactive tab {}.", tab_id);
                                }
                                Err(e) => {
                                    warn!("Failed to create dedicated WebView for tab {}: {}", tab_id, e);
                                    let _ = self.tab_manager.toggle_keep_alive(tab_id);
                                }
                            }
                        }
                    }
                } else if tab_id == self.tab_manager.active_id() {
                    if let Some(slot) = self.dedicated_webviews.remove(&tab_id) {
                        // Demote active dedicated WebView back to shared seamlessly without reloading
                        *slot.owner_tab_id.lock().unwrap_or_else(|e| e.into_inner()) = None;
                        let old_shared = std::mem::replace(&mut self.shared_content, slot);
                        #[cfg(target_os = "linux")]
                        {
                            if let Some(child) = self.content_stack.child_by_name(&old_shared.stack_name) {
                                self.content_stack.remove(&child);
                            }
                        }
                        drop(old_shared);
                        self.show_active_webview();
                        info!("Demoted active tab {} back to shared WebView.", tab_id);
                    }
                } else {
                    self.drop_dedicated_slot(tab_id);
                    info!("Released dedicated background WebView for tab {}.", tab_id);
                }
                self.sync_toolbar_state();
            }
            BrowserEvent::GoBack => {
                let active_id = self.tab_manager.active_id();
                if let Some(slot) = self.dedicated_webviews.get(&active_id) {
                    let _ = slot.webview.go_back();
                } else if let Some(target_url) = self.tab_manager.active_tab_mut().and_then(|t| t.step_back()) {
                    Self::load_slot_url(&self.shared_content, &target_url);
                    self.sync_toolbar_state();
                }
            }
            BrowserEvent::GoForward => {
                let active_id = self.tab_manager.active_id();
                if let Some(slot) = self.dedicated_webviews.get(&active_id) {
                    let _ = slot.webview.go_forward();
                } else if let Some(target_url) = self.tab_manager.active_tab_mut().and_then(|t| t.step_forward()) {
                    Self::load_slot_url(&self.shared_content, &target_url);
                    self.sync_toolbar_state();
                }
            }
            BrowserEvent::Reload => {
                let _ = self.active_slot().webview.reload();
            }
            BrowserEvent::NewTab(url) => {
                let resolved = Self::resolve_url(&url);
                let new_id = self.tab_manager.new_tab(&resolved);
                self.activate_tab_view(new_id);
                self.sync_toolbar_state();
            }
            BrowserEvent::CloseTab(id) => {
                let target_id = if id == 0 {
                    self.tab_manager.active_id()
                } else {
                    id
                };
                let prev_active_id = self.tab_manager.active_id();
                let was_active = target_id == prev_active_id;
                if let Some(new_active_id) = self.tab_manager.close_tab(target_id) {
                    self.cleanup_removed_dedicated_tabs();
                    if was_active {
                        self.activate_tab_view(new_active_id);
                    }
                }
                self.sync_toolbar_state();
            }
            BrowserEvent::SwitchTab(id) => {
                if id == self.tab_manager.active_id() {
                    return;
                }
                if self.tab_manager.switch_tab(id) {
                    self.activate_tab_view(id);
                    if let Some(title) = self.tab_manager.active_tab().map(|t| t.title.clone()) {
                        let _ = self.window.set_title(&format!("{} - Golek", title));
                    }
                }
                self.sync_toolbar_state();
            }
            BrowserEvent::ToggleShield(enabled_opt) => {
                let mut s = self.shield.lock().unwrap_or_else(|e| e.into_inner());
                let new_state = enabled_opt.unwrap_or(!s.is_enabled());
                s.set_enabled(new_state);
                info!("Golek Shields toggled to: {}", new_state);
                drop(s);
                self.sync_toolbar_state();
            }
            BrowserEvent::ToggleBookmark => {
                if let Some(tab) = self.tab_manager.active_tab() {
                    let url = tab.url.clone();
                    let title = tab.title.clone();
                    if let Ok(is_bookmarked) = self.storage.is_bookmarked(&url) {
                        if is_bookmarked {
                            if let Err(e) = self.storage.delete_bookmark_by_url(&url) {
                                warn!("Failed to delete bookmark by url {}: {}", url, e);
                            }
                        } else {
                            if let Err(e) = self.storage.add_bookmark(&title, &url, None) {
                                warn!("Failed to add bookmark {}: {}", url, e);
                            }
                        }
                    }
                }
                self.sync_toolbar_state();
            }
            BrowserEvent::ClearHistory => {
                if let Err(e) = self.storage.clear_history() {
                    warn!("Failed to clear history database: {}", e);
                }
                let _ = self.shared_content.webview.clear_all_browsing_data();
                for slot in self.dedicated_webviews.values() {
                    let _ = slot.webview.clear_all_browsing_data();
                }
                self.tab_manager.clear_closed_tabs();
                info!("Cleared browsing data, history, and closed tabs cache.");
                self.sync_toolbar_state();
            }
            BrowserEvent::DeleteBookmark(id) => {
                if let Err(e) = self.storage.delete_bookmark(id) {
                    warn!("Failed to delete bookmark id {}: {}", id, e);
                }
                self.sync_toolbar_state();
            }
            BrowserEvent::ZoomIn => {
                self.zoom_level = (self.zoom_level + 0.1).min(3.0);
                let _ = self.active_slot().webview.zoom(self.zoom_level);
                info!("Zoom level changed to: {:.1}x", self.zoom_level);
            }
            BrowserEvent::ZoomOut => {
                self.zoom_level = (self.zoom_level - 0.1).max(0.3);
                let _ = self.active_slot().webview.zoom(self.zoom_level);
                info!("Zoom level changed to: {:.1}x", self.zoom_level);
            }
            BrowserEvent::ZoomReset => {
                self.zoom_level = 1.0;
                let _ = self.active_slot().webview.zoom(1.0);
                info!("Zoom level reset to 1.0x");
            }
            BrowserEvent::DownloadStarted(url, path) => {
                info!("Download started for: {} -> {:?}", url, path);
            }
            BrowserEvent::DownloadCompleted(url, path_opt, success) => {
                let filename = path_opt.as_ref()
                    .and_then(|f| f.file_name())
                    .and_then(|f| f.to_str())
                    .unwrap_or("file");
                let path_str = path_opt.as_ref()
                    .map(|f| f.to_string_lossy().to_string())
                    .unwrap_or_default();
                let status = if success { "completed" } else { "failed" };
                if let Err(e) = self.storage.record_download_with_status(filename, &url, &path_str, status) {
                    warn!("Failed to record download in storage: {}", e);
                }
                if success {
                    info!("Download completed successfully: {}", path_str);
                } else {
                    warn!("Download failed for URL: {}", url);
                }
            }
            BrowserEvent::RulesUpdated => {
                if let Ok(updater) = crate::shield::updater::FilterUpdater::new() {
                    if let Ok(local_rules) = updater.load_local_rules() {
                        if !local_rules.is_empty() {
                            self.shield.lock().unwrap_or_else(|e| e.into_inner()).load_rules(local_rules.lines());
                            info!("Shield engine updated with fresh EasyList/EasyPrivacy rules.");
                        }
                    }
                }
            }
            BrowserEvent::ToggleDecorations => {
                self.decorations_enabled = !self.decorations_enabled;
                self.config.decorations_visible = self.decorations_enabled;
                if !self.config.incognito {
                    let _ = self.config.save();
                }
                self.window.set_decorations(self.decorations_enabled);
                info!("Window decorations toggled to: {}", self.decorations_enabled);
                self.sync_toolbar_state();
            }
            BrowserEvent::MinimizeWindow => {
                self.window.set_minimized(true);
            }
            BrowserEvent::MaximizeWindow => {
                let is_max = !self.window.is_maximized();
                self.window.set_maximized(is_max);
                self.update_webview_bounds();
                self.sync_toolbar_state();
            }
            BrowserEvent::CloseWindow => {
                if !self.config.incognito {
                    let _ = self.config.save();
                }
                std::process::exit(0);
            }
            BrowserEvent::DragWindow => {
                let _ = self.window.drag_window();
            }
            BrowserEvent::ToggleFullscreen => {
                self.is_fullscreen = !self.is_fullscreen;
                self.apply_fullscreen_state();
                info!("Fullscreen toggled to: {}", self.is_fullscreen);
            }
            BrowserEvent::SetContentFullscreen(_enabled) => {
                self.sync_content_fullscreen_from_active_webview();
                info!("Content fullscreen synced to: {}", self.is_content_fullscreen);
            }
            BrowserEvent::OpenMenu => {
                #[cfg(target_os = "linux")]
                {
                    let lang = self.current_language;
                    let menu = gtk::Menu::new();

                    let item_newtab = gtk::MenuItem::with_label(lang.new_tab());
                    let proxy_c = self.proxy.clone();
                    item_newtab.connect_activate(move |_| {
                        let _ = proxy_c.send_event(BrowserEvent::NewTab("golek://newtab".into()));
                    });
                    menu.append(&item_newtab);

                    let item_reopen = gtk::MenuItem::with_label(lang.reopen_closed_tab());
                    let proxy_c = self.proxy.clone();
                    item_reopen.connect_activate(move |_| {
                        let _ = proxy_c.send_event(BrowserEvent::ReopenClosedTab);
                    });
                    menu.append(&item_reopen);

                    let item_history = gtk::MenuItem::with_label(lang.history());
                    let proxy_c = self.proxy.clone();
                    item_history.connect_activate(move |_| {
                        let _ = proxy_c.send_event(BrowserEvent::Navigate("golek://history".into()));
                    });
                    menu.append(&item_history);

                    let item_bookmarks = gtk::MenuItem::with_label(lang.bookmarks());
                    let proxy_c = self.proxy.clone();
                    item_bookmarks.connect_activate(move |_| {
                        let _ = proxy_c.send_event(BrowserEvent::Navigate("golek://bookmarks".into()));
                    });
                    menu.append(&item_bookmarks);

                    let item_downloads = gtk::MenuItem::with_label(lang.downloads());
                    let proxy_c = self.proxy.clone();
                    item_downloads.connect_activate(move |_| {
                        let _ = proxy_c.send_event(BrowserEvent::Navigate("golek://downloads".into()));
                    });
                    menu.append(&item_downloads);

                    let item_passwords = gtk::MenuItem::with_label(lang.passwords());
                    let proxy_c = self.proxy.clone();
                    item_passwords.connect_activate(move |_| {
                        let _ = proxy_c.send_event(BrowserEvent::Navigate("golek://passwords".into()));
                    });
                    menu.append(&item_passwords);

                    menu.append(&gtk::SeparatorMenuItem::new());

                    let item_import = gtk::MenuItem::with_label(lang.import_data());
                    let proxy_c = self.proxy.clone();
                    item_import.connect_activate(move |_| {
                        let _ = proxy_c.send_event(BrowserEvent::Navigate("golek://settings".into()));
                    });
                    menu.append(&item_import);

                    let item_google = gtk::MenuItem::with_label(lang.google_login());
                    let proxy_c = self.proxy.clone();
                    item_google.connect_activate(move |_| {
                        let _ = proxy_c.send_event(BrowserEvent::OpenGoogleLogin);
                    });
                    menu.append(&item_google);

                    let item_gemini = gtk::MenuItem::with_label(lang.gemini_ai());
                    let proxy_c = self.proxy.clone();
                    item_gemini.connect_activate(move |_| {
                        let _ = proxy_c.send_event(BrowserEvent::OpenGemini);
                    });
                    menu.append(&item_gemini);

                    menu.append(&gtk::SeparatorMenuItem::new());

                    let item_win_controls = gtk::CheckMenuItem::with_label(lang.toggle_window_controls());
                    item_win_controls.set_active(self.show_window_controls);
                    let proxy_c = self.proxy.clone();
                    item_win_controls.connect_toggled(move |_| {
                        let _ = proxy_c.send_event(BrowserEvent::ToggleWindowControls);
                    });
                    menu.append(&item_win_controls);

                    let item_tab_close = gtk::CheckMenuItem::with_label(lang.toggle_tab_close_btn());
                    item_tab_close.set_active(self.show_tab_close_buttons);
                    let proxy_c = self.proxy.clone();
                    item_tab_close.connect_toggled(move |_| {
                        let _ = proxy_c.send_event(BrowserEvent::ToggleTabCloseButtons);
                    });
                    menu.append(&item_tab_close);

                    let item_decor = gtk::CheckMenuItem::with_label(lang.toggle_system_titlebar());
                    item_decor.set_active(self.decorations_enabled);
                    let proxy_c = self.proxy.clone();
                    item_decor.connect_toggled(move |_| {
                        let _ = proxy_c.send_event(BrowserEvent::ToggleDecorations);
                    });
                    menu.append(&item_decor);

                    menu.append(&gtk::SeparatorMenuItem::new());

                    let lang_submenu = gtk::Menu::new();
                    for candidate in [
                        crate::i18n::Language::English,
                        crate::i18n::Language::Indonesian,
                        crate::i18n::Language::Javanese,
                    ] {
                        let label = if candidate == lang {
                            format!("✓ {}", candidate.display_name())
                        } else {
                            format!("   {}", candidate.display_name())
                        };
                        let sub_item = gtk::MenuItem::with_label(&label);
                        let proxy_c = self.proxy.clone();
                        let code = candidate.code();
                        sub_item.connect_activate(move |_| {
                            let _ = proxy_c.send_event(BrowserEvent::SetLanguage(code.into()));
                        });
                        lang_submenu.append(&sub_item);
                    }
                    let item_lang = gtk::MenuItem::with_label(lang.language_menu());
                    item_lang.set_submenu(Some(&lang_submenu));
                    menu.append(&item_lang);

                    let item_settings = gtk::MenuItem::with_label(lang.settings());
                    let proxy_c = self.proxy.clone();
                    item_settings.connect_activate(move |_| {
                        let _ = proxy_c.send_event(BrowserEvent::Navigate("golek://settings".into()));
                    });
                    menu.append(&item_settings);

                    menu.append(&gtk::SeparatorMenuItem::new());

                    let item_exit = gtk::MenuItem::with_label(lang.exit_browser());
                    let proxy_c = self.proxy.clone();
                    item_exit.connect_activate(move |_| {
                        let _ = proxy_c.send_event(BrowserEvent::CloseWindow);
                    });
                    menu.append(&item_exit);

                    let gtk_win = self.window.gtk_window();
                    menu.show_all();
                    menu.popup_at_widget(gtk_win.upcast_ref::<gtk::Widget>(), gtk::gdk::Gravity::NorthEast, gtk::gdk::Gravity::NorthEast, None);
                }
                #[cfg(target_os = "windows")]
                {
                    let lang = self.current_language;
                    let menu = Menu::new();
                    let _ = menu.append(&MenuItem::with_id("new_tab", lang.new_tab(), true, None));
                    let _ = menu.append(&MenuItem::with_id("reopen_closed_tab", lang.reopen_closed_tab(), true, None));
                    let _ = menu.append(&MenuItem::with_id("history", lang.history(), true, None));
                    let _ = menu.append(&MenuItem::with_id("bookmarks", lang.bookmarks(), true, None));
                    let _ = menu.append(&MenuItem::with_id("downloads", lang.downloads(), true, None));
                    let _ = menu.append(&MenuItem::with_id("passwords", lang.passwords(), true, None));
                    let _ = menu.append(&PredefinedMenuItem::separator());
                    let _ = menu.append(&MenuItem::with_id("import", lang.import_data(), true, None));
                    let _ = menu.append(&MenuItem::with_id("google_login", lang.google_login(), true, None));
                    let _ = menu.append(&MenuItem::with_id("gemini", lang.gemini_ai(), true, None));
                    let _ = menu.append(&PredefinedMenuItem::separator());
                    let _ = menu.append(&CheckMenuItem::with_id("toggle_window_controls", lang.toggle_window_controls(), true, self.show_window_controls, None));
                    let _ = menu.append(&CheckMenuItem::with_id("toggle_tab_close", lang.toggle_tab_close_btn(), true, self.show_tab_close_buttons, None));
                    let _ = menu.append(&CheckMenuItem::with_id("toggle_decorations", lang.toggle_system_titlebar(), true, self.decorations_enabled, None));
                    let _ = menu.append(&PredefinedMenuItem::separator());

                    let lang_submenu = Submenu::new(lang.language_menu(), true);
                    for candidate in [
                        crate::i18n::Language::English,
                        crate::i18n::Language::Indonesian,
                        crate::i18n::Language::Javanese,
                    ] {
                        let _ = lang_submenu.append(&CheckMenuItem::with_id(
                            format!("lang:{}", candidate.code()),
                            candidate.display_name(),
                            true,
                            candidate == lang,
                            None,
                        ));
                    }
                    let _ = menu.append(&lang_submenu);
                    let _ = menu.append(&MenuItem::with_id("settings", lang.settings(), true, None));
                    let _ = menu.append(&PredefinedMenuItem::separator());
                    let _ = menu.append(&MenuItem::with_id("exit", lang.exit_browser(), true, None));

                    let hwnd = self.window.hwnd();
                    // SAFETY: hwnd is a valid Win32 window handle owned by self.window on the main UI thread.
                    // We detach the subclass immediately after the synchronous popup closes so it never holds a dangling Menu pointer.
                    unsafe {
                        menu.attach_menu_subclass_for_hwnd(hwnd);
                        let _ = menu.show_context_menu_for_hwnd(hwnd, None);
                        menu.detach_menu_subclass_from_hwnd(hwnd);
                    }
                }
            }
            BrowserEvent::OpenTabContextMenu(tab_id, _coords) => {
                #[cfg(target_os = "linux")]
                {
                    let lang = self.current_language;
                    let menu = gtk::Menu::new();

                    let item_newtab = gtk::MenuItem::with_label(lang.new_tab());
                    let proxy_c = self.proxy.clone();
                    item_newtab.connect_activate(move |_| {
                        let _ = proxy_c.send_event(BrowserEvent::NewTab("golek://newtab".into()));
                    });
                    menu.append(&item_newtab);

                    let item_reload = gtk::MenuItem::with_label(lang.reload());
                    let proxy_c = self.proxy.clone();
                    item_reload.connect_activate(move |_| {
                        let _ = proxy_c.send_event(BrowserEvent::Reload);
                    });
                    menu.append(&item_reload);

                    let item_dup = gtk::MenuItem::with_label(lang.duplicate_tab());
                    let proxy_c = self.proxy.clone();
                    item_dup.connect_activate(move |_| {
                        let _ = proxy_c.send_event(BrowserEvent::DuplicateTab(tab_id));
                    });
                    menu.append(&item_dup);

                    let is_pinned = self.tab_manager.tabs().iter().find(|t| t.id == tab_id).map(|t| t.is_pinned).unwrap_or(false);
                    let pin_label = if is_pinned { lang.unpin_tab() } else { lang.pin_tab() };
                    let item_pin = gtk::MenuItem::with_label(pin_label);
                    let proxy_c = self.proxy.clone();
                    item_pin.connect_activate(move |_| {
                        let _ = proxy_c.send_event(BrowserEvent::PinTab(tab_id));
                    });
                    menu.append(&item_pin);

                    let is_keep_alive = self.tab_manager.tab_by_id(tab_id).map(|t| t.keep_alive).unwrap_or(false);
                    let item_keep_alive = gtk::CheckMenuItem::with_label(lang.keep_tab_in_background());
                    item_keep_alive.set_active(is_keep_alive);
                    let proxy_c = self.proxy.clone();
                    item_keep_alive.connect_toggled(move |_| {
                        let _ = proxy_c.send_event(BrowserEvent::ToggleKeepAlive(tab_id));
                    });
                    menu.append(&item_keep_alive);

                    let item_reopen = gtk::MenuItem::with_label(lang.reopen_closed_tab());
                    let proxy_c = self.proxy.clone();
                    item_reopen.connect_activate(move |_| {
                        let _ = proxy_c.send_event(BrowserEvent::ReopenClosedTab);
                    });
                    menu.append(&item_reopen);

                    menu.append(&gtk::SeparatorMenuItem::new());

                    let item_close = gtk::MenuItem::with_label(lang.close_tab());
                    let proxy_c = self.proxy.clone();
                    item_close.connect_activate(move |_| {
                        let _ = proxy_c.send_event(BrowserEvent::CloseTab(tab_id));
                    });
                    menu.append(&item_close);

                    let item_close_others = gtk::MenuItem::with_label(lang.close_other_tabs());
                    let proxy_c = self.proxy.clone();
                    item_close_others.connect_activate(move |_| {
                        let _ = proxy_c.send_event(BrowserEvent::CloseOtherTabs(tab_id));
                    });
                    menu.append(&item_close_others);

                    let item_close_right = gtk::MenuItem::with_label(lang.close_tabs_to_right());
                    let proxy_c = self.proxy.clone();
                    item_close_right.connect_activate(move |_| {
                        let _ = proxy_c.send_event(BrowserEvent::CloseTabsToRight(tab_id));
                    });
                    menu.append(&item_close_right);

                    menu.append(&gtk::SeparatorMenuItem::new());

                    let item_win_controls = gtk::CheckMenuItem::with_label(lang.toggle_window_controls());
                    item_win_controls.set_active(self.show_window_controls);
                    let proxy_c = self.proxy.clone();
                    item_win_controls.connect_toggled(move |_| {
                        let _ = proxy_c.send_event(BrowserEvent::ToggleWindowControls);
                    });
                    menu.append(&item_win_controls);

                    let item_tab_close = gtk::CheckMenuItem::with_label(lang.toggle_tab_close_btn());
                    item_tab_close.set_active(self.show_tab_close_buttons);
                    let proxy_c = self.proxy.clone();
                    item_tab_close.connect_toggled(move |_| {
                        let _ = proxy_c.send_event(BrowserEvent::ToggleTabCloseButtons);
                    });
                    menu.append(&item_tab_close);

                    let item_decor = gtk::CheckMenuItem::with_label(lang.toggle_system_titlebar());
                    item_decor.set_active(self.decorations_enabled);
                    let proxy_c = self.proxy.clone();
                    item_decor.connect_toggled(move |_| {
                        let _ = proxy_c.send_event(BrowserEvent::ToggleDecorations);
                    });
                    menu.append(&item_decor);

                    let gtk_win = self.window.gtk_window();
                    menu.show_all();
                    menu.popup_at_widget(gtk_win.upcast_ref::<gtk::Widget>(), gtk::gdk::Gravity::NorthWest, gtk::gdk::Gravity::NorthWest, None);
                }
                #[cfg(target_os = "windows")]
                {
                    let lang = self.current_language;
                    let menu = Menu::new();
                    let _ = menu.append(&MenuItem::with_id("new_tab", lang.new_tab(), true, None));
                    let _ = menu.append(&MenuItem::with_id("tab_reload", lang.reload(), true, None));
                    let _ = menu.append(&MenuItem::with_id(format!("tab_dup:{}", tab_id), lang.duplicate_tab(), true, None));
                    let is_pinned = self.tab_manager.tabs().iter().find(|t| t.id == tab_id).map(|t| t.is_pinned).unwrap_or(false);
                    let pin_label = if is_pinned { lang.unpin_tab() } else { lang.pin_tab() };
                    let _ = menu.append(&MenuItem::with_id(format!("tab_pin:{}", tab_id), pin_label, true, None));
                    let is_keep_alive = self.tab_manager.tab_by_id(tab_id).map(|t| t.keep_alive).unwrap_or(false);
                    let _ = menu.append(&CheckMenuItem::with_id(
                        format!("tab_keep_alive:{}", tab_id),
                        lang.keep_tab_in_background(),
                        true,
                        is_keep_alive,
                        None,
                    ));
                    let _ = menu.append(&MenuItem::with_id("reopen_closed_tab", lang.reopen_closed_tab(), true, None));
                    let _ = menu.append(&PredefinedMenuItem::separator());
                    let _ = menu.append(&MenuItem::with_id(format!("tab_close:{}", tab_id), lang.close_tab(), true, None));
                    let _ = menu.append(&MenuItem::with_id(format!("tab_close_others:{}", tab_id), lang.close_other_tabs(), true, None));
                    let _ = menu.append(&MenuItem::with_id(format!("tab_close_right:{}", tab_id), lang.close_tabs_to_right(), true, None));
                    let _ = menu.append(&PredefinedMenuItem::separator());
                    let _ = menu.append(&CheckMenuItem::with_id("toggle_window_controls", lang.toggle_window_controls(), true, self.show_window_controls, None));
                    let _ = menu.append(&CheckMenuItem::with_id("toggle_tab_close", lang.toggle_tab_close_btn(), true, self.show_tab_close_buttons, None));
                    let _ = menu.append(&CheckMenuItem::with_id("toggle_decorations", lang.toggle_system_titlebar(), true, self.decorations_enabled, None));

                    let hwnd = self.window.hwnd();
                    // SAFETY: hwnd is a valid Win32 window handle owned by self.window on the main UI thread.
                    unsafe {
                        menu.attach_menu_subclass_for_hwnd(hwnd);
                        let _ = menu.show_context_menu_for_hwnd(hwnd, None);
                        menu.detach_menu_subclass_from_hwnd(hwnd);
                    }
                }
            }
            BrowserEvent::OpenShieldMenu => {
                #[cfg(target_os = "linux")]
                {
                    let lang = self.current_language;
                    let menu = gtk::Menu::new();
                    let (enabled, count) = {
                        let s = self.shield.lock().unwrap_or_else(|e| e.into_inner());
                        (s.is_enabled(), s.get_blocked_count())
                    };

                    let item_status = gtk::CheckMenuItem::with_label(lang.shield_protection());
                    item_status.set_active(enabled);
                    let proxy_c = self.proxy.clone();
                    item_status.connect_toggled(move |item| {
                        let _ = proxy_c.send_event(BrowserEvent::ToggleShield(Some(item.is_active())));
                    });
                    menu.append(&item_status);

                    let count_label = lang.shield_blocked_count(count);
                    let item_count = gtk::MenuItem::with_label(&count_label);
                    item_count.set_sensitive(false);
                    menu.append(&item_count);

                    menu.append(&gtk::SeparatorMenuItem::new());

                    let item_settings = gtk::MenuItem::with_label(lang.open_shield_settings());
                    let proxy_c = self.proxy.clone();
                    item_settings.connect_activate(move |_| {
                        let _ = proxy_c.send_event(BrowserEvent::Navigate("golek://settings".into()));
                    });
                    menu.append(&item_settings);

                    let gtk_win = self.window.gtk_window();
                    menu.show_all();
                    menu.popup_at_widget(gtk_win.upcast_ref::<gtk::Widget>(), gtk::gdk::Gravity::NorthEast, gtk::gdk::Gravity::NorthEast, None);
                }
                #[cfg(target_os = "windows")]
                {
                    let lang = self.current_language;
                    let menu = Menu::new();
                    let (enabled, count) = {
                        let s = self.shield.lock().unwrap_or_else(|e| e.into_inner());
                        (s.is_enabled(), s.get_blocked_count())
                    };
                    let _ = menu.append(&CheckMenuItem::with_id("shield_toggle", lang.shield_protection(), true, enabled, None));
                    let _ = menu.append(&MenuItem::with_id("shield_count_readonly", lang.shield_blocked_count(count), false, None));
                    let _ = menu.append(&PredefinedMenuItem::separator());
                    let _ = menu.append(&MenuItem::with_id("settings", lang.open_shield_settings(), true, None));

                    let hwnd = self.window.hwnd();
                    // SAFETY: hwnd is a valid Win32 window handle owned by self.window on the main UI thread.
                    unsafe {
                        menu.attach_menu_subclass_for_hwnd(hwnd);
                        let _ = menu.show_context_menu_for_hwnd(hwnd, None);
                        menu.detach_menu_subclass_from_hwnd(hwnd);
                    }
                }
            }
            BrowserEvent::DuplicateTab(id) => {
                if let Some(new_id) = self.tab_manager.duplicate_tab(id) {
                    self.activate_tab_view(new_id);
                    self.sync_toolbar_state();
                }
            }
            BrowserEvent::PinTab(id) => {
                let _ = self.tab_manager.toggle_pin_tab(id);
                self.sync_toolbar_state();
            }
            BrowserEvent::CloseOtherTabs(id) => {
                let prev_active_id = self.tab_manager.active_id();
                self.tab_manager.close_other_tabs(id);
                self.cleanup_removed_dedicated_tabs();
                if prev_active_id != id {
                    self.activate_tab_view(id);
                }
                self.sync_toolbar_state();
            }
            BrowserEvent::ReorderTabs(from_id, to_id) => {
                self.tab_manager.reorder_tabs(from_id, to_id);
                self.sync_toolbar_state();
            }
            BrowserEvent::NextTab => {
                let new_active_id = self.tab_manager.next_tab();
                self.activate_tab_view(new_active_id);
                if let Some(title) = self.tab_manager.active_tab().map(|t| t.title.clone()) {
                    let _ = self.window.set_title(&format!("{} - Golek", title));
                }
                self.sync_toolbar_state();
            }
            BrowserEvent::PrevTab => {
                let new_active_id = self.tab_manager.prev_tab();
                self.activate_tab_view(new_active_id);
                if let Some(title) = self.tab_manager.active_tab().map(|t| t.title.clone()) {
                    let _ = self.window.set_title(&format!("{} - Golek", title));
                }
                self.sync_toolbar_state();
            }
            BrowserEvent::SwitchTabIndex(index) => {
                let prev_active_id = self.tab_manager.active_id();
                if let Some(new_active_id) = self.tab_manager.switch_to_index(index) {
                    if prev_active_id != new_active_id {
                        self.activate_tab_view(new_active_id);
                        if let Some(title) = self.tab_manager.active_tab().map(|t| t.title.clone()) {
                            let _ = self.window.set_title(&format!("{} - Golek", title));
                        }
                    }
                    self.sync_toolbar_state();
                }
            }
            BrowserEvent::ImportData(browser_id) => {
                info!("Starting background import from: {}", browser_id);
                let storage_clone = self.storage.clone();
                let proxy_clone = self.proxy.clone();
                let browser_id_clone = browser_id.clone();
                std::thread::spawn(move || {
                    let summary = crate::importer::BrowserImporter::import_from_browser(&browser_id_clone, &storage_clone);
                    let _ = proxy_clone.send_event(BrowserEvent::ImportFinished(summary));
                });
            }
            BrowserEvent::ImportFinished(summary) => {
                info!("Import finished: {} bookmarks, {} history items", summary.bookmarks_imported, summary.history_imported);
                let json = serde_json::to_string(&summary).unwrap_or_default();
                let script = format!("if (window.golekOnImportFinished) {{ window.golekOnImportFinished({}); }}", json);
                let _ = self.toolbar_webview.evaluate_script(&script);
                let active_slot = self.active_slot();
                let active_url = active_slot.active_url.lock().unwrap_or_else(|e| e.into_inner()).clone();
                if Self::is_internal_url(&active_url) {
                    let _ = active_slot.webview.evaluate_script(&script);
                }
                self.sync_toolbar_state();
            }
            BrowserEvent::SetLanguage(lang_code) => {
                self.current_language = crate::i18n::Language::from_code(&lang_code);
                *self.shared_lang.lock().unwrap_or_else(|e| e.into_inner()) = self.current_language;
                self.config.language = self.current_language.code().to_string();
                if !self.config.incognito {
                    let _ = self.config.save();
                }
                info!("Language changed to: {:?}", self.current_language);
                if let Some(tab_url) = self.tab_manager.active_tab().map(|t| t.url.clone()) {
                    if tab_url.to_ascii_lowercase().starts_with("golek://") {
                        self.load_content_url(&tab_url);
                    }
                }
                self.sync_toolbar_state();
            }
            BrowserEvent::OpenGemini => {
                let _ = self.handle_event(BrowserEvent::NewTab("https://gemini.google.com".into()));
            }
            BrowserEvent::SummarizePage => {
                let js = r#"
                    if (window.golekTriggerSummary) {
                        window.golekTriggerSummary();
                    }
                "#;
                let _ = self.toolbar_webview.evaluate_script(js);
            }
            BrowserEvent::OpenGoogleLogin => {
                let _ = self.handle_event(BrowserEvent::NewTab("https://accounts.google.com/".into()));
            }
            BrowserEvent::ToggleWindowControls => {
                self.show_window_controls = !self.show_window_controls;
                self.config.window_controls_visible = self.show_window_controls;
                if !self.config.incognito {
                    let _ = self.config.save();
                }
                info!("Toggled window caption controls to: {}", self.show_window_controls);
                self.sync_toolbar_state();
            }
            BrowserEvent::ToggleTabCloseButtons => {
                self.show_tab_close_buttons = !self.show_tab_close_buttons;
                self.config.tab_close_visible = self.show_tab_close_buttons;
                if !self.config.incognito {
                    let _ = self.config.save();
                }
                info!("Toggled tab close buttons to: {}", self.show_tab_close_buttons);
                self.sync_toolbar_state();
            }
            BrowserEvent::CloseTabsToRight(id) => {
                let prev_active_id = self.tab_manager.active_id();
                self.tab_manager.close_tabs_to_right(id);
                self.cleanup_removed_dedicated_tabs();
                let new_active_id = self.tab_manager.active_id();
                if prev_active_id != new_active_id {
                    self.activate_tab_view(new_active_id);
                }
                self.sync_toolbar_state();
            }
            BrowserEvent::ReopenClosedTab => {
                if let Some(new_id) = self.tab_manager.reopen_closed_tab() {
                    self.activate_tab_view(new_id);
                    self.sync_toolbar_state();
                }
            }
            BrowserEvent::SaveCredential {
                domain,
                username,
                password,
                include_subdomains,
            } => {
                self.pending_credential_prompt = None;
                if self.config.incognito {
                    info!("Incognito mode: skipped saving credential for {}", domain);
                    return;
                }
                let active_url = self
                    .tab_manager
                    .active_tab()
                    .map(|t| t.url.clone())
                    .unwrap_or_default();
                let is_internal_page = Self::is_internal_url(&active_url);
                let active_host = StorageEngine::normalize_credential_domain(&active_url);
                let req_domain = StorageEngine::normalize_credential_domain(&domain);
                let host_matches = is_internal_page
                    || (!active_host.is_empty()
                        && !req_domain.is_empty()
                        && (active_host == req_domain
                            || active_host.ends_with(&format!(".{}", req_domain))));
                if !host_matches {
                    warn!(
                        "Security: rejected save_credential for '{}' from active host '{}'",
                        req_domain, active_host
                    );
                    return;
                }
                if let Err(e) =
                    self.storage
                        .save_credential(&req_domain, &username, &password, include_subdomains)
                {
                    warn!("Failed to save credential for {}: {}", req_domain, e);
                } else {
                    info!(
                        "Saved credential for '{}' (subdomains: {})",
                        req_domain, include_subdomains
                    );
                }
            }
            BrowserEvent::DeleteCredential(id) => {
                if let Err(e) = self.storage.delete_credential(id) {
                    warn!("Failed to delete credential id {}: {}", id, e);
                }
            }
            BrowserEvent::RequestAutofill { slot_id: _, url } => {
                self.offer_autofill_for_slot(self.active_slot(), &url);
            }
            BrowserEvent::OfferSaveCredential {
                domain,
                username,
                password,
            } => {
                if self.config.incognito || password.is_empty() {
                    return;
                }
                let req_domain = StorageEngine::normalize_credential_domain(&domain);
                if req_domain.is_empty() {
                    return;
                }
                if let Ok(existing) = self.storage.find_credentials_for_host(&req_domain) {
                    if existing
                        .iter()
                        .any(|c| c.username == username.trim() && c.password == password)
                    {
                        return;
                    }
                }
                self.pending_credential_prompt =
                    Some((req_domain.clone(), username.clone(), password.clone()));
                self.render_pending_credential_prompt_on_slot(
                    self.active_slot(),
                    &req_domain,
                    &username,
                    &password,
                );
            }
            BrowserEvent::DismissSaveCredential => {
                self.pending_credential_prompt = None;
            }
            BrowserEvent::OpenTabBarContextMenu(_coords) => {
                #[cfg(target_os = "linux")]
                {
                    let lang = self.current_language;
                    let menu = gtk::Menu::new();

                    let item_newtab = gtk::MenuItem::with_label(lang.new_tab());
                    let proxy_c = self.proxy.clone();
                    item_newtab.connect_activate(move |_| {
                        let _ = proxy_c.send_event(BrowserEvent::NewTab("golek://newtab".into()));
                    });
                    menu.append(&item_newtab);

                    let item_reopen = gtk::MenuItem::with_label(lang.reopen_closed_tab());
                    let proxy_c = self.proxy.clone();
                    item_reopen.connect_activate(move |_| {
                        let _ = proxy_c.send_event(BrowserEvent::ReopenClosedTab);
                    });
                    menu.append(&item_reopen);

                    menu.append(&gtk::SeparatorMenuItem::new());

                    let item_win_controls = gtk::CheckMenuItem::with_label(lang.toggle_window_controls());
                    item_win_controls.set_active(self.show_window_controls);
                    let proxy_c = self.proxy.clone();
                    item_win_controls.connect_toggled(move |_| {
                        let _ = proxy_c.send_event(BrowserEvent::ToggleWindowControls);
                    });
                    menu.append(&item_win_controls);

                    let item_tab_close = gtk::CheckMenuItem::with_label(lang.toggle_tab_close_btn());
                    item_tab_close.set_active(self.show_tab_close_buttons);
                    let proxy_c = self.proxy.clone();
                    item_tab_close.connect_toggled(move |_| {
                        let _ = proxy_c.send_event(BrowserEvent::ToggleTabCloseButtons);
                    });
                    menu.append(&item_tab_close);

                    let item_decor = gtk::CheckMenuItem::with_label(lang.toggle_system_titlebar());
                    item_decor.set_active(self.decorations_enabled);
                    let proxy_c = self.proxy.clone();
                    item_decor.connect_toggled(move |_| {
                        let _ = proxy_c.send_event(BrowserEvent::ToggleDecorations);
                    });
                    menu.append(&item_decor);

                    menu.append(&gtk::SeparatorMenuItem::new());

                    let item_settings = gtk::MenuItem::with_label(lang.settings());
                    let proxy_c = self.proxy.clone();
                    item_settings.connect_activate(move |_| {
                        let _ = proxy_c.send_event(BrowserEvent::Navigate("golek://settings".into()));
                    });
                    menu.append(&item_settings);

                    let gtk_win = self.window.gtk_window();
                    menu.show_all();
                    menu.popup_at_widget(gtk_win.upcast_ref::<gtk::Widget>(), gtk::gdk::Gravity::NorthWest, gtk::gdk::Gravity::NorthWest, None);
                }
                #[cfg(target_os = "windows")]
                {
                    let lang = self.current_language;
                    let menu = Menu::new();
                    let _ = menu.append(&MenuItem::with_id("new_tab", lang.new_tab(), true, None));
                    let _ = menu.append(&MenuItem::with_id("reopen_closed_tab", lang.reopen_closed_tab(), true, None));
                    let _ = menu.append(&PredefinedMenuItem::separator());
                    let _ = menu.append(&CheckMenuItem::with_id("toggle_window_controls", lang.toggle_window_controls(), true, self.show_window_controls, None));
                    let _ = menu.append(&CheckMenuItem::with_id("toggle_tab_close", lang.toggle_tab_close_btn(), true, self.show_tab_close_buttons, None));
                    let _ = menu.append(&CheckMenuItem::with_id("toggle_decorations", lang.toggle_system_titlebar(), true, self.decorations_enabled, None));
                    let _ = menu.append(&PredefinedMenuItem::separator());
                    let _ = menu.append(&MenuItem::with_id("settings", lang.settings(), true, None));

                    let hwnd = self.window.hwnd();
                    // SAFETY: hwnd is a valid Win32 window handle owned by self.window on the main UI thread.
                    unsafe {
                        menu.attach_menu_subclass_for_hwnd(hwnd);
                        let _ = menu.show_context_menu_for_hwnd(hwnd, None);
                        menu.detach_menu_subclass_from_hwnd(hwnd);
                    }
                }
            }
        }
    }

    pub fn sync_toolbar_state(&self) {
        let (current_url, can_back, can_forward) = if let Some(tab) = self.tab_manager.active_tab() {
            (tab.url.clone(), tab.can_go_back, tab.can_go_forward)
        } else {
            ("golek://newtab".to_string(), false, false)
        };

        let is_bookmarked = self.storage.is_bookmarked(&current_url).unwrap_or(false);
        let (shield_enabled, blocked_count) = {
            let s = self.shield.lock().unwrap_or_else(|e| e.into_inner());
            (s.is_enabled(), s.get_blocked_count())
        };

        let is_secure = current_url.starts_with("https://") || current_url.starts_with("golek://");
        let tabs_json = serde_json::Value::Array(self.tab_manager.get_tab_json_list());

        let payload = serde_json::json!({
            "url": current_url,
            "can_go_back": can_back,
            "can_go_forward": can_forward,
            "blocked_count": blocked_count,
            "shields_enabled": shield_enabled,
            "is_bookmarked": is_bookmarked,
            "is_secure": is_secure,
            "decorations_enabled": self.decorations_enabled,
            "show_window_controls": self.show_window_controls,
            "show_tab_close_buttons": self.show_tab_close_buttons,
            "is_maximized": self.window.is_maximized(),
            "language": self.current_language.code(),
            "tabs": tabs_json,
        });

        let script = format!("if (window.golekUpdate) {{ window.golekUpdate({}); }}", payload);
        let _ = self.toolbar_webview.evaluate_script(&script);
    }

    pub fn resolve_url(raw: &str) -> String {
        let trimmed = raw.trim();
        let trimmed_lower = trimmed.to_lowercase();
        if trimmed_lower.starts_with("golek://") {
            trimmed.to_string()
        } else if trimmed_lower.starts_with("http://") || trimmed_lower.starts_with("https://") || trimmed_lower.starts_with("file://") {
            trimmed.to_string()
        } else if trimmed_lower == "localhost"
            || trimmed_lower.starts_with("localhost:")
            || trimmed_lower.starts_with("localhost/")
            || trimmed_lower == "127.0.0.1"
            || trimmed_lower.starts_with("127.0.0.1:")
            || trimmed_lower.starts_with("127.0.0.1/") {
            format!("http://{}", trimmed)
        } else if trimmed.contains('.') && !trimmed.contains(' ') {
            if trimmed.starts_with('.') || trimmed.ends_with('.') {
                let encoded: String = percent_encoding::utf8_percent_encode(trimmed, percent_encoding::NON_ALPHANUMERIC).to_string();
                format!("https://www.google.com/search?q={}", encoded)
            } else {
                format!("https://{}", trimmed)
            }
        } else {
            let encoded: String = percent_encoding::utf8_percent_encode(trimmed, percent_encoding::NON_ALPHANUMERIC).to_string();
            format!("https://www.google.com/search?q={}", encoded)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_url_schemes() {
        assert_eq!(BrowserWindow::resolve_url("golek://newtab"), "golek://newtab");
        assert_eq!(BrowserWindow::resolve_url("https://example.com"), "https://example.com");
        assert_eq!(BrowserWindow::resolve_url("http://example.com"), "http://example.com");
        assert_eq!(BrowserWindow::resolve_url("file:///tmp/test.html"), "file:///tmp/test.html");
    }

    #[test]
    fn test_resolve_url_domain() {
        assert_eq!(BrowserWindow::resolve_url("github.com"), "https://github.com");
        assert_eq!(BrowserWindow::resolve_url("crates.io"), "https://crates.io");
    }

    #[test]
    fn test_resolve_url_localhost_and_casing() {
        assert_eq!(BrowserWindow::resolve_url("localhost"), "http://localhost");
        assert_eq!(BrowserWindow::resolve_url("localhost:3000"), "http://localhost:3000");
        assert_eq!(BrowserWindow::resolve_url("localhost/dashboard"), "http://localhost/dashboard");
        assert_eq!(BrowserWindow::resolve_url("127.0.0.1:8080"), "http://127.0.0.1:8080");
        assert_eq!(BrowserWindow::resolve_url("HTTPS://EXAMPLE.COM"), "HTTPS://EXAMPLE.COM");
        assert_eq!(BrowserWindow::resolve_url(".."), "https://www.google.com/search?q=%2E%2E");
    }

    #[test]
    fn test_resolve_url_search_queries() {
        assert_eq!(
            BrowserWindow::resolve_url("rust programming"),
            "https://www.google.com/search?q=rust%20programming"
        );
        let unicode_res = BrowserWindow::resolve_url("peramban golek — warta anyar");
        assert!(unicode_res.starts_with("https://www.google.com/search?q="));
        assert!(unicode_res.contains("peramban%20golek"));

        let symbol_res = BrowserWindow::resolve_url("c++ & rust #code");
        // Verify # and & are percent-encoded
        assert!(!symbol_res["https://www.google.com/search?q=".len()..].contains('&'));
        assert!(!symbol_res["https://www.google.com/search?q=".len()..].contains('#'));
    }

    #[test]
    fn test_ipc_privilege_separation_external_rejected() {
        let token = "test_secret_token_123456";

        // Even with a valid token, external callers (is_internal = false) MUST be rejected for privileged admin actions
        let clear_req = format!(r#"{{"action":"clear_history","token":"{}"}}"#, token);
        assert!(BrowserWindow::authorize_and_parse_content_ipc(&clear_req, false, token).is_none());

        let del_bm_req = format!(r#"{{"action":"delete_bookmark","id":42,"token":"{}"}}"#, token);
        assert!(BrowserWindow::authorize_and_parse_content_ipc(&del_bm_req, false, token).is_none());

        let import_req = format!(r#"{{"action":"import_data","target":"brave","token":"{}"}}"#, token);
        assert!(BrowserWindow::authorize_and_parse_content_ipc(&import_req, false, token).is_none());

        let login_req = format!(r#"{{"action":"google_login","token":"{}"}}"#, token);
        assert!(BrowserWindow::authorize_and_parse_content_ipc(&login_req, false, token).is_none());

        let lang_req = format!(r#"{{"action":"set_language","target":"en","token":"{}"}}"#, token);
        assert!(BrowserWindow::authorize_and_parse_content_ipc(&lang_req, false, token).is_none());
    }

    #[test]
    fn test_ipc_privileged_internal_accepted() {
        let token = "test_secret_token_123456";

        // Internal caller (is_internal = true) with valid token is authorized for admin actions
        let clear_req = format!(r#"{{"action":"clear_history","token":"{}"}}"#, token);
        match BrowserWindow::authorize_and_parse_content_ipc(&clear_req, true, token) {
            Some(BrowserEvent::ClearHistory) => {}
            other => panic!("Expected ClearHistory event, got: {:?}", other),
        }

        let del_bm_req = format!(r#"{{"action":"delete_bookmark","id":42,"token":"{}"}}"#, token);
        match BrowserWindow::authorize_and_parse_content_ipc(&del_bm_req, true, token) {
            Some(BrowserEvent::DeleteBookmark(42)) => {}
            other => panic!("Expected DeleteBookmark(42), got: {:?}", other),
        }

        let import_req = format!(r#"{{"action":"import_data","target":"firefox","token":"{}"}}"#, token);
        match BrowserWindow::authorize_and_parse_content_ipc(&import_req, true, token) {
            Some(BrowserEvent::ImportData(t)) => assert_eq!(t, "firefox"),
            other => panic!("Expected ImportData(firefox), got: {:?}", other),
        }
    }

    #[test]
    fn test_ipc_privileged_internal_rejected_without_token_or_race() {
        let token = "test_secret_token_123456";

        // Internal origin (even if spoofed by async navigation race) without valid token MUST be rejected
        let clear_no_token = r#"{"action":"clear_history"}"#;
        assert!(BrowserWindow::authorize_and_parse_content_ipc(clear_no_token, true, token).is_none());

        let clear_wrong_token = r#"{"action":"clear_history","token":"attacker_guessed_token"}"#;
        assert!(BrowserWindow::authorize_and_parse_content_ipc(clear_wrong_token, true, token).is_none());

        let del_bm_no_token = r#"{"action":"delete_bookmark","id":42}"#;
        assert!(BrowserWindow::authorize_and_parse_content_ipc(del_bm_no_token, true, token).is_none());

        let import_no_token = r#"{"action":"import_data","target":"firefox"}"#;
        assert!(BrowserWindow::authorize_and_parse_content_ipc(import_no_token, true, token).is_none());
    }

    #[test]
    fn test_ipc_navigate_scheme_blocking() {
        let token = "test_secret_token_123456";

        // Dangerous / privileged schemes blocked for external callers even without/with tokens
        let dangerous_schemes = [
            "file:///etc/passwd",
            "FILE:///home/user/.ssh/id_rsa",
            "golek://history",
            "GOLEK://bookmarks",
            "golek-action://%7B%22action%22%3A%22clear_history%22%7D",
            "javascript:alert(document.cookie)",
            "data:text/html,<h1>XSS</h1>",
        ];

        for url in dangerous_schemes {
            let msg = format!(r#"{{"action":"navigate","url":"{}"}}"#, url);
            assert!(
                BrowserWindow::authorize_and_parse_content_ipc(&msg, false, token).is_none(),
                "Expected navigation to '{}' from external origin to be blocked",
                url
            );
        }

        // Safe web navigation allowed from external caller
        let safe_msg = r#"{"action":"navigate","url":"https://rust-lang.org"}"#;
        match BrowserWindow::authorize_and_parse_content_ipc(safe_msg, false, token) {
            Some(BrowserEvent::Navigate(u)) => assert_eq!(u, "https://rust-lang.org"),
            other => panic!("Expected Navigate to https://rust-lang.org, got: {:?}", other),
        }

        // Internal caller with valid token navigating to golek:// allowed
        let internal_golek_msg = format!(r#"{{"action":"navigate","url":"golek://history","token":"{}"}}"#, token);
        match BrowserWindow::authorize_and_parse_content_ipc(&internal_golek_msg, true, token) {
            Some(BrowserEvent::Navigate(u)) => assert_eq!(u, "golek://history"),
            other => panic!("Expected Navigate to golek://history, got: {:?}", other),
        }
    }

    #[test]
    fn test_ipc_token_validation() {
        let token = "secret_valid_token_xyz";
        let invalid_token = "attacker_fake_token_abc";

        let clear_valid = format!(r#"{{"action":"clear_history","token":"{}"}}"#, token);
        assert!(matches!(
            BrowserWindow::authorize_and_parse_content_ipc(&clear_valid, true, token),
            Some(BrowserEvent::ClearHistory)
        ));

        let clear_invalid = format!(r#"{{"action":"clear_history","token":"{}"}}"#, invalid_token);
        assert!(BrowserWindow::authorize_and_parse_content_ipc(&clear_invalid, true, token).is_none());

        let clear_missing = r#"{"action":"clear_history"}"#;
        assert!(BrowserWindow::authorize_and_parse_content_ipc(clear_missing, true, token).is_none());
    }

    #[test]
    fn test_ipc_tier3_requires_token_and_shortcut_token_isolated() {
        let secret_token = "secret_admin_token";
        let shortcut_token = "shortcut_only_token";

        let tier3_actions = [
            r#"{"action":"toggle_fullscreen"}"#,
            r#"{"action":"close_tab"}"#,
            r#"{"action":"next_tab"}"#,
            r#"{"action":"prev_tab"}"#,
            r#"{"action":"switch_tab_index","index":0}"#,
            r#"{"action":"reopen_closed_tab"}"#,
            r#"{"action":"open_gemini"}"#,
            r#"{"action":"new_tab"}"#,
            r#"{"action":"reload"}"#,
            r#"{"action":"open_history"}"#,
            r#"{"action":"open_bookmarks"}"#,
            r#"{"action":"open_downloads"}"#,
            r#"{"action":"zoom_in"}"#,
            r#"{"action":"zoom_out"}"#,
            r#"{"action":"zoom_reset"}"#,
        ];

        for msg in tier3_actions {
            assert!(
                BrowserWindow::authorize_and_parse_content_ipc_with_tokens(
                    msg,
                    false,
                    secret_token,
                    Some(shortcut_token)
                )
                .is_none(),
                "Expected unauthenticated Tier 3 action '{}' to be rejected",
                msg
            );
        }

        // Valid shortcut_token authorizes Tier 3 even on external pages
        let fs_msg = format!(r#"{{"action":"toggle_fullscreen","token":"{}"}}"#, shortcut_token);
        assert!(matches!(
            BrowserWindow::authorize_and_parse_content_ipc_with_tokens(
                &fs_msg,
                false,
                secret_token,
                Some(shortcut_token)
            ),
            Some(BrowserEvent::ToggleFullscreen)
        ));

        // shortcut_token MUST NOT authorize Tier 1 admin actions or golek:// navigation even if is_internal=true
        let admin_with_shortcut = format!(r#"{{"action":"clear_history","token":"{}"}}"#, shortcut_token);
        assert!(BrowserWindow::authorize_and_parse_content_ipc_with_tokens(
            &admin_with_shortcut,
            true,
            secret_token,
            Some(shortcut_token)
        )
        .is_none());

        let internal_nav_with_shortcut = format!(
            r#"{{"action":"navigate","url":"golek://settings","token":"{}"}}"#,
            shortcut_token
        );
        assert!(BrowserWindow::authorize_and_parse_content_ipc_with_tokens(
            &internal_nav_with_shortcut,
            true,
            secret_token,
            Some(shortcut_token)
        )
        .is_none());
    }

    #[test]
    fn test_external_url_allowlist_and_loopback_blocking() {
        let token = "test_secret";
        let blocked_external = [
            "http://localhost:3000",
            "https://LOCALHOST/admin",
            "http://sub.localhost:8080",
            "http://127.0.0.1:8080/api",
            "http://127.0.1",
            "http://2130706433",
            "http://[::1]:8080/",
            "http://[::ffff:127.0.0.1]/",
            "http://0.0.0.0:8000/",
            "about:blank",
            "blob:https://example.com/123",
            "ftp://example.com/file",
            "localhost:3000",
        ];

        for url in blocked_external {
            assert!(!BrowserWindow::is_allowed_external_url(url), "Expected '{}' to be blocked", url);
            let msg = format!(r#"{{"action":"navigate","url":"{}"}}"#, url);
            assert!(
                BrowserWindow::authorize_and_parse_content_ipc(&msg, false, token).is_none(),
                "Expected IPC navigate to '{}' from external caller to be blocked",
                url
            );
        }

        assert!(BrowserWindow::is_allowed_external_url("https://example.com/path?q=1"));
        assert!(BrowserWindow::is_allowed_external_url("HTTP://RUST-LANG.ORG"));
    }

    #[test]
    fn test_download_sanitization_and_executable_blocking() {
        assert_eq!(BrowserWindow::sanitize_download_filename("../../etc/passwd"), "passwd");
        assert_eq!(BrowserWindow::sanitize_download_filename("..\\..\\evil.exe"), "evil.exe");
        assert_eq!(BrowserWindow::sanitize_download_filename(".bashrc"), "bashrc");
        assert_eq!(BrowserWindow::sanitize_download_filename("foo\0bar.txt"), "foobar.txt");
        assert_eq!(BrowserWindow::sanitize_download_filename("..."), "downloaded_file");

        assert!(BrowserWindow::is_dangerous_download("payload.exe", "https://example.com/payload.exe"));
        assert!(BrowserWindow::is_dangerous_download("invoice.pdf.exe", "https://example.com/dl"));
        assert!(BrowserWindow::is_dangerous_download("install.sh", "https://example.com/install.sh"));
        assert!(BrowserWindow::is_dangerous_download("app.desktop", "https://example.com/app.desktop"));
        assert!(BrowserWindow::is_dangerous_download("downloaded_file", "https://example.com/drop.ps1"));
        assert!(!BrowserWindow::is_dangerous_download("report.pdf", "https://example.com/report.pdf"));
        assert!(!BrowserWindow::is_dangerous_download("archive.zip", "https://example.com/archive.zip"));
    }

    #[test]
    fn test_internal_url_cross_platform_helpers() {
        assert!(BrowserWindow::is_internal_url("golek://newtab"));
        assert!(BrowserWindow::is_internal_url("http://golek.localhost/newtab"));
        assert!(BrowserWindow::is_internal_url("https://golek.localhost/settings"));
        assert!(!BrowserWindow::is_internal_url("http://golek.localhost.evil.com/settings"));
        assert!(!BrowserWindow::is_internal_url("https://example.com"));

        assert_eq!(BrowserWindow::extract_internal_page("golek://settings"), "settings");
        assert_eq!(BrowserWindow::extract_internal_page("http://golek.localhost/history?q=1"), "history");
        assert_eq!(BrowserWindow::extract_internal_page("https://golek.localhost/"), "newtab");
        assert_eq!(BrowserWindow::normalize_internal_url("http://golek.localhost/bookmarks"), "golek://bookmarks");
        assert_eq!(BrowserWindow::normalize_internal_url("https://example.com"), "https://example.com");
    }

    #[test]
    fn test_ipc_credential_privilege_separation() {
        let secret_token = "secret_admin_tok";
        let shortcut_token = "shortcut_tok";

        // delete_credential MUST be rejected from external origins even with token
        let del_ext = format!(r#"{{"action":"delete_credential","id":1,"token":"{}"}}"#, secret_token);
        assert!(BrowserWindow::authorize_and_parse_content_ipc(&del_ext, false, secret_token).is_none());

        // delete_credential MUST be rejected with shortcut_token even if is_internal=true
        let del_shortcut = format!(r#"{{"action":"delete_credential","id":1,"token":"{}"}}"#, shortcut_token);
        assert!(BrowserWindow::authorize_and_parse_content_ipc_with_tokens(
            &del_shortcut,
            true,
            secret_token,
            Some(shortcut_token)
        )
        .is_none());

        // delete_credential allowed from internal page with secret_token
        assert!(matches!(
            BrowserWindow::authorize_and_parse_content_ipc(&del_ext, true, secret_token),
            Some(BrowserEvent::DeleteCredential(1))
        ));

        // save_credential requires valid token
        let save_no_tok = r#"{"action":"save_credential","domain":"example.com","username":"u","password":"p"}"#;
        assert!(BrowserWindow::authorize_and_parse_content_ipc_with_tokens(
            save_no_tok,
            false,
            secret_token,
            Some(shortcut_token)
        )
        .is_none());

        let save_ok = format!(
            r#"{{"action":"save_credential","domain":"example.com","username":"u","password":"p","include_subdomains":true,"token":"{}"}}"#,
            shortcut_token
        );
        assert!(matches!(
            BrowserWindow::authorize_and_parse_content_ipc_with_tokens(
                &save_ok,
                false,
                secret_token,
                Some(shortcut_token)
            ),
            Some(BrowserEvent::SaveCredential { include_subdomains: true, .. })
        ));
    }

    #[test]
    fn test_generate_random_hex_token() {
        let t1 = BrowserWindow::generate_random_hex_token().expect("getrandom works");
        let t2 = BrowserWindow::generate_random_hex_token().expect("getrandom works");
        assert_eq!(t1.len(), 32);
        assert!(t1.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(t1, t2);
    }

    #[test]
    fn test_resolve_new_tab_request_security_and_shield() {
        let shield = Arc::new(Mutex::new(ShieldEngine::new()));

        assert_eq!(
            BrowserWindow::resolve_new_tab_request(
                "https://rust-lang.org/learn",
                "https://example.com",
                &shield
            ),
            Some("https://rust-lang.org/learn".to_string())
        );

        assert_eq!(
            BrowserWindow::resolve_new_tab_request(
                "javascript:alert(1)",
                "https://example.com",
                &shield
            ),
            None
        );

        assert_eq!(
            BrowserWindow::resolve_new_tab_request(
                "golek://settings",
                "https://example.com",
                &shield
            ),
            None
        );

        assert_eq!(
            BrowserWindow::resolve_new_tab_request(
                "http://127.0.0.1:8080/admin",
                "https://example.com",
                &shield
            ),
            None
        );

        assert_eq!(
            BrowserWindow::resolve_new_tab_request(
                "http://golek.localhost/bookmarks",
                "golek://newtab",
                &shield
            ),
            Some("golek://bookmarks".to_string())
        );

        // Built-in shield rule blocks ad/tracker URLs in new-tab requests
        assert_eq!(
            BrowserWindow::resolve_new_tab_request(
                "https://doubleclick.net/ad",
                "https://example.com",
                &shield
            ),
            None
        );
    }

    #[test]
    fn test_ipc_new_tab_with_url_validation() {
        let secret_token = "secret_admin_tok";
        let shortcut_token = "shortcut_tok";

        // Shortcut token can open safe external URLs in a new tab
        let valid_ext = format!(
            r#"{{"action":"new_tab","url":"https://rust-lang.org","token":"{}"}}"#,
            shortcut_token
        );
        match BrowserWindow::authorize_and_parse_content_ipc_with_tokens(
            &valid_ext,
            false,
            secret_token,
            Some(shortcut_token),
        ) {
            Some(BrowserEvent::NewTab(u)) => assert_eq!(u, "https://rust-lang.org"),
            other => panic!("Expected NewTab(https://rust-lang.org), got: {:?}", other),
        }

        // Shortcut token MUST NOT open golek:// or loopback/file URLs even if is_internal=true
        for forbidden in ["golek://settings", "file:///etc/passwd", "http://127.0.0.1:3000"] {
            let msg = format!(
                r#"{{"action":"new_tab","url":"{}","token":"{}"}}"#,
                forbidden, shortcut_token
            );
            assert!(
                BrowserWindow::authorize_and_parse_content_ipc_with_tokens(
                    &msg,
                    true,
                    secret_token,
                    Some(shortcut_token)
                )
                .is_none(),
                "Expected shortcut_token new_tab to '{}' to be rejected",
                forbidden
            );
        }

        // Internal page with secret_token may open golek:// in a new tab
        let valid_internal = format!(
            r#"{{"action":"new_tab","url":"golek://bookmarks","token":"{}"}}"#,
            secret_token
        );
        match BrowserWindow::authorize_and_parse_content_ipc_with_tokens(
            &valid_internal,
            true,
            secret_token,
            Some(shortcut_token),
        ) {
            Some(BrowserEvent::NewTab(u)) => assert_eq!(u, "golek://bookmarks"),
            other => panic!("Expected NewTab(golek://bookmarks), got: {:?}", other),
        }
    }
}
