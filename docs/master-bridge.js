(() => {
  const invoke = window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.invoke;
  window.loadformMaster = {
    active: Boolean(invoke),
    dir: () => (invoke ? invoke("master_dir") : Promise.resolve("")),
    loadCatalog: () => invoke("load_catalog_local"),
    saveCatalog: (content) => invoke("save_catalog_local", { content }),
    saveCase: (filename, content) =>
      invoke ? invoke("save_case_local", { filename, content }) : Promise.resolve(""),
    listCases: () => (invoke ? invoke("list_cases_local") : Promise.resolve([])),
    loadCase: (filename) =>
      invoke ? invoke("load_case_local", { filename }) : Promise.resolve(""),
    savePhoto: (filename, bytes) =>
      invoke
        ? invoke("save_plate_photo_local", { filename, bytes: Array.from(bytes) })
        : Promise.resolve(""),
    loadPublishKey: () => (invoke ? invoke("load_publish_key_local") : Promise.resolve("")),
    openDir: () => (invoke ? invoke("open_storage_dir") : Promise.resolve()),
  };

  const base = document.querySelector('meta[name="relay-origin"]')?.content || "";
  const validOrigin =
    /^https:\/\/[a-z0-9.-]+(?::\d+)?$/.test(base) ||
    (location.hostname === "127.0.0.1" &&
      location.protocol === "http:" &&
      location.origin === base);
  async function call(path, key, body, revision, edition) {
    if (!validOrigin) throw Error("中継先が未設定です");
    const headers = { Authorization: "Bearer " + key };
    if (body) headers["Content-Type"] = "application/json";
    if (revision != null) headers["X-Revision"] = String(revision);
    if (edition != null) headers["X-Edition"] = String(edition);
    const response = await fetch(base + "/api/sessions" + path, {
      method: body ? "POST" : "GET",
      headers,
      body: body && JSON.stringify(body),
      cache: "no-store",
      redirect: "error",
      credentials: "omit",
      referrerPolicy: "no-referrer",
      signal: AbortSignal.timeout(12000),
    });
    return { status: response.status, data: await response.json() };
  }

  // One durable entry per event so that another tab cannot replace the queue.
  // Credentials for opening the session stay in memory only.
  const prefix = (id) => "loadform:outbox:" + id + ":";
  const pending = (id) =>
    Object.keys(localStorage)
      .filter((k) => k.startsWith(prefix(id)))
      .sort()
      .map((k) => [k, localStorage.getItem(k)])
      .filter(([, v]) => v)
      .map(([k, v]) => [k, JSON.parse(v)]);
  let lastTime = 0;
  const drain = async (id, key, revision, edition) => {
    const path = "/" + id + "/events";
    let rejected = "";
    for (const [k, ev] of pending(id)) {
      const res = await call(path, key, ev);
      if (res.status === 400 || res.status === 409 || res.status === 413) {
        rejected = res.data.error || "送信を受け付けられませんでした";
      } else if (res.status !== 200 || res.data.ok !== true) {
        return JSON.stringify(res);
      }
      localStorage.removeItem(k);
    }
    const res = await call(path, key, null, rejected ? null : revision, edition);
    res.data.rejected = rejected;
    return JSON.stringify(res);
  };
  window.masterRequest = call;
  window.loadformRelay = Object.freeze({
    base: validOrigin ? base : "",
    publish: async (key, snapshot, expiry) => {
      const case_snapshot = JSON.parse(snapshot);
      const result = await call("", key, { master_protocol:1, case_snapshot, valid_until: expiry });
      if (result.status === 200 && result.data.owner)
        window.officeSession({ ...result.data, role: "office", case_snapshot });
      return JSON.stringify(result);
    },
    update: async (id, edition, snapshot, expiry) => {
      const current = window.currentOffice(id);
      const case_snapshot = JSON.parse(snapshot);
      const result = await call("/" + id + "/update", current.owner, {
        edition, case_snapshot, valid_until: expiry,
      });
      if (result.status === 200)
        window.officeSession({ ...current, ...result.data, case_snapshot });
      return JSON.stringify(result);
    },
    open: async (id, key) => JSON.stringify(await call("/" + id, key)),
    monitor: async (id, key, revision, edition) =>
      JSON.stringify(await call("/" + id + "/monitor", key, null, revision, edition)),
    pending: (id) => JSON.stringify(pending(id).map(([, { gate_id, ...ev }]) => ev)),
    enqueue: (id, event) => {
      const ev = JSON.parse(event);
      const last = pending(id).at(-1)?.[0].slice(prefix(id).length).split(":")[0];
      lastTime = Math.max(Date.now(), lastTime + 1, Number(last || 0) + 1);
      localStorage.setItem(prefix(id) + lastTime + ":" + ev.event_id, event);
    },
    sync: (id, key, revision, edition) =>
      navigator.locks
        ? navigator.locks.request(prefix(id), () => drain(id, key, revision, edition))
        : drain(id, key, revision, edition),
    copyText: async (text) => navigator.clipboard.writeText(text),
  });

  window.loadformVenue = Object.freeze({
    compressImage: async (file) => {
      if (!file || !/^image\/(jpeg|png|webp)$/.test(file.type)) {
        throw Error("JPG / PNG / WebP 画像を選択してください");
      }
      if (file.size > 20_000_000) {
        throw Error("画像は 20 MB 以下にしてください");
      }
      const url = URL.createObjectURL(file);
      try {
        const img = await new Promise((resolve, reject) => {
          const el = new Image();
          el.onload = () => resolve(el);
          el.onerror = () => reject(Error("画像を読み込めません"));
          el.src = url;
        });
        const encode = (maxDim, quality) => {
          const scale = Math.min(1, maxDim / Math.max(img.naturalWidth || 1, img.naturalHeight || 1));
          const w = Math.max(1, Math.round((img.naturalWidth || 1) * scale));
          const h = Math.max(1, Math.round((img.naturalHeight || 1) * scale));
          const canvas = document.createElement("canvas");
          canvas.width = w;
          canvas.height = h;
          const ctx = canvas.getContext("2d");
          ctx.fillStyle = "#ffffff";
          ctx.fillRect(0, 0, w, h);
          ctx.drawImage(img, 0, 0, w, h);
          return canvas.toDataURL("image/jpeg", quality);
        };
        let out = encode(1600, 0.72);
        if (out.length > 950_000) out = encode(1280, 0.6);
        if (out.length > 1_150_000) out = encode(960, 0.5);
        if (out.length > 1_200_000) throw Error("圧縮後もサイズが大きすぎます。別の画像をお試しください");
        return out;
      } finally {
        URL.revokeObjectURL(url);
      }
    },
  });
})();
