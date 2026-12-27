# LaneKit

Pengganti Dock, bar atas, Alt+Tab, dan Win+Tab untuk Windows 11. Ditulis dengan Rust dan egui, tanpa hak admin, tanpa Electron.

![Dock LaneKit](docs/gambar/dock.png)

## Fitur

- **Dock** dengan pembesaran, titik status, geser urutan, dan sembunyi otomatis saat tertutup jendela.
- **Notch dan Control Center**: jam, baterai, Wi-Fi, Bluetooth, volume, kecerahan, musik, dan notifikasi.
- **Alt+Tab dan Win+Tab** milik LaneKit. Tampilan bawaan Windows kembali saat LaneKit ditutup.
- **Desktop virtual, Mission Control, dan snap jendela** dengan animasi.
- **Pencarian** aplikasi, jendela, setelan, dan hitungan dalam satu kotak.
- **Alat**: tangkap layar dengan OCR, riwayat clipboard, coret layar, zoom, remap tombol, makro.
- **Wallpaper**: 14 pemandangan yang dilukis oleh kode, plus folder gambar sendiri.

| Control Center | Pengaturan |
|---|---|
| ![Control Center](docs/gambar/panel.png) | ![Pengaturan](docs/gambar/settings.png) |

| Pencarian | Alt+Tab |
|---|---|
| ![Pencarian](docs/gambar/search.png) | ![Alt+Tab](docs/gambar/switcher.png) |

Enam wallpaper bergaya anime, semuanya buatan sendiri di [`anime.rs`](app/src/anime.rs):

![Wallpaper bergaya anime](docs/gambar/langit.png)

## Memasang

Belum ada unduhan siap pakai. Bangun sendiri di Windows 11 dengan [Rust](https://rustup.rs) dan Visual Studio Build Tools (C++):

```powershell
git clone https://github.com/drexjgobgt/lanekit
cd lanekit\app
cargo build --release
.\target\release\lanekit.exe
```

Setelan disimpan di `%APPDATA%\LaneKit\config.json`. Untuk keluar, klik tombol daya di kiri bawah Pengaturan atau jalankan `lanekit.exe --cmd quit`.

## Pintasan utama

| Tombol | Fungsi |
|---|---|
| `Alt+Tab` | Pindah jendela di desktop ini |
| `Win+Tab` | Mission Control |
| `Alt+Space` | Pencarian |
| `Alt+G` | App Grid |
| `Alt+B` / `Alt+N` | Control Center / notifikasi |
| `Win+panah` | Snap jendela |
| `Alt+1` sampai `Alt+9` | Pindah desktop |
| `Alt+Shift+1` sampai `9` | Kirim jendela ke desktop lain |
| `Shift+Win+W` | Pilih wallpaper |
| `Win+/` | Daftar semua pintasan |

Hampir semuanya bisa diubah di Pengaturan.

## Yang diubah di Windows

LaneKit bisa menyembunyikan taskbar dan mengambil alih gestur touchpad. Setelan aslinya dicatat dulu. Proses penjaga mengembalikannya, juga saat LaneKit mati paksa.

LaneKit memakai penangkap tombol tingkat rendah untuk pintasan. Tombol tidak dikirim ke mana pun. Untuk mencari bug, LaneKit mengingat 160 kejadian terakhir di memori, hanya Alt, Win, Tab, Shift, Esc, dan panah. Catatan itu baru ditulis ke file kalau diminta lewat `--cmd state`. Riwayat clipboard hanya ada di memori.

## Batasan

- Hanya dicoba di satu PC: Windows 11, satu monitor 1920×1080, skala 125%.
- Jendela yang berjalan sebagai administrator tetap ditangani Windows.
- Saat game layar penuh eksklusif, pintasan LaneKit dijeda. Ini bisa dimatikan.
- Belum diuji: beberapa monitor, gestur touchpad dengan jari asli, layar 120 Hz.

## Hasil ukur

Build rilis di i5-1235U:

| Hal | Hasil |
|---|---|
| CPU saat diam | 0,32% dari satu inti |
| Memori private | 57 MB |
| Alt+Tab sampai daftar terlihat | 156 ms (Windows bawaan 227 ms) |
| 1.000 urutan Alt+Tab dan Win+Tab acak | 0 salah jendela, 0 panel nyangkut, 0 tampilan Windows |

## Pengembangan

```powershell
cd app
cargo test
```

Tes langsung ada di `tools/tests`. Tes ini memakai keyboard dan mouse asli, jadi tutup LaneKit dan jangan sentuh PC selama berjalan:

```powershell
.\tools\tests\live.ps1 -Exe .\app\target\release\lanekit.exe -Out $env:TEMP\lk
.\tools\tests\switch.ps1 -Exe .\app\target\release\lanekit.exe -Out $env:TEMP\lk -What random -Count 100
```

| File | Isi |
|---|---|
| `switch.rs` | Keputusan tombol Alt+Tab dan Win+Tab |
| `hotkeys.rs` | Penangkap tombol dan pintasan |
| `wm.rs` | Desktop virtual, snap, aturan jendela |
| `overlay.rs` | Mission Control, Alt+Tab, daftar pintasan |
| `dock.rs`, `notch.rs` | Dock, bar atas, Control Center |
| `guard.rs` | Penjaga yang memulihkan Windows |

Gambar ikon dibuat dari `tools/ikon` (`npm install`, lalu `node buat.js`).

## Catatan

Tampilan dan alurnya terinspirasi SnapyLane. LaneKit proyek terpisah, tidak berafiliasi dengannya, dan tidak memuat kode atau asetnya.

## Lisensi

[MIT](LICENSE). Bebas dipakai, diubah, dan disebarkan selama pemberitahuan hak ciptanya ikut disertakan.
