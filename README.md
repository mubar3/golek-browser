# Golek Browser

<p align="center">
  <img src="assets/golek.svg" width="96" height="96" alt="Golek Browser Logo">
</p>

<p align="center">
  <b>Golek Browser</b> — Ultra-fast, lightweight, memory-safe, privacy-respecting native desktop web browser engineered in <b>Rust</b>.<br>
  Peramban web desktop natif yang sangat cepat, ringan, aman terhadap memori, dan menjaga privasi, dibangun dengan bahasa pemrograman <b>Rust</b> serta mendukung lokalisasi antarmuka Bahasa Inggris, Bahasa Indonesia, dan Basa Jawa dengan tata letak internasional (LTR).
</p>

<p align="center">
  <a href="https://mubar3.github.io/golek-browser/"><img alt="Website" src="https://img.shields.io/badge/website-GitHub%20Pages-00d2ff?logo=githubpages&logoColor=white"></a>
  <a href="https://github.com/mubar3/golek-browser/releases"><img alt="Release" src="https://img.shields.io/badge/release-v0.1.0-00d2ff?logo=github&logoColor=white"></a>
  <a href="https://github.com/mubar3/golek-browser/actions/workflows/rust.yml"><img alt="Rust CI" src="https://github.com/mubar3/golek-browser/actions/workflows/rust.yml/badge.svg"></a>
  <img alt="Tests" src="https://img.shields.io/badge/tests-49%20passing-10b981">
  <img alt="Built with Rust 2021" src="https://img.shields.io/badge/built%20with-Rust%202021-f97316?logo=rust&logoColor=white">
  <img alt="Engine" src="https://img.shields.io/badge/engine-WebKitGTK%20%2B%20Tao-6366f1">
  <img alt="Adblock" src="https://img.shields.io/badge/adblock-Brave%20Engine-fb542b?logo=brave&logoColor=white">
  <a href="https://slsa.dev"><img alt="SLSA 3" src="https://slsa.dev/images/gh-badge-level3.svg"></a>
  <img alt="License" src="https://img.shields.io/badge/license-GPL--3.0--or--later-64748b">
</p>

<p align="center">
  <a href="https://mubar3.github.io/golek-browser/"><b>🌐 Kunjungi Situs Resmi GitHub Pages</b></a> &bull;
  <a href="https://github.com/mubar3/golek-browser/releases"><b>📦 Unduh Rilis (Releases)</b></a>
</p>

