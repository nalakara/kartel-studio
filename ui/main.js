"use strict";

// Kartel Studio, sisi tampilan. Semua keputusan data ada di Rust.
// Berkas ini hanya menggambar daftar akun dan meneruskan klik.

const invoke = window.__TAURI__.core.invoke;

let providers = [];
let accounts = [];
let activeId = null;
let filterProvider = "semua";
let confirmDeleteId = null;
let renameId = null;
let meterEditId = null;
let meterBusyId = null;

// Empat layanan ini meternya selalu dibaca otomatis. Daftar ini dicek
// lebih dulu supaya akun Flow tidak pernah jatuh ke form manual, juga
// bila data provider dari Rust tidak membawa kolom meter.
const AUTO_METER = ["google-flow", "muse", "suno", "elevenlabs"];
const isAutoMeter = (account) => {
  if (AUTO_METER.includes(account.provider)) return true;
  const found = providers.find((p) => p.id === account.provider);
  return Boolean(found && found.meter === "auto");
};

const el = (id) => document.getElementById(id);
const providerLabel = (id) => {
  const found = providers.find((p) => p.id === id);
  return found ? found.label : id;
};
const providerUrl = (id) => {
  const found = providers.find((p) => p.id === id);
  return found ? found.url : "";
};

function showError(message) {
  const box = el("pesan");
  box.textContent = String(message);
  box.hidden = false;
  window.clearTimeout(showError.timer);
  showError.timer = window.setTimeout(() => { box.hidden = true; }, 6000);
}

function reportBounds() {
  const rect = el("area-isi").getBoundingClientRect();
  invoke("set_content_bounds", {
    x: rect.x,
    y: rect.y,
    width: rect.width,
    height: rect.height,
  }).catch(() => {});
}

function formatChecked(millis) {
  if (!millis) return "";
  const d = new Date(millis);
  const pad = (n) => String(n).padStart(2, "0");
  return "dicek " + pad(d.getHours()) + ":" + pad(d.getMinutes());
}

function meterLabel(account) {
  const meter = account.meter;
  if (!meter) return isAutoMeter(account) ? "meter belum dibaca" : "meter belum diisi";
  if (meter.note === "gagal dibaca" && meter.percent_used == null && meter.remaining == null) {
    return "meter gagal dibaca";
  }
  let label = "";
  if (meter.percent_used != null) {
    label = Math.round(meter.percent_used) + "% terpakai";
  } else if (meter.remaining != null) {
    label = Math.round(meter.remaining).toLocaleString("id-ID") + " " + (meter.unit || "credits") + " tersisa";
  } else if (meter.status) {
    label = meter.status;
  }
  if (!label) return isAutoMeter(account) ? "meter belum dibaca" : "meter belum diisi";
  if (meter.kind === "manual") label += ", diisi manual";
  if (meter.note === "gagal dibaca") label += ", bacaan terakhir gagal";
  return label;
}

function meterFill(account) {
  const meter = account.meter;
  if (!meter) return null;
  if (meter.percent_used != null) {
    return { width: Math.min(100, Math.max(0, meter.percent_used)), level: meter.percent_used >= 90 ? "habis" : meter.percent_used >= 75 ? "menipis" : "aman" };
  }
  if (meter.status) {
    const width = meter.status === "habis" ? 100 : meter.status === "menipis" ? 80 : 30;
    return { width, level: meter.status };
  }
  // Sisa credits tanpa total yang diketahui: bar netral penuh.
  // Penyebut tidak dikarang.
  if (meter.remaining != null) return { width: 100, level: "netral" };
  return null;
}

async function refreshMeter(id, silent) {
  if (meterBusyId === id) return;
  meterBusyId = id;
  renderList();
  try {
    const updated = await invoke("refresh_meter", { id });
    const index = accounts.findIndex((a) => a.id === id);
    if (index >= 0) accounts[index] = updated;
  } catch (err) {
    if (!silent) showError(err);
    await refresh().catch(() => {});
  } finally {
    meterBusyId = null;
    renderList();
  }
}

