(function () {
  "use strict";

  var TAURI = window.__TAURI__;
  var core = TAURI && TAURI.core;
  var evt = TAURI && TAURI.event;
  var DEMO = !core;

  function invoke(cmd, args) {
    if (!core) return Promise.reject(new Error("Desktop bridge unavailable"));
    return core.invoke(cmd, args || {});
  }
  function convertFileSrc(p) { return core ? core.convertFileSrc(p) : p; }

  var $ = function (s) { return document.querySelector(s); };
  var $$ = function (s) { return Array.prototype.slice.call(document.querySelectorAll(s)); };
  function esc(s) {
    return String(s == null ? "" : s)
      .replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");
  }
  function errText(e) {
    if (e == null) return "Unknown error";
    if (typeof e === "string") return e;
    if (e.message) return String(e.message);
    try { return JSON.stringify(e); } catch (_) { return String(e); }
  }
  function toast(msg, type) {
    var box = $("#toasts");
    if (!box) return;
    var el = document.createElement("div");
    el.className = "toast" + (type ? " " + type : "");
    el.textContent = msg;
    box.appendChild(el);
    setTimeout(function () {
      el.style.opacity = "0";
      el.style.transition = "opacity .3s";
      setTimeout(function () { el.remove(); }, 320);
    }, type === "error" ? 9000 : 4200);
  }

  var MIC_SVG = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><rect x="9" y="2" width="6" height="12" rx="3"/><path d="M5 10a7 7 0 0 0 14 0"/><line x1="12" y1="19" x2="12" y2="22"/></svg>';
  var WAVE_SVG = '<svg viewBox="0 0 24 24" fill="currentColor"><rect x="2.6" y="9" width="2.6" height="6" rx="1.3"/><rect x="6.8" y="6" width="2.6" height="12" rx="1.3"/><rect x="11" y="3.5" width="2.6" height="17" rx="1.3"/><rect x="15.2" y="7.5" width="2.6" height="9" rx="1.3"/><rect x="19.4" y="10" width="2.6" height="4" rx="1.3"/></svg>';
  var HEART_SVG = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"><path d="M20.8 4.6a5.5 5.5 0 0 0-7.8 0L12 5.7l-1-1.1a5.5 5.5 0 0 0-7.8 7.8l1 1L12 21.2l7.8-7.8 1-1a5.5 5.5 0 0 0 0-7.8z"/></svg>';
  var PATH_PLAY = '<path d="M8 5v14l11-7z"/>';
  var PATH_PAUSE = '<rect x="6" y="5" width="4" height="14" rx="1"/><rect x="14" y="5" width="4" height="14" rx="1"/>';

  var TRIGGER_SHORT = {
    "f9_toggle": "F9", "f9_hold": "F9", "f8_toggle": "F8", "f8_hold": "F8",
    "ctrl_alt_space_toggle": "Ctrl+Alt+Space", "right_ctrl_hold": "Right Ctrl",
    "mouse4_hold": "M4", "mouse5_hold": "M5", "mouse4_toggle": "M4", "mouse5_toggle": "M5"
  };
  var TRIGGER_LABELS = {
    "f9_toggle": "F9 · tap to start / stop",
    "f9_hold": "F9 · hold while speaking",
    "f8_toggle": "F8 · tap to start / stop",
    "f8_hold": "F8 · hold while speaking",
    "ctrl_alt_space_toggle": "Ctrl + Alt + Space · toggle",
    "right_ctrl_hold": "Right Ctrl · hold",
    "mouse4_hold": "Mouse M4 · hold",
    "mouse5_hold": "Mouse M5 · hold",
    "mouse4_toggle": "Mouse M4 · toggle",
    "mouse5_toggle": "Mouse M5 · toggle"
  };

  // ---------------- state ----------------
  var history = [];
  var currentId = null;
  var filter = "all";
  var settingsView = null;
  var dict = { active: false, at: 0, timer: null };
  var busy = false;
  var saveTimers = {};
  var speeds = [1, 1.25, 1.5, 2, 0.75];
  var speedIdx = 0;
  var audioEl = $("#audioEl");
  var lastView = "home";
  var waveBars = [];

  // ---------------- demo data (browser preview) ----------------
  var DEMO_HISTORY = [
    { id: "d1", title: "Product sync notes", text: "We agreed to ship the live transcription update this week. Next step is testing the overlay on a second monitor.", model: "gemini-3.5-transcribe-live", language: "English", duration_sec: 84, created_at: Math.floor(Date.now() / 1000) - 3600, bookmarked: true, audio_file: null, audio_path: null, source: "dictation-live" },
    { id: "d2", title: "Interview with Mona", text: "المشروع الجديد بيبدأ الشهر الجاي، والفريق هيكبر شوية. أول حاجة هنشتغل عليها هي تجربة المستخدم.", model: "gemini-3.5-flash", language: "Arabic (Egyptian dialect)", duration_sec: 412, created_at: Math.floor(Date.now() / 1000) - 86400, bookmarked: false, audio_file: null, audio_path: null, source: "file" },
    { id: "d3", title: "Voice memo · ideas", text: "Three ideas: a floating pill that never steals focus, a library that feels like paper, and an installer that just works.", model: "gemini-3.5-transcribe-live", language: "English", duration_sec: 35, created_at: Math.floor(Date.now() / 1000) - 200000, bookmarked: false, audio_file: null, audio_path: null, source: "dictation-live" }
  ];
  var DEMO_SETTINGS = {
    file_model: "gemini-3.5-flash-lite", live_model: "gemini-3.5-transcribe-live",
    custom_file_model: "", custom_live_model: "", trigger: "f9_toggle", language: "auto",
    quality: "accurate", timestamps: false, diarization: false, type_into_focused: true,
    paste_on_stop: true, restore_clipboard: true, autostart: false, close_to_tray: true,
    mic_device: "", custom_vocabulary: "", api_key: null, has_key: false,
    quota_today: {}, today: new Date().toISOString().slice(0, 10), library_dir: "%APPDATA%\\com.voxie.transcribe\\library"
  };

  // ---------------- views ----------------
  function switchView(name) {
    ["home", "live", "library", "transcript", "settings"].forEach(function (v) {
      var el = $("#view-" + v);
      if (el) el.hidden = v !== name;
    });
    $$(".nav-seg[data-view]").forEach(function (b) {
      b.classList.toggle("active", b.getAttribute("data-view") === name);
    });
    if (name !== "transcript") lastView = name;
    $("#content").scrollTop = 0;
  }

  function matchesSearch(item) {
    var el = $("#librarySearch");
    var q = el ? el.value.trim().toLowerCase() : "";
    if (!q) return true;
    return (item.title + " " + item.text + " " + item.model).toLowerCase().indexOf(q) !== -1;
  }
  function applyFilter(items) {
    if (filter === "bookmarked") return items.filter(function (i) { return i.bookmarked; });
    if (filter === "dictation") return items.filter(function (i) { return String(i.source).indexOf("dictation") === 0; });
    if (filter === "file") return items.filter(function (i) { return i.source === "file"; });
    return items;
  }
  function sourceLabel(item) {
    if (item.source === "dictation-live") return "Live";
    if (item.source === "dictation-file") return "Dictation";
    return "File";
  }
  function fmtClock(sec) {
    if (sec == null || isNaN(sec)) return "0:00";
    sec = Math.max(0, Math.floor(sec));
    var h = Math.floor(sec / 3600), m = Math.floor((sec % 3600) / 60), s = sec % 60;
    function p2(n) { return (n < 10 ? "0" : "") + n; }
    return h > 0 ? h + ":" + p2(m) + ":" + p2(s) : m + ":" + p2(s);
  }
  function fmtDate(epochSec) {
    var d = new Date((epochSec || 0) * 1000);
    if (isNaN(d.getTime())) return "";
    return d.toLocaleString("en-GB", { day: "2-digit", month: "short", hour: "2-digit", minute: "2-digit" });
  }
  function wordCount(text) {
    var t = String(text || "").trim();
    return t ? t.split(/\s+/).length : 0;
  }
  function modelLabel(id) {
    var m = window.findModel && (window.findModel("live", id) || window.findModel("file", id));
    return m ? m.label : String(id || "");
  }
  function currentItem() {
    return history.find(function (i) { return i.id === currentId; }) || null;
  }

  // ---------------- lists ----------------
  function takeCardHtml(item) {
    return '<article class="take-card" data-open="' + esc(item.id) + '">' +
      '<div class="take-top"><div class="take-title">' + esc(item.title) + '</div>' +
      '<span class="take-dur">' + fmtClock(item.duration_sec) + '</span></div>' +
      '<div class="take-sub" dir="auto">' + esc(String(item.text || "").slice(0, 90)) + '</div>' +
      '<div class="take-foot"><span class="take-tag"><i></i>' + esc(sourceLabel(item)) + '</span>' +
      '<span>' + esc(fmtDate(item.created_at)) + '</span></div>' +
      '</article>';
  }
  function rowHtml(item) {
    var isDict = String(item.source).indexOf("dictation") === 0;
    return '<div class="take-row' + (item.id === currentId ? " playing" : "") + '" data-open="' + esc(item.id) + '">' +
      '<div class="thumb' + (isDict ? " accent" : "") + '">' + (isDict ? MIC_SVG : WAVE_SVG) + '</div>' +
      '<div class="tmain"><div class="ttitle">' + esc(item.title) + '</div>' +
      '<div class="tsub">' + esc(modelLabel(item.model)) + ' · ' + esc(fmtDate(item.created_at)) + ' · ' + esc(sourceLabel(item)) + '</div></div>' +
      '<div class="ttag">' + esc(item.language || "Auto") + '</div>' +
      '<div class="tdur">' + fmtClock(item.duration_sec) + '</div>' +
      '<button class="fav-btn' + (item.bookmarked ? " fav-on" : "") + '" data-fav="' + esc(item.id) + '" title="Bookmark" aria-label="Bookmark">' + HEART_SVG + '</button>' +
      '</div>';
  }
  function renderLists() {
    var filtered = applyFilter(history).filter(matchesSearch);
    var recent = history.slice(0, 4);
    $("#recentList").innerHTML = recent.map(takeCardHtml).join("");
    $("#recentEmpty").hidden = recent.length > 0;
    $("#libraryList").innerHTML = filtered.map(rowHtml).join("");
    $("#libraryEmpty").hidden = filtered.length > 0;
    $("#libraryCount").textContent = filtered.length + " TAKES";
    $("#navLibraryCount").textContent = history.length ? String(history.length) : "";
    $("#homeTakeCount").textContent = String(history.length);
  }
  function replaceItem(item) {
    var idx = history.findIndex(function (i) { return i.id === item.id; });
    if (idx >= 0) history[idx] = item; else history.unshift(item);
    renderLists();
  }

  // ---------------- transcript ----------------
  function openItem(id) {
    var item = history.find(function (i) { return i.id === id; });
    if (!item) return;
    setCurrent(item);
    switchView("transcript");
  }
  function setCurrent(item) {
    currentId = item ? item.id : null;
    if (!item) { $("#playerBar").hidden = true; return; }
    $("#trTitle").value = item.title || "";
    $("#trText").value = item.text || "";
    $("#trWords").textContent = wordCount(item.text) + " words";
    var chips = "";
    chips += '<span class="meta-chip">MODEL <b>' + esc(modelLabel(item.model)) + '</b></span>';
    chips += '<span class="meta-chip"><b>' + esc(sourceLabel(item)) + '</b></span>';
    chips += '<span class="meta-chip">' + esc(item.language || "Auto") + '</span>';
    if (item.duration_sec) chips += '<span class="meta-chip">DURATION <b>' + fmtClock(item.duration_sec) + '</b></span>';
    chips += '<span class="meta-chip">' + esc(fmtDate(item.created_at)) + '</span>';
    $("#trMeta").innerHTML = chips;
    syncBookmark(item);
    updatePlayerFor(item);
    renderLists();
  }
  function syncBookmark(item) {
    var on = !!(item && item.bookmarked);
    $("#btnTrBookmark").classList.toggle("fav-on", on);
    $("#playerBookmark").classList.toggle("fav-on", on);
  }
  async function toggleBookmark(id) {
    var item = history.find(function (i) { return i.id === id; });
    if (!item) return;
    var next = !item.bookmarked;
    item.bookmarked = next;
    renderLists();
    if (id === currentId) syncBookmark(item);
    try {
      var view = await invoke("update_history", { id: id, title: null, bookmarked: next, text: null });
      replaceItem(view);
      if (id === currentId) syncBookmark(view);
    } catch (e) {
      item.bookmarked = !next;
      renderLists();
      toast(errText(e), "error");
    }
  }
  function scheduleFieldSave(field, value) {
    var id = currentId;
    if (!id) return;
    clearTimeout(saveTimers[field]);
    saveTimers[field] = setTimeout(async function () {
      try {
        var args = { id: id, title: null, bookmarked: null, text: null };
        args[field] = value;
        var view = await invoke("update_history", args);
        var idx = history.findIndex(function (i) { return i.id === id; });
        if (idx >= 0) { history[idx] = view; renderLists(); if (id === currentId) updatePlayerFor(view); }
      } catch (e) { /* keep local edit */ }
    }, 700);
  }

  // ---------------- player ----------------
  function setPlayIcon(playing) {
    $("#playerPlayIcon").innerHTML = playing ? PATH_PAUSE : PATH_PLAY;
  }
  function seekFill() {
    var seek = $("#playerSeek");
    var pct = Number(seek.value) / 10;
    seek.style.background = "linear-gradient(90deg, #ff6b2c " + pct + "%, rgba(255,255,255,0.2) " + pct + "%)";
  }
  function updatePlayerFor(item) {
    var bar = $("#playerBar");
    if (!item || !item.audio_path) {
      bar.hidden = true;
      if (audioEl.dataset.itemId) {
        audioEl.pause();
        audioEl.removeAttribute("src");
        audioEl.dataset.itemId = "";
      }
      return;
    }
    bar.hidden = false;
    $("#playerTitle").textContent = item.title || "Audio";
    $("#playerSub").textContent = modelLabel(item.model) + " · " + sourceLabel(item);
    $("#playerThumb").textContent = (item.title || "A").trim().charAt(0).toUpperCase() || "A";
    if (audioEl.dataset.itemId !== item.id) {
      audioEl.src = convertFileSrc(item.audio_path);
      audioEl.dataset.itemId = item.id;
      $("#playerSeek").value = 0;
      $("#playerCur").textContent = "0:00";
      $("#playerDur").textContent = fmtClock(item.duration_sec || 0);
      setPlayIcon(false);
    }
    syncBookmark(item);
  }
  function playerInit() {
    audioEl.addEventListener("play", function () { setPlayIcon(true); });
    audioEl.addEventListener("pause", function () { setPlayIcon(false); });
    audioEl.addEventListener("ended", function () { setPlayIcon(false); });
    audioEl.addEventListener("loadedmetadata", function () { $("#playerDur").textContent = fmtClock(audioEl.duration || 0); });
    audioEl.addEventListener("timeupdate", function () {
      if (!audioEl.duration) return;
      $("#playerSeek").value = String(Math.round((audioEl.currentTime / audioEl.duration) * 1000));
      $("#playerCur").textContent = fmtClock(audioEl.currentTime);
      seekFill();
    });
    audioEl.addEventListener("error", function () {
      if (audioEl.dataset.itemId) toast("Could not play the saved audio file.", "error");
    });
    $("#playerSeek").addEventListener("input", function () {
      if (audioEl.duration) audioEl.currentTime = (Number(this.value) / 1000) * audioEl.duration;
      $("#playerCur").textContent = fmtClock(audioEl.currentTime);
      seekFill();
    });
    $("#playerPlay").addEventListener("click", function () {
      if (!audioEl.getAttribute("src")) { toast("No audio for this take."); return; }
      if (audioEl.paused) audioEl.play().catch(function () {}); else audioEl.pause();
    });
    $("#playerSpeed").addEventListener("click", function () {
      speedIdx = (speedIdx + 1) % speeds.length;
      audioEl.playbackRate = speeds[speedIdx];
      this.textContent = speeds[speedIdx] + "×";
    });
    function step(dir) {
      var list = history.filter(function (i) { return i.audio_path; });
      if (!list.length) return;
      var idx = list.findIndex(function (i) { return i.id === currentId; });
      var next = idx === -1 ? list[0] : list[(idx + dir + list.length) % list.length];
      setCurrent(next);
      if (audioEl.getAttribute("src")) audioEl.play().catch(function () {});
    }
    $("#playerPrev").addEventListener("click", function () { step(-1); });
    $("#playerNext").addEventListener("click", function () { step(1); });
    $("#playerBookmark").addEventListener("click", function () { if (currentId) toggleBookmark(currentId); });
  }

  // ---------------- processing bar ----------------
  var partialActive = false;
  function setProc(pct, stage) {
    $("#procBar").hidden = false;
    if (partialActive && pct < 100) return;
    $("#procStage").textContent = stage || "Working…";
    $("#procPct").textContent = Math.round(pct) + "%";
    $("#procFill").style.width = Math.max(0, Math.min(100, pct)) + "%";
  }
  function clearPartial() {
    partialActive = false;
    var pv = $("#procPreview");
    if (pv) { pv.hidden = true; pv.textContent = ""; }
  }
  function setPartial(text) {
    partialActive = true;
    $("#procBar").hidden = false;
    var words = wordCount(text);
    $("#procStage").textContent = "Streaming · " + words + " words";
    $("#procPct").textContent = "LIVE";
    $("#procFill").style.width = "100%";
    var pv = $("#procPreview");
    pv.hidden = false;
    pv.textContent = text;
    pv.scrollTop = pv.scrollHeight;
  }
  function hideProcSoon() {
    setTimeout(function () { $("#procBar").hidden = true; clearPartial(); }, 700);
  }

  // ---------------- file transcription ----------------
  function isAudioPath(p) {
    return /\.(mp3|wav|m4a|ogg|opus|webm|flac|aac|mp4)$/i.test(String(p || ""));
  }
  async function transcribePath(path, durationSec) {
    if (!path) return;
    if (DEMO) { toast("File transcription needs the desktop app."); return; }
    clearPartial();
    setProc(5, "Starting transcription…");
    try {
      var item = await invoke("transcribe_file", { path: path, title: null, durationSec: durationSec || null });
      replaceItem(item);
      setCurrent(item);
      switchView("transcript");
      toast("Transcription ready", "ok");
    } catch (e) {
      toast(errText(e), "error");
    } finally {
      hideProcSoon();
    }
  }
  async function pickFile() {
    if (DEMO) { toast("File picking needs the desktop app."); return; }
    try {
      var p = await invoke("open_audio_dialog");
      if (p) transcribePath(p, null);
    } catch (e) { toast(errText(e), "error"); }
  }

  // ---------------- copy / export ----------------
  async function copyText(text) {
    try { await navigator.clipboard.writeText(text); }
    catch (_) {
      var ta = document.createElement("textarea");
      ta.value = text;
      document.body.appendChild(ta);
      ta.select();
      try { document.execCommand("copy"); } catch (__) {}
      ta.remove();
    }
    toast("Copied", "ok");
  }
  function fmtSrtTime(sec) {
    sec = Math.max(0, sec);
    var h = Math.floor(sec / 3600), m = Math.floor((sec % 3600) / 60), s = Math.floor(sec % 60);
    var ms = Math.floor((sec - Math.floor(sec)) * 1000);
    function p2(n) { return (n < 10 ? "0" : "") + n; }
    function p3(n) { return ("00" + n).slice(-3); }
    return h + ":" + p2(m) + ":" + p2(s) + "," + p3(ms);
  }
  function generateSrt(item) {
    var text = String(item.text || "");
    var cues = [], re = /\[(\d{1,3}):(\d{2})(?::(\d{2}))?\]/g, m, matches = [];
    while ((m = re.exec(text)) !== null) {
      var t = m[3] !== undefined ? (+m[1]) * 3600 + (+m[2]) * 60 + (+m[3]) : (+m[1]) * 60 + (+m[2]);
      matches.push({ idx: m.index, len: m[0].length, start: t });
    }
    if (matches.length) {
      for (var i = 0; i < matches.length; i++) {
        var from = matches[i].idx + matches[i].len;
        var to = i + 1 < matches.length ? matches[i + 1].idx : text.length;
        var seg = text.slice(from, to).trim();
        if (!seg) continue;
        var end = i + 1 < matches.length ? matches[i + 1].start : matches[i].start + 5;
        if (item.duration_sec && i === matches.length - 1) end = Math.max(end, item.duration_sec);
        cues.push({ start: matches[i].start, end: Math.max(end, matches[i].start + 0.5), text: seg });
      }
    } else {
      var clean = text.replace(/\s+/g, " ").trim();
      var parts = clean.split(/(?<=[.!?؟۔])\s+/).filter(Boolean);
      if (parts.length <= 1) parts = clean.split(/\n+/).filter(Boolean);
      if (!parts.length) parts = [clean];
      var total = item.duration_sec || parts.length * 4;
      var per = total / parts.length;
      parts.forEach(function (p, i) { cues.push({ start: i * per, end: Math.min(total, (i + 1) * per), text: p }); });
    }
    return cues.map(function (c, i) {
      return (i + 1) + "\n" + fmtSrtTime(c.start) + " --> " + fmtSrtTime(c.end) + "\n" + c.text + "\n";
    }).join("\n");
  }
  function slug(s) {
    var out = String(s || "transcript").replace(/[^\p{L}\p{N} _-]/gu, "").trim().replace(/\s+/g, "-").slice(0, 60);
    return out || "transcript";
  }
  async function exportItem(kind) {
    var item = currentItem();
    if (!item) { toast("Open a take first."); return; }
    var content, ext;
    if (kind === "md") {
      ext = "md";
      content = "# " + item.title + "\n\n_Model: " + item.model + " · " + fmtDate(item.created_at) + " · " + wordCount(item.text) + " words_\n\n" + item.text + "\n";
    } else if (kind === "srt") {
      ext = "srt";
      content = generateSrt(item);
    } else {
      ext = "txt";
      content = item.title + "\n\n" + item.text + "\n";
    }
    if (DEMO) { toast("Export needs the desktop app."); return; }
    try {
      var saved = await invoke("save_text_dialog", { defaultName: slug(item.title) + "." + ext, content: content });
      if (saved) toast("Saved: " + saved, "ok");
    } catch (e) { toast(errText(e), "error"); }
  }

  // ---------------- dictation ----------------
  var FINAL_TEXT = "", INTERIM_TEXT = "";
  function updateTimer() {
    if (dict.at) $("#liveTimer").textContent = fmtClock((Date.now() - dict.at) / 1000);
  }
  function renderStream() {
    var box = $("#liveText");
    if (!FINAL_TEXT && !INTERIM_TEXT) {
      box.innerHTML = '<span class="stream-placeholder">Your words will appear here the moment you speak.</span>';
      $("#liveWords").textContent = "0 words";
      return;
    }
    box.innerHTML = '<span class="t-final">' + esc(FINAL_TEXT) + '</span>' +
      (INTERIM_TEXT ? '<span class="t-interim">' + (FINAL_TEXT ? " " : "") + esc(INTERIM_TEXT) + '</span>' : '') +
      (dict.active ? '<span class="caret"></span>' : '');
    box.scrollTop = box.scrollHeight;
    $("#liveWords").textContent = wordCount(FINAL_TEXT + " " + INTERIM_TEXT) + " words";
  }
  function setDictationUI(active, payload) {
    payload = payload || {};
    dict.active = active;
    $("#navLiveLabel").textContent = active ? "Stop" : "Dictate";
    $$(".nav-live").forEach(function (b) { b.classList.toggle("on", active); });
    $("#liveMicBtn").classList.toggle("recording", active);
    $("#btnLiveToggle").textContent = active ? "Stop" : "Start";
    $("#btnLiveToggle").classList.toggle("stop", active);
    $("#streamDot").classList.toggle("on", active);
    $("#homeLiveTitle").textContent = active ? "Stop the stream" : "Start a stream";
    $("#homeLiveCta").textContent = active ? "End session" : "Begin listening";
    var pill = $("#liveStatusPill");
    if (active) {
      dict.at = payload.at || Date.now();
      pill.textContent = payload.mode === "fallback" ? "FALLBACK" : "LIVE";
      pill.className = "status-pill on";
      $("#liveStatus").textContent = payload.mode === "fallback"
        ? "Recording — live unavailable, will transcribe when you stop"
        : "Listening… finalized sentences land at your cursor";
      clearInterval(dict.timer);
      dict.timer = setInterval(updateTimer, 250);
      updateTimer();
      setWave(true);
    } else {
      pill.textContent = "IDLE";
      pill.className = "status-pill";
      $("#liveStatus").textContent = "Idle — press your hotkey or the mic button";
      clearInterval(dict.timer);
      dict.timer = null;
      $("#liveTimer").textContent = "00:00";
      setWave(false);
    }
    renderStream();
  }
  function setWave(active) {
    var wf = $("#waveform");
    if (!waveBars.length) {
      for (var i = 0; i < 48; i++) {
        var b = document.createElement("span");
        b.className = "wave-bar";
        wf.appendChild(b);
        waveBars.push(b);
      }
    }
    wf.classList.toggle("active", !!active);
    if (!active) waveBars.forEach(function (b) { b.style.height = "4px"; });
  }
  function onLevel(level) {
    var lvl = Math.min(1, Math.max(0, level));
    waveBars.forEach(function (b, i) {
      var center = 1 - Math.abs(i - waveBars.length / 2) / (waveBars.length / 2);
      var h = 4 + lvl * 52 * (0.35 + center * 0.65) * (0.55 + Math.random() * 0.45);
      b.style.height = h.toFixed(1) + "px";
    });
  }
  async function toggleDictationUI() {
    if (DEMO) { toast("Live dictation needs the desktop app."); return; }
    try {
      if (dict.active) await invoke("stop_dictation");
      else await invoke("start_dictation");
      syncDictation();
    } catch (e) {
      toast(errText(e), "error");
      syncDictation();
    }
  }
  async function syncDictation() {
    if (DEMO) return;
    try {
      var st = await invoke("get_dictation_state");
      setDictationUI(!!st.active, { mode: st.mode, at: st.started_at || 0 });
      FINAL_TEXT = st.text || ""; INTERIM_TEXT = st.interim || "";
      renderStream();
    } catch (_) {}
  }
  async function checkForUpdates(manual) {
    if (DEMO) { if (manual) toast("Updates are checked in the desktop app."); return; }
    try {
      var info = await invoke("check_for_updates");
      if (!info) { if (manual) toast("You're on the latest version", "ok"); return; }
      var notes = info.notes ? "\n\n" + String(info.notes).slice(0, 600) : "";
      if (!confirm("Update available: v" + info.version + notes + "\n\nDownload and install now? The app will restart.")) return;
      setProc(1, "Downloading update v" + info.version + "…");
      var installed = await invoke("install_update");
      if (!installed) { hideProcSoon(); toast("You're on the latest version", "ok"); }
    } catch (e) {
      hideProcSoon();
      if (manual) toast(errText(e), "error");
    }
  }
  function bindEvents() {
    if (!evt) return;
    function on(name, fn) { evt.listen(name, function (e) { fn(e.payload || {}); }).catch(function () {}); }
    on("dictation://started", function (p) { FINAL_TEXT = ""; INTERIM_TEXT = ""; setDictationUI(true, p); switchView("live"); });
    on("dictation://partial", function (p) { FINAL_TEXT = p.text || ""; INTERIM_TEXT = p.interim || ""; renderStream(); });
    on("dictation://level", function (p) { onLevel(p.level || 0); });
    on("dictation://ws-failed", function (p) { toast(p.message || "Live unavailable — recording instead."); $("#liveStatusPill").textContent = "FALLBACK"; $("#liveStatusPill").className = "status-pill warn"; });
    on("dictation://transcribing", function () { $("#liveStatus").textContent = "Transcribing your recording…"; $("#liveStatusPill").textContent = "PROCESSING"; });
    on("dictation://finished", function (p) {
      if (p.item) { replaceItem(p.item); if (dict.active) { /* keep current view */ } }
      toast("Done — text inserted at your cursor and saved", "ok");
    });
    on("dictation://stopped", function () { setDictationUI(false, {}); });
    on("dictation://error", function (p) { toast(p.message || "Dictation error", "error"); setDictationUI(false, {}); });
    on("transcribe://progress", function (p) { setProc(p.percent || 0, p.stage || "Working…"); if ((p.percent || 0) >= 100) hideProcSoon(); });
    on("transcribe://partial", function (p) { setPartial(p.text || ""); });
    on("ui://open-settings", function () { switchView("settings"); });
    on("updater://progress", function (p) {
      var pct = p.total ? Math.round((p.downloaded / p.total) * 100) : 5;
      setProc(pct, "Downloading update…");
    });
    on("updater://finished", function () {
      setProc(100, "Update downloaded — restarting…");
      toast("Update installed — restarting…", "ok");
    });
  }

  // ---------------- languages ----------------
  var LANGUAGES_ARABIC = [
    ["Arabic (Modern Standard)", "العربية (فصحى)"], ["Arabic (Egyptian dialect)", "العربية — مصري"],
    ["Arabic (Saudi dialect)", "العربية — سعودي"], ["Arabic (Gulf dialect)", "العربية — خليجي"],
    ["Arabic (Kuwaiti dialect)", "العربية — كويتي"], ["Arabic (Qatari dialect)", "العربية — قطري"],
    ["Arabic (Omani dialect)", "العربية — عُماني"], ["Arabic (Bahraini dialect)", "العربية — بحريني"],
    ["Arabic (Yemeni dialect)", "العربية — يمني"], ["Arabic (Jordanian dialect)", "العربية — أردني"],
    ["Arabic (Palestinian dialect)", "العربية — فلسطيني"], ["Arabic (Lebanese dialect)", "العربية — لبناني"],
    ["Arabic (Syrian dialect)", "العربية — سوري"], ["Arabic (Iraqi dialect)", "العربية — عراقي"],
    ["Arabic (Moroccan dialect - Darija)", "العربية — مغربي (دارجة)"], ["Arabic (Algerian dialect)", "العربية — جزائري"],
    ["Arabic (Tunisian dialect)", "العربية — تونسي"], ["Arabic (Libyan dialect)", "العربية — ليبي"],
    ["Arabic (Sudanese dialect)", "العربية — سوداني"], ["Arabic (Mauritanian dialect)", "العربية — موريتاني"]
  ];
  var LANGUAGES_WORLD = [
    ["English", "English"], ["Spanish", "Español"], ["French", "Français"], ["German", "Deutsch"],
    ["Italian", "Italiano"], ["Portuguese", "Português"], ["Brazilian Portuguese", "Português (Brasil)"],
    ["Dutch", "Nederlands"], ["Russian", "Русский"], ["Ukrainian", "Українська"],
    ["Polish", "Polski"], ["Turkish", "Türkçe"], ["Swedish", "Svenska"],
    ["Norwegian (Bokmål)", "Norsk"], ["Danish", "Dansk"], ["Finnish", "Suomi"],
    ["Czech", "Čeština"], ["Slovak", "Slovenčina"], ["Hungarian", "Magyar"],
    ["Romanian", "Română"], ["Bulgarian", "Български"], ["Greek", "Ελληνικά"],
    ["Serbian", "Српски"], ["Croatian", "Hrvatski"], ["Slovenian", "Slovenščina"],
    ["Lithuanian", "Lietuvių"], ["Latvian", "Latviešu"], ["Estonian", "Eesti"],
    ["Catalan", "Català"], ["Basque", "Euskara"], ["Hebrew", "עברית"],
    ["Persian (Farsi)", "فارسی"], ["Urdu", "اردو"], ["Pashto", "پښتو"],
    ["Kurdish", "کوردی"], ["Sindhi", "سنڌي"], ["Azerbaijani", "Azərbaycan"],
    ["Georgian", "ქართული"], ["Armenian", "Հայերեն"], ["Kazakh", "Қазақша"],
    ["Uzbek", "O‘zbek"], ["Turkmen", "Türkmen"], ["Tajik", "Тоҷикӣ"],
    ["Hindi", "हिन्दी"], ["Bengali", "বাংলা"], ["Tamil", "தமிழ்"],
    ["Telugu", "తెలుగు"], ["Marathi", "मराठी"], ["Gujarati", "ગુજરાતી"],
    ["Kannada", "ಕನ್ನಡ"], ["Malayalam", "മലയാളം"], ["Punjabi", "ਪੰਜਾਬੀ"],
    ["Nepali", "नेपाली"], ["Sinhala", "සිංහල"], ["Khmer", "ខ្មែរ"],
    ["Lao", "ລາວ"], ["Thai", "ไทย"], ["Burmese (Myanmar)", "မြန်မာ"],
    ["Vietnamese", "Tiếng Việt"], ["Indonesian", "Bahasa Indonesia"],
    ["Malay", "Bahasa Melayu"], ["Filipino (Tagalog)", "Filipino"],
    ["Chinese (Mandarin)", "中文（普通话）"], ["Japanese", "日本語"], ["Korean", "한국어"],
    ["Mongolian", "Монгол"], ["Amharic", "አማርኛ"], ["Hausa", "Hausa"],
    ["Yoruba", "Yorùbá"], ["Igbo", "Igbo"], ["Zulu", "isiZulu"],
    ["Swahili", "Kiswahili"], ["Afrikaans", "Afrikaans"], ["Somali", "Soomaali"],
    ["Malagasy", "Malagasy"]
  ];
  var LEGACY_LANG = { ar: "Arabic (Modern Standard)", en: "English", fr: "French", de: "German", es: "Spanish", tr: "Turkish", ur: "Urdu", hi: "Hindi" };
  function populateLanguages() {
    var sel = $("#selLanguage");
    if (!sel || sel.dataset.filled) return;
    sel.dataset.filled = "1";
    function group(label, arr) {
      var g = document.createElement("optgroup");
      g.label = label;
      arr.forEach(function (pair) {
        var o = document.createElement("option");
        o.value = pair[0];
        o.textContent = pair[1] === pair[0] ? pair[0] : pair[1] + "  ·  " + pair[0];
        g.appendChild(o);
      });
      sel.appendChild(g);
    }
    var auto = document.createElement("option");
    auto.value = "auto"; auto.textContent = "Auto-detect — تلقائي";
    sel.appendChild(auto);
    group("Arabic & dialects — العربية واللهجات", LANGUAGES_ARABIC);
    group("World languages — لغات العالم", LANGUAGES_WORLD);
  }

  // ---------------- settings ----------------
  function fillModelSelect(selId, group, current) {
    var sel = $("#" + selId);
    if (!sel) return;
    var cur = String(current || "").replace(/^models\//, "");
    sel.innerHTML = "";
    ((window.MODEL_DATA && window.MODEL_DATA[group]) || []).forEach(function (m) {
      var o = document.createElement("option");
      o.value = m.id;
      o.textContent = m.label + " (" + m.id + ")";
      sel.appendChild(o);
    });
    var exists = ((window.MODEL_DATA && window.MODEL_DATA[group]) || []).some(function (m) { return m.id === cur; });
    if (!exists && cur) {
      var o = document.createElement("option");
      o.value = cur; o.textContent = cur + " (custom)";
      sel.appendChild(o);
    }
    sel.value = cur;
  }
  function effectiveModel(selId, customId) {
    var c = $("#" + customId).value.trim().replace(/^models\//, "");
    return c || $("#" + selId).value;
  }
  function effectiveFileModelJs() {
    var c = $("#customFileModel").value.trim().replace(/^models\//, "");
    if (c) return c;
    var q = $("#selQuality") ? $("#selQuality").value : "accurate";
    if (q === "accurate") return "gemini-3.5-flash";
    return $("#selFileModel").value;
  }
  function quotaBoxHtml(elId, group, modelId) {
    var el = $("#" + elId);
    if (!el) return;
    var m = window.findModel ? window.findModel(group, modelId) : null;
    var used = (settingsView && settingsView.quota_today && settingsView.quota_today[modelId]) || 0;
    function row(k, v, extra) {
      return '<div class="qrow"><span>' + k + '</span><span><span class="qv">' + esc(v) + "</span>" + (extra || "") + "</span></div>";
    }
    if (!m) {
      el.innerHTML = row("Model", modelId) + row("RPM", "—") + row("TPM", "—") + row("RPD", "—", '<span class="qused">used today: ' + used + "</span>");
      return;
    }
    el.innerHTML = row("Model", m.label) + row("Requests / min", m.rpm) + row("Tokens / min", m.tpm) + row("Requests / day", m.rpd, '<span class="qused">used today: ' + used + "</span>");
  }
  function renderQuota() {
    quotaBoxHtml("quotaFileRows", "file", effectiveFileModelJs());
    quotaBoxHtml("quotaLiveRows", "live", effectiveModel("selLiveModel", "customLiveModel"));
  }
  function applySettingsMeta(v) {
    if (!v) return;
    $("#apiDot").classList.toggle("ok", !!v.has_key);
    $("#heroKeyStatus").textContent = v.has_key ? "API KEY READY" : "NO API KEY";
    if (v.library_dir) $("#libraryPath").textContent = v.library_dir;
    $("#liveModelName").textContent = modelLabel(effectiveModel("selLiveModel", "customLiveModel")) || "Live model";
    $("#liveMicName").textContent = v.mic_device ? String(v.mic_device).slice(0, 18) : "Default";
    $("#liveLang").textContent = !v.language || v.language === "auto" ? "Auto" : String(v.language).split(" ")[0];
    renderQuota();
  }

  function fillSettings() {
    var s = settingsView;
    if (!s) return;
    $("#setApiKey").value = s.api_key || "";
    $("#selTrigger").innerHTML = Object.keys(TRIGGER_LABELS).map(function (k) {
      return '<option value="' + k + '">' + esc(TRIGGER_LABELS[k]) + "</option>";
    }).join("");
    $("#selTrigger").value = s.trigger || "f9_toggle";
    populateLanguages();
    var langVal = s.language || "auto";
    if (LEGACY_LANG[langVal]) langVal = LEGACY_LANG[langVal];
    var selLang = $("#selLanguage");
    var exists = false;
    for (var li = 0; li < selLang.options.length; li++) if (selLang.options[li].value === langVal) { exists = true; break; }
    if (!exists) {
      var lo = document.createElement("option");
      lo.value = langVal; lo.textContent = langVal;
      selLang.appendChild(lo);
    }
    selLang.value = langVal;
    $("#selQuality").value = s.quality || "accurate";
    $("#chkTypeFocused").checked = !!s.type_into_focused;
    $("#chkPasteStop").checked = !!s.paste_on_stop;
    $("#chkRestoreClip").checked = !!s.restore_clipboard;
    $("#chkAutostart").checked = !!s.autostart;
    $("#chkCloseTray").checked = s.close_to_tray !== false;
    $("#chkTimestamps").checked = !!s.timestamps;
    $("#chkDiarization").checked = !!s.diarization;
    $("#inpVocab").value = s.custom_vocabulary || "";
    fillModelSelect("selFileModel", "file", s.file_model);
    fillModelSelect("selLiveModel", "live", s.live_model);
    $("#customFileModel").value = s.custom_file_model || "";
    $("#customLiveModel").value = s.custom_live_model || "";
    updateHotkeyHints();
    applySettingsMeta(s);
    loadMics();
  }
  function updateHotkeyHints() {
    var v = $("#selTrigger") ? $("#selTrigger").value : "f9_toggle";
    var short = TRIGGER_SHORT[v] || "F9";
    $("#homeHotkey").textContent = short;
    $("#homeHotkey2").textContent = short;
    $("#liveHotkey").textContent = short;
    $("#stepHotkey").textContent = (TRIGGER_LABELS[v] || short) + " anywhere.";
  }
  async function loadMics() {
    var sel = $("#selMic");
    if (!sel) return;
    var current = settingsView ? settingsView.mic_device || "" : "";
    sel.innerHTML = '<option value="">System default</option>';
    if (DEMO) return;
    try {
      var res = await invoke("list_microphones");
      (res.devices || []).forEach(function (name) {
        var o = document.createElement("option");
        o.value = name; o.textContent = name;
        sel.appendChild(o);
      });
      sel.value = current;
    } catch (_) {}
  }
  function collectSettings() {
    return {
      file_model: $("#selFileModel").value,
      live_model: $("#selLiveModel").value,
      custom_file_model: $("#customFileModel").value.trim(),
      custom_live_model: $("#customLiveModel").value.trim(),
      trigger: $("#selTrigger").value,
      language: $("#selLanguage").value,
      quality: $("#selQuality").value,
      timestamps: $("#chkTimestamps").checked,
      diarization: $("#chkDiarization").checked,
      type_into_focused: $("#chkTypeFocused").checked,
      paste_on_stop: $("#chkPasteStop").checked,
      restore_clipboard: $("#chkRestoreClip").checked,
      autostart: $("#chkAutostart").checked,
      close_to_tray: $("#chkCloseTray").checked,
      mic_device: $("#selMic").value,
      custom_vocabulary: $("#inpVocab").value.trim()
    };
  }
  var savingSettings = false;
  function markSaved() {
    var el = $("#saveState");
    el.textContent = "SAVED";
    setTimeout(function () { el.textContent = "AUTO-SAVE ON"; }, 1400);
  }
  async function saveSettings(clearKey, silent) {
    if (savingSettings || DEMO) return;
    savingSettings = true;
    try {
      var view = await invoke("save_settings", {
        input: { settings: collectSettings(), api_key: clearKey ? "" : $("#setApiKey").value, clear_api_key: !!clearKey }
      });
      settingsView = view;
      updateHotkeyHints();
      applySettingsMeta(view);
      markSaved();
      if (!silent) toast("Settings saved", "ok");
    } catch (e) {
      if (!silent) toast(errText(e), "error");
    } finally {
      savingSettings = false;
    }
  }
  var saveDebounce = null;
  function autoSave() {
    clearTimeout(saveDebounce);
    saveDebounce = setTimeout(function () { saveSettings(false, true); }, 450);
  }
  async function testKey() {
    var btn = $("#btnTestKey"), out = $("#testResult");
    btn.disabled = true;
    out.textContent = "Testing key against Google…";
    try {
      var key = $("#setApiKey").value.trim();
      var models = await invoke("test_api_key", { apiKey: key || null });
      var fileId = effectiveFileModelJs();
      var liveId = effectiveModel("selLiveModel", "customLiveModel");
      var warns = [];
      function suggest(list, keys) {
        for (var i = 0; i < keys.length; i++) {
          var f = list.find(function (id) { return id.indexOf(keys[i]) !== -1; });
          if (f) return f;
        }
        return null;
      }
      if (models.indexOf(fileId) === -1) {
        var sf = suggest(models, ["flash-lite", "flash"]);
        warns.push("File model «" + fileId + "» is not available." + (sf ? " Closest: " + sf : ""));
      }
      if (models.indexOf(liveId) === -1) {
        var sl = suggest(models, ["transcribe", "-live", "live"]);
        warns.push("Live model «" + liveId + "» is not available." + (sl ? " Closest: " + sl : ""));
      }
      out.textContent = "Key works — " + models.length + " models available." + (warns.length ? "\n" + warns.join("\n") : " Selected models are available.");
      toast(warns.length ? "Key works — check the model notes." : "API key works", warns.length ? "" : "ok");
      if (key) saveSettings(false, true);
    } catch (e) {
      out.textContent = errText(e);
      toast(errText(e), "error");
    } finally {
      btn.disabled = false;
    }
  }

  // ---------------- wiring ----------------
  function wire() {
    document.addEventListener("click", function (e) {
      var fav = e.target.closest("[data-fav]");
      if (fav) { e.stopPropagation(); toggleBookmark(fav.getAttribute("data-fav")); return; }
      var open = e.target.closest("[data-open]");
      if (open) { openItem(open.getAttribute("data-open")); return; }
      var act = e.target.closest("[data-action]");
      if (act) {
        var a = act.getAttribute("data-action");
        if (a === "open-file") pickFile();
        if (a === "dictate") toggleDictationUI();
        return;
      }
      var nav = e.target.closest("[data-view]");
      if (nav) { switchView(nav.getAttribute("data-view")); return; }
    });
    document.addEventListener("keydown", function (e) {
      if ((e.key === "Enter" || e.key === " ") && e.target.matches(".glass-card")) {
        e.preventDefault();
        e.target.click();
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
        var inEditor = document.activeElement === $("#trText") || document.activeElement === $("#trTitle");
        if (inEditor) { e.preventDefault(); scheduleFieldSave("text", $("#trText").value); toast("Saved", "ok"); }
      }
    });
    $("#libraryChips").addEventListener("click", function (e) {
      var chip = e.target.closest(".chip");
      if (!chip) return;
      filter = chip.getAttribute("data-filter");
      $$("#libraryChips .chip").forEach(function (c) { c.classList.toggle("active", c === chip); });
      renderLists();
    });
    $("#librarySearch").addEventListener("input", renderLists);
    $("#trBackBtn").addEventListener("click", function () { switchView(lastView === "transcript" ? "home" : lastView); });
    $("#trTitle").addEventListener("input", function () { scheduleFieldSave("title", this.value); });
    $("#trText").addEventListener("input", function () {
      $("#trWords").textContent = wordCount(this.value) + " words";
      scheduleFieldSave("text", this.value);
    });
    $("#btnCopy").addEventListener("click", function () {
      var item = currentItem();
      if (item) copyText($("#trText").value || item.text);
    });
    $("#btnExportTxt").addEventListener("click", function () { exportItem("txt"); });
    $("#btnExportMd").addEventListener("click", function () { exportItem("md"); });
    $("#btnExportSrt").addEventListener("click", function () { exportItem("srt"); });
    $("#btnTrBookmark").addEventListener("click", function () { if (currentId) toggleBookmark(currentId); });
    $("#btnTrDelete").addEventListener("click", async function () {
      var item = currentItem();
      if (!item) return;
      if (!confirm('Delete "' + item.title + '"?\nThis also deletes its saved audio.')) return;
      if (DEMO) { history = history.filter(function (i) { return i.id !== item.id; }); currentId = null; renderLists(); switchView("home"); return; }
      try {
        await invoke("delete_history", { id: item.id });
        history = history.filter(function (i) { return i.id !== item.id; });
        currentId = null;
        $("#playerBar").hidden = true;
        renderLists();
        switchView("home");
        toast("Deleted");
      } catch (e) { toast(errText(e), "error"); }
    });

    $("#liveMicBtn").addEventListener("click", toggleDictationUI);
    $("#btnLiveToggle").addEventListener("click", toggleDictationUI);
    $("#btnLiveCopy").addEventListener("click", function () { copyText(FINAL_TEXT + (INTERIM_TEXT ? " " + INTERIM_TEXT : "")); });

    // settings
    $("#btnShowKey").addEventListener("click", function () {
      var inp = $("#setApiKey");
      var show = inp.type === "password";
      inp.type = show ? "text" : "password";
      this.textContent = show ? "Hide" : "Show";
    });
    $("#btnClearKey").addEventListener("click", function () {
      if (!confirm("Remove the saved API key from this PC?")) return;
      $("#setApiKey").value = "";
      saveSettings(true, false);
    });
    $("#btnTestKey").addEventListener("click", testKey);
    $("#setApiKey").addEventListener("change", autoSave);
    $("#linkAiStudio").addEventListener("click", function (e) {
      e.preventDefault();
      if (DEMO) return;
      invoke("open_url", { url: "https://aistudio.google.com/apikey" }).catch(function (err) { toast(errText(err), "error"); });
    });
    ["selTrigger", "selLanguage", "selMic", "chkTypeFocused", "chkPasteStop", "chkRestoreClip", "chkAutostart", "chkCloseTray", "chkTimestamps", "chkDiarization", "selFileModel", "selLiveModel", "selQuality"].forEach(function (id) {
      var el = document.getElementById(id);
      if (el) el.addEventListener("change", function () { updateHotkeyHints(); renderQuota(); autoSave(); });
    });
    ["customFileModel", "customLiveModel"].forEach(function (id) {
      var el = document.getElementById(id);
      el.addEventListener("input", renderQuota);
      el.addEventListener("change", autoSave);
    });
    $("#inpVocab").addEventListener("change", autoSave);
    $("#btnOpenLibrary").addEventListener("click", function () {
      if (DEMO) return;
      invoke("open_library_folder").catch(function (e) { toast(errText(e), "error"); });
    });
    $("#btnCheckUpdates").addEventListener("click", function () { checkForUpdates(true); });
    $("#btnClearHistory").addEventListener("click", async function () {
      if (!confirm("Delete ALL takes and their saved audio? This cannot be undone.")) return;
      if (DEMO) { history = []; currentId = null; renderLists(); return; }
      try {
        await invoke("clear_history");
        history = [];
        currentId = null;
        $("#playerBar").hidden = true;
        renderLists();
        toast("Library cleared");
      } catch (e) { toast(errText(e), "error"); }
    });

    // drag & drop
    if (TAURI && TAURI.window && TAURI.window.getCurrentWindow) {
      try {
        TAURI.window.getCurrentWindow().onDragDropEvent(function (e) {
          var p = (e && e.payload) || {};
          if (p.type === "over" || p.type === "enter") $("#dragOverlay").hidden = false;
          else if (p.type === "drop") {
            $("#dragOverlay").hidden = true;
            var paths = p.paths || [];
            (async function () {
              for (var i = 0; i < paths.length; i++) if (isAudioPath(paths[i])) await transcribePath(paths[i], null);
            })();
          } else $("#dragOverlay").hidden = true;
        });
      } catch (_) {}
    }
  }

  // ---------------- init ----------------
  async function init() {
    wire();
    playerInit();
    bindEvents();
    if (DEMO) {
      history = DEMO_HISTORY.slice();
      settingsView = DEMO_SETTINGS;
    } else {
      try { settingsView = await invoke("get_settings"); } catch (e) { console.error("get_settings failed", e); }
      try { history = await invoke("list_history"); } catch (e) { console.error("list_history failed", e); history = []; }
    }
    if (settingsView) fillSettings();
    renderLists();
    seekFill();
    syncDictation();
    if (!DEMO) setTimeout(function () { checkForUpdates(false); }, 5000);
    if (settingsView && !settingsView.has_key && !DEMO) {
      setTimeout(function () { toast("Welcome to Voxie — add your Google AI Studio API key in Settings to start dictating."); }, 600);
    }
    var splash = $("#splash");
    if (splash) {
      setTimeout(function () {
        splash.classList.add("hide");
        setTimeout(function () { splash.remove(); }, 500);
      }, 700);
    }
  }
  document.addEventListener("DOMContentLoaded", init);
})();
