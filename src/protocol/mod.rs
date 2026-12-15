use crate::i18n::Language;
use crate::storage::StorageEngine;

pub fn escape_html(input: &str) -> String {
    let mut escaped = String::with_capacity(input.len());
    for c in input.chars() {
        match c {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            _ => escaped.push(c),
        }
    }
    escaped
}

pub fn sanitize_href(url: &str) -> String {
    let lower = url.trim().to_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("golek://") {
        escape_html(url)
    } else {
        "#".to_string()
    }
}

pub struct InternalPages;

impl InternalPages {
    fn nonce_attr(nonce: &str) -> String {
        if nonce.is_empty() {
            String::new()
        } else {
            format!(" nonce=\"{}\"", escape_html(nonce))
        }
    }

    pub fn render_newtab(blocked_total: u64, lang: Language, token: &str) -> String {
        Self::render_newtab_with_nonce(blocked_total, lang, token, "")
    }

    pub fn render_newtab_with_nonce(blocked_total: u64, lang: Language, token: &str, nonce: &str) -> String {
        let nonce_attr = Self::nonce_attr(nonce);
        let bw_saved = ((blocked_total as f64) * 0.08).round() as u64;
        let time_saved = ((blocked_total as f64) * 0.04).round() as u64;

        let dir = lang.direction();
        let lang_code = lang.code();

        let (
            greetings_title,
            search_placeholder,
            gemini_placeholder,
            ads_label,
            bw_label,
            time_label,
            migration_title,
            migration_desc,
            import_chrome_btn,
            import_brave_btn,
            toast_importing_prefix,
            toast_success_1,
            toast_success_2,
            toast_success_3,
            toast_fail_prefix,
            toast_fail_default,
            date_locales_js,
        ) = match lang {
            Language::English => (
                "Welcome to Golek",
                "Search with Google or ask Gemini AI...",
                "Ask Gemini AI anything...",
                "Trackers & Ads Blocked",
                "Bandwidth Saved",
                "Estimated Time Saved",
                "One-Click Browser Data Migration",
                "Import your bookmarks and history from your previous browser into Golek.",
                "Import Chrome",
                "Import Brave",
                "Importing data from ",
                "Successfully imported ",
                " bookmarks and ",
                " history entries from ",
                "Failed to import from ",
                "Profile not found",
                "['en-US']",
            ),
            Language::Indonesian => (
                "Selamat Datang di Golek",
                "Cari dengan Google atau tanya Gemini AI...",
                "Tanyakan apa saja ke Gemini AI...",
                "Pelacak & Iklan Diblokir",
                "Kuota Data Dihemat",
                "Estimasi Waktu Dihemat",
                "Migrasi Data Peramban Sekali Klik",
                "Impor markah dan riwayat penjelajahan dari peramban lama Anda langsung ke Golek.",
                "Impor Chrome",
                "Impor Brave",
                "Mengimpor data dari ",
                "Berhasil mengimpor ",
                " markah dan ",
                " riwayat dari ",
                "Gagal mengimpor dari ",
                "Profil tidak ditemukan",
                "['id-ID', 'en-US']",
            ),
            Language::Javanese => (
                "Sugeng Rawuh ing Golek",
                "Goleki nganggo Google utawa takon Gemini AI...",
                "Takon apa wae marang Gemini AI...",
                "Pelacak & Iklan Diblokir",
                "Data sing Diirit",
                "Wektu sing Diirit",
                "Migrasi Data Peramban Sak Klik",
                "Impor tetenger lan riwayat jelajah saka peramban lawas langsung menyang Golek.",
                "Impor Chrome",
                "Impor Brave",
                "Ngimpor data saka ",
                "Kasil ngimpor ",
                " tetenger lan ",
                " riwayat saka ",
                "Gagal ngimpor saka ",
                "Profil ora ditemokake",
                "['jv-ID', 'id-ID', 'en-US']",
            ),
        };

        format!(
            r###"<!DOCTYPE html>
<html lang="{lang_code}" dir="{dir}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>Golek Browser</title>
<style>
  :root {{
    --bg-deep: #0a0b0e;
    --card-surface: rgba(22, 24, 30, 0.78);
    --card-border: rgba(255, 255, 255, 0.08);
    --card-glow: rgba(0, 210, 255, 0.15);
    --accent-cyan: #00d2ff;
    --accent-orange: #ff5500;
    --accent-gemini: #a855f7;
    --text-primary: #f8fafc;
    --text-secondary: #94a3b8;
    --font: system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, "Inter", sans-serif;
  }}

  * {{ box-sizing: border-box; margin: 0; padding: 0; }}

  body {{
    background-color: var(--bg-deep);
    background-image: 
      radial-gradient(at 0% 0%, rgba(0, 210, 255, 0.09) 0px, transparent 50%),
      radial-gradient(at 100% 100%, rgba(255, 85, 0, 0.07) 0px, transparent 50%),
      radial-gradient(at 50% 50%, rgba(15, 17, 23, 0.95) 0px, var(--bg-deep) 100%);
    color: var(--text-primary);
    font-family: var(--font);
    direction: ltr;
    text-align: left;
    min-height: 100vh;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: flex-start;
    padding: 30px 20px 40px;
    overflow-x: hidden;
  }}

  /* Top Hero Clock & Header */
  .hero-header {{
    display: flex;
    flex-direction: column;
    align-items: center;
    margin-top: 15px;
    margin-bottom: 25px;
    text-align: center;
  }}

  .clock {{
    font-size: 54px;
    font-weight: 700;
    letter-spacing: -1.5px;
    color: #ffffff;
    text-shadow: 0 4px 20px rgba(0, 0, 0, 0.6);
  }}

  .date-string {{
    font-size: 13px;
    color: var(--text-secondary);
    font-weight: 500;
    letter-spacing: 0.5px;
    margin-top: 2px;
  }}

  .greeting {{
    font-size: 15px;
    color: var(--accent-cyan);
    font-weight: 600;
    margin-top: 6px;
    display: flex;
    align-items: center;
    gap: 8px;
  }}

  /* Shields Live Telemetry Strip */
  .telemetry-strip {{
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 14px;
    width: 100%;
    max-width: 660px;
    margin-bottom: 28px;
  }}

  .stat-card {{
    background: var(--card-surface);
    backdrop-filter: blur(16px);
    -webkit-backdrop-filter: blur(16px);
    border: 1px solid var(--card-border);
    border-radius: 16px;
    padding: 14px 18px;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.3);
    transition: transform 0.2s ease, border-color 0.2s ease;
  }}

  .stat-card:hover {{
    transform: translateY(-2px);
    border-color: rgba(0, 210, 255, 0.3);
  }}

  .stat-header {{
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 11px;
    color: var(--text-secondary);
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.6px;
  }}

  .stat-value {{
    font-size: 24px;
    font-weight: 700;
    margin-top: 6px;
    color: #ffffff;
  }}

  .stat-value.cyan {{ color: var(--accent-cyan); text-shadow: 0 0 16px rgba(0, 210, 255, 0.4); }}
  .stat-value.orange {{ color: var(--accent-orange); text-shadow: 0 0 16px rgba(255, 85, 0, 0.4); }}
  .stat-value.purple {{ color: var(--accent-gemini); text-shadow: 0 0 16px rgba(168, 85, 247, 0.4); }}

  /* Universal Search Box */
  .search-container {{
    width: 100%;
    max-width: 660px;
    margin-bottom: 26px;
    position: relative;
  }}

  .search-bar {{
    width: 100%;
    background: rgba(24, 26, 34, 0.85);
    backdrop-filter: blur(20px);
    -webkit-backdrop-filter: blur(20px);
    border: 1px solid var(--card-border);
    border-radius: 28px;
    padding: 6px 14px 6px 20px;
    display: flex;
    align-items: center;
    gap: 12px;
    box-shadow: 0 10px 30px rgba(0, 0, 0, 0.5);
    transition: border-color 0.25s, box-shadow 0.25s;
  }}

  .search-bar:focus-within {{
    border-color: var(--accent-cyan);
    box-shadow: 0 0 0 3px rgba(0, 210, 255, 0.2), 0 12px 35px rgba(0, 0, 0, 0.6);
  }}

  .search-icon {{
    color: var(--text-secondary);
    display: flex;
    align-items: center;
    flex-shrink: 0;
  }}

  .search-input {{
    flex: 1;
    background: transparent;
    border: none;
    outline: none;
    color: var(--text-primary);
    font-size: 15px;
    font-family: inherit;
    direction: ltr;
    text-align: left;
  }}

  .search-input::placeholder {{
    color: #64748b;
  }}

  .ai-mode-toggle {{
    background: rgba(168, 85, 247, 0.15);
    border: 1px solid rgba(168, 85, 247, 0.35);
    color: #d8b4fe;
    font-size: 12px;
    font-weight: 600;
    padding: 6px 14px;
    border-radius: 20px;
    display: flex;
    align-items: center;
    gap: 6px;
    cursor: pointer;
    transition: background 0.2s, transform 0.15s;
    user-select: none;
  }}

  .ai-mode-toggle:hover {{
    background: rgba(168, 85, 247, 0.28);
    transform: scale(1.03);
  }}

  .ai-mode-toggle.active {{
    background: linear-gradient(135deg, #a855f7, #6366f1);
    color: #ffffff;
    border-color: transparent;
    box-shadow: 0 0 14px rgba(168, 85, 247, 0.4);
  }}

  /* One-Click Browser Data Migration Card */
  .migration-banner {{
    width: 100%;
    max-width: 660px;
    background: linear-gradient(135deg, rgba(28, 30, 38, 0.85), rgba(18, 20, 26, 0.95));
    border: 1px solid rgba(0, 210, 255, 0.2);
    border-radius: 16px;
    padding: 16px 20px;
    margin-bottom: 26px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    box-shadow: 0 10px 25px rgba(0, 0, 0, 0.35);
  }}

  .migration-info {{
    display: flex;
    flex-direction: column;
    gap: 3px;
  }}

  .migration-title {{
    font-size: 13px;
    font-weight: 600;
    color: var(--text-primary);
    display: flex;
    align-items: center;
    gap: 8px;
  }}

  .migration-desc {{
    font-size: 11px;
    color: var(--text-secondary);
  }}

  .migration-actions {{
    display: flex;
    gap: 8px;
    flex-shrink: 0;
  }}

  .migrate-btn {{
    background: rgba(255, 255, 255, 0.06);
    border: 1px solid rgba(255, 255, 255, 0.14);
    color: var(--text-primary);
    padding: 6px 12px;
    border-radius: 8px;
    font-size: 12px;
    font-weight: 500;
    cursor: pointer;
    transition: background 0.15s, border-color 0.15s, transform 0.1s;
    display: flex;
    align-items: center;
    gap: 6px;
  }}

  .migrate-btn:hover {{
    background: rgba(0, 210, 255, 0.18);
    border-color: var(--accent-cyan);
    transform: translateY(-1px);
  }}

  .migrate-btn svg {{
    width: 13px;
    height: 13px;
    fill: currentColor;
  }}

  /* Curated Bookmarks & Shortcuts Grid */
  .shortcuts-grid {{
    width: 100%;
    max-width: 660px;
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 14px;
  }}

  .shortcut-card {{
    background: var(--card-surface);
    backdrop-filter: blur(12px);
    -webkit-backdrop-filter: blur(12px);
    border: 1px solid var(--card-border);
    border-radius: 14px;
    padding: 16px 12px;
    display: flex;
    flex-direction: column;
    align-items: center;
    text-decoration: none;
    color: var(--text-primary);
    transition: all 0.2s cubic-bezier(0.16, 1, 0.3, 1);
  }}

  .shortcut-card:hover {{
    transform: translateY(-3px);
    background: rgba(30, 34, 44, 0.9);
    border-color: rgba(255, 255, 255, 0.2);
    box-shadow: 0 10px 25px rgba(0, 0, 0, 0.4);
  }}

  .shortcut-icon-wrap {{
    width: 44px;
    height: 44px;
    border-radius: 12px;
    background: rgba(255, 255, 255, 0.05);
    display: flex;
    align-items: center;
    justify-content: center;
    margin-bottom: 10px;
    transition: transform 0.2s;
  }}

  .shortcut-card:hover .shortcut-icon-wrap {{
    transform: scale(1.08);
  }}

  .shortcut-title {{
    font-size: 12px;
    font-weight: 500;
    color: var(--text-primary);
  }}

  /* Status Notification Toast */
  .status-toast {{
    position: fixed;
    bottom: 24px;
    left: 50%;
    transform: translateX(-50%);
    background: rgba(20, 22, 28, 0.95);
    border: 1px solid var(--accent-cyan);
    color: #ffffff;
    padding: 10px 22px;
    border-radius: 20px;
    font-size: 13px;
    font-weight: 500;
    display: none;
    align-items: center;
    gap: 10px;
    box-shadow: 0 12px 30px rgba(0, 0, 0, 0.6);
    z-index: 1000;
  }}
</style>
</head>
<body>

  <!-- Top Hero Clock & Header -->
  <div class="hero-header">
    <div class="clock" id="live-clock">--:--</div>
    <div class="date-string" id="live-date">...</div>
    <div class="greeting">
      <span>{greetings_title}</span>
    </div>
  </div>

  <!-- Shields Live Telemetry Strip -->
  <div class="telemetry-strip">
    <div class="stat-card">
      <div class="stat-header">
        <svg width="14" height="14" viewBox="0 0 24 24" fill="currentColor" color="#00d2ff"><path d="M12 1L3 5v6c0 5.55 3.84 10.74 9 12 5.16-1.26 9-6.45 9-12V5l-9-4zm-2 16l-4-4 1.41-1.41L10 14.17l6.59-6.59L18 9l-8 8z"/></svg>
        <span>{ads_label}</span>
      </div>
      <div class="stat-value cyan">{blocked_total}</div>
    </div>
    <div class="stat-card">
      <div class="stat-header">
        <svg width="14" height="14" viewBox="0 0 24 24" fill="currentColor" color="#ff5500"><path d="M19.35 10.04C18.67 6.59 15.64 4 12 4 9.11 4 6.6 5.64 5.35 8.04 2.34 8.36 0 10.91 0 14c0 3.31 2.69 6 6 6h13c2.76 0 5-2.24 5-5 0-2.64-2.05-4.78-4.65-4.96z"/></svg>
        <span>{bw_label}</span>
      </div>
      <div class="stat-value orange">{bw_saved} MB</div>
    </div>
    <div class="stat-card">
      <div class="stat-header">
        <svg width="14" height="14" viewBox="0 0 24 24" fill="currentColor" color="#a855f7"><path d="M11.99 2C6.47 2 2 6.48 2 12s4.47 10 9.99 10C17.52 22 22 17.52 22 12S17.52 2 11.99 2zM12 20c-4.42 0-8-3.58-8-8s3.58-8 8-8 8 3.58 8 8-3.58 8-8 8zm.5-13H11v6l5.25 3.15.75-1.23-4.5-2.67z"/></svg>
        <span>{time_label}</span>
      </div>
      <div class="stat-value purple">{time_saved}s</div>
    </div>
  </div>

  <!-- Universal Omnibox Search -->
  <div class="search-container">
    <form id="search-form" action="https://www.google.com/search" method="GET">
      <div class="search-bar">
        <div class="search-icon">
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><circle cx="11" cy="11" r="8"/><line x1="21" y1="21" x2="16.65" y2="16.65"/></svg>
        </div>
        <input type="text" name="q" class="search-input" id="search-input" placeholder="{search_placeholder}" autocomplete="off" spellcheck="false" autofocus>
        <div class="ai-mode-toggle" id="gemini-toggle" title="Toggle Gemini AI Copilot">
          <svg width="14" height="14" viewBox="0 0 24 24" fill="currentColor"><path d="M12 2l2.4 7.6L22 12l-7.6 2.4L12 22l-2.4-7.6L2 12l7.6-2.4z"/></svg>
          <span>Gemini AI</span>
        </div>
      </div>
    </form>
  </div>

  <!-- Browser Data Migration Banner -->
  <div class="migration-banner">
    <div class="migration-info">
      <div class="migration-title">
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/></svg>
        <span>{migration_title}</span>
      </div>
      <div class="migration-desc">{migration_desc}</div>
    </div>
    <div class="migration-actions">
      <button class="migrate-btn" data-import="google-chrome">
        <span>{import_chrome_btn}</span>
      </button>
      <button class="migrate-btn" data-import="brave">
        <span>{import_brave_btn}</span>
      </button>
    </div>
  </div>

  <!-- Curated Shortcuts Grid -->
  <div class="shortcuts-grid">
    <a href="https://google.com" class="shortcut-card">
      <div class="shortcut-icon-wrap">
        <svg width="22" height="22" viewBox="0 0 24 24" fill="currentColor" color="#4285F4"><path d="M22.56 12.25c0-.78-.07-1.53-.2-2.25H12v4.26h5.92c-.26 1.37-1.04 2.53-2.21 3.31v2.77h3.57c2.08-1.92 3.28-4.74 3.28-8.09z"/><path d="M12 23c2.97 0 5.46-.98 7.28-2.66l-3.57-2.77c-.98.66-2.23 1.06-3.71 1.06-2.86 0-5.29-1.93-6.16-4.53H2.18v2.84C3.99 20.53 7.7 23 12 23z"/><path d="M5.84 14.09c-.22-.66-.35-1.36-.35-2.09s.13-1.43.35-2.09V7.06H2.18C1.43 8.55 1 10.22 1 12s.43 3.45 1.18 4.94l2.85-2.22.81-.63z"/><path d="M12 5.38c1.62 0 3.06.56 4.21 1.64l3.15-3.15C17.45 2.09 14.97 1 12 1 7.7 1 3.99 3.47 2.18 7.06l3.66 2.84c.87-2.6 3.3-4.52 6.16-4.52z"/></svg>
      </div>
      <div class="shortcut-title">Google</div>
    </a>
    <a href="https://gemini.google.com" class="shortcut-card">
      <div class="shortcut-icon-wrap">
        <svg width="22" height="22" viewBox="0 0 24 24" fill="currentColor" color="#A855F7"><path d="M12 2l2.4 7.6L22 12l-7.6 2.4L12 22l-2.4-7.6L2 12l7.6-2.4z"/></svg>
      </div>
      <div class="shortcut-title">Gemini AI</div>
    </a>
    <a href="https://youtube.com" class="shortcut-card">
      <div class="shortcut-icon-wrap">
        <svg width="22" height="22" viewBox="0 0 24 24" fill="currentColor" color="#FF0000"><path d="M23.498 6.186a3.016 3.016 0 0 0-2.122-2.136C19.505 3.545 12 3.545 12 3.545s-7.505 0-9.377.505A3.017 3.017 0 0 0 .502 6.186C0 8.07 0 12 0 12s0 3.93.502 5.814a3.016 3.016 0 0 0 2.122 2.136c1.871.505 9.376.505 9.376.505s7.505 0 9.377-.505a3.015 3.015 0 0 0 2.122-2.136C24 15.93 24 12 24 12s0-3.93-.502-5.814zM9.545 15.568V8.432L15.818 12l-6.273 3.568z"/></svg>
      </div>
      <div class="shortcut-title">YouTube</div>
    </a>
    <a href="https://x.com" class="shortcut-card">
      <div class="shortcut-icon-wrap">
        <svg width="22" height="22" viewBox="0 0 24 24" fill="currentColor" color="#F0F2F5"><path d="M18.244 2.25h3.308l-7.227 8.26 8.502 11.24H16.17l-5.214-6.817L4.99 21.75H1.68l7.73-8.835L1.254 2.25H8.08l4.713 6.231zm-1.161 17.52h1.833L7.084 4.126H5.117z"/></svg>
      </div>
      <div class="shortcut-title">X (Twitter)</div>
    </a>
    <a href="https://github.com" class="shortcut-card">
      <div class="shortcut-icon-wrap">
        <svg width="22" height="22" viewBox="0 0 24 24" fill="currentColor" color="#F0F2F5"><path d="M12 2C6.48 2 2 6.48 2 12c0 4.42 2.87 8.17 6.84 9.5.5.08.66-.23.66-.5v-1.69c-2.77.6-3.36-1.34-3.36-1.34-.46-1.16-1.11-1.47-1.11-1.47-.91-.62.07-.6.07-.6 1 .07 1.53 1.03 1.53 1.03.87 1.52 2.34 1.07 2.91.83.1-.65.35-1.09.63-1.34-2.22-.25-4.55-1.11-4.55-4.92 0-1.11.38-2 1.03-2.71-.1-.25-.45-1.29.1-2.64 0 0 .84-.27 2.75 1.02.79-.22 1.65-.33 2.5-.33.85 0 1.71.11 2.5.33 1.91-1.29 2.75-1.02 2.75-1.02.55 1.35.2 2.39.1 2.64.65.71 1.03 1.6 1.03 2.71 0 3.82-2.34 4.66-4.57 4.91.36.31.69.92.69 1.85V21c0 .27.16.59.67.5C19.14 20.16 22 16.42 22 12A10 10 0 0 0 12 2z"/></svg>
      </div>
      <div class="shortcut-title">GitHub</div>
    </a>
    <a href="https://reddit.com" class="shortcut-card">
      <div class="shortcut-icon-wrap">
        <svg width="22" height="22" viewBox="0 0 24 24" fill="currentColor" color="#FF4500"><path d="M12 2a10 10 0 1 0 10 10A10 10 0 0 0 12 2zm5.01 10.74a1.76 1.76 0 0 1 .1.59c0 2.21-2.28 4-5.11 4s-5.11-1.79-5.11-4c0-.2.04-.4.1-.59a1.69 1.69 0 0 1-.22-.84c0-.95.77-1.72 1.72-1.72.56 0 1.05.27 1.36.68 1.03-.68 2.38-1.11 3.86-1.16l.66-3.09 2.15.46a1.23 1.23 0 1 1 2.4.45c0 .68-.55 1.23-1.23 1.23-.55 0-1.01-.36-1.17-.86l-1.89-.4-.56 2.64c1.45.06 2.79.48 3.81 1.15.31-.41.8-.68 1.36-.68.95 0 1.72.77 1.72 1.72 0 .31-.08.6-.22.84z"/></svg>
      </div>
      <div class="shortcut-title">Reddit</div>
    </a>
    <a href="https://wikipedia.org" class="shortcut-card">
      <div class="shortcut-icon-wrap">
        <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M4 19.5A2.5 2.5 0 0 1 6.5 17H20"/><path d="M6.5 2H20v20H6.5A2.5 2.5 0 0 1 4 19.5v-15A2.5 2.5 0 0 1 6.5 2z"/></svg>
      </div>
      <div class="shortcut-title">Wikipedia</div>
    </a>
    <a href="https://news.ycombinator.com" class="shortcut-card">
      <div class="shortcut-icon-wrap">
        <svg width="22" height="22" viewBox="0 0 24 24" fill="currentColor" color="#FF6600"><polygon points="13 2 3 14 12 14 11 22 21 10 12 10 13 2"/></svg>
      </div>
      <div class="shortcut-title">Hacker News</div>
    </a>
  </div>

  <!-- Status Notification Toast -->
  <div class="status-toast" id="toast">
    <span id="toast-text">...</span>
  </div>

  <script{nonce_attr}>
    // Multi-Layer IPC Bridge
    function sendIpc(action, data) {{
      const payload = JSON.stringify({{ action: action, token: "{token}", ...(data || {{}}) }});
      if (window.ipc && typeof window.ipc.postMessage === 'function') {{
        window.ipc.postMessage(payload);
        return;
      }}
      if (window.webkit && window.webkit.messageHandlers && window.webkit.messageHandlers.ipc) {{
        window.webkit.messageHandlers.ipc.postMessage(payload);
        return;
      }}
      window.location.href = 'golek-action://' + encodeURIComponent(payload);
    }}

    // Live Clock & Greeting
    function updateClock() {{
      const now = new Date();
      const hours = String(now.getHours()).padStart(2, '0');
      const mins = String(now.getMinutes()).padStart(2, '0');
      document.getElementById('live-clock').textContent = hours + ':' + mins;

      const locales = {date_locales_js};
      const opts = {{ weekday: 'long', month: 'short', day: 'numeric' }};
      document.getElementById('live-date').textContent = now.toLocaleDateString(locales, opts);
    }}
    setInterval(updateClock, 1000);
    updateClock();

    let geminiMode = false;
    const toggle = document.getElementById('gemini-toggle');
    const input = document.getElementById('search-input');
    const form = document.getElementById('search-form');

    toggle.onclick = () => {{
      geminiMode = !geminiMode;
      toggle.classList.toggle('active', geminiMode);
      if (geminiMode) {{
        input.placeholder = '{gemini_placeholder}';
      }} else {{
        input.placeholder = '{search_placeholder}';
      }}
      input.focus();
    }};

    form.onsubmit = (e) => {{
      const query = input.value.trim();
      if (!query) return false;
      if (geminiMode) {{
        e.preventDefault();
        const geminiUrl = 'https://gemini.google.com/app?q=' + encodeURIComponent(query);
        window.location.href = geminiUrl;
        return false;
      }}
      return true;
    }};

    // Browser Migration Trigger
    const browserNames = {{
      'google-chrome': 'Google Chrome',
      'brave': 'Brave',
      'firefox': 'Firefox',
      'microsoft-edge': 'Microsoft Edge',
      'chromium': 'Chromium'
    }};

    function triggerImport(browser) {{
      const displayName = browserNames[browser] || browser;
      const msg = '{toast_importing_prefix}' + displayName + '...';
      showToast(msg);
      sendIpc('import_data', {{ target: browser }});
    }}

    document.querySelectorAll('.migrate-btn[data-import]').forEach((btn) => {{
      btn.addEventListener('click', () => {{
        const target = btn.getAttribute('data-import');
        if (target) triggerImport(target);
      }});
    }});

    window.golekOnImportFinished = function(summary) {{
      const displayName = browserNames[summary.browser_name] || summary.browser_name;
      if (summary.success) {{
        const msg = '{toast_success_1}' + summary.bookmarks_imported + '{toast_success_2}' + summary.history_imported + '{toast_success_3}' + displayName;
        showToast(msg);
      }} else {{
        const msg = '{toast_fail_prefix}' + displayName + ': ' + (summary.message || '{toast_fail_default}');
        showToast(msg);
      }}
    }};

    function showToast(text) {{
      const toast = document.getElementById('toast');
      const toastText = document.getElementById('toast-text');
      toastText.textContent = text;
      toast.style.display = 'flex';
      setTimeout(() => {{
        toast.style.display = 'none';
      }}, 5000);
    }}
  </script>
</body>
</html>
"###
        )
    }

