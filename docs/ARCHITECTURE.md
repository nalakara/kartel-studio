# Arsitektur Kartel Studio

Satu aplikasi Tauri 2, tampilan HTML, CSS, dan JavaScript biasa tanpa langkah build frontend. Rust memakai tauri, serde, serde_json, dan plugin resmi updater serta process. Semua keputusan data ada di Rust, berkas `ui/main.js` hanya menggambar dan meneruskan klik.

## Bagian-bagiannya

- `src-tauri/src/lib.rs`: seluruh logika. Registry provider satu tempat di konstanta `PROVIDERS`, termasuk alamat layanan dan jenis meternya.
- `ui/index.html`, `ui/style.css`, `ui/main.js`: sidebar akun, bilah atas, panel pustaka prompt, panel storyboard.
- Data lokal di folder data aplikasi: `accounts.json`, `prompts.json`, `storyboard.json`, dan laporan `meter-probe-<layanan>.json` bila bacaan meter gagal.

## Isolasi sesi

Setiap akun dibuka sebagai child webview di jendela utama, di kanan sidebar. Di macOS tiap webview diberi `profile_identifier` 16 byte yang diturunkan deterministik dari id akun (hash FNV-1a dan splitmix64, bit versi dan varian UUID dipasang). Identifier yang sama selalu menunjuk penyimpanan WKWebsiteDataStore yang sama, jadi sesi login bertahan setelah aplikasi ditutup, dan antar akun tidak pernah berbagi. Awalan kunci hash dan identifier aplikasi `com.yudhan.multiakun` sengaja dipertahankan dari nama lama MultiAkun, menggantinya berarti semua sesi login yang sudah ada hilang. Berpindah akun menyembunyikan webview lain, bukan menghancurkannya, supaya keadaan halamannya utuh. Menghapus akun menutup webview lalu memanggil `remove_profile`, jadi sesi ikut terhapus.

Popup login dibuka sebagai jendela sungguhan dengan identifier yang sama, supaya hasil login kembali ke akun yang benar.

## Meter kuota

Tombol Segarkan menyuntikkan skrip pembaca ke webview akun yang terbuka lewat `eval_with_callback`, hasilnya kembali sebagai JSON. Google Flow, Suno, dan ElevenLabs dibaca sisa credits atau karakternya dari teks halaman dan aria-label. Muse dibaca persen kuota terpakainya dari teks halaman, dan bila tidak ketemu dicoba fetch same-origin dengan sesi yang sudah login. Gemini, ChatGPT, Claude, dan Dola tidak memajang angka kuota, meternya manual dan selalu berlabel diisi manual.

Angka tidak pernah dikarang. Bacaan gagal mempertahankan nilai lama, memberi catatan gagal dibaca, dan menyimpan laporan probe berisi alamat halaman dan potongan teks relevan, tanpa cookie atau token.

Penjaga penting di tampilan: empat layanan otomatis dicek dari daftar tetap `AUTO_METER` sebelum melihat data provider, jadi akun Flow tidak bisa tampil sebagai form manual walaupun data provider lama tidak membawa kolom meter.

## Unduhan

Handler `on_download` menyimpan berkas ke folder Downloads dengan nama anti timpa. Di atasnya ada jembatan blob: skrip awal di tiap webview akun mencegat klik tautan `blob:` ber-atribut download, membaca blob sampai 25 MB, lalu mengunduh ulang sebagai data URL supaya handler native yang menyimpannya. Di atas 25 MB klik dikembalikan ke jalur bawaan halaman, karena data URL memuat seluruh berkas di memori sebagai base64. Child webview tidak punya IPC Tauri, jadi jembatan ini sengaja tidak bergantung padanya.

## Panel prompt dan storyboard

Panel adalah HTML di jendela utama. Child webview menutupi area isi, jadi selama panel terbuka webview akun aktif disembunyikan lewat perintah `set_active_visible`, dan ditampilkan lagi saat panel ditutup.

Storyboard adalah papan adegan lokal per akun Flow, tersimpan di `storyboard.json`. Tool storyboard resmi Google Flow tinggal di dalam proyek Flow pada menu Tools dan tidak punya alamat mandiri yang bisa diverifikasi, jadi Kartel Studio tidak menebak alamatnya. Papan lokal ini tempat merencanakan adegan, prompt tiap adegan bisa disalin, dipakai langsung ke kotak teks akun aktif, atau diekspor sebagai Markdown ke Downloads.

Sisipan prompt memakai skrip yang mencari kotak teks aktif atau textarea dan contenteditable terakhir yang terlihat, mengisinya, lalu memicu event input. Bila kotak teks tidak ketemu, prompt disalin ke clipboard dan pesannya mengatakan itu apa adanya.

## Update dalam aplikasi

Plugin updater resmi Tauri memeriksa `latest.json` di GitHub Releases, mengunduh bundel `.app.tar.gz`, memverifikasi tanda tangannya dengan public key yang tertanam di `tauri.conf.json`, memasangnya menggantikan bundel lama, lalu aplikasi restart. Perintah `check_update` dan `install_update` di Rust membungkus plugin itu dan menerjemahkan kegagalannya ke bahasa awam. Kemajuan unduhan dikirim ke tampilan sebagai event `update-progress`. Data akun dan sesi tinggal di folder Application Support, di luar bundel, jadi update tidak menyentuhnya. Nama binary, identifier aplikasi, dan awalan kunci hash sesi dibekukan, mengganti salah satunya mengorbankan sesi login yang sudah ada.

Endpoint update menunjuk repo `nalakara/kartel-studio`. Selama repo itu private, aplikasi tidak bisa membaca rilisnya tanpa login. Repo perlu dibuat publik, atau rilis diterbitkan di repo publik terpisah dan endpoint diganti.

## Batas yang diketahui

- Butuh macOS 14 atau lebih baru, karena penyimpanan webview per profil.
- Akun tidak aktif webview-nya hidup di RAM. Banyak akun terbuka di mesin 8 GB akan terasa.
- Pola baca meter bergantung pada bentuk teks halaman layanan. Kalau layanan mengubah tampilannya, laporan probe adalah bahan perbaikannya.
- Aplikasi belum ditandatangani Apple. Build sendiri, buka pertama dengan klik kanan lalu Open.