function renderMeter(account, item) {
  const wrap = document.createElement("div");
  wrap.className = "meter";

  const fill = meterFill(account);
  const bar = document.createElement("div");
  bar.className = "meter-bar";
  bar.setAttribute("role", "img");
  bar.setAttribute("aria-label", meterLabel(account));
  if (fill) {
    const inner = document.createElement("div");
    inner.className = "meter-isi " + fill.level;
    inner.style.width = fill.width + "%";
    bar.appendChild(inner);
  }
  wrap.appendChild(bar);

  const row = document.createElement("div");
  row.className = "meter-baris";
  const label = document.createElement("span");
  label.className = "meter-label";
  label.textContent = meterBusyId === account.id ? "membaca meter..." : meterLabel(account);
  row.appendChild(label);

  const checked = account.meter && account.meter.checked_at
    ? formatChecked(account.meter.checked_at)
    : "";
  if (checked) {
    const time = document.createElement("span");
    time.className = "meter-waktu";
    time.textContent = checked;
    row.appendChild(time);
  }

  const btn = document.createElement("button");
  btn.type = "button";
  btn.className = "meter-tombol";
  if (isAutoMeter(account)) {
    btn.textContent = "Segarkan";
    btn.disabled = meterBusyId === account.id;
    btn.addEventListener("click", () => refreshMeter(account.id, false));
  } else {
    btn.textContent = "Isi meter";
    btn.addEventListener("click", () => {
      meterEditId = meterEditId === account.id ? null : account.id;
      renderList();
    });
  }
  row.appendChild(btn);
  wrap.appendChild(row);

  if (meterEditId === account.id && !isAutoMeter(account)) {
    wrap.appendChild(renderMeterForm(account));
  }
  item.appendChild(wrap);
}

function renderMeterForm(account) {
  const form = document.createElement("form");
  form.className = "meter-form";
  const meter = account.meter || {};

  const percentLabel = document.createElement("label");
  percentLabel.textContent = "Persen terpakai (0 sampai 100, boleh kosong)";
  const percent = document.createElement("input");
  percent.type = "number";
  percent.min = "0";
  percent.max = "100";
  percent.step = "1";
  percent.value = meter.percent_used != null ? String(Math.round(meter.percent_used)) : "";
  percentLabel.appendChild(percent);
  form.appendChild(percentLabel);

  const statusLabel = document.createElement("label");
  statusLabel.textContent = "Atau status saja";
  const status = document.createElement("select");
  for (const [value, text] of [["", "Tidak diisi"], ["aman", "Aman"], ["menipis", "Menipis"], ["habis", "Habis"]]) {
    const option = document.createElement("option");
    option.value = value;
    option.textContent = text;
    if ((meter.status || "") === value) option.selected = true;
    status.appendChild(option);
  }
  statusLabel.appendChild(status);
  form.appendChild(statusLabel);

  const actions = document.createElement("div");
  actions.className = "form-actions";
  const save = document.createElement("button");
  save.type = "submit";
  save.textContent = "Simpan meter";
  const cancel = document.createElement("button");
  cancel.type = "button";
  cancel.textContent = "Batal";
  cancel.addEventListener("click", () => { meterEditId = null; renderList(); });
  actions.append(save, cancel);
  form.appendChild(actions);

  form.addEventListener("submit", async (event) => {
    event.preventDefault();
    try {
      const updated = await invoke("set_manual_meter", {
        id: account.id,
        percentUsed: percent.value === "" ? null : Number(percent.value),
        remaining: null,
        unit: null,
        status: status.value === "" ? null : status.value,
      });
      const index = accounts.findIndex((a) => a.id === account.id);
      if (index >= 0) accounts[index] = updated;
      meterEditId = null;
      renderList();
    } catch (err) {
      showError(err);
    }
  });
  return form;
}

function visibleAccounts() {
  if (filterProvider === "semua") return accounts;
  return accounts.filter((a) => a.provider === filterProvider);
}

function renderFilter() {
  const nav = el("filter");
  nav.innerHTML = "";
  const options = [{ id: "semua", label: "Semua" }].concat(providers);
  for (const option of options) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.textContent = option.label;
    btn.setAttribute("aria-pressed", String(filterProvider === option.id));
    btn.addEventListener("click", () => {
      filterProvider = option.id;
      renderFilter();
      renderList();
    });
    nav.appendChild(btn);
  }
}

