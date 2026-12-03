const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const statusDot = document.getElementById("statusDot");
const statusText = document.getElementById("statusText");
const activeModeLabel = document.getElementById("activeModeLabel");
const roiPill = document.getElementById("roiPill");
const roiSubtext = document.getElementById("roiSubtext");

const btnToggle = document.getElementById("btnToggle");
const toggleTitle = document.getElementById("toggleTitle");
const toggleSub = document.getElementById("toggleSub");
const btnSelectRoi = document.getElementById("btnSelectRoi");
const btnTestOverlay = document.getElementById("btnTestOverlay");
const btnMoveOverlay = document.getElementById("btnMoveOverlay");

const btnOpenSettings = document.getElementById("btnOpenSettings");
const btnOpenGuide = document.getElementById("btnOpenGuide");
const btnCheckUpdate = document.getElementById("btnCheckUpdate");
const btnSaveConfig = document.getElementById("btnSaveConfig");

const updateVersionText = document.getElementById("updateVersionText");
const updateNotes = document.getElementById("updateNotes");
const btnDownloadUpdate = document.getElementById("btnDownloadUpdate");
let pendingDownloadUrl = "";

const profileSelect = document.getElementById("profileSelect");
const btnNewGame = document.getElementById("btnNewGame");
const btnDeleteGame = document.getElementById("btnDeleteGame");
const targetWindowSelect = document.getElementById("targetWindowSelect");
const btnRefreshWindows = document.getElementById("btnRefreshWindows");
const newGameName = document.getElementById("newGameName");
const newGameCategory = document.getElementById("newGameCategory");
const btnConfirmNewGame = document.getElementById("btnConfirmNewGame");

const gameCategory = document.getElementById("gameCategory");
const mcGender = document.getElementById("mcGender");
const hideSpeaker = document.getElementById("hideSpeaker");
const themePreset = document.getElementById("themePreset");
const charactersSection = document.getElementById("charactersSection");
const provider = document.getElementById("provider");
const ollamaFields = document.getElementById("ollamaFields");
const geminiFields = document.getElementById("geminiFields");

const sourceLang = document.getElementById("sourceLang");
const modelName = document.getElementById("modelName");
const apiKey = document.getElementById("apiKey");
const localModel = document.getElementById("localModel");
const localModelSelect = document.getElementById("localModelSelect");
const btnRefreshModels = document.getElementById("btnRefreshModels");
const ollamaStatus = document.getElementById("ollamaStatus");
const localUrl = document.getElementById("localUrl");
const stabilityMs = document.getElementById("stabilityMs");
const fontSize = document.getElementById("fontSize");
const fontSizeVal = document.getElementById("fontSizeVal");
const outlineWidth = document.getElementById("outlineWidth");
const outlineWidthVal = document.getElementById("outlineWidthVal");
const bgOpacity = document.getElementById("bgOpacity");
const bgOpacityVal = document.getElementById("bgOpacityVal");
const textColor = document.getElementById("textColor");
const outlineColor = document.getElementById("outlineColor");
const charList = document.getElementById("charList");
const btnAddChar = document.getElementById("btnAddChar");
const gameTone = document.getElementById("gameTone");
const btnOpenToneModal = document.getElementById("btnOpenToneModal");
const toneTagGrid = document.getElementById("toneTagGrid");
const customToneInput = document.getElementById("customToneInput");
const btnApplyTones = document.getElementById("btnApplyTones");
const storySummary = document.getElementById("storySummary");
const btnOpenGameLog = document.getElementById("btnOpenGameLog");
const btnSummarizeNow = document.getElementById("btnSummarizeNow");
const btnClearMemory = document.getElementById("btnClearMemory");
const glossary = document.getElementById("glossary");

fontSize.addEventListener("input", () => (fontSizeVal.textContent = fontSize.value));
outlineWidth.addEventListener("input", () => (outlineWidthVal.textContent = outlineWidth.value));
bgOpacity.addEventListener("input", () => (bgOpacityVal.textContent = bgOpacity.value));

const CHAR_PALETTE = ["#f472b6", "#60a5fa", "#fde047", "#4ade80", "#c084fc", "#fb923c"];

