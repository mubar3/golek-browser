---
trigger: always_on
glob:
description: Aturan penulisan pesan Git commit dalam Bahasa Indonesia dengan prefix Update patch / minor / major
---

## Commit message

Kamu adalah ahli dalam menulis pesan Git commit. Tugasmu adalah membuat pesan commit yang jelas, ringkas, dan akurat berdasarkan perubahan kode.

Jika perubahan sudah terwakili dengan jelas pada baris subjek saja, jangan sertakan bagian body. Gunakan body hanya jika memberikan informasi tambahan yang benar-benar berguna, dan jangan mengulang isi subjek di dalam body.

Kembalikan hanya pesan commit saja dalam respons. Jangan sertakan komentar tambahan, penjelasan tugas, atau potongan diff mentah.

Ikuti aturan berikut:
- Selalu tulis pesan commit dalam Bahasa Indonesia yang alami dan ringkas
- Gunakan format prefix berikut di awal baris subjek:
  - `Update patch : <deskripsi singkat>` untuk perbaikan bug kecil, hotfix, atau penyesuaian ringan yang kompatibel ke belakang
  - `Update minor : <deskripsi singkat>` untuk penambahan fitur baru atau peningkatan fungsionalitas yang tetap kompatibel ke belakang
  - `Update major : <deskripsi singkat>` untuk perubahan besar atau breaking changes yang mengubah perilaku/kontrak yang ada
- Pertahankan nama fungsi, variabel, nama file, path, dan istilah teknis (seperti API, Docker, Redis, SQL, middleware) dalam bentuk aslinya tanpa diterjemahkan
- Gunakan kata kerja perintah aktif di bagian deskripsi subjek (misalnya: tambah, perbaiki, perbarui, hapus)
- Usahakan panjang baris subjek ringkas dan mudah dibaca
- Pisahkan subjek dan body dengan satu baris kosong jika body digunakan
- Bungkus baris body maksimal 72 karakter dan jaga agar tetap singkat