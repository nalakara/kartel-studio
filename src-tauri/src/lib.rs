// Kartel Studio: pengelola banyak akun AI dalam satu jendela.
// Setiap akun punya webview sendiri dengan penyimpanan sesi yang terpisah.
// Semua data tinggal di komputer ini. Tidak ada server, tidak ada lisensi,
// tidak ada pelacakan.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::webview::{DownloadEvent, NewWindowResponse, WebviewBuilder};
use tauri::{AppHandle, LogicalPosition, LogicalSize, Manager, State, WebviewUrl, WebviewWindowBuilder};

// ---------------------------------------------------------------------------
// Daftar provider. Ini satu-satunya tempat provider didaftarkan.
// Tambah atau ubah provider cukup di sini, tampilan mengikuti.
// ---------------------------------------------------------------------------

#[derive(Clone, Serialize)]
struct Provider {
    id: &'static str,
    label: &'static str,
    url: &'static str,
    // "auto" berarti meter dibaca dari halaman layanan.
    // "manual" berarti layanan tidak memajang angka kuota,
    // jadi meter diisi sendiri oleh pengguna.
    meter: &'static str,
}

const PROVIDERS: &[Provider] = &[
    Provider { id: "google-flow", label: "Google Flow", url: "https://flow.google/", meter: "auto" },
    Provider { id: "gemini", label: "Gemini", url: "https://gemini.google.com/app", meter: "manual" },
    Provider { id: "chatgpt", label: "ChatGPT", url: "https://chatgpt.com/", meter: "manual" },
    Provider { id: "claude", label: "Claude", url: "https://claude.ai/", meter: "manual" },
    Provider { id: "muse", label: "Muse", url: "https://muse.ai/", meter: "auto" },
    Provider { id: "dola", label: "Dola", url: "https://www.dola.com/chat/", meter: "manual" },
    Provider { id: "suno", label: "Suno", url: "https://suno.com/", meter: "auto" },
    Provider { id: "elevenlabs", label: "ElevenLabs", url: "https://elevenlabs.io/", meter: "auto" },
];

fn provider_by_id(id: &str) -> Option<&'static Provider> {
    PROVIDERS.iter().find(|p| p.id == id)
}

// ---------------------------------------------------------------------------
// Data akun, disimpan sebagai JSON di folder data aplikasi.
// ---------------------------------------------------------------------------