function addCharacterRow(char = {}) {
  const card = document.createElement("div");
  card.className = "char-card";

  const defaultColor = char.color || CHAR_PALETTE[charList.children.length % CHAR_PALETTE.length];
  const gender = char.gender || "female";
  card.innerHTML = `
    <div class="char-top">
      <input type="text" class="c-src" placeholder="ชื่อในเกม (Maria)" value="${char.source_name || ""}" />
      <input type="text" class="c-th" placeholder="ชื่อไทย (ป้ามาเรีย)" value="${char.thai_name || ""}" />
      <select class="c-gen" title="เพศของตัวละครนี้">
        <option value="female" ${gender === "female" ? "selected" : ""}>👩 หญิง</option>
        <option value="male" ${gender === "male" ? "selected" : ""}>👨 ชาย</option>
      </select>
      <input type="color" class="c-col" value="${defaultColor}" title="สีชื่อตัวละคร" />
      <button type="button" class="char-del" title="ลบ">✕</button>
    </div>
    <div class="char-bottom">
      <input type="text" class="c-rel" placeholder="ความสัมพันธ์ (เช่น ป้า)" value="${char.relation || ""}" />
      <input type="text" class="c-self" placeholder="แทนตัวเอง (เช่น ป้า, หนู)" value="${char.self_pronoun || ""}" />
      <input type="text" class="c-call" placeholder="เรียกตัวเอก (เช่น หลาน, พี่)" value="${char.call_mc || ""}" />
    </div>
  `;
  card.querySelector(".char-del").addEventListener("click", () => card.remove());
  charList.appendChild(card);
}

function collectCharacters() {
  return Array.from(charList.querySelectorAll(".char-card"))
    .map((card) => ({
      source_name: card.querySelector(".c-src").value.trim(),
      thai_name: card.querySelector(".c-th").value.trim(),
      gender: card.querySelector(".c-gen").value || "female",
      relation: card.querySelector(".c-rel").value.trim(),
      self_pronoun: card.querySelector(".c-self").value.trim(),
      call_mc: card.querySelector(".c-call").value.trim(),
      color: card.querySelector(".c-col").value || "#fde047",
    }))
    .filter((c) => c.source_name || c.thai_name);
}

btnAddChar.addEventListener("click", () => addCharacterRow());

let isOverlayUnlocked = false;

const lastOcr = document.getElementById("lastOcr");
const lastTrans = document.getElementById("lastTrans");
const toastEl = document.getElementById("toast");

let isRunning = false;
let toastTimer = null;

function showToast(msg) {
  toastEl.textContent = msg;
  toastEl.classList.add("show");
  if (toastTimer) clearTimeout(toastTimer);
  toastTimer = setTimeout(() => {
    toastEl.classList.remove("show");
  }, 2200);
}

function openModal(id) {
  document.getElementById(id).classList.add("open");
}

function closeModal(id) {
  document.getElementById(id).classList.remove("open");
}

// Close modals on backdrop click, close button, or Escape
document.querySelectorAll("[data-close]").forEach((el) => {
  el.addEventListener("click", () => closeModal(el.dataset.close));
});

document.querySelectorAll(".modal-backdrop").forEach((backdrop) => {
  backdrop.addEventListener("click", (e) => {
    if (e.target === backdrop) backdrop.classList.remove("open");
  });
});

window.addEventListener("keydown", (e) => {
  if (e.key === "Escape") {
    document.querySelectorAll(".modal-backdrop.open").forEach((m) => m.classList.remove("open"));
  }
});

// Stability preset chips
const chips = document.querySelectorAll(".chip");
function syncStabilityChips(val) {
  stabilityMs.value = String(val);
  chips.forEach((c) => {
    c.classList.toggle("active", Number(c.dataset.ms) === Number(val));
  });
}

chips.forEach((chip) => {
  chip.addEventListener("click", () => syncStabilityChips(chip.dataset.ms));
});

const CATEGORY_LABELS = {
  general: "🎮 เกมทั่วไป",
  vn: "📖 Visual Novel",
  adult: "🔞 เกมผู้ใหญ่ 18+",
};

const THEME_TONES = {
  modern: "Modern slice-of-life / family setting, natural everyday Thai dialogue",
  campus: "College / school campus setting, casual teen & senior/junior Thai pronouns (พี่/น้อง, ฉัน/นาย)",
  fantasy: "Fantasy / Isekai setting, dramatic RPG Thai tone (ข้า/เจ้า/ท่าน)",
  scifi: "Sci-Fi / Cyberpunk setting, sleek futuristic Thai dialogue",
  historical: "Historical / period drama setting, classic formal Thai dialogue",
};