> **Pemberitahuan Lisensi & Modifikasi (GPL-3.0-or-later):** **Golek Browser** adalah fork yang dimodifikasi dari Valorex karya Tarek ([@seotarek](https://github.com/seotarek)), dimodifikasi dan dikembangkan oleh **mubar3** (2026).

---

## ⚡ Ringkasan (Overview)

**Golek Browser** is designed as a streamlined, lightning-fast alternative to bloated Electron apps and heavy Chromium forks. Powered by Rust's zero-cost abstractions, native WebKitGTK rendering, and the official Brave `adblock-rust` rule-matching engine, Golek Browser starts in milliseconds, uses **10x less RAM** than Electron, and blocks aggressive trackers before they hit your CPU.

**Golek Browser** dirancang dari awal sebagai peramban web desktop yang ringan dan sangat cepat sebagai alternatif bagi aplikasi Electron yang boros memori dan fork Chromium yang berat. Berbasis bahasa Rust dan mesin rendering natif WebKitGTK serta terintegrasi langsung dengan mesin pemblokir iklan resmi Brave (`adblock-rust`), Golek Browser mampu melakukan penjelajahan yang aman dan instan dengan penggunaan RAM sekitar 25–40 MB saat diam.

---

## 🚀 Fitur Utama (Key Features)

- **Zero-Bloat Performance (Performa Tinggi & Hemat Memori):** Biner natif terkompilasi (~8MB) dengan penggunaan RAM minimal saat diam (25–40MB dibanding 400MB+ pada Chromium/Electron).
- **Golek Shield (Pelindung Iklan & Pelacak):** Mesin resmi Brave `adblock-rust` yang mendukung EasyList, EasyPrivacy, penyembunyian elemen kosmetik, serta penghitung telemetri terblokir secara real-time.
- **Chrome CSD & Tab Strip (Bilah Jendela & Tab Modern):** Client-Side Decorations (CSD) presisi tinggi, dukungan drag jendela penuh, pin tab, duplikasi tab, pengurutan tab, pemulihan tab tertutup (`Ctrl+Shift+T`), serta opsi **Keep Active in Background** (klik kanan tab) agar tab tertentu (seperti YouTube/musik/chat) tetap berjalan dengan `WebView` terpisah sementara tab biasa berbagi 1 `WebView` hemat RAM.
- **SQLite Storage Engine (Mesin Penyimpanan Lokal SQLite WAL):** SQLite tertanam dengan Write-Ahead Logging untuk riwayat, markah (bookmarks), dan pelacakan unduhan yang cepat.
- **1-Click Browser Data Migration (Migrasi Data Sekali Klik):** Impor profil secara mudah dari Google Chrome, Brave, Mozilla Firefox, Microsoft Edge, dan Chromium.
- **Trilingual Localization & International Layout (Inggris, Indonesia & Jawa):** Mendukung Bahasa Inggris (`en`), Bahasa Indonesia (`id`), dan Basa Jawa (`jv`) dengan tata letak internasional kiri-ke-kanan (`ltr`) yang konsisten dan bersih.
- **Built-in Internal Pages (Halaman Sistem Bawaan):** Protokol khusus `golek://`:
  - `golek://newtab` — Dasbor bersih dengan jam langsung, pintasan pilihan, dan telemetri Shield.
  - `golek://history` — Pencarian dan pengelolaan riwayat penjelajahan dengan hapus sekali klik.
  - `golek://bookmarks` — Pustaka markah terstruktur dengan pencarian instan.
  - `golek://downloads` — Pengelola unduhan real-time dengan isolasi path berkas.
  - `golek://settings` — Pengaturan tampilan (toggle CSD, tombol tutup tab, pengalih bahasa, dan filter iklan).
- **Gemini Quick Access (Akses Cepat ke Gemini):** Perutean pencarian Omnibox dan bilah aksi teks mengambang untuk pencarian Google instan, salin teks, dan peluncuran kueri Gemini.

---

## 📊 Perbandingan Teknis (Technical Benchmark)

| Metrik | Golek Browser | Fork Chromium | Aplikasi Electron |
| :--- | :--- | :--- | :--- |
| **Memori Saat Diam (Idle RAM)** | **25 – 40 MB** | 350 – 600 MB | 450 – 800 MB |
| **Ukuran Biner** | **~8 MB** | ~180 MB | ~140 MB |
| **Waktu Startup Dingin** | **< 120 ms** | ~850 ms | ~1,800 ms |
| **Keamanan Memori** | **100% Rust Ownership** | C++ (risiko UAF) | Node.js + V8 |
| **Mesin Adblock** | **Brave adblock-rust** | Perlu ekstensi | Perlu ekstensi |
| **Lokalisasi Antarmuka** | **Inggris / Indonesia / Jawa (LTR)** | Generik | Generik |

> **Catatan Metodologi Pengukuran:** Angka di atas diukur secara lokal di lingkungan pengujian Linux (Fedora/GNOME x86_64, memori diam pada satu tab kosong melalui Resident Set Size, dan ukuran biner terkompilasi rilis yang telah di-strip). Hasil aktual dapat bervariasi tergantung perangkat keras, distribusi Linux, dan versi pustaka WebKitGTK yang terpasang.

---

## 📁 Arsitektur Proyek (Architecture)

```mermaid
flowchart TD
    subgraph UI["Native GTK3 / CSD Host Process"]
        A[Client-Side Decorations Window] --> B[TabStrip & Omnibox Controller]
        B --> C[Multilingual LTR UI Controller]
    end

    subgraph Core["Browser Core (Rust Engine)"]
        B --> D[BrowserManager & TabCache]
        D --> E[Protocol Dispatcher golek://]
        D --> F[Golek Shield Engine]
        D --> G[SQLite WAL Storage]
    end

    subgraph Shield["Privacy & Security Pipeline"]
        F --> H[Brave adblock-rust Engine]
        H -->|Network Filter| I[EasyList & EasyPrivacy Rules]
        H -->|Cosmetic Filter| J[DOM Element Hider Script]
        F --> K[Background Filter Auto-Updater]
    end

    subgraph WebEngine["WebKitGTK Multi-Process Runtime"]
        D -->|Secure IPC| L[WebKitWebContext 4.1]
        L --> M[WebKitWebView Sandboxed WebProcess]
        M -->|DOM Event Channel| J
    end

    subgraph Persistence["Local Isolated Storage"]
        G --> N[(History SQLite)]
        G --> O[(Bookmarks SQLite)]
        G --> P[(Downloads SQLite)]
        E --> Q[Custom Protocol Server]
    end

    style UI fill:#0f172a,stroke:#3b82f6,stroke-width:2px,color:#fff
    style Core fill:#0f172a,stroke:#10b981,stroke-width:2px,color:#fff
    style Shield fill:#0f172a,stroke:#f43f5e,stroke-width:2px,color:#fff
    style WebEngine fill:#0f172a,stroke:#8b5cf6,stroke-width:2px,color:#fff
    style Persistence fill:#0f172a,stroke:#f59e0b,stroke-width:2px,color:#fff
```

### Rincian Modul

```
golek/
├── Cargo.toml            # Manifes proyek & profil optimasi rilis
├── assets/               # Aset merek, logo vektor & entri desktop
│   ├── golek.svg         # Ikon vektor resmi
│   └── golek.desktop     # Integrasi desktop standar XDG
├── docs/                 # Dokumentasi GitHub Pages & halaman utama
│   ├── index.html        # Halaman pameran dwibahasa interaktif
│   └── assets/           # Aset web & branding
├── src/
│   ├── main.rs           # Titik masuk aplikasi & siklus event loop GTK
│   ├── lib.rs            # Ekspor pustaka & binding integrasi
│   ├── browser/          # Pengendali jendela dua lapis & konten webview
│   │   ├── mod.rs        # Dispatcher IPC, penjaga origin keamanan & navigasi
│   │   └── tab.rs        # TabManager, pin, pengurutan & cache tab tertutup
│   ├── config/           # Konfigurasi pengguna & penyimpanan JSON persisten
│   ├── i18n.rs           # Mesin lokalisasi 3 bahasa (Inggris, Indonesia, Jawa)
│   ├── importer/         # Migrasi profil peramban (Chrome, Brave, Firefox, Edge)
│   ├── protocol/         # Renderer halaman internal (protokol golek://)
│   ├── shield/           # Mesin Golek Shield & pembaru filter latar belakang
│   │   ├── mod.rs        # Pencocokan aturan, injeksi skrip kosmetik & penghitung
│   │   └── updater.rs    # Pembaru otomatis EasyList/EasyPrivacy di latar belakang
│   ├── storage/          # Mesin penyimpanan SQLite WAL (Riwayat, Markah, Unduhan)
│   └── ui/               # Bilah judul CSD modern bergaya Chrome, Omnibox & bilah Tab
└── src/tests             # Rangkaian uji unit otomatis (49 pengujian lulus)
```

---

## 🖥️ Dukungan Platform & Peta Jalan

| Platform | Mesin Backend | Status | Detail |
| :--- | :--- | :--- | :--- |
| **Linux (x86_64)** | **WebKitGTK 4.1 + GTK3** | **Didukung Resmi** | Target Tier-1 resmi, CSD penuh, webview dua lapis natif, diuji di Fedora/Ubuntu/Arch. |
| **Windows (x86_64)** | **WebView2 + Win32 + Muda** | **Didukung Resmi** | Webview dua lapis natif (`build_as_child`), menu konteks Win32 natif, dan impor profil Chrome/Brave/Edge/Firefox Windows. |
| **macOS (Apple / Intel)**| *WKWebView / Cocoa* | *Peta Jalan (Dalam Rencana)* | Memerlukan integrasi menu & hierarki jendela Cocoa; belum diverifikasi di CI. |

> **Cakupan Pengujian & Keamanan:** Proyek ini dilengkapi unit test otomatis yang mencakup logika ekstraksi URL, normalisasi protokol internal lintas platform (`golek://` & `golek.localhost`), mesin SQLite, algoritma perutean, ukuran filter pemblokiran, dan isolasi IPC. Seluruh kode mengikuti prinsip Defense-in-Depth, isolasi Session Nonces, dan Content Security Policy ketat (`frame-ancestors 'none'`).

---

## 🛠️ Pembangunan & Menjalankan (Building & Running)

### A. Linux

#### 1. Prasyarat Sistem (Linux)

**Fedora / RHEL / CentOS:**
```bash
sudo dnf install -y rust cargo gtk3-devel webkit2gtk4.1-devel
```

**Ubuntu / Debian / Linux Mint:**
```bash
sudo apt update && sudo apt install -y build-essential curl pkg-config libgtk-3-dev libwebkit2gtk-4.1-dev
```

**Arch Linux / Manjaro:**
```bash
sudo pacman -S --needed base-devel rust webkit2gtk-4.1
```

#### 2. Kompilasi & Menjalankan di Linux

```bash
# 1. Kloning repositori
git clone https://github.com/mubar3/golek.git
cd golek

# 2. Jalankan rangkaian uji otomatis
cargo test --locked

# 3. Bangun biner rilis yang teroptimasi
cargo build --release --locked

# 4. Jalankan Golek Browser
./target/release/golek
```

Atau jalankan langsung dalam mode pengembangan (debug):
```bash
cargo run
```

Opsi baris perintah (CLI):
```bash
./target/release/golek https://google.com      # Buka URL tertentu saat startup
./target/release/golek --incognito             # Jalankan dalam mode penyamaran (incognito)
./target/release/golek --disable-shields       # Jalankan tanpa pemblokir iklan bawaan
```

#### 3. Integrasi Menu Aplikasi Desktop Linux

Untuk memasang Golek Browser ke dalam menu aplikasi desktop Linux Anda:
```bash
sudo cp target/release/golek /usr/local/bin/
sudo cp assets/golek.svg /usr/share/icons/hicolor/scalable/apps/golek.svg
sudo cp assets/golek.desktop /usr/share/applications/
sudo update-desktop-database
```

---

### B. Windows (Windows 10 / 11 x86_64)

#### 1. Prasyarat Sistem (Windows)

1. **Microsoft Edge WebView2 Runtime** — sudah terpasang secara bawaan di Windows 11 dan sebagian besar Windows 10 (jika belum, unduh dari [Microsoft Edge WebView2](https://developer.microsoft.com/en-us/microsoft-edge/webview2/)).
2. **Visual Studio Build Tools (C++ Desktop Development)** — diperlukan oleh Rust MSVC toolchain:
   ```powershell
   winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
   ```
3. **Rust Toolchain (`rustup`)**:
   ```powershell
   winget install Rustlang.Rustup
   ```
   *(Setelah instalasi, buka ulang terminal PowerShell agar `cargo` dan `rustc` dikenali.)*

#### 2. Kompilasi & Menjalankan di Windows (PowerShell)

```powershell
# 1. Kloning repositori
git clone https://github.com/mubar3/golek.git
cd golek

# 2. Jalankan rangkaian uji otomatis
cargo test --locked

# 3. Bangun biner rilis Windows (golek.exe tanpa jendela CMD & sudah tertanam ikon aplikasi)
cargo build --release --locked

# 4. Jalankan Golek Browser
.\target\release\golek.exe
```

Atau jalankan langsung dalam mode pengembangan (debug):
```powershell
cargo run
```

Opsi baris perintah (CLI) di Windows:
```powershell
.\target\release\golek.exe https://google.com    # Buka URL tertentu saat startup
.\target\release\golek.exe --incognito           # Jalankan dalam mode penyamaran (incognito)
.\target\release\golek.exe --disable-shields     # Jalankan tanpa pemblokir iklan bawaan
```

---

### C. Cross-Compile Windows (`.exe`) dari WSL / Linux

Jika Anda ingin membangun file `golek.exe` langsung dari **WSL (Ubuntu)** atau **Linux** tanpa memasang Visual Studio di Windows, gunakan `cargo-xwin`:

```bash
# 1. Pasang clang, lld, llvm, target Windows MSVC, dan cargo-xwin (cukup sekali)
sudo apt update && sudo apt install -y clang lld llvm
rustup target add x86_64-pc-windows-msvc
cargo install --locked cargo-xwin

# 2. Masuk ke direktori proyek dan bangun golek.exe
cd /mnt/c/project/golek-browser
cargo xwin build --release --target x86_64-pc-windows-msvc
```

File `golek.exe` hasil kompilasi akan tersimpan di `target/x86_64-pc-windows-msvc/release/golek.exe` dan dapat langsung dijalankan di Windows melalui PowerShell:
```powershell
.\target\x86_64-pc-windows-msvc\release\golek.exe
```

---

## ⌨️ Pintasan Papan Ketik (Keyboard Shortcuts)

| Pintasan | Aksi | Keterangan |
| :--- | :--- | :--- |
| `Ctrl + T` | New Tab | Buka tab baru |
| `Ctrl + W` | Close Tab | Tutup tab saat ini |
| `Ctrl + Shift + T` | Reopen Closed Tab | Buka kembali tab terakhir yang ditutup |
| `Ctrl + Tab` | Next Tab | Pindah ke tab berikutnya |
| `Ctrl + Shift + Tab` | Previous Tab | Pindah ke tab sebelumnya |
| `Ctrl + 1` .. `Ctrl + 9` | Switch to Tab N | Pindah langsung ke tab ke-N |
| `Ctrl + R` / `F5` | Reload Page | Muat ulang halaman |
| `Ctrl + L` / `Alt + D` | Focus Omnibox | Fokus ke bilah alamat dan pencarian |
| `Ctrl + D` | Bookmark Tab | Tambahkan halaman ini ke markah |
| `Ctrl + H` | History | Buka riwayat penjelajahan (`golek://history`) |
| `Ctrl + J` | Downloads | Buka pengelola unduhan (`golek://downloads`) |
| `Ctrl + B` | Bookmarks | Buka pustaka markah (`golek://bookmarks`) |
| `Ctrl + +` / `Ctrl + -` | Zoom In / Out | Perbesar / perkecil tampilan halaman |
| `Ctrl + 0` | Reset Zoom | Kembalikan ukuran zoom ke standar |
| `F11` | Toggle Fullscreen | Masuk / keluar mode layar penuh |

---

## 📄 Lisensi (License)

Proyek ini dilisensikan di bawah [GNU General Public License v3.0 or later](LICENSE).

Golek Browser merupakan karya turunan yang dimodifikasi berdasarkan proyek sumber terbuka Valorex (GPL-3.0-or-later). Seluruh modifikasi tetap dirilis di bawah lisensi yang sama sesuai ketentuan GPL-3.0.

---

## 👨‍💻 Author & Maintainer

- **mubar3 ([@mubar3](https://github.com/mubar3))** — Author & Maintainer **Golek Browser**
- **Tarek ([@seotarek](https://github.com/seotarek))** — Upstream Author (**Valorex**)