    pub fn render_history(storage: &StorageEngine, lang: Language, token: &str) -> String {
        Self::render_history_with_nonce(storage, lang, token, "")
    }

    pub fn render_history_with_nonce(storage: &StorageEngine, lang: Language, token: &str, nonce: &str) -> String {
        let nonce_attr = Self::nonce_attr(nonce);
        let entries = storage.get_recent_history(500).unwrap_or_default();
        let dir = lang.direction();
        let lang_code = lang.code();

        let (page_title, clear_btn_label, empty_label, confirm_msg) = match lang {
            Language::English => (
                "Browsing History",
                "Clear Browsing Data",
                "No browsing history recorded yet.",
                "Are you sure you want to clear all browsing history?",
            ),
            Language::Indonesian => (
                "Riwayat Penjelajahan",
                "Hapus Data Penjelajahan",
                "Belum ada riwayat penjelajahan yang tercatat.",
                "Apakah Anda yakin ingin menghapus seluruh riwayat penjelajahan?",
            ),
            Language::Javanese => (
                "Riwayat Jelajah",
                "Busak Data Jelajah",
                "Durung ana riwayat jelajah sing kecathet.",
                "Apa sampeyan yakin arep mbusak kabeh riwayat jelajah?",
            ),
        };

        let mut list_html = String::new();
        for item in entries {
            let display_time = item.visit_time.split('T').next().unwrap_or(&item.visit_time);
            let safe_time = escape_html(display_time);
            let safe_url = escape_html(&item.url);
            let safe_href = sanitize_href(&item.url);
            let safe_title = escape_html(&item.title);
            list_html.push_str(&format!(
                r#"<div class="history-item">
                    <span class="history-time">{}</span>
                    <a href="{}" class="history-title">{}</a>
                    <span class="history-url">{}</span>
                </div>"#,
                safe_time, safe_href, safe_title, safe_url
            ));
        }

        if list_html.is_empty() {
            list_html = format!(r#"<div class="empty">{}</div>"#, empty_label);
        }

        format!(
            r###"<!DOCTYPE html>
<html lang="{lang_code}" dir="{dir}">
<head>
<meta charset="utf-8">
<title>{page_title} - Golek</title>
<style>
  :root {{
    --bg: #121316;
    --card: #1c1d22;
    --border: #2b2d35;
    --accent: #00d2ff;
    --text: #f0f2f5;
    --secondary: #9aa0ad;
    --font: system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
  }}
  * {{ box-sizing: border-box; margin: 0; padding: 0; }}
  body {{
    background: var(--bg);
    color: var(--text);
    font-family: var(--font);
    direction: ltr;
    text-align: left;
    padding: 40px;
    max-width: 900px;
    margin: 0 auto;
  }}
  .header {{
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 24px;
    padding-bottom: 16px;
    border-bottom: 1px solid var(--border);
  }}
  h1 {{ font-size: 26px; }}
  .clear-btn {{
    background: #ef4444;
    border: none;
    color: white;
    padding: 8px 16px;
    border-radius: 6px;
    cursor: pointer;
    font-size: 13px;
    font-weight: 600;
    transition: opacity 0.2s;
  }}
  .clear-btn:hover {{ opacity: 0.85; }}
  .history-list {{
    display: flex;
    flex-direction: column;
    gap: 8px;
  }}
  .history-item {{
    background: var(--card);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 12px 16px;
    display: flex;
    align-items: center;
    gap: 16px;
  }}
  .history-time {{
    font-size: 12px;
    color: var(--secondary);
    min-width: 80px;
  }}
  .history-title {{
    color: var(--text);
    font-weight: 500;
    text-decoration: none;
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }}
  .history-title:hover {{
    color: var(--accent);
    text-decoration: underline;
  }}
  .history-url {{
    font-size: 12px;
    color: var(--secondary);
    max-width: 250px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    direction: ltr;
    unicode-bidi: isolate;
    text-align: left;
  }}
  .empty {{
    text-align: center;
    padding: 60px 0;
    color: var(--secondary);
    font-size: 16px;
  }}
</style>
</head>
<body>
  <div class="header">
    <h1>{page_title}</h1>
    <button class="clear-btn" id="clear-history-btn">{clear_btn_label}</button>
  </div>
  <div class="history-list">
    {list_html}
  </div>
  <script{nonce_attr}>
    function sendIpc(action, data) {{
      const payload = JSON.stringify({{ action: action, token: "{token}", ...(data || {{}}) }});
      if (window.ipc && typeof window.ipc.postMessage === 'function') {{
        window.ipc.postMessage(payload);
        return;
      }}
      if (window.webkit && window.webkit.messageHandlers && window.webkit.messageHandlers.ipc) {{
        window.webkit.messageHandlers.ipc.postMessage(payload);
        return;
      }}
      window.location.href = 'golek-action://' + encodeURIComponent(payload);
    }}

    function clearAllHistory() {{
      if (confirm('{confirm_msg}')) {{
        sendIpc('clear_history');
        setTimeout(() => location.reload(), 300);
      }}
    }}

    const clearHistoryBtn = document.getElementById('clear-history-btn');
    if (clearHistoryBtn) {{
      clearHistoryBtn.addEventListener('click', clearAllHistory);
    }}
  </script>
</body>
</html>
"###
        )
    }

    pub fn render_bookmarks(storage: &StorageEngine, lang: Language, token: &str) -> String {
        Self::render_bookmarks_with_nonce(storage, lang, token, "")
    }

    pub fn render_bookmarks_with_nonce(storage: &StorageEngine, lang: Language, token: &str, nonce: &str) -> String {
        let nonce_attr = Self::nonce_attr(nonce);
        let entries = storage.get_bookmarks().unwrap_or_default();
        let dir = lang.direction();
        let lang_code = lang.code();

        let (page_title, remove_label, empty_label) = match lang {
            Language::English => (
                "Bookmarks",
                "Remove",
                "No bookmarks saved yet. Click the star icon in the address bar to bookmark any page!",
            ),
            Language::Indonesian => (
                "Markah",
                "Hapus",
                "Belum ada markah tersimpan. Klik ikon bintang di bilah alamat untuk menyimpan halaman!",
            ),
            Language::Javanese => (
                "Tetenger",
                "Busak",
                "Durung ana tetenger sing disimpen. Klik ikon lintang ing bilah alamat kanggo nyimpen kaca!",
            ),
        };

        let mut list_html = String::new();
        for item in entries {
            let safe_url = escape_html(&item.url);
            let safe_href = sanitize_href(&item.url);
            let safe_title = escape_html(&item.title);
            list_html.push_str(&format!(
                r##"<div class="bookmark-item">
                    <span class="bookmark-icon"><svg width="14" height="14" viewBox="0 0 24 24" fill="#fbbf24"><path d="M12 17.27L18.18 21l-1.64-7.03L22 9.24l-7.19-.61L12 2 9.19 8.63 2 9.24l5.46 4.73L5.82 21z"/></svg></span>
                    <a href="{}" class="bookmark-title">{}</a>
                    <span class="bookmark-url">{}</span>
                    <button class="del-btn" data-bookmark-id="{}">{}</button>
                </div>"##,
                safe_href, safe_title, safe_url, item.id, remove_label
            ));
        }

        if list_html.is_empty() {
            list_html = format!(r#"<div class="empty">{}</div>"#, empty_label);
        }

        format!(
            r###"<!DOCTYPE html>
<html lang="{lang_code}" dir="{dir}">
<head>
<meta charset="utf-8">
<title>{page_title} - Golek</title>
<style>
  :root {{
    --bg: #121316;
    --card: #1c1d22;
    --border: #2b2d35;
    --accent: #fbbf24;
    --text: #f0f2f5;
    --secondary: #9aa0ad;
    --font: system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
  }}
  * {{ box-sizing: border-box; margin: 0; padding: 0; }}
  body {{
    background: var(--bg);
    color: var(--text);
    font-family: var(--font);
    direction: ltr;
    text-align: left;
    padding: 40px;
    max-width: 900px;
    margin: 0 auto;
  }}
  h1 {{ font-size: 26px; margin-bottom: 24px; padding-bottom: 16px; border-bottom: 1px solid var(--border); }}
  .bookmarks-list {{ display: flex; flex-direction: column; gap: 8px; }}
  .bookmark-item {{
    background: var(--card);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 12px 16px;
    display: flex;
    align-items: center;
    gap: 14px;
  }}
  .bookmark-icon {{ color: var(--accent); }}
  .bookmark-title {{
    color: var(--text);
    font-weight: 500;
    text-decoration: none;
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }}
  .bookmark-title:hover {{ text-decoration: underline; }}
  .bookmark-url {{
    font-size: 12px;
    color: var(--secondary);
    max-width: 250px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    direction: ltr;
    unicode-bidi: isolate;
    text-align: left;
  }}
  .del-btn {{
    background: transparent;
    border: 1px solid var(--border);
    color: #ef4444;
    padding: 4px 10px;
    border-radius: 6px;
    cursor: pointer;
    font-size: 11px;
  }}
  .del-btn:hover {{ background: rgba(239, 68, 68, 0.1); }}
  .empty {{ text-align: center; padding: 60px 0; color: var(--secondary); font-size: 16px; }}
</style>
</head>
<body>
  <h1>{page_title}</h1>
  <div class="bookmarks-list">
    {list_html}
  </div>
  <script{nonce_attr}>
    function sendIpc(action, data) {{
      const payload = JSON.stringify({{ action: action, token: "{token}", ...(data || {{}}) }});
      if (window.ipc && typeof window.ipc.postMessage === 'function') {{
        window.ipc.postMessage(payload);
        return;
      }}
      if (window.webkit && window.webkit.messageHandlers && window.webkit.messageHandlers.ipc) {{
        window.webkit.messageHandlers.ipc.postMessage(payload);
        return;
      }}
      window.location.href = 'golek-action://' + encodeURIComponent(payload);
    }}

    function deleteBookmark(id) {{
      sendIpc('delete_bookmark', {{ id: id }});
      setTimeout(() => location.reload(), 300);
    }}

    document.querySelectorAll('.del-btn[data-bookmark-id]').forEach((btn) => {{
      btn.addEventListener('click', () => {{
        const id = parseInt(btn.getAttribute('data-bookmark-id'), 10);
        if (!Number.isNaN(id)) deleteBookmark(id);
      }});
    }});
  </script>
</body>
</html>
"###
        )
    }

    pub fn render_downloads(storage: &StorageEngine, lang: Language, _token: &str) -> String {
        Self::render_downloads_with_nonce(storage, lang, _token, "")
    }

    pub fn render_downloads_with_nonce(storage: &StorageEngine, lang: Language, _token: &str, _nonce: &str) -> String {
        let entries = storage.get_downloads().unwrap_or_default();
        let dir = lang.direction();
        let lang_code = lang.code();

        let (page_title, empty_label, completed_badge, failed_badge) = match lang {
            Language::English => ("Downloads", "No downloaded files recorded yet.", "COMPLETED", "FAILED"),
            Language::Indonesian => ("Unduhan", "Belum ada berkas yang diunduh.", "SELESAI", "GAGAL"),
            Language::Javanese => ("Undhuhan", "Durung ana berkas sing diundhuh.", "RAMPUNG", "GAGAL"),
        };

        let mut list_html = String::new();
        for item in entries {
            let safe_filename = escape_html(&item.filename);
            let safe_path = escape_html(&item.path);
            let is_failed = item.status == "failed";
            let (badge_text, badge_class) = if is_failed {
                (failed_badge, "badge failed")
            } else {
                (completed_badge, "badge")
            };
            list_html.push_str(&format!(
                r#"<div class="download-item">
                    <span class="file-icon"><svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/></svg></span>
                    <div class="file-info">
                      <div class="filename">{}</div>
                      <div class="filepath">{}</div>
                    </div>
                    <span class="{}">{}</span>
                </div>"#,
                safe_filename, safe_path, badge_class, badge_text
            ));
        }

        if list_html.is_empty() {
            list_html = format!(r#"<div class="empty">{}</div>"#, empty_label);
        }

        format!(
            r###"<!DOCTYPE html>
<html lang="{lang_code}" dir="{dir}">
<head>
<meta charset="utf-8">
<title>{page_title} - Golek</title>
<style>
  :root {{
    --bg: #121316;
    --card: #1c1d22;
    --border: #2b2d35;
    --accent: #00d2ff;
    --text: #f0f2f5;
    --secondary: #9aa0ad;
    --font: system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
  }}
  * {{ box-sizing: border-box; margin: 0; padding: 0; }}
  body {{
    background: var(--bg);
    color: var(--text);
    font-family: var(--font);
    direction: ltr;
    text-align: left;
    padding: 40px;
    max-width: 900px;
    margin: 0 auto;
  }}
  h1 {{ font-size: 26px; margin-bottom: 24px; padding-bottom: 16px; border-bottom: 1px solid var(--border); }}
  .downloads-list {{ display: flex; flex-direction: column; gap: 8px; }}
  .download-item {{
    background: var(--card);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 12px 16px;
    display: flex;
    align-items: center;
    gap: 16px;
  }}
  .file-icon {{ font-size: 20px; }}
  .file-info {{ flex: 1; }}
  .filename {{ font-weight: 500; font-size: 14px; margin-bottom: 2px; direction: ltr; unicode-bidi: isolate; display: inline-block; text-align: left; }}
  .filepath {{ font-size: 11px; color: var(--secondary); direction: ltr; unicode-bidi: isolate; text-align: left; }}
  .badge {{
    background: rgba(16, 185, 129, 0.15);
    color: #10b981;
    padding: 4px 8px;
    border-radius: 4px;
    font-size: 11px;
    font-weight: 600;
  }}
  .badge.failed {{
    background: rgba(239, 68, 68, 0.15);
    color: #ef4444;
  }}
  .empty {{ text-align: center; padding: 60px 0; color: var(--secondary); font-size: 16px; }}
</style>
</head>
<body>
  <h1>{page_title}</h1>
  <div class="downloads-list">
    {list_html}
  </div>
</body>
</html>
"###
        )
    }

    pub fn render_settings(lang: Language, token: &str) -> String {
        Self::render_settings_with_nonce(lang, token, "")
    }

    pub fn render_settings_with_nonce(lang: Language, token: &str, nonce: &str) -> String {
        let nonce_attr = Self::nonce_attr(nonce);
        let dir = lang.direction();
        let lang_code = lang.code();

        let en_active = if lang == Language::English { " active" } else { "" };
        let id_active = if lang == Language::Indonesian { " active" } else { "" };
        let jv_active = if lang == Language::Javanese { " active" } else { "" };

        let engine_backend = if cfg!(target_os = "windows") {
            "WebView2"
        } else {
            "WebKitGTK 4.1"
        };
        let core_desc = match lang {
            Language::English => format!("Rust + Wry 0.57 + {} + Native Chrome compatibility.", engine_backend),
            Language::Indonesian => format!("Rust + Wry 0.57 + {} + kompatibilitas identitas Chrome natif.", engine_backend),
            Language::Javanese => format!("Rust + Wry 0.57 + {} + kompatibilitas identitas Chrome natif.", engine_backend),
        };

        let (pw_mgr_t, pw_mgr_d, pw_mgr_btn) = match lang {
            Language::English => (
                "Saved Passwords & Credentials",
                "Manage saved logins for domains and subdomains with one-click autofill.",
                "Manage Passwords",
            ),
            Language::Indonesian => (
                "Kata Sandi & Kredensial Tersimpan",
                "Kelola info login untuk domain dan subdomain dengan pengisian otomatis.",
                "Kelola Kata Sandi",
            ),
            Language::Javanese => (
                "Tembung Sandi & Kredensial Disimpen",
                "Atur login sing disimpen kanggo domain lan subdomain kanthi isi otomatis.",
                "Atur Tembung Sandi",
            ),
        };

        let (
            doc_title,
            header_title,
            mig_sec,
            mig_chrome_t,
            mig_chrome_d,
            mig_chrome_btn,
            mig_brave_t,
            mig_brave_d,
            mig_brave_btn,
            mig_ff_t,
            mig_ff_d,
            mig_ff_btn,
            web_sec,
            google_t,
            google_d,
            google_btn,
            gemini_t,
            gemini_d,
            gemini_btn,
            cookie_t,
            cookie_d,
            enabled_badge,
            shield_sec,
            adblock_t,
            adblock_d,
            cosmetic_t,
            cosmetic_d,
            active_badge,
            search_sec,
            search_t,
            search_d,
            search_badge,
            app_sec,
            win_ctrl_t,
            win_ctrl_d,
            win_ctrl_btn,
            tab_close_t,
            tab_close_d,
            tab_close_btn,
            sys_bar_t,
            sys_bar_d,
            sys_bar_btn,
            arch_sec,
            core_t,
            _core_d,
            core_badge,
            toast_win_ctrl,
            toast_tab_close,
            toast_sys_bar,
            toast_importing_prefix,
            toast_import_done_1,
            toast_import_done_2,
            toast_import_done_3,
        ) = match lang {
            Language::English => (
                "Settings - Golek",
                "Golek Settings",
                "Browser Data Migration",
                "Import from Google Chrome",
                "Imports bookmarks and history from your local Google Chrome profile.",
                "Import Chrome",
                "Import from Brave Browser",
                "Imports bookmarks and history from your local Brave profile.",
                "Import Brave",
                "Import from Mozilla Firefox",
                "Imports bookmarks and history from Firefox SQLite databases.",
                "Import Firefox",
                "Web Services & Gemini Assistant",
                "Google Services Sign-in",
                "Launch official Google account authentication page in a dedicated browser tab.",
                "Sign in to Google",
                "Google Gemini Quick Access",
                "Launch Google Gemini in a new tab for research assistance and query analysis.",
                "Launch Gemini",
                "Cookie & Session Storage",
                "Store web cookies and session state locally in the user config profile.",
                "ENABLED",
                "Shields & Privacy Protection",
                "Global Ad & Tracker Blocking",
                "Brave Adblock engine blocking third-party telemetry, ads, and malware.",
                "Cosmetic Element Hiding",
                "Removes empty visual gaps and collapsed ad banners on web pages.",
                "ACTIVE",
                "Search Engine",
                "Default Search Provider",
                "Google Search engine configured for universal omnibox queries.",
                "Google (Default)",
                "Appearance & Window Controls",
                "Window Caption Controls",
                "Show or hide the window caption buttons (Minimize, Maximize, Close) in the tab bar.",
                "Toggle Controls",
                "Tab Close (X) Button",
                "Show or hide the close (X) button on tabs to prevent accidental tab closing.",
                "Toggle Close (X)",
                "System Title Bar",
                "Use OS native window decoration title bar instead of integrated tab bar.",
                "Toggle System Bar",
                "Architecture & Diagnostics",
                "Golek Core Engine",
                "Rust + Wry 0.57 + WebKitGTK 4.1 + Native Chrome spoofing.",
                "v0.2.0",
                "Toggled Window Caption Controls",
                "Toggled Tab Close Button",
                "Toggled System Title Bar",
                "Importing data from ",
                "Successfully imported ",
                " bookmarks and ",
                " history entries from ",
            ),
            Language::Indonesian => (
                "Pengaturan - Golek",
                "Pengaturan Golek",
                "Migrasi Data Peramban",
                "Impor dari Google Chrome",
                "Mengimpor markah dan riwayat penjelajahan dari profil lokal Google Chrome Anda.",
                "Impor Chrome",
                "Impor dari Brave Browser",
                "Mengimpor markah dan riwayat penjelajahan dari profil lokal Brave Anda.",
                "Impor Brave",
                "Impor dari Mozilla Firefox",
                "Mengimpor markah dan riwayat penjelajahan dari basis data SQLite Firefox.",
                "Impor Firefox",
                "Layanan Web & Asisten Gemini",
                "Masuk Layanan Google",
                "Buka halaman autentikasi resmi akun Google di tab baru.",
                "Masuk ke Google",
                "Akses Cepat Google Gemini",
                "Buka Google Gemini di tab baru untuk bantuan riset dan analisis informasi.",
                "Buka Gemini",
                "Penyimpanan Cookie & Sesi",
                "Simpan cookie web dan sesi aktif secara lokal pada profil pengguna.",
                "AKTIF",
                "Perlindungan Privasi & Shield",
                "Pemblokiran Iklan & Pelacak Global",
                "Mesin Brave Adblock memblokir telemetri pihak ketiga, iklan, dan malware.",
                "Penyembunyian Elemen Kosmetik",
                "Menghapus celah kosong dan spanduk iklan pada halaman web.",
                "AKTIF",
                "Mesin Pencari",
                "Penyedia Pencarian Bawaan",
                "Google Search dikonfigurasi secara bawaan untuk pencarian bilah alamat.",
                "Google (Bawaan)",
                "Tampilan & Kontrol Jendela",
                "Tombol Kontrol Jendela",
                "Tampilkan atau sembunyikan tombol kontrol jendela (Perkecil, Perbesar, Tutup) di bilah tab.",
                "Ubah Kontrol",
                "Tombol Tutup Tab (X)",
                "Tampilkan atau sembunyikan tombol tutup (X) pada tab untuk mencegah penutupan tidak sengaja.",
                "Ubah Tombol (X)",
                "Bilah Judul Sistem",
                "Gunakan bilah judul bawaan sistem operasi alih-alih bilah tab terintegrasi.",
                "Ubah Bilah Sistem",
                "Arsitektur & Diagnostik",
                "Mesin Inti Golek",
                "Rust + Wry 0.57 + WebKitGTK 4.1 + kompatibilitas identitas Chrome natif.",
                "v0.2.0",
                "Tombol kontrol jendela diperbarui",
                "Tombol tutup tab diperbarui",
                "Bilah judul sistem diperbarui",
                "Mengimpor data dari ",
                "Berhasil mengimpor ",
                " markah dan ",
                " riwayat dari ",
            ),
            Language::Javanese => (
                "Setelan - Golek",
                "Setelan Golek",
                "Migrasi Data Peramban",
                "Impor saka Google Chrome",
                "Ngimpor tetenger lan riwayat jelajah saka profil lokal Google Chrome sampeyan.",
                "Impor Chrome",
                "Impor saka Brave Browser",
                "Ngimpor tetenger lan riwayat jelajah saka profil lokal Brave sampeyan.",
                "Impor Brave",
                "Impor saka Mozilla Firefox",
                "Ngimpor tetenger lan riwayat jelajah saka basis data SQLite Firefox.",
                "Impor Firefox",
                "Layanan Web & Asisten Gemini",
                "Mlebu Layanan Google",
                "Bukak kaca autentikasi resmi akun Google ing tab anyar.",
                "Mlebu Google",
                "Akses Cepet Google Gemini",
                "Bukak Google Gemini ing tab anyar kanggo pitulungan riset lan analisis informasi.",
                "Bukak Gemini",
                "Panyimpenan Cookie & Sesi",
                "Simpen cookie web lan sesi aktif sacara lokal ing profil panganggo.",
                "URIP",
                "Pangayoman Privasi & Shield",
                "Blokir Iklan & Pelacak Global",
                "Mesin Brave Adblock mblokir telemetri pihak katelu, iklan, lan malware.",
                "Ndelikake Elemen Kosmetik",
                "Mbusak celah kosong lan spanduk iklan ing kaca web supaya tetep resik.",
                "AKTIF",
                "Mesin Pangluru",
                "Penyedia Pangluru Baku",
                "Google Search ditata minangka mesin pangluru baku kanggo bilah alamat.",
                "Google (Baku)",
                "Tampilan & Kontrol Jendhela",
                "Tombol Kontrol Jendhela",
                "Tuduhake utawa delikake tombol kontrol jendhela (Cilikake, Gedhekake, Tutup) ing bilah tab.",
                "Ganti Kontrol",
                "Tombol Tutup Tab (X)",
                "Tuduhake utawa delikake tombol tutup (X) ing tab supaya ora ora sengaja ketutup.",
                "Ganti Tombol (X)",
                "Bilah Judhul Sistem",
                "Gunakake bilah judhul asli sistem operasi tinimbang bilah tab terintegrasi.",
                "Ganti Bilah Sistem",
                "Arsitektur & Diagnostik",
                "Mesin Inti Golek",
                "Rust + Wry 0.57 + WebKitGTK 4.1 + kompatibilitas identitas Chrome natif.",
                "v0.2.0",
                "Tombol kontrol jendhela diganti",
                "Tombol tutup tab diganti",
                "Bilah judhul sistem diganti",
                "Ngimpor data saka ",
                "Kasil ngimpor ",
                " tetenger lan ",
                " riwayat saka ",
            ),
        };

        format!(
            r###"<!DOCTYPE html>
<html lang="{lang_code}" dir="{dir}">
<head>
<meta charset="utf-8">
<title>{doc_title}</title>
<style>
  :root {{
    --bg: #0f1013;
    --card: #18191f;
    --border: #282a33;
    --accent: #00d2ff;
    --accent-gemini: #a855f7;
    --text: #f0f2f5;
    --secondary: #9aa0ad;
    --font: system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
  }}
  * {{ box-sizing: border-box; margin: 0; padding: 0; }}
  body {{
    background: var(--bg);
    color: var(--text);
    font-family: var(--font);
    direction: ltr;
    text-align: left;
    padding: 40px;
    max-width: 820px;
    margin: 0 auto;
  }}
  .header-wrap {{
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 24px;
    padding-bottom: 16px;
    border-bottom: 1px solid var(--border);
    gap: 16px;
    flex-wrap: wrap;
  }}
  h1 {{ font-size: 26px; }}
  .lang-toggle-bar {{
    display: flex;
    gap: 6px;
    background: rgba(255, 255, 255, 0.05);
    padding: 4px;
    border-radius: 8px;
    border: 1px solid var(--border);
  }}
  .lang-btn {{
    background: transparent;
    border: none;
    color: var(--secondary);
    padding: 6px 14px;
    border-radius: 6px;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    transition: all 0.15s;
  }}
  .lang-btn:hover {{
    color: var(--text);
  }}
  .lang-btn.active {{
    background: var(--accent);
    color: #000000;
  }}
  .section {{
    background: var(--card);
    border: 1px solid var(--border);
    border-radius: 12px;
    padding: 20px;
    margin-bottom: 20px;
  }}
  .section-title {{ font-size: 16px; font-weight: 600; margin-bottom: 12px; color: #ffffff; }}
  .setting-row {{
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 16px;
    padding: 14px 0;
    border-bottom: 1px solid rgba(255,255,255,0.05);
  }}
  .setting-row:last-child {{ border-bottom: none; }}
  .setting-desc {{ font-size: 12px; color: var(--secondary); margin-top: 4px; line-height: 1.5; }}
  .badge {{
    background: rgba(0, 210, 255, 0.15);
    color: var(--accent);
    padding: 5px 10px;
    border-radius: 6px;
    font-size: 11px;
    font-weight: 600;
    flex-shrink: 0;
  }}
  .badge.purple {{
    background: rgba(168, 85, 247, 0.18);
    color: var(--accent-gemini);
  }}
  .badge.green {{
    background: rgba(16, 185, 129, 0.18);
    color: #10b981;
  }}
  .btn-action {{
    background: rgba(255, 255, 255, 0.08);
    border: 1px solid var(--border);
    color: var(--text);
    padding: 6px 14px;
    border-radius: 6px;
    font-size: 12px;
    font-weight: 500;
    cursor: pointer;
    transition: background 0.15s, border-color 0.15s;
    font-family: inherit;
    flex-shrink: 0;
  }}
  .btn-action:hover {{
    background: rgba(0, 210, 255, 0.15);
    border-color: var(--accent);
  }}
  .btn-action.purple:hover {{
    background: rgba(168, 85, 247, 0.2);
    border-color: var(--accent-gemini);
  }}
  .toast {{
    position: fixed;
    bottom: 20px;
    right: 20px;
    background: #1e2028;
    border: 1px solid var(--accent);
    color: #fff;
    padding: 12px 20px;
    border-radius: 8px;
    display: none;
    font-size: 13px;
    box-shadow: 0 10px 25px rgba(0, 0, 0, 0.5);
    z-index: 1000;
  }}
</style>
</head>
<body>
  <div class="header-wrap">
    <h1>{header_title}</h1>
    <div class="lang-toggle-bar">
      <button class="lang-btn{en_active}" data-lang="en">English</button>
      <button class="lang-btn{id_active}" data-lang="id">Indonesia</button>
      <button class="lang-btn{jv_active}" data-lang="jv">Jawa</button>
    </div>
  </div>

  <!-- Data Migration Section -->
  <div class="section">
    <div class="section-title">{mig_sec}</div>
    <div class="setting-row">
      <div>
        <div>{mig_chrome_t}</div>
        <div class="setting-desc">{mig_chrome_d}</div>
      </div>
      <button class="btn-action" data-import="google-chrome">{mig_chrome_btn}</button>
    </div>
    <div class="setting-row">
      <div>
        <div>{mig_brave_t}</div>
        <div class="setting-desc">{mig_brave_d}</div>
      </div>
      <button class="btn-action" data-import="brave">{mig_brave_btn}</button>
    </div>
    <div class="setting-row">
      <div>
        <div>{mig_ff_t}</div>
        <div class="setting-desc">{mig_ff_d}</div>
      </div>
      <button class="btn-action" data-import="firefox">{mig_ff_btn}</button>
    </div>
  </div>

  <!-- Google & Gemini AI Integration -->
  <div class="section">
    <div class="section-title">{web_sec}</div>
    <div class="setting-row">
      <div>
        <div>{google_t}</div>
        <div class="setting-desc">{google_d}</div>
      </div>
      <button class="btn-action" data-action="google-login">{google_btn}</button>
    </div>
    <div class="setting-row">
      <div>
        <div>{gemini_t}</div>
        <div class="setting-desc">{gemini_d}</div>
      </div>
      <button class="btn-action purple" data-action="open-gemini">{gemini_btn}</button>
    </div>
    <div class="setting-row">
      <div>
        <div>{cookie_t}</div>
        <div class="setting-desc">{cookie_d}</div>
      </div>
      <span class="badge green">{enabled_badge}</span>
    </div>
    <div class="setting-row">
      <div>
        <div>{pw_mgr_t}</div>
        <div class="setting-desc">{pw_mgr_d}</div>
      </div>
      <a class="btn-action" href="golek://passwords" style="text-decoration:none;">{pw_mgr_btn}</a>
    </div>
  </div>

  <!-- Shields Section -->
  <div class="section">
    <div class="section-title">{shield_sec}</div>
    <div class="setting-row">
      <div>
        <div>{adblock_t}</div>
        <div class="setting-desc">{adblock_d}</div>
      </div>
      <span class="badge">{active_badge}</span>
    </div>
    <div class="setting-row">
      <div>
        <div>{cosmetic_t}</div>
        <div class="setting-desc">{cosmetic_d}</div>
      </div>
      <span class="badge">{active_badge}</span>
    </div>
  </div>

  <!-- Search Engine -->
  <div class="section">
    <div class="section-title">{search_sec}</div>
    <div class="setting-row">
      <div>
        <div>{search_t}</div>
        <div class="setting-desc">{search_d}</div>
      </div>
      <span class="badge">{search_badge}</span>
    </div>
  </div>

  <!-- Appearance & Window Controls -->
  <div class="section">
    <div class="section-title">{app_sec}</div>
    <div class="setting-row">
      <div>
        <div>{win_ctrl_t}</div>
        <div class="setting-desc">{win_ctrl_d}</div>
      </div>
      <button class="btn-action" data-action="toggle-window-controls">{win_ctrl_btn}</button>
    </div>
    <div class="setting-row">
      <div>
        <div>{tab_close_t}</div>
        <div class="setting-desc">{tab_close_d}</div>
      </div>
      <button class="btn-action" data-action="toggle-tab-close">{tab_close_btn}</button>
    </div>
    <div class="setting-row">
      <div>
        <div>{sys_bar_t}</div>
        <div class="setting-desc">{sys_bar_d}</div>
      </div>
      <button class="btn-action" data-action="toggle-system-titlebar">{sys_bar_btn}</button>
    </div>
  </div>

  <!-- Engine Info -->
  <div class="section">
    <div class="section-title">{arch_sec}</div>
    <div class="setting-row">
      <div>
        <div>{core_t}</div>
        <div class="setting-desc">{core_desc}</div>
      </div>
      <span class="badge">{core_badge}</span>
    </div>
  </div>

  <div class="toast" id="toast"></div>

  <script{nonce_attr}>
    function sendIpc(action, data) {{
      const payload = JSON.stringify({{ action: action, token: "{token}", ...(data || {{}}) }});
      if (window.ipc && typeof window.ipc.postMessage === 'function') {{
        window.ipc.postMessage(payload);
        return;
      }}
      if (window.webkit && window.webkit.messageHandlers && window.webkit.messageHandlers.ipc) {{
        window.webkit.messageHandlers.ipc.postMessage(payload);
        return;
      }}
      window.location.href = 'golek-action://' + encodeURIComponent(payload);
    }}

    function switchLang(code) {{
      sendIpc('set_language', {{ target: code }});
      setTimeout(() => location.reload(), 200);
    }}

    function toggleWindowControls() {{
      sendIpc('toggle_window_controls');
      showToast('{toast_win_ctrl}');
    }}

    function toggleTabClose() {{
      sendIpc('toggle_tab_close');
      showToast('{toast_tab_close}');
    }}

    function toggleSystemTitlebar() {{
      sendIpc('toggle_decorations');
      showToast('{toast_sys_bar}');
    }}

    const browserNames = {{
      'google-chrome': 'Google Chrome',
      'chromium': 'Chromium',
      'brave': 'Brave',
      'microsoft-edge': 'Microsoft Edge',
      'firefox': 'Firefox'
    }};

    function runImport(browser) {{
      const bName = browserNames[browser] || browser;
      showToast('{toast_importing_prefix}' + bName + '...');
      sendIpc('import_data', {{ target: browser }});
    }}

    function loginGoogle() {{
      sendIpc('google_login');
    }}

    function openGemini() {{
      sendIpc('open_gemini');
    }}

    document.querySelectorAll('[data-lang]').forEach((btn) => {{
      btn.addEventListener('click', () => switchLang(btn.getAttribute('data-lang')));
    }});
    document.querySelectorAll('[data-import]').forEach((btn) => {{
      btn.addEventListener('click', () => runImport(btn.getAttribute('data-import')));
    }});
    document.querySelectorAll('[data-action]').forEach((btn) => {{
      btn.addEventListener('click', () => {{
        const act = btn.getAttribute('data-action');
        if (act === 'google-login') loginGoogle();
        else if (act === 'open-gemini') openGemini();
        else if (act === 'toggle-window-controls') toggleWindowControls();
        else if (act === 'toggle-tab-close') toggleTabClose();
        else if (act === 'toggle-system-titlebar') toggleSystemTitlebar();
      }});
    }});

    window.golekOnImportFinished = function(summary) {{
      const bName = browserNames[summary.browser_name] || summary.browser_name;
      showToast('{toast_import_done_1}' + summary.bookmarks_imported + '{toast_import_done_2}' + summary.history_imported + '{toast_import_done_3}' + bName);
    }};

    function showToast(msg) {{
      const t = document.getElementById('toast');
      t.textContent = msg;
      t.style.display = 'block';
      setTimeout(() => {{ t.style.display = 'none'; }}, 5000);
    }}
  </script>
</body>
</html>
"###
        )
    }

    pub fn render_passwords(storage: &StorageEngine, lang: Language, token: &str) -> String {
        Self::render_passwords_with_nonce(storage, lang, token, "")
    }

    pub fn render_passwords_with_nonce(
        storage: &StorageEngine,
        lang: Language,
        token: &str,
        nonce: &str,
    ) -> String {
        let nonce_attr = Self::nonce_attr(nonce);
        let entries = storage.get_credentials().unwrap_or_default();
        let dir = lang.direction();
        let lang_code = lang.code();

        let (
            page_title,
            subtitle,
            domain_ph,
            user_ph,
            pass_ph,
            subdomain_label,
            save_btn_label,
            show_label,
            hide_label,
            remove_label,
            sub_badge_on,
            sub_badge_off,
            empty_label,
            _saved_toast,
        ) = match lang {
            Language::English => (
                "Saved Passwords",
                "Save login credentials for an exact domain/subdomain or enable subdomain matching (*.domain.com).",
                "Domain or host:port (e.g. app.example.com, example.com, or 192.168.1.1:8080)",
                "Username or email",
                "Password",
                "Include all subdomains (*.domain)",
                "Save Credential",
                "Show",
                "Hide",
                "Remove",
                "Domain + Subdomains",
                "Exact Host Only",
                "No saved credentials yet. Log in on any website or add one above.",
                "Credential saved!",
            ),
            Language::Indonesian => (
                "Kata Sandi Tersimpan",
                "Simpan kredensial login untuk domain/subdomain tertentu atau aktifkan pencocokan subdomain (*.domain.com).",
                "Domain atau host:port (mis. app.example.com, example.com, atau 192.168.1.1:8080)",
                "Nama pengguna atau email",
                "Kata sandi",
                "Sertakan semua subdomain (*.domain)",
                "Simpan Kredensial",
                "Lihat",
                "Sembunyikan",
                "Hapus",
                "Domain + Subdomain",
                "Host Persis Saja",
                "Belum ada kredensial tersimpan. Login di situs web atau tambahkan di atas.",
                "Kredensial disimpan!",
            ),
            Language::Javanese => (
                "Tembung Sandi Disimpen",
                "Simpen kredensial login kanggo domain/subdomain tartamtu utawa aktifake subdomain (*.domain.com).",
                "Domain utawa host:port (contone app.example.com, example.com, utawa 192.168.1.1:8080)",
                "Jeneng panganggo utawa email",
                "Tembung sandi",
                "Kalebu kabeh subdomain (*.domain)",
                "Simpen Kredensial",
                "Deleng",
                "Delikake",
                "Busak",
                "Domain + Subdomain",
                "Host Persis Wae",
                "Durung ana kredensial disimpen. Mlebu ing situs web utawa tambahake ing ndhuwur.",
                "Kredensial disimpen!",
            ),
        };

        let mut list_html = String::new();
        for item in entries {
            let safe_domain = escape_html(&item.domain);
            let safe_user = if item.username.trim().is_empty() {
                "(Password / PIN only)".to_string()
            } else {
                escape_html(&item.username)
            };
            let safe_pass = escape_html(&item.password);
            let badge_text = if item.include_subdomains {
                sub_badge_on
            } else {
                sub_badge_off
            };
            let badge_class = if item.include_subdomains {
                "scope-badge sub"
            } else {
                "scope-badge"
            };
            list_html.push_str(&format!(
                r##"<div class="cred-item">
                    <div class="cred-main">
                        <div class="cred-domain"><span>{safe_domain}</span> <span class="{badge_class}">{badge_text}</span></div>
                        <div class="cred-user">{safe_user}</div>
                    </div>
                    <input type="password" class="cred-pass" value="{safe_pass}" readonly>
                    <button class="toggle-btn" type="button">{show_label}</button>
                    <button class="del-btn" type="button" data-cred-id="{}">{remove_label}</button>
                </div>"##,
                item.id
            ));
        }

        if list_html.is_empty() {
            list_html = format!(r#"<div class="empty">{}</div>"#, empty_label);
        }

        format!(
            r###"<!DOCTYPE html>
<html lang="{lang_code}" dir="{dir}">
<head>
<meta charset="utf-8">
<title>{page_title} - Golek</title>
<style>
  :root {{
    --bg: #0f1013;
    --card: #18191f;
    --border: #282a33;
    --accent: #00d2ff;
    --text: #f0f2f5;
    --secondary: #9aa0ad;
    --font: system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
  }}
  * {{ box-sizing: border-box; margin: 0; padding: 0; }}
  body {{
    background: var(--bg);
    color: var(--text);
    font-family: var(--font);
    direction: ltr;
    text-align: left;
    padding: 40px;
    max-width: 900px;
    margin: 0 auto;
  }}
  h1 {{ font-size: 26px; margin-bottom: 6px; }}
  .subtitle {{ color: var(--secondary); font-size: 13px; margin-bottom: 24px; padding-bottom: 16px; border-bottom: 1px solid var(--border); }}
  .add-card {{
    background: var(--card);
    border: 1px solid var(--border);
    border-radius: 12px;
    padding: 18px;
    margin-bottom: 24px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }}
  .form-row {{
    display: grid;
    grid-template-columns: 1.4fr 1fr 1fr;
    gap: 10px;
  }}
  .input-field {{
    background: #101116;
    border: 1px solid var(--border);
    color: var(--text);
    padding: 9px 12px;
    border-radius: 8px;
    font-size: 13px;
    outline: none;
  }}
  .input-field:focus {{ border-color: var(--accent); }}
  .form-actions {{
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
  }}
  .check-wrap {{
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    color: var(--secondary);
    cursor: pointer;
  }}
  .save-btn {{
    background: var(--accent);
    border: none;
    color: #050810;
    padding: 8px 16px;
    border-radius: 8px;
    font-size: 13px;
    font-weight: 700;
    cursor: pointer;
  }}
  .save-btn:hover {{ opacity: 0.9; }}
  .cred-list {{ display: flex; flex-direction: column; gap: 10px; }}
  .cred-item {{
    background: var(--card);
    border: 1px solid var(--border);
    border-radius: 10px;
    padding: 12px 16px;
    display: flex;
    align-items: center;
    gap: 12px;
  }}
  .cred-main {{ flex: 1; min-width: 0; }}
  .cred-domain {{ font-weight: 600; font-size: 14px; display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }}
  .cred-user {{ font-size: 12px; color: var(--secondary); margin-top: 2px; }}
  .scope-badge {{
    font-size: 10px;
    padding: 2px 7px;
    border-radius: 999px;
    background: rgba(255,255,255,0.08);
    color: var(--secondary);
  }}
  .scope-badge.sub {{
    background: rgba(0, 210, 255, 0.14);
    color: var(--accent);
  }}
  .cred-pass {{
    background: #101116;
    border: 1px solid var(--border);
    color: var(--text);
    padding: 6px 10px;
    border-radius: 6px;
    font-size: 12px;
    width: 160px;
  }}
  .toggle-btn {{
    background: rgba(255,255,255,0.07);
    border: 1px solid var(--border);
    color: var(--text);
    padding: 5px 10px;
    border-radius: 6px;
    cursor: pointer;
    font-size: 11px;
  }}
  .del-btn {{
    background: transparent;
    border: 1px solid var(--border);
    color: #ef4444;
    padding: 5px 10px;
    border-radius: 6px;
    cursor: pointer;
    font-size: 11px;
  }}
  .del-btn:hover {{ background: rgba(239, 68, 68, 0.12); }}
  .empty {{ text-align: center; padding: 48px 0; color: var(--secondary); font-size: 14px; }}
</style>
</head>
<body>
  <h1>{page_title}</h1>
  <p class="subtitle">{subtitle}</p>

  <form class="add-card" id="add-cred-form">
    <div class="form-row">
      <input type="text" class="input-field" id="cred-domain" placeholder="{domain_ph}" required>
      <input type="text" class="input-field" id="cred-user" placeholder="{user_ph}">
      <input type="password" class="input-field" id="cred-pass" placeholder="{pass_ph}" required>
    </div>
    <div class="form-actions">
      <label class="check-wrap">
        <input type="checkbox" id="cred-subdomains" checked>
        <span>{subdomain_label}</span>
      </label>
      <button type="submit" class="save-btn">{save_btn_label}</button>
    </div>
  </form>

  <div class="cred-list">
    {list_html}
  </div>

  <script{nonce_attr}>
    function sendIpc(action, data) {{
      const payload = JSON.stringify({{ action: action, token: "{token}", ...(data || {{}}) }});
      if (window.ipc && typeof window.ipc.postMessage === 'function') {{
        window.ipc.postMessage(payload);
        return;
      }}
      if (window.webkit && window.webkit.messageHandlers && window.webkit.messageHandlers.ipc) {{
        window.webkit.messageHandlers.ipc.postMessage(payload);
        return;
      }}
      window.location.href = 'golek-action://' + encodeURIComponent(payload);
    }}

    document.getElementById('add-cred-form').addEventListener('submit', (e) => {{
      e.preventDefault();
      const domain = document.getElementById('cred-domain').value.trim();
      const username = document.getElementById('cred-user').value.trim();
      const password = document.getElementById('cred-pass').value;
      const include_subdomains = document.getElementById('cred-subdomains').checked;
      if (!domain || !password) return;
      sendIpc('save_credential', {{ domain, username, password, include_subdomains }});
      setTimeout(() => location.reload(), 250);
    }});

    document.querySelectorAll('.toggle-btn').forEach((btn) => {{
      btn.addEventListener('click', () => {{
        const input = btn.previousElementSibling;
        if (!input) return;
        const isPw = input.type === 'password';
        input.type = isPw ? 'text' : 'password';
        btn.textContent = isPw ? '{hide_label}' : '{show_label}';
      }});
    }});

    document.querySelectorAll('.del-btn[data-cred-id]').forEach((btn) => {{
      btn.addEventListener('click', () => {{
        const id = parseInt(btn.getAttribute('data-cred-id'), 10);
        if (!Number.isNaN(id)) {{
          sendIpc('delete_credential', {{ id }});
          setTimeout(() => location.reload(), 250);
        }}
      }});
    }});
  </script>
</body>
</html>
"###
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_escape_html() {
        assert_eq!(escape_html("<script>alert('xss')</script>"), "&lt;script&gt;alert(&#39;xss&#39;)&lt;/script&gt;");
        assert_eq!(escape_html("Hello & \"World\""), "Hello &amp; &quot;World&quot;");
    }

    #[test]
    fn test_sanitize_href() {
        assert_eq!(sanitize_href("javascript:alert(1)"), "#");
        assert_eq!(sanitize_href("JAVASCRIPT:void(0)"), "#");
        assert_eq!(sanitize_href("data:text/html,evil"), "#");
        assert_eq!(sanitize_href("https://golek.org"), "https://golek.org");
        assert_eq!(sanitize_href("http://example.com"), "http://example.com");
        assert_eq!(sanitize_href("golek://settings"), "golek://settings");
    }

    #[test]
    fn test_render_settings_contains_accurate_descriptions() {
        let test_token = "secret_nonce_abc123";

        let en_html = InternalPages::render_settings(Language::English, test_token);
        assert!(en_html.contains("Web Services & Gemini Assistant"));
        assert!(en_html.contains("Google Gemini Quick Access"));
        assert!(en_html.contains("Cookie & Session Storage"));
        assert!(en_html.contains("dir=\"ltr\""));
        assert!(!en_html.contains("dir=\"rtl\""));
        assert!(en_html.contains(test_token));

        let id_html = InternalPages::render_settings(Language::Indonesian, test_token);
        assert!(id_html.contains("Pengaturan Golek"));
        assert!(id_html.contains("Layanan Web & Asisten Gemini"));
        assert!(id_html.contains("dir=\"ltr\""));
        assert!(!id_html.contains("dir=\"rtl\""));
        assert!(id_html.contains(test_token));

        let jv_html = InternalPages::render_settings(Language::Javanese, test_token);
        assert!(jv_html.contains("Setelan Golek"));
        assert!(jv_html.contains("Layanan Web & Asisten Gemini"));
        assert!(jv_html.contains("dir=\"ltr\""));
        assert!(!jv_html.contains("dir=\"rtl\""));
        assert!(jv_html.contains(test_token));
    }

    #[test]
    fn test_render_newtab_trilingual_ltr() {
        let test_token = "newtab_token_xyz987";

        let en_newtab = InternalPages::render_newtab(500, Language::English, test_token);
        assert!(en_newtab.contains("dir=\"ltr\""));
        assert!(en_newtab.contains("lang=\"en\""));
        assert!(en_newtab.contains("Welcome to Golek"));
        assert!(en_newtab.contains(test_token));

        let id_newtab = InternalPages::render_newtab(500, Language::Indonesian, test_token);
        assert!(id_newtab.contains("dir=\"ltr\""));
        assert!(id_newtab.contains("lang=\"id\""));
        assert!(id_newtab.contains("Selamat Datang di Golek"));
        assert!(id_newtab.contains(test_token));

        let jv_newtab = InternalPages::render_newtab(500, Language::Javanese, test_token);
        assert!(jv_newtab.contains("dir=\"ltr\""));
        assert!(jv_newtab.contains("lang=\"jv\""));
        assert!(jv_newtab.contains("Sugeng Rawuh ing Golek"));
        assert!(jv_newtab.contains(test_token));
    }

    #[test]
    fn test_render_with_nonce_csp_compliance() {
        let token = "tok_123";
        let nonce = "nonce_deadbeef";

        let newtab = InternalPages::render_newtab_with_nonce(10, Language::English, token, nonce);
        assert!(newtab.contains("<script nonce=\"nonce_deadbeef\">"));
        assert!(!newtab.contains("onclick="));

        let settings_en = InternalPages::render_settings_with_nonce(Language::English, token, nonce);
        assert!(settings_en.contains("<script nonce=\"nonce_deadbeef\">"));
        assert!(!settings_en.contains("onclick="));

        let settings_id = InternalPages::render_settings_with_nonce(Language::Indonesian, token, nonce);
        assert!(settings_id.contains("<script nonce=\"nonce_deadbeef\">"));
        assert!(!settings_id.contains("onclick="));

        let settings_jv = InternalPages::render_settings_with_nonce(Language::Javanese, token, nonce);
        assert!(settings_jv.contains("<script nonce=\"nonce_deadbeef\">"));
        assert!(!settings_jv.contains("onclick="));

        let storage = StorageEngine::new_in_memory().unwrap();
        storage.save_credential("example.com", "user@example.com", "pw123", true).unwrap();
        let pw_page = InternalPages::render_passwords_with_nonce(&storage, Language::English, token, nonce);
        assert!(pw_page.contains("<script nonce=\"nonce_deadbeef\">"));
        assert!(pw_page.contains("example.com"));
        assert!(pw_page.contains("Domain + Subdomains"));
        assert!(!pw_page.contains("onclick="));
    }
}