themePreset.addEventListener("change", () => {
  const val = themePreset.value;
  if (THEME_TONES[val]) {
    const prefix =
      gameCategory.value === "adult"
        ? "Adult Visual Novel (18+), "
        : gameCategory.value === "vn"
          ? "Visual Novel, "
          : "Video game, ";
    gameTone.value = `${prefix}${THEME_TONES[val]}`;
  }
});

btnOpenToneModal.addEventListener("click", () => {
  const current = (gameTone.value || "").toLowerCase();
  toneTagGrid.querySelectorAll('input[type="checkbox"]').forEach((cb) => {
    const keyword = cb.value.split("(")[0].split("/")[0].trim().toLowerCase();
    cb.checked = keyword.length > 0 && current.includes(keyword);
  });
  customToneInput.value = "";
  openModal("toneModal");
});

btnApplyTones.addEventListener("click", () => {
  const selected = Array.from(toneTagGrid.querySelectorAll('input[type="checkbox"]:checked')).map(
    (cb) => cb.value
  );
  const custom = customToneInput.value.trim();
  if (custom) selected.push(custom);

  if (selected.length > 0) {
    const prefix =
      gameCategory.value === "adult"
        ? "Adult Visual Novel (18+)"
        : gameCategory.value === "vn"
          ? "Visual Novel"
          : "Video game";
    gameTone.value = `${prefix}, ${selected.join(", ")}`;
  }
  closeModal("toneModal");
  showToast("✨ อัปเดตแนวเกมแล้ว (กดบันทึกการตั้งค่าเพื่อเก็บ)");
});

function syncCategoryUI(autoUpdateTone = false) {
  const cat = gameCategory.value || "adult";
  const showChars = cat === "vn" || cat === "adult";
  charactersSection.style.display = showChars ? "flex" : "none";

  if (autoUpdateTone) {
    if (cat === "general") {
      gameTone.value = "Video game (Action / RPG), concise and natural Thai subtitles";
      syncStabilityChips(100);
    } else if (cat === "vn") {
      gameTone.value = "Visual Novel, natural emotional character dialogue";
      syncStabilityChips(180);
    } else {
      gameTone.value = "Adult Visual Novel (18+), natural uncensored emotional dialogue";
      syncStabilityChips(180);
    }
  }
  toggleProviderFields();
}

gameCategory.addEventListener("change", () => syncCategoryUI(true));

function toggleProviderFields() {
  const isOllama = provider.value === "ollama";
  ollamaFields.style.display = isOllama ? "flex" : "none";
  geminiFields.style.display = isOllama ? "none" : "flex";
  const catLabel = CATEGORY_LABELS[gameCategory.value] || CATEGORY_LABELS.adult;
  activeModeLabel.textContent = isOllama
    ? `${catLabel} • Local (${localModel.value || "ollama"})`
    : `${catLabel} • Gemini (${modelName.value})`;
}

provider.addEventListener("change", toggleProviderFields);
localModelSelect.addEventListener("change", () => {
  localModel.value = localModelSelect.value;
  toggleProviderFields();
});

async function refreshOllamaModels(silent = false) {
  ollamaStatus.textContent = "กำลังค้นหาโมเดลในเครื่อง...";
  const current = localModel.value || "huihui_ai/qwen2.5-abliterate:7b";
  try {
    const models = await invoke("list_ollama_models", {
      localUrl: localUrl.value.trim() || "http://localhost:11434/api/chat",
    });

    localModelSelect.innerHTML = "";
    const list = models.length > 0 ? models : [current];
    if (!list.includes(current)) list.unshift(current);

    list.forEach((name) => {
      const opt = document.createElement("option");
      opt.value = name;
      opt.textContent = models.includes(name) ? name : `${name} (ค่าที่บันทึกไว้)`;
      localModelSelect.appendChild(opt);
    });

    localModelSelect.value = current;
    localModel.value = localModelSelect.value;
    ollamaStatus.textContent =
      models.length > 0
        ? `✅ พบ ${models.length} โมเดลในเครื่อง`
        : "⚠️ ยังไม่พบโมเดลใน Ollama (ลองรัน ollama pull)";
    if (!silent) showToast(`🔄 พบ ${models.length} โมเดลในเครื่อง`);
  } catch (err) {
    localModelSelect.innerHTML = "";
    const opt = document.createElement("option");
    opt.value = current;
    opt.textContent = current;
    localModelSelect.appendChild(opt);
    ollamaStatus.textContent = "⚠️ ยังไม่ได้เปิดแอป Ollama";
    if (!silent) showToast("⚠️ ยังไม่ได้เปิดแอป Ollama");
  }
}

