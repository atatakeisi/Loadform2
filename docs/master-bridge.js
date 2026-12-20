(() => {
  const invoke = window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.invoke;
  window.loadformMaster = {
    active: Boolean(invoke),
    dir: () => (invoke ? invoke("master_dir") : Promise.resolve("")),
    saveCase: (filename, content) =>
      invoke ? invoke("save_case_local", { filename, content }) : Promise.resolve(""),
    listCases: () => (invoke ? invoke("list_cases_local") : Promise.resolve([])),
    loadCase: (filename) => (invoke ? invoke("load_case_local", { filename }) : Promise.resolve("")),
    savePhoto: (filename, bytes) =>
      invoke
        ? invoke("save_plate_photo_local", { filename, bytes: Array.from(bytes) })
        : Promise.resolve(""),
    openDir: () => (invoke ? invoke("open_storage_dir") : Promise.resolve()),
  };

  const cleanBase = (u) => String(u || "").trim().replace(/\/+$/, "");
  window.loadformRelay = {
    getSavedUrl: () => {
      try {
        return localStorage.getItem("loadform_relay_url") || "";
      } catch {
        return "";
      }
    },
    setSavedUrl: (u) => {
      try {
        localStorage.setItem("loadform_relay_url", cleanBase(u));
      } catch {}
    },
    publish: async (baseUrl, caseSnapshotJson, validUntil) => {
      const base = cleanBase(baseUrl);
      const res = await fetch(`${base}/api/sessions`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          case_snapshot: JSON.parse(caseSnapshotJson),
          valid_until: validUntil || undefined,
        }),
      });
      const data = await res.json().catch(() => ({}));
      return JSON.stringify({ status: res.status, data });
    },
    fetchSession: async (baseUrl, token) => {
      const base = cleanBase(baseUrl);
      const res = await fetch(`${base}/api/sessions/${encodeURIComponent(token)}`);
      const data = await res.json().catch(() => ({}));
      return JSON.stringify({ status: res.status, data });
    },
    sendEvent: async (baseUrl, token, eventJson) => {
      const base = cleanBase(baseUrl);
      const res = await fetch(`${base}/api/sessions/${encodeURIComponent(token)}/events`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: eventJson,
      });
      const data = await res.json().catch(() => ({}));
      return JSON.stringify({ status: res.status, data });
    },
    pollEvents: async (baseUrl, token) => {
      const base = cleanBase(baseUrl);
      const res = await fetch(`${base}/api/sessions/${encodeURIComponent(token)}/events`);
      const data = await res.json().catch(() => ({}));
      return JSON.stringify({ status: res.status, data });
    },
    copyText: async (text) => {
      if (navigator.clipboard && navigator.clipboard.writeText) {
        await navigator.clipboard.writeText(text);
        return true;
      }
      return false;
    },
  };
})();