function renderList() {
  const list = el("daftar-akun");
  const status = el("daftar-status");
  list.innerHTML = "";

  const shown = visibleAccounts();
  if (accounts.length === 0) {
    status.textContent = "Belum ada akun. Klik Tambah akun untuk membuat yang pertama.";
  } else if (shown.length === 0) {
    status.textContent = "Tidak ada akun untuk layanan ini.";
  } else {
    status.textContent = "";
  }

  for (const account of shown) {
    const item = document.createElement("li");
    if (account.id === activeId) item.className = "aktif";

    if (renameId === account.id) {
      const input = document.createElement("input");
      input.className = "ganti-nama-input";
      input.value = account.name;
      input.setAttribute("aria-label", "Nama baru akun");
      const save = async () => {
        try {
          await invoke("rename_account", { id: account.id, name: input.value });
          renameId = null;
          await refresh();
        } catch (err) {
          showError(err);
        }
      };
      input.addEventListener("keydown", (event) => {
        if (event.key === "Enter") save();
        if (event.key === "Escape") { renameId = null; renderList(); }
      });
      input.addEventListener("blur", () => {
        if (renameId === account.id) { renameId = null; renderList(); }
      });
      item.appendChild(input);
      list.appendChild(item);
      input.focus();
      input.select();
      continue;
    }

    const openBtn = document.createElement("button");
    openBtn.type = "button";
    openBtn.className = "akun-buka";
    const name = document.createElement("span");
    name.className = "akun-nama";
    name.textContent = account.name;
    const service = document.createElement("span");
    service.className = "akun-layanan";
    service.textContent = providerLabel(account.provider);
    openBtn.append(name, service);
    openBtn.addEventListener("click", () => openAccount(account.id));
    item.appendChild(openBtn);
    renderMeter(account, item);

    const actions = document.createElement("div");
    actions.className = "akun-aksi";

    const renameBtn = document.createElement("button");
    renameBtn.type = "button";
    renameBtn.textContent = "Ganti nama";
    renameBtn.addEventListener("click", () => {
      renameId = account.id;
      confirmDeleteId = null;
      renderList();
    });
    actions.appendChild(renameBtn);

    const deleteBtn = document.createElement("button");
    deleteBtn.type = "button";
    if (confirmDeleteId === account.id) {
      deleteBtn.textContent = "Yakin hapus? Sesi login ikut terhapus";
      deleteBtn.className = "yakin";
      deleteBtn.addEventListener("click", async () => {
        try {
          await invoke("delete_account", { id: account.id });
          confirmDeleteId = null;
          if (activeId === account.id) setActive(null);
          await refresh();
        } catch (err) {
          showError(err);
        }
      });
    } else {
      deleteBtn.textContent = "Hapus";
      deleteBtn.addEventListener("click", () => {
        confirmDeleteId = account.id;
        renderList();
      });
    }
    actions.appendChild(deleteBtn);
    item.appendChild(actions);
    list.appendChild(item);
  }
}

function setActive(id) {
  activeId = id;
  const account = accounts.find((a) => a.id === id);
  el("akun-aktif-nama").textContent = account ? account.name : "Belum ada akun terbuka";
  el("akun-aktif-layanan").textContent = account ? providerLabel(account.provider) : "";
  el("muat-ulang-btn").disabled = !account;
  el("browser-btn").disabled = !account;
  el("storyboard-btn").disabled = !(account && account.provider === "google-flow");
  el("penampung").hidden = Boolean(account);
}

async function openAccount(id) {
  confirmDeleteId = null;
  closePanels();
  reportBounds();
  try {
    await invoke("open_account", { id });
    setActive(id);
    renderList();
    reportBounds();
    // Meter layanan otomatis dibaca sekali setelah halaman diberi waktu
    // termuat. Kegagalan di sini diam saja, angka lama tetap tampil.
    const account = accounts.find((a) => a.id === id);
    if (account && isAutoMeter(account)) {
      window.setTimeout(() => refreshMeter(id, true), 3000);
    }
  } catch (err) {
    showError(err);
  }
}

async function refresh() {
  accounts = await invoke("list_accounts");
  if (activeId && !accounts.some((a) => a.id === activeId)) setActive(null);
  renderList();
}

async function init() {
  try {
    providers = await invoke("list_providers");
    const select = el("provider-select");
    for (const provider of providers) {
      const option = document.createElement("option");
      option.value = provider.id;
      option.textContent = provider.label;
      select.appendChild(option);
    }
    renderFilter();
    await refresh();
  } catch (err) {
    el("daftar-status").textContent = "Daftar akun gagal dimuat. Tutup lalu buka lagi aplikasinya.";
    showError(err);
  }
  reportBounds();
}

el("tambah-btn").addEventListener("click", () => {
  const form = el("tambah-form");
  form.hidden = !form.hidden;
  if (!form.hidden) el("nama-input").focus();
});

el("batal-btn").addEventListener("click", () => {
  el("tambah-form").hidden = true;
});