btnRefreshModels.addEventListener("click", () => refreshOllamaModels(false));

function renderStatus() {
  if (isRunning) {
    statusDot.classList.add("running");
    statusText.textContent = "กำลังแปลซับแบบเรียลไทม์...";
    btnToggle.classList.add("running");
    toggleTitle.textContent = "⏸ หยุดแปลชั่วคราว";
    toggleSub.textContent = "กดอีกครั้งเพื่อหยุดจับภาพ";
  } else {
    statusDot.classList.remove("running");
    statusText.textContent = "พร้อมใช้งาน — กดปุ่มสีฟ้าเพื่อเริ่มแปล";
    btnToggle.classList.remove("running");
    toggleTitle.textContent = "▶ เริ่มแปลซับเลย!";
    toggleSub.textContent = "ซับไทยจะเด้งทับหน้าจอเกมอัตโนมัติ";
  }
}

function renderRoi(roi) {
  if (roi && roi.width > 0 && roi.height > 0) {
    roiPill.textContent = `✅ กรอบซับพร้อมแล้ว (${roi.width}×${roi.height})`;
    roiPill.classList.add("ready");
    roiSubtext.textContent = `เลือกไว้แล้วที่ (${roi.x}, ${roi.y}) • กดเพื่อครอบใหม่`;
  } else {
    roiPill.textContent = "⏳ ยังไม่ได้ครอบกรอบซับ";
    roiPill.classList.remove("ready");
    roiSubtext.textContent = "กดแล้วลากเมาส์คลุมกล่องข้อความ";
  }
}

function renderProfiles(config) {
  const active = (config.active_profile || "เกมทั่วไป").trim();
  const names = Object.keys(config.profiles || {}).sort();
  if (!names.includes(active)) {
    names.unshift(active);
  }
  profileSelect.innerHTML = "";
  names.forEach((n) => {
    const opt = document.createElement("option");
    opt.value = n;
    opt.textContent = n;
    opt.selected = n === active;
    profileSelect.appendChild(opt);
  });
  profileSelect.value = active;
  btnDeleteGame.style.display = names.length > 1 ? "inline-block" : "none";
}

async function refreshOpenWindows(savedTarget = "", silent = true) {
  const current = savedTarget !== undefined ? savedTarget : targetWindowSelect.value;
  try {
    const windows = await invoke("list_open_windows");
    targetWindowSelect.innerHTML = "";

    const anyOpt = document.createElement("option");
    anyOpt.value = "";
    anyOpt.textContent = "🌐 จับทุกหน้าต่าง (ไม่ล็อก — พับจออาจดึงข้อความอื่น)";
    targetWindowSelect.appendChild(anyOpt);

    const list = [...windows];
    if (current && !list.includes(current)) {
      list.unshift(current);
    }

    list.forEach((title) => {
      const opt = document.createElement("option");
      opt.value = title;
      opt.textContent = windows.includes(title) ? `🎯 ${title}` : `🎯 ${title} (ยังไม่เปิด)`;
      targetWindowSelect.appendChild(opt);
    });

    targetWindowSelect.value = current || "";
    if (!silent) showToast(`🔄 พบ ${windows.length} หน้าต่างที่เปิดอยู่`);
  } catch (err) {
    console.error("Failed to list windows:", err);
  }
}

targetWindowSelect.addEventListener("change", async () => {
  await invoke("set_target_window", { targetWindow: targetWindowSelect.value });
  showToast(
    targetWindowSelect.value
      ? `🔒 ล็อกจับเฉพาะหน้าต่าง: ${targetWindowSelect.value}`
      : "🌐 ปลดล็อกเป็นจับทั้งหน้าจอแล้ว"
  );
});

btnRefreshWindows.addEventListener("click", () =>
  refreshOpenWindows(targetWindowSelect.value, false)
);

