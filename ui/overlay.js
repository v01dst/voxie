(function () {
  var pill = document.getElementById("pill");
  var label = document.getElementById("label");
  var snippet = document.getElementById("snippet");
  var titles = {
    connecting: "CONNECTING",
    listening: "LISTENING",
    processing: "TRANSCRIBING",
    done: "DONE",
    error: "SOMETHING WENT WRONG"
  };
  function onState(e) {
    var p = e.payload || {};
    var state = p.state || "listening";
    pill.setAttribute("data-state", state);
    label.textContent = (state === "listening" && p.label) ? String(p.label).toUpperCase() : (titles[state] || String(p.label || "").toUpperCase() || "…");
    if (state !== "listening") snippet.textContent = "";
  }
  function onPartial(e) {
    var t = (e.payload && e.payload.text) || "";
    snippet.textContent = t ? t.slice(-80) : "";
  }
  if (window.__TAURI__ && window.__TAURI__.event) {
    window.__TAURI__.event.listen("overlay://state", onState);
    window.__TAURI__.event.listen("overlay://partial", onPartial);
  }
})();
