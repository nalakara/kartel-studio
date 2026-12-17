# Catatan perubahan

## 1.0.0

Rilis konsolidasi pertama dengan nama Kartel Studio. Tidak ada lagi versi liar di antaranya.

- Nama baru Kartel Studio, ikon baru. Identifier aplikasi sengaja tetap `com.yudhan.multiakun` supaya akun dan sesi login yang sudah ada tetap terbaca.
- Meter Google Flow tidak bisa lagi jatuh ke form manual. Empat layanan otomatis (Google Flow, Muse, Suno, ElevenLabs) dicek dari daftar tetap di tampilan, jadi meter Flow selalu tombol Segarkan dengan label sisa credits.
- Pembaca credits Flow diperkuat: teks halaman bahasa Inggris dan Indonesia, plus aria-label dan title pada lencana paket.
- `update.sh` untuk memperbarui instalasi lama tanpa menyalin berkas satu per satu.
- Jembatan unduhan blob untuk hasil generate sampai 25 MB, di atas handler unduhan bawaan ke folder Downloads.
- Papan storyboard lokal per akun Flow: adegan dengan deskripsi shot, prompt, durasi, catatan, salin atau pakai prompt, ekspor Markdown ke Downloads.
- Pustaka prompt lokal: cari, tambah, ubah, hapus, salin, dan pakai di akun aktif dengan sisipan ke kotak teks atau cadangan clipboard.
- Berkas repo lengkap: README, LICENSE, CHANGELOG, docs/ARCHITECTURE.

Belum teruji di Mac pada saat rilis ini ditulis: compile Rust 1.0.0, bacaan meter Flow melawan halaman asli, jembatan unduhan blob, sisipan prompt, dan panel storyboard. Yang sudah terbukti dari versi sebelumnya tetap berlaku di bawah.

## 0.2.0

- Meter kuota gaya bar tipis di bawah nama akun. Otomatis untuk Muse (persen terpakai), Google Flow, Suno, dan ElevenLabs (sisa credits atau karakter). Manual untuk Gemini, ChatGPT, Claude, dan Dola, selalu berlabel diisi manual.
- Laporan probe bila bacaan otomatis gagal, disimpan di folder data aplikasi tanpa cookie atau token.
- Perbaikan posisi panel akun yang menimpa bilah atas di macOS.

Catatan jujur: pada pemasangan 0.2.0 di Mac pemiliknya, akun Flow sempat tampil sebagai meter manual karena berkas Rust tidak ikut tersalin saat update manual. Itu sebabnya 1.0.0 membawa `update.sh` dan penjaga di tampilan.

## 0.1.0

- Manajer akun pertama: tambah, ganti nama, hapus akun, pindah akun tanpa sesi tercampur, filter layanan, Cmd+1 sampai Cmd+9.
- Delapan layanan: Google Flow, Gemini, ChatGPT, Claude, Muse, Dola, Suno, ElevenLabs.
- Isolasi sesi per akun memakai penyimpanan webview terpisah yang diturunkan dari id akun.
- Hapus akun ikut menghapus sesi loginnya.
- Unduhan ke folder Downloads dengan penamaan anti timpa.

Terbukti di Mac Intel pemiliknya pada 0.1.0: login Google Flow di dalam WKWebView diterima, sesi tetap login setelah aplikasi ditutup dan dibuka lagi, dan dua akun Flow berpindah tanpa sesi tercampur.
