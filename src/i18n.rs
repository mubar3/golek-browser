use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    English,
    Indonesian,
    Javanese,
}

impl Default for Language {
    fn default() -> Self {
        Language::English
    }
}

impl Language {
    pub fn from_code(code: &str) -> Self {
        let lower = code.trim().to_lowercase();
        if lower.starts_with("id") || lower.starts_with("in") {
            Language::Indonesian
        } else if lower.starts_with("jv") || lower.starts_with("jw") {
            Language::Javanese
        } else {
            Language::English
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Language::English => "en",
            Language::Indonesian => "id",
            Language::Javanese => "jv",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            Language::English => "English",
            Language::Indonesian => "Bahasa Indonesia",
            Language::Javanese => "Basa Jawa",
        }
    }

    pub fn is_rtl(&self) -> bool {
        false
    }

    pub fn direction(&self) -> &'static str {
        "ltr"
    }

    pub fn next(&self) -> Self {
        match self {
            Language::English => Language::Indonesian,
            Language::Indonesian => Language::Javanese,
            Language::Javanese => Language::English,
        }
    }

    // --- Tab and Window UI Strings ---
    pub fn new_tab(&self) -> &'static str {
        match self {
            Language::English => "New Tab",
            Language::Indonesian => "Tab Baru",
            Language::Javanese => "Tab Anyar",
        }
    }

    pub fn open_link_in_new_tab(&self) -> &'static str {
        match self {
            Language::English => "Open link in new tab",
            Language::Indonesian => "Buka tautan di tab baru",
            Language::Javanese => "Bukak tautan ing tab anyar",
        }
    }

    pub fn close_tab(&self) -> &'static str {
        match self {
            Language::English => "Close Tab",
            Language::Indonesian => "Tutup Tab",
            Language::Javanese => "Tutup Tab",
        }
    }

    pub fn close_other_tabs(&self) -> &'static str {
        match self {
            Language::English => "Close Other Tabs",
            Language::Indonesian => "Tutup Tab Lainnya",
            Language::Javanese => "Tutup Tab Liyane",
        }
    }

    pub fn close_tabs_to_right(&self) -> &'static str {
        match self {
            Language::English => "Close Tabs to the Right",
            Language::Indonesian => "Tutup Tab di Sebelah Kanan",
            Language::Javanese => "Tutup Tab ing Sisih Tengen",
        }
    }

    pub fn duplicate_tab(&self) -> &'static str {
        match self {
            Language::English => "Duplicate Tab",
            Language::Indonesian => "Duplikat Tab",
            Language::Javanese => "Duplikat Tab",
        }
    }

    pub fn pin_tab(&self) -> &'static str {
        match self {
            Language::English => "Pin Tab",
            Language::Indonesian => "Sematkan Tab",
            Language::Javanese => "Sematake Tab",
        }
    }

    pub fn unpin_tab(&self) -> &'static str {
        match self {
            Language::English => "Unpin Tab",
            Language::Indonesian => "Lepas Sematan Tab",
            Language::Javanese => "Copot Sematan Tab",
        }
    }

    pub fn keep_tab_in_background(&self) -> &'static str {
        match self {
            Language::English => "Keep Active in Background",
            Language::Indonesian => "Tetap Aktif di Latar Belakang",
            Language::Javanese => "Tetep Urip ing Latar Mburi",
        }
    }

    pub fn reload(&self) -> &'static str {
        match self {
            Language::English => "Reload",
            Language::Indonesian => "Muat Ulang",
            Language::Javanese => "Muat Ulang",
        }
    }

    pub fn reopen_closed_tab(&self) -> &'static str {
        match self {
            Language::English => "Reopen Closed Tab",
            Language::Indonesian => "Buka Kembali Tab Tertutup",
            Language::Javanese => "Bukak Maneh Tab sing Ditutup",
        }
    }

    // --- Window Controls ---
    pub fn toggle_window_controls(&self) -> &'static str {
        match self {
            Language::English => "Window Caption Controls",
            Language::Indonesian => "Tombol Kontrol Jendela",
            Language::Javanese => "Tombol Kontrol Jendhela",
        }
    }

    pub fn toggle_tab_close_btn(&self) -> &'static str {
        match self {
            Language::English => "Tab Close (X) Button",
            Language::Indonesian => "Tombol Tutup Tab (X)",
            Language::Javanese => "Tombol Tutup Tab (X)",
        }
    }

    pub fn toggle_system_titlebar(&self) -> &'static str {
        match self {
            Language::English => "Use System Title Bar",
            Language::Indonesian => "Gunakan Bilah Judul Sistem",
            Language::Javanese => "Gunakake Bilah Judhul Sistem",
        }
    }

    // --- Menu & Navigation Strings ---
    pub fn history(&self) -> &'static str {
        match self {
            Language::English => "Browsing History",
            Language::Indonesian => "Riwayat Penjelajahan",
            Language::Javanese => "Riwayat Jelajah",
        }
    }

    pub fn bookmarks(&self) -> &'static str {
        match self {
            Language::English => "Bookmarks",
            Language::Indonesian => "Markah",
            Language::Javanese => "Tetenger",
        }
    }

    pub fn downloads(&self) -> &'static str {
        match self {
            Language::English => "Downloads",
            Language::Indonesian => "Unduhan",
            Language::Javanese => "Undhuhan",
        }
    }

    pub fn passwords(&self) -> &'static str {
        match self {
            Language::English => "Saved Passwords",
            Language::Indonesian => "Kata Sandi Tersimpan",
            Language::Javanese => "Tembung Sandi Disimpen",
        }
    }

    pub fn settings(&self) -> &'static str {
        match self {
            Language::English => "Settings",
            Language::Indonesian => "Pengaturan",
            Language::Javanese => "Setelan",
        }
    }

    pub fn google_login(&self) -> &'static str {
        match self {
            Language::English => "Sign in to Google Account",
            Language::Indonesian => "Masuk ke Akun Google",
            Language::Javanese => "Mlebu menyang Akun Google",
        }
    }

    pub fn gemini_ai(&self) -> &'static str {
        match self {
            Language::English => "Gemini AI Copilot",
            Language::Indonesian => "Asisten AI Gemini",
            Language::Javanese => "Asisten AI Gemini",
        }
    }

    pub fn import_data(&self) -> &'static str {
        match self {
            Language::English => "Import Browser Data",
            Language::Indonesian => "Impor Data Peramban",
            Language::Javanese => "Impor Data Peramban",
        }
    }

    pub fn language_menu(&self) -> &'static str {
        match self {
            Language::English => "Language",
            Language::Indonesian => "Bahasa",
            Language::Javanese => "Basa",
        }
    }

    pub fn switch_language(&self) -> &'static str {
        match self {
            Language::English => "Switch to Bahasa Indonesia",
            Language::Indonesian => "Ganti ke Basa Jawa",
            Language::Javanese => "Switch to English",
        }
    }

    pub fn shield_protection(&self) -> &'static str {
        match self {
            Language::English => "Shield Protection",
            Language::Indonesian => "Perlindungan Shield",
            Language::Javanese => "Pangayoman Shield",
        }
    }

    pub fn shield_blocked_count(&self, count: u64) -> String {
        match self {
            Language::English => format!("Trackers & Ads Blocked: {}", count),
            Language::Indonesian => format!("Pelacak & Iklan Diblokir: {}", count),
            Language::Javanese => format!("Pelacak & Iklan Diblokir: {}", count),
        }
    }

    pub fn open_shield_settings(&self) -> &'static str {
        match self {
            Language::English => "Open Shield Settings",
            Language::Indonesian => "Buka Pengaturan Shield",
            Language::Javanese => "Bukak Setelan Shield",
        }
    }

    pub fn exit_browser(&self) -> &'static str {
        match self {
            Language::English => "Exit Golek",
            Language::Indonesian => "Keluar dari Golek",
            Language::Javanese => "Metu saka Golek",
        }
    }

    pub fn search_placeholder(&self) -> &'static str {
        match self {
            Language::English => "Search with Google or enter web address...",
            Language::Indonesian => "Cari dengan Google atau masukkan alamat web...",
            Language::Javanese => "Goleki nganggo Google utawa lebokake alamat web...",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_language_defaults_and_switching() {
        let lang_default = Language::default();
        assert_eq!(lang_default, Language::English);
        assert!(!lang_default.is_rtl());
        assert_eq!(lang_default.direction(), "ltr");

        let lang_en = Language::from_code("en");
        assert_eq!(lang_en, Language::English);
        assert!(!lang_en.is_rtl());
        assert_eq!(lang_en.direction(), "ltr");
        assert_eq!(lang_en.new_tab(), "New Tab");
        assert_eq!(lang_en.open_link_in_new_tab(), "Open link in new tab");

        let lang_id = Language::from_code("id");
        assert_eq!(lang_id, Language::Indonesian);
        assert!(!lang_id.is_rtl());
        assert_eq!(lang_id.direction(), "ltr");
        assert_eq!(lang_id.new_tab(), "Tab Baru");
        assert_eq!(lang_id.open_link_in_new_tab(), "Buka tautan di tab baru");

        let lang_jv = Language::from_code("jv");
        assert_eq!(lang_jv, Language::Javanese);
        assert!(!lang_jv.is_rtl());
        assert_eq!(lang_jv.direction(), "ltr");
        assert_eq!(lang_jv.new_tab(), "Tab Anyar");
        assert_eq!(lang_jv.open_link_in_new_tab(), "Bukak tautan ing tab anyar");

        // Legacy or unknown language codes safely fallback to English LTR
        let lang_legacy = Language::from_code("ar");
        assert_eq!(lang_legacy, Language::English);
        assert!(!lang_legacy.is_rtl());
        assert_eq!(lang_legacy.direction(), "ltr");
    }
}