el("tambah-form").addEventListener("submit", async (event) => {
  event.preventDefault();
  const provider = el("provider-select").value;
  const name = el("nama-input").value;
  try {
    const account = await invoke("add_account", { provider, name });
    el("nama-input").value = "";
    el("tambah-form").hidden = true;
    filterProvider = "semua";
    renderFilter();
    await refresh();
    await openAccount(account.id);
  } catch (err) {
    showError(err);
  }
});

el("muat-ulang-btn").addEventListener("click", async () => {
  if (!activeId) return;
  try {
    await invoke("reload_account", { id: activeId });
  } catch (err) {
    showError(err);
  }
});

el("browser-btn").addEventListener("click", async () => {
  const account = accounts.find((a) => a.id === activeId);
  if (!account) return;
  try {
    await invoke("open_external", { url: providerUrl(account.provider) });
  } catch (err) {
    showError(err);
  }
});

document.addEventListener("keydown", (event) => {
  if (!event.metaKey) return;
  const n = Number(event.key);
  if (n >= 1 && n <= 9) {
    const target = visibleAccounts()[n - 1];
    if (target) {
      event.preventDefault();
      openAccount(target.id);
    }
  }
});

window.addEventListener("resize", reportBounds);

// ---------------------------------------------------------------------------
// Update dalam aplikasi. Tombol di footer sidebar memeriksa rilis baru,
// dan pemeriksaan diam-diam sekali saat aplikasi dibuka hanya muncul
// kalau memang ada update. Akun dan sesi tidak disentuh proses ini.
// ---------------------------------------------------------------------------

let updateState = "idle"; // idle | memeriksa | tersedia | mengunduh

function setUpdateStatus(text) {
  el("update-status").textContent = text;
}

async function checkUpdate(silent) {
  if (updateState === "memeriksa" || updateState === "mengunduh") return;
  updateState = "memeriksa";
  const btn = el("update-btn");
  btn.disabled = true;
  if (!silent) setUpdateStatus("Memeriksa update...");
  try {
    const info = await invoke("check_update");
    if (info.available) {
      updateState = "tersedia";
      setUpdateStatus("Update tersedia: versi " + info.version + ".");
      btn.textContent = "Update sekarang";
      btn.disabled = false;
    } else {
      updateState = "idle";
      if (!silent) setUpdateStatus("Sudah versi terbaru (" + info.current_version + ").");
      btn.textContent = "Periksa update";
      btn.disabled = false;
    }
  } catch (err) {
    updateState = "idle";
    btn.textContent = "Periksa update";
    btn.disabled = false;
    if (!silent) setUpdateStatus(String(err));
  }
}

async function installUpdate() {
  if (updateState !== "tersedia") return;
  updateState = "mengunduh";
  const btn = el("update-btn");
  btn.disabled = true;
  btn.textContent = "Mengunduh...";
  el("update-bar").hidden = false;
  setUpdateStatus("Mengunduh update...");
  try {
    await invoke("install_update");
    // Berhasil berarti aplikasi restart sendiri dari sisi Rust.
    setUpdateStatus("Update terpasang. Aplikasi restart...");
  } catch (err) {
    updateState = "tersedia";
    btn.disabled = false;
    btn.textContent = "Update sekarang";
    el("update-bar").hidden = true;
    setUpdateStatus(String(err));
  }
}

el("update-btn").addEventListener("click", () => {
  if (updateState === "tersedia") installUpdate();
  else checkUpdate(false);
});

if (window.__TAURI__.event && window.__TAURI__.event.listen) {
  window.__TAURI__.event.listen("update-progress", (event) => {
    const data = event.payload || {};
    if (data.phase === "pasang") {
      el("update-bar-isi").style.width = "100%";
      setUpdateStatus("Memasang update, aplikasi akan restart...");
    } else if (typeof data.percent === "number") {
      const pct = Math.round(data.percent);
      el("update-bar-isi").style.width = pct + "%";
      setUpdateStatus("Mengunduh update... " + pct + "%");
    } else {
      setUpdateStatus("Mengunduh update...");
    }
  });
}

init().then(() => checkUpdate(true));

// ---------------------------------------------------------------------------
// Panel pustaka prompt dan storyboard. Panel adalah HTML di jendela
// utama, jadi webview akun aktif disembunyikan selama panel terbuka.
// ---------------------------------------------------------------------------

let prompts = [];
let promptEditId = null;
let scenes = [];
let sceneEditId = null;

function closePanels() {
  el("panel-prompt").hidden = true;
  el("panel-storyboard").hidden = true;
  invoke("set_active_visible", { visible: true }).catch(() => {});
}

