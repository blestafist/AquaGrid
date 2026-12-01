(() => {
  "use strict";

  let connection;

  function open() {
    connection ??= new Promise((resolve, reject) => {
      const request = indexedDB.open("aquagrid", 1);
      request.onupgradeneeded = () => request.result.createObjectStore("workspaces");
      request.onsuccess = () => {
        const db = request.result;
        db.onversionchange = () => { db.close(); connection = undefined; };
        resolve(db);
      };
      request.onerror = () => reject(new Error("Browser storage is unavailable. Progress was not saved."));
      request.onblocked = () => reject(new Error("Close other AquaGrid tabs and reload to unlock browser storage."));
    }).catch((error) => { connection = undefined; throw error; });
    return connection;
  }

  async function read(operation) {
    const db = await open();
    return new Promise((resolve, reject) => {
      const request = operation(db.transaction("workspaces").objectStore("workspaces"));
      request.onsuccess = () => resolve(request.result);
      request.onerror = () => reject(new Error("Could not read progress from browser storage."));
    });
  }

  async function save(id, snapshot, previousRevision) {
    const db = await open();
    return new Promise((resolve, reject) => {
      const tx = db.transaction("workspaces", "readwrite");
      const store = tx.objectStore("workspaces");
      const current = store.get(id);
      let stale = false;
      current.onsuccess = () => {
        if ((current.result?.revision ?? 0) !== previousRevision) {
          stale = true;
          tx.abort();
        } else {
          store.put({ snapshot, revision: previousRevision + 1 }, id);
        }
      };
      tx.oncomplete = () => resolve();
      tx.onabort = () => reject(new Error(stale
        ? "Progress changed in another tab. Reload before continuing."
        : "Could not save progress in this browser. Check available storage and try again."));
    });
  }

  window.aquaStorage = { get: (id) => read((store) => store.get(id)), keys: () => read((store) => store.getAllKeys()), save };
})();
