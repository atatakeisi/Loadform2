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
})();
