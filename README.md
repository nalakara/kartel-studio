# Kartel Studio

Aplikasi desktop pribadi untuk membuka banyak akun AI dalam satu jendela di Mac. Setiap akun punya sesi login sendiri yang terpisah dari akun lain, jadi beberapa akun Google Flow bisa hidup berdampingan tanpa saling menendang. Pemakaian utamanya memang Google Flow, lengkap dengan meter sisa credits, papan storyboard per akun, dan pustaka prompt.

Layanan yang tersedia: Google Flow, Gemini, ChatGPT, Claude, Muse, Dola, Suno, dan ElevenLabs. Daftar ini diatur di satu tempat, yaitu konstanta `PROVIDERS` di `src-tauri/src/lib.rs`.

Tidak ada lisensi berbayar, tidak ada langganan, tidak ada server, tidak ada pelacakan. Semua data tinggal di Mac ini.

## Fitur

- **Manajer akun**: tambah, ganti nama, hapus akun dari sidebar. Berpindah akun tidak mencampur sesi, tiap akun login dengan sesinya sendiri. Filter per layanan, Cmd+1 sampai Cmd+9 untuk berpindah cepat. Menghapus akun ikut menghapus sesi loginnya.
- **Meter kuota**: bar tipis di bawah nama akun. Google Flow, Suno, dan ElevenLabs dibaca sisa credits atau karakternya secara otomatis dari halaman akun, Muse dibaca persen kuota terpakainya. Gemini, ChatGPT, Claude, dan Dola meternya diisi manual karena layanannya tidak memajang angka, dan labelnya selalu menyebut diisi manual.
- **Storyboard**: papan adegan lokal untuk akun Flow yang aktif. Tiap adegan berisi judul, deskripsi shot, prompt, durasi, dan catatan. Prompt adegan bisa disalin, dipakai langsung ke kotak teks Flow, atau seluruh papan diekspor sebagai Markdown ke folder Downloads.
- **Pustaka prompt**: simpan prompt dengan judul, isi, dan tag. Ada pencarian, salin ke clipboard, dan tombol Pakai di akun aktif yang menyisipkan prompt ke kotak teks layanan. Bila kotak teks tidak ketemu, prompt disalin ke clipboard dan aplikasi mengatakannya apa adanya.
- **Unduhan**: hasil generate mendarat di folder Downloads, nama yang bentrok diberi akhiran -1, -2, dan seterusnya. Unduhan blob sampai 25 MB dijembatani ke handler unduhan bawaan.

## Menjalankan untuk uji pertama

Butuh Node dan Rust yang sudah terpasang, dan macOS 14 atau lebih baru. Dari folder ini:

```sh
npm install
npm run dev
```

Jendela aplikasi akan terbuka. Terminal tetap sibuk selama aplikasi berjalan, itu normal. Tutup jendela aplikasi untuk berhenti, atau tekan Ctrl+C di Terminal.

Compile Rust pertama kali bisa memakan waktu beberapa menit dan folder `src-tauri/target` bisa membengkak sampai beberapa GB. Itu bengkel compile mode debug, bukan ukuran aplikasinya. Aplikasi finalnya kecil karena memakai WKWebView bawaan macOS, tidak membawa browser sendiri.

## Memperbarui instalasi lama

Jangan menyalin berkas satu per satu, itu cara update setengah jadi. Unzip rilis baru ke folder mana pun, lalu jalankan script update dari folder rilis itu dengan menunjuk folder instalasi lama:

```sh
cd ~/Downloads && unzip kartel-studio-v1.1.0-src.zip
cd kartel-studio
./update.sh ~/Downloads/multiakun
cd ~/Downloads/multiakun && npm run dev
```

Sesuaikan path terakhir dengan lokasi instalasi lama yang sebenarnya. Script menyalin seluruh source baru kecuali `node_modules` dan `src-tauri/target` milik instalasi lama, jadi tidak perlu `npm install` ulang dan compile berikutnya hanya crate aplikasi ini. Data akun, sesi login, prompt, dan storyboard tinggal di folder Application Support dan tidak disentuh update.

Cara lain yang sama amannya: unzip ke folder baru, jalankan dari sana. Akun dan sesi tetap terbaca karena tempat datanya sama.

## Membuat aplikasi .app

```sh
npm run build
```

Hasilnya ada di `src-tauri/target/release/bundle/macos/Kartel Studio.app`, dan berkas `.dmg` di folder `bundle/dmg` di sebelahnya. Salin aplikasinya ke folder Applications. Saat pertama dibuka, klik kanan lalu pilih Open, karena aplikasi ini dibuat sendiri dan belum ditandatangani Apple. Kalau macOS tetap menolak, tanda tangan ad-hoc lokal biasanya cukup untuk pemakaian sendiri: `codesign --force --deep --sign - "/Applications/Kartel Studio.app"`, lalu klik kanan Open lagi.