function applyStateToUI(state) {
  renderProfiles(state.config);
  gameCategory.value = state.config.category || "adult";
  mcGender.value = state.config.mc_gender || "male";
  hideSpeaker.checked =
    typeof state.config.hide_speaker_on_overlay === "boolean"
      ? state.config.hide_speaker_on_overlay
      : true;
  provider.value = state.config.provider || "ollama";
  sourceLang.value = state.config.source_lang || "en-US";
  modelName.value = state.config.model_name || "gemini-2.5-flash";
  apiKey.value = state.config.api_key || "";
  localModel.value = state.config.local_model || "huihui_ai/qwen2.5-abliterate:7b";
  localUrl.value = state.config.local_url || "http://localhost:11434/api/chat";
  syncStabilityChips(state.config.stability_ms || 180);
  fontSize.value = state.config.font_size || 28;
  fontSizeVal.textContent = fontSize.value;
  outlineWidth.value = typeof state.config.outline_width === "number" ? state.config.outline_width : 2;
  outlineWidthVal.textContent = outlineWidth.value;
  bgOpacity.value = typeof state.config.bg_opacity === "number" ? state.config.bg_opacity : 72;
  bgOpacityVal.textContent = bgOpacity.value;
  textColor.value = state.config.text_color || "#ffffff";
  outlineColor.value = state.config.outline_color || "#000000";
  charList.innerHTML = "";
  (state.config.characters || []).forEach((c) => addCharacterRow(c));
  gameTone.value =
    state.config.game_tone || "Visual Novel (Ren'Py), natural emotional character dialogue";
  storySummary.value = state.config.story_summary || "";
  glossary.value = state.config.glossary || "";
  syncCategoryUI(false);
  refreshOpenWindows(state.config.target_window || "", true);
  isRunning = Boolean(state.running);
  renderStatus();
  renderRoi(state.config.roi);
}

async function loadInitialState() {
  try {
    const state = await invoke("get_app_state");
    applyStateToUI(state);
    refreshOllamaModels(true);
  } catch (err) {
    console.error("Failed to load state:", err);
  }
}

profileSelect.addEventListener("change", async () => {
  const state = await invoke("switch_game_profile", { name: profileSelect.value });
  applyStateToUI(state);
  showToast(`🎮 สลับเป็นเกม: ${profileSelect.value}`);
});

btnNewGame.addEventListener("click", () => {
  newGameName.value = "";
  openModal("newGameModal");
  setTimeout(() => newGameName.focus(), 100);
});

btnConfirmNewGame.addEventListener("click", async () => {
  const name = newGameName.value.trim();
  if (!name) return;
  const state = await invoke("create_game_profile", {
    name,
    category: newGameCategory.value || "adult",
  });
  applyStateToUI(state);
  closeModal("newGameModal");
  showToast(`🎮 สร้างโปรไฟล์ "${name}" แล้ว`);
});

btnDeleteGame.addEventListener("click", async () => {
  const name = profileSelect.value;
  const state = await invoke("delete_game_profile", { name });
  applyStateToUI(state);
  showToast(`🗑 ลบโปรไฟล์ "${name}" แล้ว`);
});

btnOpenSettings.addEventListener("click", () => {
  openModal("settingsModal");
  if (provider.value === "ollama") refreshOllamaModels(true);
});
btnOpenGuide.addEventListener("click", () => openModal("guideModal"));

btnSaveConfig.addEventListener("click", async () => {
  await invoke("save_config", {
    config: {
      provider: provider.value,
      category: gameCategory.value || "adult",
      mc_gender: mcGender.value || "male",
      hide_speaker_on_overlay: hideSpeaker.checked,
      source_lang: sourceLang.value,
      model_name: modelName.value,
      api_key: apiKey.value.trim(),
      local_url: localUrl.value.trim(),
      local_model: localModel.value.trim() || "gemma3:4b",
      stability_ms: Number(stabilityMs.value) || 180,
      font_size: Number(fontSize.value) || 28,
      text_color: textColor.value || "#ffffff",
      outline_color: outlineColor.value || "#000000",
      outline_width: Number(outlineWidth.value),
      bg_opacity: Number(bgOpacity.value),
      characters: collectCharacters(),
      story_summary: storySummary.value.trim(),
      target_window: targetWindowSelect.value || "",
      game_tone: gameTone.value.trim(),
      glossary: glossary.value,
    },
  });
  toggleProviderFields();
  closeModal("settingsModal");
  showToast("✓ บันทึกการตั้งค่าเรียบร้อย");
});

