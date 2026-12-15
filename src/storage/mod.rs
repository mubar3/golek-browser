use chrono::Utc;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// Kunci utama untuk enkripsi/dekripsi kata sandi di SQLite (`golek.db`).
/// Anda dapat mengubah string kunci di fungsi ini sesuai keinginan sebelum kompilasi.
pub fn credential_master_key() -> &'static str {
    "GolekBrowser-ChangeThisSecretKey-2026!"
}

fn derive_keystream_block(key: &[u8], nonce: &[u8; 16], counter: u32) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"golek-cred-stream-v1");
    hasher.update(key);
    hasher.update(nonce);
    hasher.update(counter.to_le_bytes());
    hasher.finalize().into()
}

fn compute_auth_tag(key: &[u8], nonce: &[u8; 16], ciphertext: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"golek-cred-mac-v1");
    hasher.update(key);
    hasher.update(nonce);
    hasher.update(ciphertext);
    hasher.finalize().into()
}

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

fn hex_decode(hex: &str) -> Option<Vec<u8>> {
    if hex.len() % 2 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(hex.len() / 2);
    let bytes = hex.as_bytes();
    for chunk in bytes.chunks_exact(2) {
        let s = std::str::from_utf8(chunk).ok()?;
        let val = u8::from_str_radix(s, 16).ok()?;
        out.push(val);
    }
    Some(out)
}

/// Mengenkripsi password menggunakan kunci dari `credential_master_key()`.
pub fn encrypt_credential_password(plaintext: &str) -> Result<String, Box<dyn std::error::Error>> {
    let key = credential_master_key().as_bytes();
    let mut nonce = [0u8; 16];
    getrandom::getrandom(&mut nonce)
        .map_err(|e| format!("Failed to generate credential nonce: {}", e))?;

    let plain_bytes = plaintext.as_bytes();
    let mut ciphertext = Vec::with_capacity(plain_bytes.len());
    for (idx, chunk) in plain_bytes.chunks(32).enumerate() {
        let block = derive_keystream_block(key, &nonce, idx as u32);
        for (i, &b) in chunk.iter().enumerate() {
            ciphertext.push(b ^ block[i]);
        }
    }
    let tag = compute_auth_tag(key, &nonce, &ciphertext);
    Ok(format!(
        "enc:v1:{}:{}:{}",
        hex_encode(&nonce),
        hex_encode(&ciphertext),
        hex_encode(&tag)
    ))
}