## Update dalam aplikasi

Sejak 1.1.0 aplikasi bisa memperbarui dirinya sendiri. Di footer sidebar ada label versi dan tombol Periksa update. Aplikasi juga memeriksa sekali secara diam-diam saat dibuka, dan hanya menampilkan kabar kalau memang ada versi baru. Klik Update sekarang, aplikasi mengunduh bundel baru, memverifikasi tanda tangannya, memasangnya, lalu restart sendiri. Yang diganti hanya bundel aplikasinya. Akun, sesi login, prompt, dan storyboard tinggal di folder Application Support dan tidak disentuh update.

Satu keputusan yang harus diambil sebelum pemeriksaan update pertama bisa berhasil: repo `nalakara/kartel-studio` saat ini private, jadi aplikasi tidak bisa membaca `latest.json` dan aset rilisnya tanpa login. Pilih salah satu:

1. Jadikan repo itu publik. Endpoint yang sudah terpasang langsung bekerja.
2. Terbitkan rilis di repo publik terpisah, lalu ganti alamat endpoint di `src-tauri/tauri.conf.json` pada `plugins.updater.endpoints` ke repo itu.

## Rilis dan update

Penyiapan sekali saja di Mac, membuat pasangan kunci tanda tangan update:

```sh
mkdir -p ~/.tauri
npm run signer
```

Perintah itu membuat `~/.tauri/kartel-studio.key` (kunci privat) dan `~/.tauri/kartel-studio.key.pub` (kunci publik), dan menanyakan password untuk kunci privatnya. Lalu:

1. Salin seluruh isi `~/.tauri/kartel-studio.key.pub` ke `src-tauri/tauri.conf.json` pada `plugins.updater.pubkey`, menggantikan penanda `GANTI_DENGAN_PUBLIC_KEY_DARI_TAURI_SIGNER`. Kunci publik aman dibagikan dan memang harus tertanam di aplikasi.
2. Cadangkan kunci privat dan passwordnya di tempat aman di luar repo. Kalau kunci privat hilang, aplikasi yang sudah terpasang tidak akan pernah menerima update lagi, karena tanda tangan rilis baru tidak bisa diverifikasi. Kunci privat jangan pernah di-commit, pola `*.key` sudah masuk `.gitignore`.

Setiap rilis berikutnya:

1. Naikkan nomor versi di `package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, dan label versi di `ui/index.html`. Tulis entri `CHANGELOG.md`.
2. Build dengan kunci privat di environment:

```sh
export TAURI_SIGNING_PRIVATE_KEY="$HOME/.tauri/kartel-studio.key"
export TAURI_SIGNING_PRIVATE_KEY_PASSWORD="password kunci privat"
npm run build
```

3. Hasil build di `src-tauri/target/release/bundle/`: `macos/Kartel Studio.app`, `dmg/Kartel Studio_<versi>_x64.dmg`, plus artefak update `macos/Kartel Studio.app.tar.gz` dan tanda tangannya `macos/Kartel Studio.app.tar.gz.sig`.
4. Buat `latest.json` dari templat `docs/latest.json.example`: isi `version` tanpa huruf v, `notes`, `pub_date` format RFC 3339, `platforms.darwin-x86_64.signature` dengan isi berkas `.sig` (isinya, bukan path-nya), dan `url` ke aset `.app.tar.gz` pada rilis itu. Nama aset di GitHub tidak boleh mengandung spasi, jadi unggah bundel update dengan nama tanpa spasi, misalnya `Kartel.Studio.app.tar.gz`, dan samakan dengan `url`.
5. Buat GitHub Release dengan tag `v<versi>`, unggah `.app.tar.gz`, `.dmg`, dan `latest.json`. Aplikasi versi lama akan menemukan `latest.json` lewat alamat `releases/latest/download/latest.json`, menawarkan update, dan memasangnya setelah tanda tangan cocok.

## Meter kuota, cara bacanya

Di bawah nama tiap akun ada bar meter tipis, label angka atau status, jam terakhir dicek, dan tombol Segarkan atau Isi meter.

- **Dibaca otomatis** dari halaman akun yang sedang terbuka: Google Flow (sisa credits), Suno (sisa credits), ElevenLabs (sisa karakter), Muse (persen kuota mingguan terpakai). Meter dibaca sekali saat akun dibuka, dan bisa disegarkan manual. Akun harus sudah dibuka dan halamannya termuat sebelum meter bisa dibaca. Akun Flow tidak pernah menampilkan form isi manual, itu memang disengaja dan dijaga di kode tampilan.
- **Diisi manual**: Gemini, ChatGPT, Claude, dan Dola, berupa persen terpakai atau status aman, menipis, habis.
- Warna bar berubah oranye saat terpakai 75 persen atau status menipis, dan merah saat 90 persen atau status habis. Untuk sisa credits tanpa total yang diketahui, bar tampil netral penuh dan hanya angkanya yang ditunjukkan, penyebutnya tidak dikarang.
- Kalau bacaan otomatis gagal, angka lama dipertahankan dan label menyebut bacaan terakhir gagal. Aplikasi menyimpan laporan probe di `~/Library/Application Support/com.yudhan.multiakun/meter-probe-<layanan>.json`, berisi alamat halaman, potongan teks yang relevan, dan status percobaan baca. Laporan ini tidak berisi cookie atau token.
- Khusus Muse, persen kuota tinggal di dialog Settings, General, Usage. Kalau meter gagal dibaca dari halaman utama, buka dialog itu lalu klik Segarkan lagi.

## Storyboard dan pustaka prompt

Tombol Storyboard di bilah atas aktif saat akun Google Flow sedang terbuka. Papan adegannya lokal per akun, jadi tiap akun Flow punya rencananya sendiri. Tool storyboard resmi Google Flow tinggal di dalam proyek Flow pada menu Tools dan tidak punya alamat mandiri, jadi Kartel Studio tidak menebak alamatnya. Papan lokal ini untuk merencanakan adegan sebelum credits dibelanjakan di Flow.

Pustaka prompt dibuka dari tombol di sidebar, berlaku untuk semua layanan. Prompt dan adegan mulai dari kosong, tidak ada contoh bawaan.

## Di mana datanya

- Daftar akun: `~/Library/Application Support/com.yudhan.multiakun/accounts.json`
- Pustaka prompt: `~/Library/Application Support/com.yudhan.multiakun/prompts.json`
- Papan storyboard: `~/Library/Application Support/com.yudhan.multiakun/storyboard.json`
- Sesi login tiap akun: disimpan macOS sebagai penyimpanan webview terpisah per akun, dikelola sistem.
- Hasil unduhan dan ekspor storyboard: folder Downloads.

Nama folder data masih `com.yudhan.multiakun` walaupun aplikasinya sekarang bernama Kartel Studio. Itu disengaja: identifier aplikasi tidak diganti supaya akun dan sesi login yang sudah ada tetap terbaca setelah ganti nama.

## Privasi

Tidak ada server, tidak ada telemetri, tidak ada akun Kartel Studio. Aplikasi hanya membuka halaman layanan yang dipilih, membaca teks halaman itu untuk meter saat diminta, dan menyimpan JSON lokal. Kredensial login tidak pernah dibaca atau disimpan aplikasi, sesi dipegang penyimpanan webview macOS per akun.

## Menghapus semuanya

1. Hapus `Kartel Studio.app` dari Applications.
2. Hapus folder `~/Library/Application Support/com.yudhan.multiakun` dan `~/Library/Caches/com.yudhan.multiakun`.
3. Hapus folder source ini. Folder `src-tauri/target` di dalamnya adalah yang besar, `cargo clean --manifest-path src-tauri/Cargo.toml` membuangnya tanpa menghapus source. Kalau Rust tidak dipakai untuk hal lain, `rustup self uninstall` membersihkannya.

## Yang sudah terbukti dan yang belum

Sudah terbukti di Mac Intel pemiliknya: login Google Flow di dalam WKWebView diterima, sesi tetap login setelah aplikasi ditutup dan dibuka lagi, dan dua akun Flow berpindah tanpa sesi tercampur.

Belum teruji pada rilis 1.1.0 ini:

- Compile Rust 1.1.0, bacaan meter Flow melawan halaman aslinya, dan alur update dalam aplikasi dari ujung ke ujung. Updater baru bisa terbukti setelah kunci tanda tangan dibuat, public key dipasang, dan rilis pertama diterbitkan di repo publik. Pola bacanya diuji dengan teks contoh, ujian sebenarnya di Mac. Kalau meleset, laporan probe adalah jalan perbaikannya.
- Jembatan unduhan blob dan unduhan hasil generate dari Flow.
- Sisipan prompt ke kotak teks layanan, dan panel storyboard serta pustaka prompt secara keseluruhan.
- Jendela popup untuk login, misalnya Suno dan sebagian alur Google.
- Kecepatan Google Flow di Intel HD Graphics 6000. Kalau berat, itu batas perangkat, bukan aplikasi ini.
- Akun yang sedang tidak aktif webview-nya disembunyikan, bukan dimatikan. Banyak akun terbuka sekaligus berarti banyak halaman hidup di RAM 8 GB.

## Pengembangan

Tauri 2 dengan tampilan HTML, CSS, dan JavaScript biasa, tanpa langkah build frontend. Rust memakai tauri, serde, serde_json, dan plugin resmi updater serta process. Penjelasan bagian-bagiannya ada di `docs/ARCHITECTURE.md`, riwayat versi di `CHANGELOG.md`. Lisensi MIT, lihat `LICENSE`.

Rilis diterbitkan otomatis oleh GitHub Actions setiap versi baru masuk ke main.