// Meter kuota per akun. Semua kolom opsional supaya accounts.json lama
// (versi 0.1, tanpa meter) tetap terbaca apa adanya.
#[derive(Clone, Default, Serialize, Deserialize)]
struct Meter {
    #[serde(default)]
    kind: Option<String>, // "auto" atau "manual"
    #[serde(default)]
    percent_used: Option<f64>,
    #[serde(default)]
    remaining: Option<f64>,
    #[serde(default)]
    unit: Option<String>,
    #[serde(default)]
    status: Option<String>, // "aman", "menipis", atau "habis"
    #[serde(default)]
    checked_at: Option<u64>, // milidetik sejak epoch
    #[serde(default)]
    note: Option<String>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Account {
    id: String,
    provider: String,
    name: String,
    created_at: u64,
    #[serde(default)]
    meter: Option<Meter>,
}

#[derive(Clone, Copy)]
struct Bounds {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl Default for Bounds {
    fn default() -> Self {
        // Sidebar 260px dan bilah atas 52px, sisanya area isi.
        Bounds { x: 260.0, y: 52.0, width: 1020.0, height: 768.0 }
    }
}

struct AppState {
    accounts: Mutex<Vec<Account>>,
    bounds: Mutex<Bounds>,
    active: Mutex<Option<String>>,
    counter: Mutex<u64>,
}

fn accounts_file(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join("accounts.json"))
}

fn load_accounts(app: &AppHandle) -> Vec<Account> {
    let Ok(path) = accounts_file(app) else { return Vec::new() };
    let Ok(text) = std::fs::read_to_string(&path) else { return Vec::new() };
    serde_json::from_str(&text).unwrap_or_default()
}

fn save_accounts(app: &AppHandle, accounts: &[Account]) -> Result<(), String> {
    let path = accounts_file(app)?;
    let text = serde_json::to_string_pretty(accounts).map_err(|e| e.to_string())?;
    std::fs::write(&path, text).map_err(|e| e.to_string())
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Identitas penyimpanan sesi per akun.
//
// Di macOS, WKWebView bisa diberi data_store_identifier berupa 16 byte.
// Identifier yang sama selalu menunjuk penyimpanan yang sama, jadi sesi
// login akun bertahan setelah aplikasi ditutup dan dibuka lagi.
// Identifier diturunkan dari id akun dengan hash FNV-1a dan splitmix64,
// lalu bit versi dan varian UUID dipasang supaya bentuknya sah.
// ---------------------------------------------------------------------------

fn data_store_identifier(account_id: &str) -> [u8; 16] {
    fn fnv1a(seed: u64, bytes: &[u8]) -> u64 {
        let mut hash = seed;
        for b in bytes {
            hash ^= *b as u64;
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        hash
    }
    fn splitmix64(mut x: u64) -> u64 {
        x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = x;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    let key = format!("multiakun:{account_id}");
    let lo = splitmix64(fnv1a(0xcbf2_9ce4_8422_2325, key.as_bytes()));
    let hi = splitmix64(fnv1a(0x8422_2325_cbf2_9ce4, key.as_bytes()));

    let mut id = [0u8; 16];
    id[..8].copy_from_slice(&lo.to_be_bytes());
    id[8..].copy_from_slice(&hi.to_be_bytes());
    id[6] = (id[6] & 0x0f) | 0x40; // versi 4
    id[8] = (id[8] & 0x3f) | 0x80; // varian RFC 4122
    id
}

fn webview_label(account_id: &str) -> String {
    format!("akun-{account_id}")
}

// ---------------------------------------------------------------------------
// Pembuatan webview akun
// ---------------------------------------------------------------------------

fn unique_download_path(dir: &PathBuf, file_name: &str) -> PathBuf {
    let candidate = dir.join(file_name);
    if !candidate.exists() {
        return candidate;
    }
    let path = PathBuf::from(file_name);
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("unduhan");
    let ext = path.extension().and_then(|s| s.to_str());
    for n in 1..1000 {
        let name = match ext {
            Some(e) => format!("{stem}-{n}.{e}"),
            None => format!("{stem}-{n}"),
        };
        let candidate = dir.join(name);
        if !candidate.exists() {
            return candidate;
        }
    }
    dir.join(format!("{stem}-{}.bin", now_millis()))
}

// Jembatan unduhan blob, ditulis sendiri.
//
// Sebagian layanan mengunduh hasil generate lewat tautan blob: yang
// dibuat di halaman. Handler unduhan bawaan WKWebView tidak selalu
// menangkapnya. Skrip ini mencegat klik tautan blob: ber-atribut
// download, membaca blob-nya, lalu mengunduh ulang sebagai data URL
// supaya handler native (on_download) yang menyimpannya ke Downloads.
//
// Batas jujur: data URL memuat seluruh berkas di memori sebagai teks
// base64, jadi jembatan ini hanya untuk berkas sampai 25 MB. Lebih
// besar dari itu klik dibiarkan apa adanya ke jalur bawaan halaman.
// Child webview tidak punya IPC Tauri, jadi mekanisme ini sengaja
// tidak bergantung padanya.
const DOWNLOAD_BRIDGE_JS: &str = r##"
(function () {
  if (window.__kartelDownloadBridge) return;
  window.__kartelDownloadBridge = true;
  var MAX_BYTES = 25 * 1024 * 1024;
  document.addEventListener("click", function (event) {
    var anchor = event.target && event.target.closest
      ? event.target.closest("a[download]")
      : null;
    if (!anchor) return;
    var href = anchor.href || "";
    if (href.indexOf("blob:") !== 0) return;
    if (anchor.dataset.kartelBridge === "1") return;
    event.preventDefault();
    event.stopPropagation();
    var name = anchor.getAttribute("download") || "unduhan";
    fetch(href)
      .then(function (r) { return r.blob(); })
      .then(function (blob) {
        if (blob.size > MAX_BYTES) {
          // Terlalu besar untuk data URL. Kembalikan klik ke jalur
          // bawaan halaman apa adanya.
          anchor.dataset.kartelBridge = "1";
          anchor.click();
          return;
        }
        var reader = new FileReader();
        reader.onload = function () {
          var a = document.createElement("a");
          a.href = String(reader.result);
          a.download = name;
          a.dataset.kartelBridge = "1";
          document.body.appendChild(a);
          a.click();
          a.remove();
        };
        reader.readAsDataURL(blob);
      })
      .catch(function () {
        anchor.dataset.kartelBridge = "1";
        anchor.click();
      });
  }, true);
})();
"##;

fn create_account_webview(
    app: &AppHandle,
    account: &Account,
    bounds: Bounds,
) -> Result<(), String> {
    let provider = provider_by_id(&account.provider)
        .ok_or_else(|| format!("Provider tidak dikenal: {}", account.provider))?;
    let url: tauri::Url = provider.url.parse().map_err(|e| format!("{e}"))?;
    let window = app
        .get_window("main")
        .ok_or_else(|| "Jendela utama tidak ditemukan".to_string())?;

    let identifier = data_store_identifier(&account.id);
    let popup_app = app.clone();
    let popup_counter = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
    let downloads_dir = app
        .path()
        .download_dir()
        .unwrap_or_else(|_| PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("Downloads"));

    let mut builder = WebviewBuilder::new(webview_label(&account.id), WebviewUrl::External(url))
        .initialization_script(DOWNLOAD_BRIDGE_JS)
        .on_navigation(|url| {
            matches!(url.scheme(), "http" | "https" | "about" | "blob" | "data")
        })
        .on_new_window(move |url, _features| {
            // Popup login (Google, Suno, dan sejenisnya) dibuka sebagai
            // jendela sungguhan yang memakai penyimpanan sesi akun yang sama,
            // supaya hasil loginnya kembali ke akun ini.
            let n = popup_counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let label = format!("popup-{}-{n}", now_millis());
            let mut popup = WebviewWindowBuilder::new(
                &popup_app,
                label,
                WebviewUrl::External(url),
            )
            .title("Kartel Studio")
            .inner_size(900.0, 700.0);
            #[cfg(target_os = "macos")]
            {
                popup = popup.profile_identifier(identifier);
            }
            match popup.build() {
                Ok(window) => NewWindowResponse::Create { window },
                Err(_) => NewWindowResponse::Deny,
            }
        })
        .on_download(move |_webview, event| {
            if let DownloadEvent::Requested { url, destination } = event {
                let file_name = url
                    .path_segments()
                    .and_then(|mut s| s.next_back())
                    .filter(|s| !s.is_empty())
                    .unwrap_or("unduhan")
                    .to_string();
                *destination = unique_download_path(&downloads_dir, &file_name);
            }
            true
        });

    #[cfg(target_os = "macos")]
    {
        builder = builder.profile_identifier(identifier);
    }

    let webview = window
        .add_child(
            builder,
            LogicalPosition::new(bounds.x, bounds.y),
            LogicalSize::new(bounds.width, bounds.height),
        )
        .map_err(|e| e.to_string())?;
    webview.show().map_err(|e| e.to_string())?;
    Ok(())
}

fn apply_bounds(app: &AppHandle, bounds: Bounds) {
    if let Some(state) = app.try_state::<AppState>() {
        if let Ok(active) = state.active.lock() {
            if let Some(id) = active.as_ref() {
                if let Some(webview) = app.get_webview(&webview_label(id)) {
                    let _ = webview.set_position(LogicalPosition::new(bounds.x, bounds.y));
                    let _ = webview.set_size(LogicalSize::new(bounds.width, bounds.height));
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Meter kuota: pembaca halaman per provider.
//
// Skrip di bawah disuntikkan ke webview akun yang sedang terbuka dan
// hasilnya dikembalikan sebagai JSON lewat eval_with_callback (Tauri 2.11).
// Pembaca hanya melihat teks halaman dan, khusus Muse, mencoba fetch
// same-origin dengan sesi yang sudah login. Tidak ada kredensial yang
// dibaca atau dikirim ke mana pun.
//
// Kalau angka tidak ketemu, pembaca mengembalikan laporan probe berisi
// alamat halaman, potongan teks yang relevan, dan status fetch kandidat.
// Laporan itu disimpan ke folder data aplikasi supaya polanya bisa
// diperbaiki dari bukti, bukan tebakan. Angka tidak pernah dikarang:
// gagal dibaca berarti nilai lama dipertahankan apa adanya.
// ---------------------------------------------------------------------------

const METER_READER_JS: &str = r##"
(function () {
  var provider = "__PROVIDER__";
  function num(s) {
    if (!s) return null;
    s = String(s).trim().replace(/\.(?=\d{3}\b)/g, "").replace(/,(?=\d{3}\b)/g, "").replace(",", ".");
    var v = parseFloat(s);
    return isNaN(v) ? null : v;
  }
  function snippets(text) {
    var out = [];
    var lines = text.split("\n");
    for (var i = 0; i < lines.length && out.length < 12; i++) {
      var line = lines[i].trim();
      if (line && /credit|usage|weekly|limit|kuota|character|% used|resets/i.test(line)) {
        out.push(line.slice(0, 160));
      }
    }
    return out;
  }
  function resources() {
    try {
      return performance.getEntriesByType("resource")
        .map(function (e) { return e.name.split("?")[0]; })
        .filter(function (u) { return /subscri|usage|quota/i.test(u); })
        .slice(0, 12);
    } catch (e) { return []; }
  }
  try {
    var text = document.body ? document.body.innerText : "";
    // Angka credits sering tinggal di lencana paket atau tombol yang
    // teksnya tidak ikut innerText, tapi ada di aria-label atau title.
    var attrText = "";
    try {
      var nodes = document.querySelectorAll("[aria-label], [title]");
      var parts = [];
      for (var i = 0; i < nodes.length && parts.length < 40; i++) {
        var label = nodes[i].getAttribute("aria-label") || nodes[i].getAttribute("title") || "";
        if (/credit|kredit|kuota|usage|plan|paket/i.test(label)) parts.push(label);
      }
      attrText = parts.join("\n");
    } catch (e) {}
    var haystack = text + "\n" + attrText;
    var probe = { url: location.href, snippets: snippets(haystack), resources: resources(), fetches: [] };
    var m = null;

    if (provider === "muse") {
      m = haystack.match(/(\d+(?:[.,]\d+)?)\s*%\s*used/i)
        || haystack.match(/weekly[^%]{0,80}?(\d+(?:[.,]\d+)?)\s*%/i);
      if (m) {
        return JSON.stringify({ ok: true, percent_used: num(m[1]), unit: "%", probe: probe });
      }
      // Angka persen Muse tinggal di dialog Settings, General, Usage,
      // jadi teks halaman utama sering tidak memuatnya. Coba jalur data
      // same-origin yang lazim; hasil dan statusnya masuk laporan probe.
      if (!window.__maMeterFetchStarted) {
        window.__maMeterFetchStarted = true;
        window.__maMeterResult = "";
        var candidates = ["/api/subscription", "/api/usage", "/api/settings/usage", "/api/user/subscription", "/api/me/usage"];
        var done = 0;
        var report = { url: location.href, snippets: probe.snippets, resources: probe.resources, fetches: [] };
        function findPercent(obj, depth) {
          if (!obj || depth > 6) return null;
          if (typeof obj === "object") {
            for (var k in obj) {
              if (/used_?percent|percent_?used|usage_?percent/i.test(k) && typeof obj[k] === "number") return obj[k];
              var found = findPercent(obj[k], depth + 1);
              if (found !== null) return found;
            }
          }
          return null;
        }
        candidates.forEach(function (path) {
          fetch(path, { credentials: "include", headers: { "accept": "application/json" } })
            .then(function (r) {
              return r.text().then(function (body) {
                report.fetches.push({ path: path, status: r.status, sample: body.slice(0, 200) });
                if (r.ok) {
                  try {
                    var pct = findPercent(JSON.parse(body), 0);
                    if (pct !== null && !window.__maMeterResult) {
                      window.__maMeterResult = JSON.stringify({ ok: true, percent_used: pct, unit: "%", probe: report });
                    }
                  } catch (e) {}
                }
              });
            })
            .catch(function (e) { report.fetches.push({ path: path, status: 0, sample: String(e).slice(0, 120) }); })
            .then(function () {
              done += 1;
              if (done === candidates.length && !window.__maMeterResult) {
                window.__maMeterResult = JSON.stringify({ ok: false, error: "persen tidak ditemukan", probe: report });
              }
            });
        });
      }
      return JSON.stringify({ ok: false, pending: true, probe: probe });
    }

    if (provider === "google-flow" || provider === "suno") {
      m = haystack.match(/([\d][\d.,]*)\s*(?:Google Flow\s*)?(?:credits?|kredit)\b/i)
        || haystack.match(/(?:sisa|remaining|left)\s*(?:credits?|kredit)[^\d]{0,24}([\d][\d.,]*)/i)
        || haystack.match(/(?:credits?|kredit)[^\d]{0,24}([\d][\d.,]*)/i);
      if (m) {
        return JSON.stringify({ ok: true, remaining: num(m[1]), unit: "credits", probe: probe });
      }
      // Sisa credits Flow tinggal di panel profil kanan atas, bukan di
      // halaman utama. Klik foto/inisial profil, tunggu panelnya, baca,
      // lalu tutup lagi dengan Escape.
      if (provider === "google-flow" && !window.__maMeterFetchStarted) {
        window.__maMeterFetchStarted = true;
        window.__maMeterResult = "";
        var report2 = { url: location.href, snippets: [], resources: probe.resources, fetches: [] };
        var buttons = Array.prototype.slice.call(document.querySelectorAll("button, [role=button], a"));
        var avatar = null;
        for (var bi = 0; bi < buttons.length; bi++) {
          var b = buttons[bi];
          var label = (b.getAttribute("aria-label") || "") + " " + (b.getAttribute("title") || "");
          var rect = b.getBoundingClientRect();
          var img = b.querySelector("img");
          var imgAlt = img ? (img.getAttribute("alt") || "") : "";
          if (rect.top < 120 && rect.right > window.innerWidth - 160 &&
              (/google account|akun google|profile|profil/i.test(label + " " + imgAlt) || img)) {
            avatar = b;
          }
        }
        if (!avatar) {
          window.__maMeterResult = JSON.stringify({ ok: false, error: "tombol profil Flow tidak ditemukan", probe: report2 });
        } else {
          avatar.click();
          var tries = 0;
          var timer = setInterval(function () {
            tries += 1;
            var t = document.body ? document.body.innerText : "";
            report2.snippets = snippets(t);
            var mm = t.match(/([\d][\d.,]*)\s*(?:Google Flow\s*)?(?:credits?|kredit)\b/i);
            if (mm || tries >= 10) {
              clearInterval(timer);
              document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
              if (mm) {
                window.__maMeterResult = JSON.stringify({ ok: true, remaining: num(mm[1]), unit: "credits", probe: report2 });
              } else {
                window.__maMeterResult = JSON.stringify({ ok: false, error: "angka credits tidak ditemukan di panel profil", probe: report2 });
              }
            }
          }, 400);
        }
        return JSON.stringify({ ok: false, pending: true, probe: probe });
      }
    }

    if (provider === "elevenlabs") {
      m = haystack.match(/([\d][\d.,]*)\s*(?:characters?|credits?)\s*(?:remaining|left|sisa)/i)
        || haystack.match(/(?:remaining|left|sisa)[^\d]{0,24}([\d][\d.,]*)\s*(?:characters?|credits?)/i)
        || haystack.match(/([\d][\d.,]*)\s*\/\s*[\d.,]+\s*(?:characters?|credits?)/i);
      if (m) {
        return JSON.stringify({ ok: true, remaining: num(m[1]), unit: "karakter", probe: probe });
      }
    }

    return JSON.stringify({ ok: false, error: "angka tidak ditemukan di halaman", probe: probe });
  } catch (e) {
    return JSON.stringify({ ok: false, error: String(e), probe: { url: location.href } });
  }
})()
"##;

fn eval_json_blocking(
    webview: &tauri::webview::Webview,
    script: String,
) -> Result<serde_json::Value, String> {
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    webview
        .eval_with_callback(script, move |result| {
            let _ = tx.send(result);
        })
        .map_err(|e| e.to_string())?;
    let raw = rx
        .recv_timeout(std::time::Duration::from_secs(5))
        .map_err(|_| "Halaman tidak menjawab saat meter dibaca.".to_string())?;
    // Hasil eval diserialkan sebagai JSON. Skrip kita mengembalikan string
    // JSON, jadi buka bungkusnya dua lapis bila perlu.
    let value: serde_json::Value =
        serde_json::from_str(&raw).unwrap_or(serde_json::Value::String(raw));
    match value {
        serde_json::Value::String(inner) => {
            serde_json::from_str(&inner).map_err(|e| format!("Hasil bacaan meter tidak terbaca: {e}"))
        }
        other => Ok(other),
    }
}

fn read_meter_blocking(
    webview: tauri::webview::Webview,
    provider_id: &str,
) -> Result<serde_json::Value, String> {
    let script = METER_READER_JS.replace("__PROVIDER__", provider_id);
    let first = eval_json_blocking(&webview, script)?;
    if first.get("pending").and_then(|v| v.as_bool()) != Some(true) {
        return Ok(first);
    }
    // Pembaca Muse sedang menunggu fetch same-origin. Tanya hasilnya
    // berkala, paling lama sekitar lima detik.
    for _ in 0..8 {
        std::thread::sleep(std::time::Duration::from_millis(600));
        let polled = eval_json_blocking(&webview, "window.__maMeterResult || ''".to_string())?;
        if let Some(text) = polled.as_str() {
            if !text.is_empty() {
                return serde_json::from_str(text)
                    .map_err(|e| format!("Hasil bacaan meter tidak terbaca: {e}"));
            }
        }
    }
    Ok(first)
}

fn write_meter_probe(
    app: &AppHandle,
    account: &Account,
    result: &serde_json::Value,
) -> Option<PathBuf> {
    let dir = app.path().app_data_dir().ok()?;
    std::fs::create_dir_all(&dir).ok()?;
    let path = dir.join(format!("meter-probe-{}.json", account.provider));
    let report = serde_json::json!({
        "provider": account.provider,
        "account_name": account.name,
        "checked_at": now_millis(),
        "result": result,
    });
    std::fs::write(&path, serde_json::to_string_pretty(&report).ok()?).ok()?;
    Some(path)
}

// ---------------------------------------------------------------------------
// Perintah yang dipanggil tampilan
// ---------------------------------------------------------------------------

#[tauri::command]
fn list_providers() -> Vec<Provider> {
    PROVIDERS.to_vec()
}

#[tauri::command]
fn list_accounts(state: State<'_, AppState>) -> Vec<Account> {
    state.accounts.lock().map(|a| a.clone()).unwrap_or_default()
}

#[tauri::command]
fn add_account(
    app: AppHandle,
    state: State<'_, AppState>,
    provider: String,
    name: String,
) -> Result<Account, String> {
    if provider_by_id(&provider).is_none() {
        return Err(format!("Provider tidak dikenal: {provider}"));
    }
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err("Nama akun belum diisi.".to_string());
    }
    let counter = {
        let mut c = state.counter.lock().map_err(|_| "Keadaan aplikasi terkunci.".to_string())?;
        *c += 1;
        *c
    };
    let account = Account {
        id: format!("{}-{counter}", now_millis()),
        provider,
        name,
        created_at: now_millis(),
        meter: None,
    };
    let mut accounts = state.accounts.lock().map_err(|_| "Keadaan aplikasi terkunci.".to_string())?;
    accounts.push(account.clone());
    save_accounts(&app, &accounts)?;
    Ok(account)
}

#[tauri::command]
fn rename_account(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    name: String,
) -> Result<(), String> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err("Nama akun belum diisi.".to_string());
    }
    let mut accounts = state.accounts.lock().map_err(|_| "Keadaan aplikasi terkunci.".to_string())?;
    let account = accounts
        .iter_mut()
        .find(|a| a.id == id)
        .ok_or_else(|| "Akun tidak ditemukan.".to_string())?;
    account.name = name;
    save_accounts(&app, &accounts)
}

#[tauri::command]
fn delete_account(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<(), String> {
    // Tutup webview-nya dulu, baru hapus penyimpanan sesinya.
    if let Some(webview) = app.get_webview(&webview_label(&id)) {
        let _ = webview.close();
    }
    {
        let mut active = state.active.lock().map_err(|_| "Keadaan aplikasi terkunci.".to_string())?;
        if active.as_deref() == Some(id.as_str()) {
            *active = None;
        }
    }
    {
        let mut accounts = state.accounts.lock().map_err(|_| "Keadaan aplikasi terkunci.".to_string())?;
        accounts.retain(|a| a.id != id);
        save_accounts(&app, &accounts)?;
    }
    #[cfg(target_os = "macos")]
    {
        let app = app.clone();
        let identifier = data_store_identifier(&id);
        tauri::async_runtime::spawn(async move {
            let _ = app.remove_profile(identifier).await;
        });
    }
    Ok(())
}

#[tauri::command]
fn open_account(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<(), String> {
    let account = {
        let accounts = state.accounts.lock().map_err(|_| "Keadaan aplikasi terkunci.".to_string())?;
        accounts
            .iter()
            .find(|a| a.id == id)
            .cloned()
            .ok_or_else(|| "Akun tidak ditemukan.".to_string())?
    };
    let bounds = *state.bounds.lock().map_err(|_| "Keadaan aplikasi terkunci.".to_string())?;

    // Sembunyikan webview akun lain. Tidak dihancurkan, supaya sesi dan
    // keadaan halamannya tetap utuh saat berpindah akun.
    {
        let accounts = state.accounts.lock().map_err(|_| "Keadaan aplikasi terkunci.".to_string())?;
        for other in accounts.iter() {
            if other.id != id {
                if let Some(webview) = app.get_webview(&webview_label(&other.id)) {
                    let _ = webview.hide();
                }
            }
        }
    }

    match app.get_webview(&webview_label(&id)) {
        Some(webview) => {
            webview
                .set_position(LogicalPosition::new(bounds.x, bounds.y))
                .map_err(|e| e.to_string())?;
            webview
                .set_size(LogicalSize::new(bounds.width, bounds.height))
                .map_err(|e| e.to_string())?;
            webview.show().map_err(|e| e.to_string())?;
            let _ = webview.set_focus();
        }
        None => create_account_webview(&app, &account, bounds)?,
    }

    let mut active = state.active.lock().map_err(|_| "Keadaan aplikasi terkunci.".to_string())?;
    *active = Some(id);
    Ok(())
}

#[tauri::command]
fn reload_account(app: AppHandle, id: String) -> Result<(), String> {
    match app.get_webview(&webview_label(&id)) {
        Some(webview) => webview.reload().map_err(|e| e.to_string()),
        None => Err("Akun ini belum dibuka.".to_string()),
    }
}

#[tauri::command]
async fn refresh_meter(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<Account, String> {
    let account = {
        let accounts = state.accounts.lock().map_err(|_| "Keadaan aplikasi terkunci.".to_string())?;
        accounts
            .iter()
            .find(|a| a.id == id)
            .cloned()
            .ok_or_else(|| "Akun tidak ditemukan.".to_string())?
    };
    let provider = provider_by_id(&account.provider)
        .ok_or_else(|| format!("Provider tidak dikenal: {}", account.provider))?;
    if provider.meter != "auto" {
        return Err(format!(
            "{} tidak memajang angka kuota, meternya diisi manual.",
            provider.label
        ));
    }
    let webview = app.get_webview(&webview_label(&id)).ok_or_else(|| {
        "Akun ini belum dibuka. Klik namanya dulu, tunggu halamannya termuat, lalu segarkan meter.".to_string()
    })?;

    let provider_id = account.provider.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        read_meter_blocking(webview, &provider_id)
    })
    .await
    .map_err(|e| e.to_string())??;

    if result.get("ok").and_then(|v| v.as_bool()) != Some(true) {
        // Gagal dibaca: nilai lama dipertahankan, hanya catatan yang
        // berubah, dan laporan probe disimpan untuk bahan perbaikan.
        let probe_path = write_meter_probe(&app, &account, &result);
        {
            let mut accounts = state.accounts.lock().map_err(|_| "Keadaan aplikasi terkunci.".to_string())?;
            if let Some(found) = accounts.iter_mut().find(|a| a.id == id) {
                let meter = found.meter.get_or_insert_with(Meter::default);
                meter.kind = Some("auto".to_string());
                meter.note = Some("gagal dibaca".to_string());
            }
            save_accounts(&app, &accounts)?;
        }
        let mut message =
            "Meter gagal dibaca dari halaman. Angka lama tidak diubah.".to_string();
        if account.provider == "muse" {
            message.push_str(
                " Untuk Muse, buka Settings lalu General lalu Usage di halaman akun ini, kemudian segarkan lagi.",
            );
        }
        if let Some(path) = probe_path {
            message.push_str(&format!(" Laporan probe: {}", path.display()));
        }
        return Err(message);
    }

    let updated = {
        let mut accounts = state.accounts.lock().map_err(|_| "Keadaan aplikasi terkunci.".to_string())?;
        let found = accounts
            .iter_mut()
            .find(|a| a.id == id)
            .ok_or_else(|| "Akun tidak ditemukan.".to_string())?;
        let meter = found.meter.get_or_insert_with(Meter::default);
        meter.kind = Some("auto".to_string());
        meter.percent_used = result.get("percent_used").and_then(|v| v.as_f64());
        meter.remaining = result.get("remaining").and_then(|v| v.as_f64());
        meter.unit = result
            .get("unit")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        meter.status = None;
        meter.checked_at = Some(now_millis());
        meter.note = None;
        let snapshot = found.clone();
        save_accounts(&app, &accounts)?;
        snapshot
    };
    Ok(updated)
}

#[tauri::command]
fn set_manual_meter(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    percent_used: Option<f64>,
    remaining: Option<f64>,
    unit: Option<String>,
    status: Option<String>,
) -> Result<Account, String> {
    if let Some(p) = percent_used {
        if !(0.0..=100.0).contains(&p) {
            return Err("Persen terpakai harus antara 0 dan 100.".to_string());
        }
    }
    if let Some(s) = &status {
        if !matches!(s.as_str(), "aman" | "menipis" | "habis") {
            return Err("Status meter tidak dikenal.".to_string());
        }
    }
    let mut accounts = state.accounts.lock().map_err(|_| "Keadaan aplikasi terkunci.".to_string())?;
    let found = accounts
        .iter_mut()
        .find(|a| a.id == id)
        .ok_or_else(|| "Akun tidak ditemukan.".to_string())?;
    found.meter = Some(Meter {
        kind: Some("manual".to_string()),
        percent_used,
        remaining,
        unit: unit.filter(|u| !u.trim().is_empty()),
        status,
        checked_at: Some(now_millis()),
        note: None,
    });
    let snapshot = found.clone();
    save_accounts(&app, &accounts)?;
    Ok(snapshot)
}

// ---------------------------------------------------------------------------
// Pustaka prompt dan papan storyboard. Keduanya JSON lokal di folder
// data aplikasi. Tidak ada prompt atau adegan contoh, mulai dari kosong.
// ---------------------------------------------------------------------------

#[derive(Clone, Serialize, Deserialize)]
struct PromptItem {
    id: String,
    title: String,
    body: String,
    #[serde(default)]
    tags: String,
    updated_at: u64,
}

#[derive(Clone, Serialize, Deserialize)]
struct Scene {
    id: String,
    account_id: String,
    title: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    prompt: String,
    #[serde(default)]
    duration: String,
    #[serde(default)]
    notes: String,
    updated_at: u64,
}

fn data_file(app: &AppHandle, name: &str) -> Result<PathBuf, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join(name))
}

fn load_json_vec<T: serde::de::DeserializeOwned>(app: &AppHandle, name: &str) -> Vec<T> {
    let Ok(path) = data_file(app, name) else { return Vec::new() };
    let Ok(text) = std::fs::read_to_string(&path) else { return Vec::new() };
    serde_json::from_str(&text).unwrap_or_default()
}

fn save_json_vec<T: Serialize>(app: &AppHandle, name: &str, items: &[T]) -> Result<(), String> {
    let path = data_file(app, name)?;
    let text = serde_json::to_string_pretty(items).map_err(|e| e.to_string())?;
    std::fs::write(&path, text).map_err(|e| e.to_string())
}

#[tauri::command]
fn list_prompts(app: AppHandle) -> Vec<PromptItem> {
    load_json_vec(&app, "prompts.json")
}

#[tauri::command]
fn save_prompt(
    app: AppHandle,
    id: Option<String>,
    title: String,
    body: String,
    tags: String,
) -> Result<PromptItem, String> {
    let title = title.trim().to_string();
    if title.is_empty() || body.trim().is_empty() {
        return Err("Judul dan isi prompt belum lengkap.".to_string());
    }
    let mut prompts: Vec<PromptItem> = load_json_vec(&app, "prompts.json");
    let item = match id.and_then(|wanted| prompts.iter_mut().find(|p| p.id == wanted)) {
        Some(found) => {
            found.title = title;
            found.body = body;
            found.tags = tags.trim().to_string();
            found.updated_at = now_millis();
            found.clone()
        }
        None => {
            let item = PromptItem {
                id: format!("prompt-{}", now_millis()),
                title,
                body,
                tags: tags.trim().to_string(),
                updated_at: now_millis(),
            };
            prompts.push(item.clone());
            item
        }
    };
    save_json_vec(&app, "prompts.json", &prompts)?;
    Ok(item)
}

#[tauri::command]
fn delete_prompt(app: AppHandle, id: String) -> Result<(), String> {
    let mut prompts: Vec<PromptItem> = load_json_vec(&app, "prompts.json");
    prompts.retain(|p| p.id != id);
    save_json_vec(&app, "prompts.json", &prompts)
}

// Menyisipkan prompt ke kotak teks akun aktif. Mengembalikan true bila
// sisipan berhasil. Bila gagal, tampilan menyalin ke clipboard dan
// mengatakannya apa adanya.
const INSERT_PROMPT_JS: &str = r##"
(function () {
  var text = __PROMPT_JSON__;
  function visible(el) {
    var r = el.getBoundingClientRect();
    return r.width > 40 && r.height > 12 && !el.disabled && !el.readOnly;
  }
  try {
    var active = document.activeElement;
    var target = null;
    if (active && (active.tagName === "TEXTAREA" || active.isContentEditable)) {
      target = active;
    } else {
      var candidates = document.querySelectorAll("textarea, [contenteditable='true']");
      for (var i = candidates.length - 1; i >= 0; i--) {
        if (visible(candidates[i])) { target = candidates[i]; break; }
      }
    }
    if (!target) return JSON.stringify({ ok: false });
    target.focus();
    if (target.tagName === "TEXTAREA" || target.tagName === "INPUT") {
      var setter = Object.getOwnPropertyDescriptor(
        Object.getPrototypeOf(target), "value"
      );
      var next = target.value ? target.value + "\n" + text : text;
      if (setter && setter.set) setter.set.call(target, next);
      else target.value = next;
      target.dispatchEvent(new Event("input", { bubbles: true }));
      target.dispatchEvent(new Event("change", { bubbles: true }));
    } else {
      document.execCommand("selectAll", false, null);
      document.execCommand("insertText", false, text);
    }
    return JSON.stringify({ ok: true });
  } catch (e) {
    return JSON.stringify({ ok: false, error: String(e) });
  }
})()
"##;

#[tauri::command]
async fn use_prompt(app: AppHandle, account_id: String, body: String) -> Result<bool, String> {
    let webview = app.get_webview(&webview_label(&account_id)).ok_or_else(|| {
        "Akun aktif belum dibuka, prompt disalin ke clipboard saja.".to_string()
    })?;
    let script = INSERT_PROMPT_JS.replace(
        "__PROMPT_JSON__",
        &serde_json::to_string(&body).map_err(|e| e.to_string())?,
    );
    let result = tauri::async_runtime::spawn_blocking(move || {
        eval_json_blocking(&webview, script)
    })
    .await
    .map_err(|e| e.to_string())??;
    Ok(result.get("ok").and_then(|v| v.as_bool()) == Some(true))
}

#[tauri::command]
fn list_scenes(app: AppHandle, account_id: String) -> Vec<Scene> {
    let scenes: Vec<Scene> = load_json_vec(&app, "storyboard.json");
    scenes.into_iter().filter(|s| s.account_id == account_id).collect()
}

#[tauri::command]
fn save_scene(
    app: AppHandle,
    id: Option<String>,
    account_id: String,
    title: String,
    description: String,
    prompt: String,
    duration: String,
    notes: String,
) -> Result<Scene, String> {
    let title = title.trim().to_string();
    if title.is_empty() {
        return Err("Judul adegan belum diisi.".to_string());
    }
    let mut scenes: Vec<Scene> = load_json_vec(&app, "storyboard.json");
    let scene = match id.and_then(|wanted| scenes.iter_mut().find(|s| s.id == wanted)) {
        Some(found) => {
            found.title = title;
            found.description = description;
            found.prompt = prompt;
            found.duration = duration;
            found.notes = notes;
            found.updated_at = now_millis();
            found.clone()
        }
        None => {
            let scene = Scene {
                id: format!("adegan-{}", now_millis()),
                account_id,
                title,
                description,
                prompt,
                duration,
                notes,
                updated_at: now_millis(),
            };
            scenes.push(scene.clone());
            scene
        }
    };
    save_json_vec(&app, "storyboard.json", &scenes)?;
    Ok(scene)
}

#[tauri::command]
fn delete_scene(app: AppHandle, id: String) -> Result<(), String> {
    let mut scenes: Vec<Scene> = load_json_vec(&app, "storyboard.json");
    scenes.retain(|s| s.id != id);
    save_json_vec(&app, "storyboard.json", &scenes)
}

#[tauri::command]
fn export_storyboard(
    app: AppHandle,
    state: State<'_, AppState>,
    account_id: String,
) -> Result<String, String> {
    let account_name = {
        let accounts = state.accounts.lock().map_err(|_| "Keadaan aplikasi terkunci.".to_string())?;
        accounts
            .iter()
            .find(|a| a.id == account_id)
            .map(|a| a.name.clone())
            .unwrap_or_else(|| "akun".to_string())
    };
    let scenes = list_scenes(app.clone(), account_id);
    if scenes.is_empty() {
        return Err("Belum ada adegan untuk diekspor.".to_string());
    }
    let mut text = format!("# Storyboard {account_name}\n");
    for (index, scene) in scenes.iter().enumerate() {
        text.push_str(&format!("\n## Adegan {}: {}\n", index + 1, scene.title));
        if !scene.duration.trim().is_empty() {
            text.push_str(&format!("\nDurasi: {}\n", scene.duration.trim()));
        }
        if !scene.description.trim().is_empty() {
            text.push_str(&format!("\n{}\n", scene.description.trim()));
        }
        if !scene.prompt.trim().is_empty() {
            text.push_str(&format!("\nPrompt:\n{}\n", scene.prompt.trim()));
        }
        if !scene.notes.trim().is_empty() {
            text.push_str(&format!("\nCatatan: {}\n", scene.notes.trim()));
        }
    }
    let downloads = app
        .path()
        .download_dir()
        .unwrap_or_else(|_| PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("Downloads"));
    let safe_name: String = account_name
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
        .collect();
    let path = unique_download_path(&downloads, &format!("storyboard-{safe_name}.md"));
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    Ok(path.display().to_string())
}

// Panel prompt dan storyboard adalah HTML di jendela utama. Child
// webview akun menutupi area isi, jadi webview aktif disembunyikan
// selama panel terbuka dan ditampilkan lagi saat panel ditutup.
#[tauri::command]
fn set_active_visible(
    app: AppHandle,
    state: State<'_, AppState>,
    visible: bool,
) -> Result<(), String> {
    let active = state.active.lock().map_err(|_| "Keadaan aplikasi terkunci.".to_string())?;
    if let Some(id) = active.as_ref() {
        if let Some(webview) = app.get_webview(&webview_label(id)) {
            if visible {
                webview.show().map_err(|e| e.to_string())?;
            } else {
                webview.hide().map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(())
}

#[tauri::command]
fn set_content_bounds(
    app: AppHandle,
    state: State<'_, AppState>,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
) {
    // Di macOS posisi child webview dihitung dari atas jendela termasuk
    // title bar, sedangkan koordinat DOM mulai di bawahnya.
    #[cfg(target_os = "macos")]
    let y = y + 28.0;
    let bounds = Bounds {
        x,
        y,
        width: width.max(200.0),
        height: height.max(200.0),
    };
    if let Ok(mut stored) = state.bounds.lock() {
        *stored = bounds;
    }
    apply_bounds(&app, bounds);
}

#[tauri::command]
fn open_external(url: String) -> Result<(), String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("Alamat ini tidak dibuka.".to_string());
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(&url)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = &url;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Update dalam aplikasi. Plugin updater resmi Tauri memeriksa latest.json
// di GitHub Releases, mengunduh bundel baru, memverifikasi tanda tangannya
// dengan public key di tauri.conf.json, lalu memasangnya menggantikan
// bundel .app yang lama. Data akun dan sesi login tinggal di folder
// Application Support, di luar bundel, jadi tidak tersentuh update.
// ---------------------------------------------------------------------------

#[derive(Serialize)]
struct UpdateInfo {
    available: bool,
    version: Option<String>,
    notes: Option<String>,
    current_version: String,
}

// Terjemahkan kegagalan updater jadi kalimat yang bisa ditindaklanjuti.
// Detail teknis aslinya tetap disertakan di akhir supaya bisa dilaporkan.
fn update_error_message(err: &tauri_plugin_updater::Error) -> String {
    let detail = err.to_string();
    let lower = detail.to_lowercase();
    let plain = if lower.contains("signature") || lower.contains("pubkey") || lower.contains("public key") {
        "Tanda tangan update tidak cocok, update dibatalkan demi keamanan. Pastikan public key di tauri.conf.json adalah pasangan kunci yang dipakai menandatangani rilis."
    } else if lower.contains("404") || lower.contains("not found") {
        "Berkas update tidak ditemukan di server rilis. Kalau repo masih private, aplikasi tidak bisa membacanya tanpa login, repo atau rilisnya perlu dibuat publik."
    } else if lower.contains("network") || lower.contains("dns") || lower.contains("connect") || lower.contains("timed out") || lower.contains("timeout") {
        "Server update tidak terjangkau. Periksa koneksi internet, lalu coba lagi."
    } else {
        "Pemeriksaan update gagal."
    };
    format!("{plain} ({detail})")
}

#[tauri::command]
async fn check_update(app: AppHandle) -> Result<UpdateInfo, String> {
    use tauri_plugin_updater::UpdaterExt;
    let current_version = app.package_info().version.to_string();
    let updater = app.updater().map_err(|e| update_error_message(&e))?;
    match updater.check().await {
        Ok(Some(update)) => Ok(UpdateInfo {
            available: true,
            version: Some(update.version.clone()),
            notes: update.body.clone(),
            current_version,
        }),
        Ok(None) => Ok(UpdateInfo {
            available: false,
            version: None,
            notes: None,
            current_version,
        }),
        Err(e) => Err(update_error_message(&e)),
    }
}

#[tauri::command]
async fn install_update(app: AppHandle) -> Result<(), String> {
    use tauri::Emitter;
    use tauri_plugin_updater::UpdaterExt;
    let updater = app.updater().map_err(|e| update_error_message(&e))?;
    let update = match updater.check().await {
        Ok(Some(update)) => update,
        Ok(None) => return Err("Tidak ada update yang tersedia saat ini.".to_string()),
        Err(e) => return Err(update_error_message(&e)),
    };
    let progress_app = app.clone();
    let mut downloaded: u64 = 0;
    update
        .download_and_install(
            move |chunk_length, content_length| {
                downloaded += chunk_length as u64;
                let percent = content_length
                    .filter(|total| *total > 0)
                    .map(|total| ((downloaded as f64 / total as f64) * 100.0).min(100.0));
                let _ = progress_app.emit(
                    "update-progress",
                    serde_json::json!({ "phase": "unduh", "percent": percent }),
                );
            },
            {
                let finish_app = app.clone();
                move || {
                    let _ = finish_app.emit(
                        "update-progress",
                        serde_json::json!({ "phase": "pasang", "percent": 100.0 }),
                    );
                }
            },
        )
        .await
        .map_err(|e| update_error_message(&e))?;
    // Bundel baru sudah terpasang. Restart supaya versi baru yang jalan.
    app.restart();
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            #[cfg(desktop)]
            app.handle()
                .plugin(tauri_plugin_updater::Builder::new().build());
            let accounts = load_accounts(app.handle());
            app.manage(AppState {
                accounts: Mutex::new(accounts),
                bounds: Mutex::new(Bounds::default()),
                active: Mutex::new(None),
                counter: Mutex::new(0),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_providers,
            list_accounts,
            add_account,
            rename_account,
            delete_account,
            open_account,
            reload_account,
            refresh_meter,
            set_manual_meter,
            list_prompts,
            save_prompt,
            delete_prompt,
            use_prompt,
            list_scenes,
            save_scene,
            delete_scene,
            export_storyboard,
            set_active_visible,
            set_content_bounds,
            open_external,
            check_update,
            install_update
        ])
        .run(tauri::generate_context!())
        .expect("Kartel Studio gagal dijalankan");
}