async function openPanel(which) {
  el("panel-prompt").hidden = which !== "prompt";
  el("panel-storyboard").hidden = which !== "storyboard";
  el("penampung").hidden = true;
  await invoke("set_active_visible", { visible: false }).catch(() => {});
}

async function copyText(text, doneMessage) {
  try {
    await navigator.clipboard.writeText(text);
    showError(doneMessage);
  } catch (err) {
    showError("Clipboard tidak bisa diakses. Salin manual dari isi prompt.");
  }
}

async function usePromptBody(body) {
  if (activeId) {
    try {
      const inserted = await invoke("use_prompt", { accountId: activeId, body });
      if (inserted) {
        closePanels();
        showError("Prompt sudah disisipkan ke kotak teks akun aktif.");
        return;
      }
    } catch (err) {
      // Lanjut ke clipboard di bawah, pesannya jujur soal itu.
    }
  }
  await copyText(body, "Kotak teks tidak ketemu, prompt disalin ke clipboard. Tempel manual dengan Cmd+V.");
}

function renderPrompts() {
  const list = el("daftar-prompt");
  const query = el("prompt-cari").value.trim().toLowerCase();
  list.innerHTML = "";
  const shown = prompts.filter((p) =>
    !query || (p.title + " " + p.body + " " + p.tags).toLowerCase().includes(query));
  el("prompt-status").textContent = prompts.length === 0
    ? "Belum ada prompt. Klik Prompt baru untuk menyimpan yang pertama."
    : shown.length === 0 ? "Tidak ada prompt yang cocok dengan pencarian." : "";
  for (const prompt of shown) {
    const item = document.createElement("li");
    const title = document.createElement("strong");
    title.textContent = prompt.title;
    const body = document.createElement("p");
    body.textContent = prompt.body;
    item.append(title, body);
    if (prompt.tags) {
      const tags = document.createElement("span");
      tags.className = "tag";
      tags.textContent = prompt.tags;
      item.appendChild(tags);
    }
    const actions = document.createElement("div");
    actions.className = "panel-aksi";
    const useBtn = document.createElement("button");
    useBtn.type = "button";
    useBtn.textContent = "Pakai di akun aktif";
    useBtn.addEventListener("click", () => usePromptBody(prompt.body));
    const copyBtn = document.createElement("button");
    copyBtn.type = "button";
    copyBtn.textContent = "Salin";
    copyBtn.addEventListener("click", () => copyText(prompt.body, "Prompt disalin ke clipboard."));
    const editBtn = document.createElement("button");
    editBtn.type = "button";
    editBtn.textContent = "Ubah";
    editBtn.addEventListener("click", () => {
      promptEditId = prompt.id;
      el("prompt-judul").value = prompt.title;
      el("prompt-isi").value = prompt.body;
      el("prompt-tag").value = prompt.tags || "";
      el("prompt-form").hidden = false;
      el("prompt-judul").focus();
    });
    const deleteBtn = document.createElement("button");
    deleteBtn.type = "button";
    deleteBtn.textContent = "Hapus";
    deleteBtn.addEventListener("click", async () => {
      try {
        await invoke("delete_prompt", { id: prompt.id });
        prompts = await invoke("list_prompts");
        renderPrompts();
      } catch (err) { showError(err); }
    });
    actions.append(useBtn, copyBtn, editBtn, deleteBtn);
    item.appendChild(actions);
    list.appendChild(item);
  }
}

async function openPromptPanel() {
  await openPanel("prompt");
  try {
    prompts = await invoke("list_prompts");
    renderPrompts();
  } catch (err) { showError(err); }
}

el("prompt-btn").addEventListener("click", openPromptPanel);
el("prompt-tutup").addEventListener("click", closePanels);
el("prompt-cari").addEventListener("input", renderPrompts);
el("prompt-tambah").addEventListener("click", () => {
  promptEditId = null;
  el("prompt-judul").value = "";
  el("prompt-isi").value = "";
  el("prompt-tag").value = "";
  el("prompt-form").hidden = false;
  el("prompt-judul").focus();
});
el("prompt-batal").addEventListener("click", () => { el("prompt-form").hidden = true; });
el("prompt-form").addEventListener("submit", async (event) => {
  event.preventDefault();
  try {
    await invoke("save_prompt", {
      id: promptEditId,
      title: el("prompt-judul").value,
      body: el("prompt-isi").value,
      tags: el("prompt-tag").value,
    });
    el("prompt-form").hidden = true;
    prompts = await invoke("list_prompts");
    renderPrompts();
  } catch (err) { showError(err); }
});