/// Mendekripsi password tersimpan menggunakan kunci dari `credential_master_key()`.
pub fn decrypt_credential_password(stored: &str) -> String {
    let Some(rest) = stored.strip_prefix("enc:v1:") else {
        // Fallback kompatibilitas untuk data lama yang belum terenkripsi
        return stored.to_string();
    };
    let mut parts = rest.split(':');
    let (Some(nonce_hex), Some(ct_hex), Some(tag_hex), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return String::new();
    };
    let (Some(nonce_vec), Some(ciphertext), Some(tag_vec)) = (
        hex_decode(nonce_hex),
        hex_decode(ct_hex),
        hex_decode(tag_hex),
    ) else {
        return String::new();
    };
    let Ok(nonce): Result<[u8; 16], _> = nonce_vec.try_into() else {
        return String::new();
    };

    let key = credential_master_key().as_bytes();
    let expected_tag = compute_auth_tag(key, &nonce, &ciphertext);
    if tag_vec.len() != expected_tag.len()
        || tag_vec
            .iter()
            .zip(expected_tag.iter())
            .fold(0u8, |acc, (a, b)| acc | (a ^ b))
            != 0
    {
        return String::new();
    }

    let mut plaintext = Vec::with_capacity(ciphertext.len());
    for (idx, chunk) in ciphertext.chunks(32).enumerate() {
        let block = derive_keystream_block(key, &nonce, idx as u32);
        for (i, &b) in chunk.iter().enumerate() {
            plaintext.push(b ^ block[i]);
        }
    }
    String::from_utf8(plaintext).unwrap_or_default()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: i64,
    pub url: String,
    pub title: String,
    pub visit_time: String,
    pub visit_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BookmarkEntry {
    pub id: i64,
    pub title: String,
    pub url: String,
    pub created_at: String,
    pub folder: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadEntry {
    pub id: i64,
    pub filename: String,
    pub url: String,
    pub path: String,
    pub timestamp: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CredentialEntry {
    pub id: i64,
    pub domain: String,
    pub username: String,
    pub password: String,
    pub include_subdomains: bool,
    pub updated_at: String,
}

#[derive(Clone)]
pub struct StorageEngine {
    conn: Arc<Mutex<Connection>>,
}

impl StorageEngine {
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let db_path = Self::default_db_path()?;
        if let Some(parent) = db_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(&db_path)?;
        let engine = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        engine.init_schema()?;
        Ok(engine)
    }

    pub fn new_in_memory() -> Result<Self, Box<dyn std::error::Error>> {
        let conn = Connection::open_in_memory()?;
        let engine = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        engine.init_schema()?;
        Ok(engine)
    }

    fn default_db_path() -> Result<PathBuf, Box<dyn std::error::Error>> {
        let mut path = dirs::config_dir().ok_or("Failed to locate user config directory")?;
        path.push("golek");
        path.push("golek.db");
        Ok(path)
    }

    fn init_schema(&self) -> Result<(), Box<dyn std::error::Error>> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute_batch(
            "
            PRAGMA busy_timeout = 5000;
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            PRAGMA foreign_keys = ON;

            CREATE TABLE IF NOT EXISTS history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                url TEXT NOT NULL UNIQUE,
                title TEXT NOT NULL,
                visit_time TEXT NOT NULL,
                visit_count INTEGER NOT NULL DEFAULT 1
            );

            CREATE TABLE IF NOT EXISTS bookmarks (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                title TEXT NOT NULL,
                url TEXT NOT NULL UNIQUE,
                created_at TEXT NOT NULL,
                folder TEXT NOT NULL DEFAULT 'default'
            );

            CREATE TABLE IF NOT EXISTS site_shields (
                domain TEXT PRIMARY KEY,
                shields_enabled INTEGER NOT NULL DEFAULT 1,
                aggressive_mode INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS downloads (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                filename TEXT NOT NULL,
                url TEXT NOT NULL,
                path TEXT NOT NULL,
                timestamp TEXT NOT NULL,
                status TEXT NOT NULL DEFAULT 'completed'
            );

            CREATE TABLE IF NOT EXISTS credentials (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                domain TEXT NOT NULL,
                username TEXT NOT NULL,
                password TEXT NOT NULL,
                include_subdomains INTEGER NOT NULL DEFAULT 1,
                updated_at TEXT NOT NULL,
                UNIQUE(domain, username)
            );

            CREATE INDEX IF NOT EXISTS idx_history_time ON history(visit_time DESC);
            CREATE INDEX IF NOT EXISTS idx_bookmarks_folder ON bookmarks(folder);
            CREATE INDEX IF NOT EXISTS idx_downloads_id ON downloads(id DESC);
            CREATE INDEX IF NOT EXISTS idx_credentials_domain ON credentials(domain);
            ",
        )?;
        Ok(())
    }

    pub fn record_history(&self, url: &str, title: &str) -> Result<(), Box<dyn std::error::Error>> {
        if url.trim().is_empty() || url.starts_with("golek://") {
            return Ok(());
        }
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute(
            "
            INSERT INTO history (url, title, visit_time, visit_count)
            VALUES (?1, ?2, ?3, 1)
            ON CONFLICT(url) DO UPDATE SET
                title = CASE WHEN length(?2) > 0 THEN ?2 ELSE history.title END,
                visit_time = ?3,
                visit_count = history.visit_count + 1
            ",
            params![url, title, now],
        )?;
        Ok(())
    }

    pub fn record_history_with_time(&self, url: &str, title: &str, visit_time: &str, visit_count: i64) -> Result<(), Box<dyn std::error::Error>> {
        if url.trim().is_empty() || url.starts_with("golek://") {
            return Ok(());
        }
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute(
            "
            INSERT INTO history (url, title, visit_time, visit_count)
            VALUES (?1, ?2, ?3, ?4)
            ON CONFLICT(url) DO UPDATE SET
                title = CASE WHEN length(?2) > 0 THEN ?2 ELSE history.title END,
                visit_time = MAX(history.visit_time, ?3),
                visit_count = MAX(history.visit_count, ?4)
            ",
            params![url, title, visit_time, visit_count],
        )?;
        Ok(())
    }

    pub fn record_history_with_time_batch(&self, entries: &[(&str, &str, &str, i64)]) -> Result<usize, Box<dyn std::error::Error>> {
        if entries.is_empty() {
            return Ok(0);
        }
        let mut conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let tx = conn.transaction()?;
        let mut count = 0;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO history (url, title, visit_time, visit_count)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(url) DO UPDATE SET
                     title = CASE WHEN length(?2) > 0 THEN ?2 ELSE history.title END,
                     visit_time = MAX(history.visit_time, ?3),
                     visit_count = MAX(history.visit_count, ?4)",
            )?;
            for (url, title, visit_time, visit_count) in entries {
                if url.trim().is_empty() || url.starts_with("golek://") {
                    continue;
                }
                stmt.execute(params![url, title, visit_time, visit_count])?;
                count += 1;
            }
        }
        tx.commit()?;
        Ok(count)
    }

    pub fn update_history_title(&self, url: &str, title: &str) -> Result<(), Box<dyn std::error::Error>> {
        if url.trim().is_empty() || title.trim().is_empty() || url.starts_with("golek://") {
            return Ok(());
        }
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute(
            "UPDATE history SET title = ?2 WHERE url = ?1",
            params![url, title],
        )?;
        Ok(())
    }

    pub fn get_recent_history(&self, limit: usize) -> Result<Vec<HistoryEntry>, Box<dyn std::error::Error>> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut stmt = conn.prepare(
            "SELECT id, url, title, visit_time, visit_count FROM history ORDER BY visit_time DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |row| {
            Ok(HistoryEntry {
                id: row.get(0)?,
                url: row.get(1)?,
                title: row.get(2)?,
                visit_time: row.get(3)?,
                visit_count: row.get(4)?,
            })
        })?;

        let mut entries = Vec::new();
        for entry in rows {
            entries.push(entry?);
        }
        Ok(entries)
    }

    pub fn search_history(&self, query: &str) -> Result<Vec<HistoryEntry>, Box<dyn std::error::Error>> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let escaped = query.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
        let pattern = format!("%{}%", escaped);
        let mut stmt = conn.prepare(
            "SELECT id, url, title, visit_time, visit_count FROM history 
             WHERE url LIKE ?1 ESCAPE '\\' OR title LIKE ?1 ESCAPE '\\' 
             ORDER BY visit_time DESC LIMIT 100",
        )?;
        let rows = stmt.query_map(params![pattern], |row| {
            Ok(HistoryEntry {
                id: row.get(0)?,
                url: row.get(1)?,
                title: row.get(2)?,
                visit_time: row.get(3)?,
                visit_count: row.get(4)?,
            })
        })?;

        let mut entries = Vec::new();
        for entry in rows {
            entries.push(entry?);
        }
        Ok(entries)
    }

    pub fn clear_history(&self) -> Result<(), Box<dyn std::error::Error>> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute("DELETE FROM history", [])?;
        Ok(())
    }

    pub fn add_bookmark(&self, title: &str, url: &str, folder: Option<&str>) -> Result<i64, Box<dyn std::error::Error>> {
        let now = Utc::now().to_rfc3339();
        let target_folder = folder.unwrap_or("default");
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let id: i64 = conn.query_row(
            "
            INSERT INTO bookmarks (title, url, created_at, folder)
            VALUES (?1, ?2, ?3, ?4)
            ON CONFLICT(url) DO UPDATE SET
                title = ?1,
                folder = ?4
            RETURNING id
            ",
            params![title, url, now, target_folder],
            |row| row.get(0),
        )?;
        Ok(id)
    }

    pub fn add_bookmarks_batch(&self, bookmarks: &[(&str, &str, Option<&str>)]) -> Result<usize, Box<dyn std::error::Error>> {
        if bookmarks.is_empty() {
            return Ok(0);
        }
        let now = Utc::now().to_rfc3339();
        let mut conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let tx = conn.transaction()?;
        let mut count = 0;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO bookmarks (title, url, created_at, folder)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(url) DO UPDATE SET
                     title = ?1,
                     folder = ?4",
            )?;
            for (title, url, folder) in bookmarks {
                if url.trim().is_empty() {
                    continue;
                }
                let target_folder = folder.unwrap_or("default");
                stmt.execute(params![title, url, now, target_folder])?;
                count += 1;
            }
        }
        tx.commit()?;
        Ok(count)
    }

    pub fn get_bookmarks(&self) -> Result<Vec<BookmarkEntry>, Box<dyn std::error::Error>> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut stmt = conn.prepare("SELECT id, title, url, created_at, folder FROM bookmarks ORDER BY id DESC")?;
        let rows = stmt.query_map([], |row| {
            Ok(BookmarkEntry {
                id: row.get(0)?,
                title: row.get(1)?,
                url: row.get(2)?,
                created_at: row.get(3)?,
                folder: row.get(4)?,
            })
        })?;

        let mut entries = Vec::new();
        for entry in rows {
            entries.push(entry?);
        }
        Ok(entries)
    }

    pub fn delete_bookmark(&self, id: i64) -> Result<(), Box<dyn std::error::Error>> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute("DELETE FROM bookmarks WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn delete_bookmark_by_url(&self, url: &str) -> Result<bool, Box<dyn std::error::Error>> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let affected = conn.execute("DELETE FROM bookmarks WHERE url = ?1", params![url])?;
        Ok(affected > 0)
    }

    pub fn is_bookmarked(&self, url: &str) -> Result<bool, Box<dyn std::error::Error>> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut stmt = conn.prepare("SELECT COUNT(*) FROM bookmarks WHERE url = ?1")?;
        let count: i64 = stmt.query_row(params![url], |row| row.get(0))?;
        Ok(count > 0)
    }

    pub fn get_site_shield(&self, domain: &str) -> Result<Option<bool>, Box<dyn std::error::Error>> {
        let norm_domain = domain.trim().to_lowercase();
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut stmt = conn.prepare("SELECT shields_enabled FROM site_shields WHERE domain = ?1")?;
        let mut rows = stmt.query(params![norm_domain])?;
        if let Some(row) = rows.next()? {
            let val: i64 = row.get(0)?;
            Ok(Some(val != 0))
        } else {
            Ok(None)
        }
    }

    pub fn set_site_shield(&self, domain: &str, enabled: bool) -> Result<(), Box<dyn std::error::Error>> {
        let norm_domain = domain.trim().to_lowercase();
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute(
            "
            INSERT INTO site_shields (domain, shields_enabled, aggressive_mode)
            VALUES (?1, ?2, 0)
            ON CONFLICT(domain) DO UPDATE SET shields_enabled = ?2
            ",
            params![norm_domain, if enabled { 1 } else { 0 }],
        )?;
        Ok(())
    }

    pub fn record_download(&self, filename: &str, url: &str, path: &str) -> Result<i64, Box<dyn std::error::Error>> {
        self.record_download_with_status(filename, url, path, "completed")
    }

    pub fn record_download_with_status(&self, filename: &str, url: &str, path: &str, status: &str) -> Result<i64, Box<dyn std::error::Error>> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute(
            "
            INSERT INTO downloads (filename, url, path, timestamp, status)
            VALUES (?1, ?2, ?3, ?4, ?5)
            ",
            params![filename, url, path, now, status],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn get_downloads(&self) -> Result<Vec<DownloadEntry>, Box<dyn std::error::Error>> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut stmt = conn.prepare("SELECT id, filename, url, path, timestamp, status FROM downloads ORDER BY id DESC")?;
        let rows = stmt.query_map([], |row| {
            Ok(DownloadEntry {
                id: row.get(0)?,
                filename: row.get(1)?,
                url: row.get(2)?,
                path: row.get(3)?,
                timestamp: row.get(4)?,
                status: row.get(5)?,
            })
        })?;

        let mut entries = Vec::new();
        for entry in rows {
            entries.push(entry?);
        }
        Ok(entries)
    }

    pub fn clear_downloads(&self) -> Result<(), Box<dyn std::error::Error>> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute("DELETE FROM downloads", [])?;
        Ok(())
    }

    pub fn normalize_credential_domain(raw: &str) -> String {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return String::new();
        }
        if let Ok(parsed) = url::Url::parse(trimmed) {
            if let Some(host_str) = parsed.host_str() {
                let host = host_str
                    .trim_start_matches("*.")
                    .trim_end_matches('.')
                    .to_ascii_lowercase();
                if host.is_empty() {
                    return String::new();
                }
                return match parsed.port() {
                    Some(port) => format!("{}:{}", host, port),
                    None => host,
                };
            }
        }

        let authority = trimmed
            .trim_start_matches("*.")
            .split(['/', '?', '#'])
            .next()
            .unwrap_or("")
            .trim();

        let (host_part, port_part) = if let Some(rest) = authority.strip_prefix('[') {
            if let Some(end_bracket) = rest.find(']') {
                let ipv6 = &authority[..=end_bracket + 1];
                let after = &rest[end_bracket + 1..];
                let port = after
                    .strip_prefix(':')
                    .filter(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) && p.parse::<u16>().is_ok());
                (ipv6, port)
            } else {
                (authority, None)
            }
        } else if authority.matches(':').count() == 1 {
            if let Some((h, p)) = authority.split_once(':') {
                let valid_port =
                    !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) && p.parse::<u16>().is_ok();
                (h, if valid_port { Some(p) } else { None })
            } else {
                (authority, None)
            }
        } else {
            (authority, None)
        };

        let host = host_part
            .trim_start_matches("*.")
            .trim_end_matches('.')
            .to_ascii_lowercase();
        if host.is_empty() {
            return String::new();
        }
        match port_part {
            Some(port) => format!("{}:{}", host, port),
            None => host,
        }
    }

    pub fn save_credential(
        &self,
        domain_or_url: &str,
        username: &str,
        password: &str,
        include_subdomains: bool,
    ) -> Result<i64, Box<dyn std::error::Error>> {
        let domain = Self::normalize_credential_domain(domain_or_url);
        if domain.is_empty() || password.is_empty() {
            return Err("Domain and password must not be empty".into());
        }
        let encrypted_password = encrypt_credential_password(password)?;
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let id: i64 = conn.query_row(
            "
            INSERT INTO credentials (domain, username, password, include_subdomains, updated_at)
            VALUES (?1, ?2, ?3, ?4, ?5)
            ON CONFLICT(domain, username) DO UPDATE SET
                password = ?3,
                include_subdomains = ?4,
                updated_at = ?5
            RETURNING id
            ",
            params![
                domain,
                username.trim(),
                encrypted_password,
                if include_subdomains { 1 } else { 0 },
                now
            ],
            |row| row.get(0),
        )?;
        Ok(id)
    }

    pub fn get_credentials(&self) -> Result<Vec<CredentialEntry>, Box<dyn std::error::Error>> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut stmt = conn.prepare(
            "SELECT id, domain, username, password, include_subdomains, updated_at FROM credentials ORDER BY domain ASC, updated_at DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            let stored_password: String = row.get(3)?;
            Ok(CredentialEntry {
                id: row.get(0)?,
                domain: row.get(1)?,
                username: row.get(2)?,
                password: decrypt_credential_password(&stored_password),
                include_subdomains: row.get::<_, i64>(4)? != 0,
                updated_at: row.get(5)?,
            })
        })?;
        let mut list = Vec::new();
        for row in rows {
            list.push(row?);
        }
        Ok(list)
    }

    pub fn find_credentials_for_host(
        &self,
        host_or_url: &str,
    ) -> Result<Vec<CredentialEntry>, Box<dyn std::error::Error>> {
        let host = Self::normalize_credential_domain(host_or_url);
        if host.is_empty() {
            return Ok(Vec::new());
        }
        let all = self.get_credentials()?;
        let mut exact = Vec::new();
        let mut subdomain = Vec::new();
        for entry in all {
            if entry.domain == host {
                exact.push(entry);
            } else if entry.include_subdomains && host.ends_with(&format!(".{}", entry.domain)) {
                subdomain.push(entry);
            }
        }
        exact.extend(subdomain);
        Ok(exact)
    }

    pub fn delete_credential(&self, id: i64) -> Result<(), Box<dyn std::error::Error>> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute("DELETE FROM credentials WHERE id = ?1", params![id])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_history_flow() {
        let storage = StorageEngine::new_in_memory().unwrap();
        storage.record_history("https://rust-lang.org", "Rust Programming").unwrap();
        storage.record_history("https://duckduckgo.com", "DuckDuckGo").unwrap();
        storage.record_history("https://rust-lang.org", "Rust Programming Language").unwrap();

        let entries = storage.get_recent_history(10).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].url, "https://rust-lang.org");
        assert_eq!(entries[0].visit_count, 2);
        assert_eq!(entries[0].title, "Rust Programming Language");

        let search = storage.search_history("duck").unwrap();
        assert_eq!(search.len(), 1);
        assert_eq!(search[0].url, "https://duckduckgo.com");

        storage.clear_history().unwrap();
        assert!(storage.get_recent_history(10).unwrap().is_empty());
    }

    #[test]
    fn test_bookmarks_flow() {
        let storage = StorageEngine::new_in_memory().unwrap();
        let id = storage.add_bookmark("Google", "https://google.com", None).unwrap();
        assert!(id > 0);
        assert!(storage.is_bookmarked("https://google.com").unwrap());
        assert!(!storage.is_bookmarked("https://not-bookmarked.com").unwrap());

        let bookmarks = storage.get_bookmarks().unwrap();
        assert_eq!(bookmarks.len(), 1);
        assert_eq!(bookmarks[0].title, "Google");

        storage.delete_bookmark(bookmarks[0].id).unwrap();
        assert!(!storage.is_bookmarked("https://google.com").unwrap());
        assert!(storage.get_bookmarks().unwrap().is_empty());
    }

    #[test]
    fn test_site_shields_persistence() {
        let storage = StorageEngine::new_in_memory().unwrap();
        assert_eq!(storage.get_site_shield("example.com").unwrap(), None);

        storage.set_site_shield("example.com", false).unwrap();
        assert_eq!(storage.get_site_shield("example.com").unwrap(), Some(false));

        storage.set_site_shield("example.com", true).unwrap();
        assert_eq!(storage.get_site_shield("example.com").unwrap(), Some(true));
    }

    #[test]
    fn test_downloads_flow() {
        let storage = StorageEngine::new_in_memory().unwrap();
        let id = storage.record_download("sample.pdf", "https://example.com/sample.pdf", "/home/user/Downloads/sample.pdf").unwrap();
        assert!(id > 0);

        let list = storage.get_downloads().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].filename, "sample.pdf");
        assert_eq!(list[0].status, "completed");

        storage.clear_downloads().unwrap();
        assert!(storage.get_downloads().unwrap().is_empty());
    }

    #[test]
    fn test_delete_bookmark_by_url_and_update_title() {
        let storage = StorageEngine::new_in_memory().unwrap();
        storage.add_bookmark("Google", "https://google.com", None).unwrap();
        assert!(storage.is_bookmarked("https://google.com").unwrap());

        let deleted = storage.delete_bookmark_by_url("https://google.com").unwrap();
        assert!(deleted);
        assert!(!storage.is_bookmarked("https://google.com").unwrap());

        storage.record_history("https://news.com", "Old Title").unwrap();
        storage.update_history_title("https://news.com", "New Updated Title").unwrap();
        let history = storage.get_recent_history(10).unwrap();
        assert_eq!(history[0].title, "New Updated Title");
    }

    #[test]
    fn test_bookmark_returning_id_on_conflict() {
        let storage = StorageEngine::new_in_memory().unwrap();
        let id1 = storage.add_bookmark("Google", "https://google.com", None).unwrap();
        let id2 = storage.add_bookmark("Google Updated", "https://google.com", None).unwrap();
        assert_eq!(id1, id2);
        let bms = storage.get_bookmarks().unwrap();
        assert_eq!(bms.len(), 1);
        assert_eq!(bms[0].title, "Google Updated");
    }

    #[test]
    fn test_record_history_batch() {
        let storage = StorageEngine::new_in_memory().unwrap();
        let batch = vec![
            ("https://site1.com", "Site 1", "2026-10-29T00:00:00Z", 2),
            ("https://site2.com", "Site 2", "2026-10-29T00:01:00Z", 5),
            ("golek://settings", "Settings", "2026-10-29T00:02:00Z", 1),
        ];
        let inserted = storage.record_history_with_time_batch(&batch).unwrap();
        assert_eq!(inserted, 2);
        let recent = storage.get_recent_history(10).unwrap();
        assert_eq!(recent.len(), 2);
    }

    #[test]
    fn test_add_bookmarks_batch() {
        let storage = StorageEngine::new_in_memory().unwrap();
        let batch = vec![
            ("Site 1", "https://site1.com", Some("Folder 1")),
            ("Site 2", "https://site2.com", None),
        ];
        let inserted = storage.add_bookmarks_batch(&batch).unwrap();
        assert_eq!(inserted, 2);
        let bms = storage.get_bookmarks().unwrap();
        assert_eq!(bms.len(), 2);
    }

    #[test]
    fn test_search_history_wildcards() {
        let storage = StorageEngine::new_in_memory().unwrap();
        storage.record_history("https://100%real.com", "100% Real Site").unwrap();
        storage.record_history("https://other.com", "Other Site").unwrap();

        let res = storage.search_history("100%").unwrap();
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].url, "https://100%real.com");
    }

    #[test]
    fn test_credentials_domain_and_subdomain_matching() {
        let storage = StorageEngine::new_in_memory().unwrap();
        let id1 = storage
            .save_credential("https://example.com/login", "alice@example.com", "secret123", true)
            .unwrap();
        assert!(id1 > 0);
        let id2 = storage
            .save_credential("auth.other.org", "bob", "pass456", false)
            .unwrap();
        assert!(id2 > 0);

        // Exact domain & subdomain match for example.com (include_subdomains = true)
        let m_root = storage.find_credentials_for_host("example.com").unwrap();
        assert_eq!(m_root.len(), 1);
        assert_eq!(m_root[0].username, "alice@example.com");

        let m_sub = storage.find_credentials_for_host("app.mail.example.com").unwrap();
        assert_eq!(m_sub.len(), 1);
        assert_eq!(m_sub[0].password, "secret123");

        // Must NOT match unrelated domain suffix spoofing (e.g. badexample.com)
        assert!(storage.find_credentials_for_host("badexample.com").unwrap().is_empty());

        // include_subdomains = false only matches exact host auth.other.org
        assert_eq!(storage.find_credentials_for_host("auth.other.org").unwrap().len(), 1);
        assert!(storage.find_credentials_for_host("sub.auth.other.org").unwrap().is_empty());
        assert!(storage.find_credentials_for_host("other.org").unwrap().is_empty());

        storage.delete_credential(id1).unwrap();
        assert_eq!(storage.get_credentials().unwrap().len(), 1);
    }

    #[test]
    fn test_credential_encryption_roundtrip_and_non_plaintext_db() {
        let storage = StorageEngine::new_in_memory().unwrap();
        let secret = "MySuperSecretPass!2026";
        storage
            .save_credential("app.example.com", "user@example.com", secret, true)
            .unwrap();

        // Verify raw SQLite column is encrypted and does not contain plaintext
        let raw_db_val: String = {
            let conn = storage.conn.lock().unwrap();
            conn.query_row(
                "SELECT password FROM credentials WHERE username = 'user@example.com'",
                [],
                |r| r.get(0),
            )
            .unwrap()
        };
        assert!(raw_db_val.starts_with("enc:v1:"));
        assert!(!raw_db_val.contains(secret));

        // Verify decrypted output matches original password
        let creds = storage.find_credentials_for_host("app.example.com").unwrap();
        assert_eq!(creds.len(), 1);
        assert_eq!(creds[0].password, secret);

        // Verify random nonce produces different ciphertexts for same input
        let c1 = encrypt_credential_password(secret).unwrap();
        let c2 = encrypt_credential_password(secret).unwrap();
        assert_ne!(c1, c2);
        assert_eq!(decrypt_credential_password(&c1), secret);
        assert_eq!(decrypt_credential_password(&c2), secret);

        // Verify PIN / password-only credential (empty username) is allowed
        let pin_id = storage
            .save_credential("pin.example.com", "", "482910", false)
            .unwrap();
        assert!(pin_id > 0);
        let pin_creds = storage.find_credentials_for_host("pin.example.com").unwrap();
        assert_eq!(pin_creds.len(), 1);
        assert_eq!(pin_creds[0].username, "");
        assert_eq!(pin_creds[0].password, "482910");
    }

    #[test]
    fn test_credentials_different_ports_same_domain_or_ip() {
        let storage = StorageEngine::new_in_memory().unwrap();

        // Save different passwords for the same IP on different ports
        storage
            .save_credential("http://192.168.1.10:8080/login", "admin", "pass-8080", false)
            .unwrap();
        storage
            .save_credential("http://192.168.1.10:9000/login", "admin", "pass-9000", false)
            .unwrap();
        storage
            .save_credential("http://192.168.1.10/login", "admin", "pass-default", false)
            .unwrap();

        let p8080 = storage.find_credentials_for_host("http://192.168.1.10:8080/dashboard").unwrap();
        assert_eq!(p8080.len(), 1);
        assert_eq!(p8080[0].domain, "192.168.1.10:8080");
        assert_eq!(p8080[0].password, "pass-8080");

        let p9000 = storage.find_credentials_for_host("192.168.1.10:9000").unwrap();
        assert_eq!(p9000.len(), 1);
        assert_eq!(p9000[0].domain, "192.168.1.10:9000");
        assert_eq!(p9000[0].password, "pass-9000");

        let p_def = storage.find_credentials_for_host("http://192.168.1.10:80/").unwrap();
        assert_eq!(p_def.len(), 1);
        assert_eq!(p_def[0].domain, "192.168.1.10");
        assert_eq!(p_def[0].password, "pass-default");

        // Unsaved port on same IP must not match any of the above
        assert!(storage.find_credentials_for_host("192.168.1.10:3000").unwrap().is_empty());

        // Localhost and IPv6 with ports
        storage
            .save_credential("localhost:3000", "dev", "dev-3000", false)
            .unwrap();
        storage
            .save_credential("http://[::1]:8081/auth", "v6", "v6-pass", false)
            .unwrap();
        assert_eq!(
            storage.find_credentials_for_host("http://localhost:3000/app").unwrap()[0].password,
            "dev-3000"
        );
        assert!(storage.find_credentials_for_host("localhost:4000").unwrap().is_empty());
        assert_eq!(
            storage.find_credentials_for_host("[::1]:8081").unwrap()[0].password,
            "v6-pass"
        );

        // Subdomain matching respects port
        storage
            .save_credential("https://example.com:8443", "user", "sub-8443", true)
            .unwrap();
        assert_eq!(
            storage.find_credentials_for_host("https://app.example.com:8443").unwrap().len(),
            1
        );
        assert!(storage.find_credentials_for_host("https://app.example.com:9443").unwrap().is_empty());
        assert!(storage.find_credentials_for_host("https://app.example.com").unwrap().is_empty());
    }
}