btnSelectRoi.addEventListener("click", async () => {
  await invoke("open_roi_selector");
});

btnToggle.addEventListener("click", async () => {
  isRunning = await invoke("toggle_running");
  renderStatus();
  showToast(isRunning ? "▶ เริ่มแปลซับแล้ว!" : "⏸ หยุดแปลชั่วคราว");
});

btnTestOverlay.addEventListener("click", async () => {
  await invoke("test_overlay");
  showToast("👁 ส่งตัวอย่างซับขึ้นหน้าจอแล้ว");
});

btnMoveOverlay.addEventListener("click", async () => {
  isOverlayUnlocked = await invoke("set_overlay_unlocked", { unlocked: !isOverlayUnlocked });
  btnMoveOverlay.textContent = isOverlayUnlocked ? "🔒 ล็อกกล่องซับ" : "✥ ย้ายกล่องซับ";
  showToast(isOverlayUnlocked ? "✥ ลากกล่องซับบนจอได้เลย!" : "🔒 ล็อกตำแหน่งซับแล้ว (คลิกทะลุได้)");
});

listen("overlay-lock-changed", (event) => {
  isOverlayUnlocked = Boolean(event.payload);
  btnMoveOverlay.textContent = isOverlayUnlocked ? "🔒 ล็อกกล่องซับ" : "✥ ย้ายกล่องซับ";
});

listen("roi-updated", (event) => {
  renderRoi(event.payload);
  showToast("✅ ครอบกรอบซับเรียบร้อยแล้ว");
});

listen("subtitle-updated", (event) => {
  const { ocr, speaker, translated } = event.payload || {};
  if (ocr) lastOcr.textContent = `ต้นฉบับ: ${ocr.replace(/\n/g, " / ")}`;
  if (translated) {
    lastTrans.textContent = speaker ? `${speaker}: ${translated}` : translated;
  }
});

async function checkUpdates(silent = false) {
  try {
    const info = await invoke("check_for_updates");
    if (info.has_update) {
      updateVersionText.textContent = `เวอร์ชันปัจจุบัน v${info.current_version} → เวอร์ชันใหม่ v${info.latest_version}`;
      updateNotes.textContent = info.release_notes || "อัปเดตปรับปรุงประสิทธิภาพ";
      pendingDownloadUrl = info.download_url || info.release_url;
      openModal("updateModal");
    } else if (!silent) {
      showToast(`✅ คุณใช้เวอร์ชันล่าสุด (v${info.current_version}) อยู่แล้ว`);
    }
  } catch (err) {
    if (!silent) showToast("⚠️ ยังไม่พบข้อมูลอัปเดตบน GitHub");
  }
}

btnCheckUpdate.addEventListener("click", () => checkUpdates(false));
btnDownloadUpdate.addEventListener("click", async () => {
  if (pendingDownloadUrl) {
    await invoke("open_external_url", { url: pendingDownloadUrl });
    closeModal("updateModal");
  }
});

listen("model-status", (event) => {
  const { ready, message } = event.payload || {};
  if (!isRunning || !message) return;
  statusText.textContent = message;
  if (ready) {
    statusDot.classList.add("running");
    showToast("✅ โมเดลพร้อมแล้ว!");
  }
});

listen("story-summary-updated", (event) => {
  if (typeof event.payload === "string") {
    storySummary.value = event.payload;
  }
});

btnOpenGameLog.addEventListener("click", async () => {
  await invoke("open_game_log");
});

btnSummarizeNow.addEventListener("click", async () => {
  btnSummarizeNow.textContent = "⏳ กำลังสรุป...";
  try {
    const summary = await invoke("summarize_story_now");
    storySummary.value = summary || "";
    showToast("✨ อัปเดตสรุปเนื้อเรื่องเรียบร้อย");
  } catch (err) {
    showToast("⚠️ สรุปไม่สำเร็จ (เช็กว่าเปิด Ollama/API แล้ว)");
  } finally {
    btnSummarizeNow.textContent = "✨ สรุปตอนนี้";
  }
});

btnClearMemory.addEventListener("click", async () => {
  await invoke("clear_story_memory");
  storySummary.value = "";
  showToast("🗑 ล้างความจำเนื้อเรื่องเกมนี้แล้ว");
});

loadInitialState();
setTimeout(() => checkUpdates(true), 2000);