function renderScenes() {
  const list = el("daftar-adegan");
  list.innerHTML = "";
  el("storyboard-status").textContent = scenes.length === 0
    ? "Belum ada adegan untuk akun ini. Klik Adegan baru untuk mulai."
    : "";
  scenes.forEach((scene, index) => {
    const item = document.createElement("li");
    const title = document.createElement("strong");
    title.textContent = "Adegan " + (index + 1) + ": " + scene.title
      + (scene.duration ? " (" + scene.duration + ")" : "");
    item.appendChild(title);
    if (scene.description) {
      const desc = document.createElement("p");
      desc.textContent = scene.description;
      item.appendChild(desc);
    }
    if (scene.prompt) {
      const prompt = document.createElement("p");
      prompt.className = "adegan-prompt";
      prompt.textContent = scene.prompt;
      item.appendChild(prompt);
    }
    if (scene.notes) {
      const notes = document.createElement("p");
      notes.className = "adegan-catatan";
      notes.textContent = scene.notes;
      item.appendChild(notes);
    }
    const actions = document.createElement("div");
    actions.className = "panel-aksi";
    if (scene.prompt) {
      const useBtn = document.createElement("button");
      useBtn.type = "button";
      useBtn.textContent = "Pakai prompt";
      useBtn.addEventListener("click", () => usePromptBody(scene.prompt));
      const copyBtn = document.createElement("button");
      copyBtn.type = "button";
      copyBtn.textContent = "Salin prompt";
      copyBtn.addEventListener("click", () => copyText(scene.prompt, "Prompt adegan disalin ke clipboard."));
      actions.append(useBtn, copyBtn);
    }
    const editBtn = document.createElement("button");
    editBtn.type = "button";
    editBtn.textContent = "Ubah";
    editBtn.addEventListener("click", () => {
      sceneEditId = scene.id;
      el("adegan-judul").value = scene.title;
      el("adegan-deskripsi").value = scene.description || "";
      el("adegan-prompt").value = scene.prompt || "";
      el("adegan-durasi").value = scene.duration || "";
      el("adegan-catatan").value = scene.notes || "";
      el("adegan-form").hidden = false;
      el("adegan-judul").focus();
    });
    const deleteBtn = document.createElement("button");
    deleteBtn.type = "button";
    deleteBtn.textContent = "Hapus";
    deleteBtn.addEventListener("click", async () => {
      try {
        await invoke("delete_scene", { id: scene.id });
        scenes = await invoke("list_scenes", { accountId: activeId });
        renderScenes();
      } catch (err) { showError(err); }
    });
    actions.append(editBtn, deleteBtn);
    item.appendChild(actions);
    list.appendChild(item);
  });
}

async function openStoryboardPanel() {
  const account = accounts.find((a) => a.id === activeId);
  if (!account || account.provider !== "google-flow") return;
  el("storyboard-judul").textContent = "Storyboard " + account.name;
  await openPanel("storyboard");
  try {
    scenes = await invoke("list_scenes", { accountId: activeId });
    renderScenes();
  } catch (err) { showError(err); }
}

el("storyboard-btn").addEventListener("click", openStoryboardPanel);
el("storyboard-tutup").addEventListener("click", closePanels);
el("adegan-tambah").addEventListener("click", () => {
  sceneEditId = null;
  for (const id of ["adegan-judul", "adegan-deskripsi", "adegan-prompt", "adegan-durasi", "adegan-catatan"]) {
    el(id).value = "";
  }
  el("adegan-form").hidden = false;
  el("adegan-judul").focus();
});
el("adegan-batal").addEventListener("click", () => { el("adegan-form").hidden = true; });
el("adegan-form").addEventListener("submit", async (event) => {
  event.preventDefault();
  try {
    await invoke("save_scene", {
      id: sceneEditId,
      accountId: activeId,
      title: el("adegan-judul").value,
      description: el("adegan-deskripsi").value,
      prompt: el("adegan-prompt").value,
      duration: el("adegan-durasi").value,
      notes: el("adegan-catatan").value,
    });
    el("adegan-form").hidden = true;
    scenes = await invoke("list_scenes", { accountId: activeId });
    renderScenes();
  } catch (err) { showError(err); }
});
el("storyboard-ekspor").addEventListener("click", async () => {
  try {
    const path = await invoke("export_storyboard", { accountId: activeId });
    showError("Storyboard diekspor ke " + path);
  } catch (err) { showError(err); }
});
