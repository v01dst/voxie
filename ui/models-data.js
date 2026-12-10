// Model presets + quotas from the user's Google AI Studio limits table.
window.MODEL_DATA = {
  file: [
    { id: "gemini-3.5-flash", label: "Gemini 3.5 Flash", rpm: "5", tpm: "250K", rpd: "20", note: "High accuracy" },
    { id: "gemini-3.5-flash-lite", label: "Gemini 3.5 Flash Lite", rpm: "15", tpm: "250K", rpd: "500", note: "Highest quota · fast" },
    { id: "gemini-3.1-flash-lite", label: "Gemini 3.1 Flash Lite", rpm: "15", tpm: "250K", rpd: "500" },
    { id: "gemini-2.5-flash-lite", label: "Gemini 2.5 Flash Lite", rpm: "10", tpm: "250K", rpd: "20" },
    { id: "gemini-3.8-flash", label: "Gemini 3.8 Flash", rpm: "5", tpm: "250K", rpd: "20" },
    { id: "gemini-3.6-flash", label: "Gemini 3.6 Flash", rpm: "5", tpm: "250K", rpd: "20" },
    { id: "gemini-3-flash", label: "Gemini 3 Flash", rpm: "5", tpm: "250K", rpd: "20" },
    { id: "gemini-4-hydrogen", label: "Gemini 4 Hydrogen", rpm: "5", tpm: "250K", rpd: "20" }
  ],
  live: [
    { id: "gemini-3.5-transcribe-live", label: "Gemini 3.5 Transcribe Live", rpm: "Unlimited", tpm: "20K", rpd: "Unlimited", note: "Recommended for Live" },
    { id: "gemini-3.5-transcribe", label: "Gemini 3.5 Transcribe", rpm: "3", tpm: "10K", rpd: "25" },
    { id: "gemini-3.8-live", label: "Gemini 3.8 Live", rpm: "Unlimited", tpm: "65K", rpd: "Unlimited" },
    { id: "gemini-3.8-live-extended-thinking", label: "Gemini 3.8 Live Extended Thinking", rpm: "Unlimited", tpm: "65K", rpd: "Unlimited" },
    { id: "gemini-3.5-live-translate", label: "Gemini 3.5 Live Translate", rpm: "Unlimited", tpm: "20K", rpd: "Unlimited" },
    { id: "gemini-3-flash-live", label: "Gemini 3 Flash Live", rpm: "Unlimited", tpm: "65K", rpd: "Unlimited" },
    { id: "gemini-4-live", label: "Gemini 4 Live", rpm: "Unlimited", tpm: "65K", rpd: "Unlimited" },
    { id: "gemini-4-live-translate", label: "Gemini 4 Live Translate", rpm: "Unlimited", tpm: "20K", rpd: "Unlimited" }
  ]
};

window.findModel = function (group, id) {
  id = String(id || "").replace(/^models\//, "");
  return (window.MODEL_DATA[group] || []).find(function (m) { return m.id === id; }) || null;
};
