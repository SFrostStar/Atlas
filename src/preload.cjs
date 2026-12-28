const { contextBridge, ipcRenderer } = require('electron');

contextBridge.exposeInMainWorld('atlas', {
  getState: () => ipcRenderer.invoke('atlas:get-state'),
  getStatistics: () => ipcRenderer.invoke('atlas:get-statistics'),
  startupReady: () => ipcRenderer.invoke('atlas:startup-ready'),
  checkUpdates: () => ipcRenderer.invoke('atlas:check-updates'),
  applyUpdate: () => ipcRenderer.invoke('atlas:apply-update'),
  refreshMods: () => ipcRenderer.invoke('atlas:refresh-mods'),
  changeMod: (id, source, project, action) => ipcRenderer.invoke('atlas:change-mod', id, source, project, action),
  modPage: id => ipcRenderer.invoke('atlas:mod-page', id),
  updateInstance: (id,patch) => ipcRenderer.invoke('atlas:update-instance', id,patch),
  supportGift: () => ipcRenderer.invoke('atlas:support-gift'),
  dismissSupport: () => ipcRenderer.invoke('atlas:dismiss-support'),
  startInstall: () => ipcRenderer.invoke('atlas:start-install'),
  cancelInstall: () => ipcRenderer.invoke('atlas:cancel-install'),
  chooseMinecraftInstall: () => ipcRenderer.invoke('atlas:choose-minecraft-install'),
  createInstance: (input) => ipcRenderer.invoke('atlas:create-instance', input),
  selectInstance: (id) => ipcRenderer.invoke('atlas:select-instance', id),
  deleteInstance: (id) => ipcRenderer.invoke('atlas:delete-instance', id),
  launch: (id) => ipcRenderer.invoke('atlas:launch', id),
  launchAnother: (id, windowName) => ipcRenderer.invoke('atlas:launch-another', id, windowName),
  stopGame: (sessionId) => ipcRenderer.invoke('atlas:stop-game', sessionId),
  restartGame: (sessionId) => ipcRenderer.invoke('atlas:restart-game', sessionId),
  openFolder: (kind, id) => ipcRenderer.invoke('atlas:open-folder', kind, id),
  chooseRuntime: () => ipcRenderer.invoke('atlas:choose-runtime'),
  chooseSource: () => ipcRenderer.invoke('atlas:choose-source'),
  saveSettings: (patch) => ipcRenderer.invoke('atlas:save-settings', patch),
  setInstanceMemory: (id, memoryMb) => ipcRenderer.invoke('atlas:set-instance-memory', id, memoryMb),
  addLocalAccount: name => ipcRenderer.invoke('atlas:add-local-account', name),
  selectAccount: id => ipcRenderer.invoke('atlas:select-account', id),
  removeAccount: id => ipcRenderer.invoke('atlas:remove-account', id),
  getSkins: () => ipcRenderer.invoke('atlas:get-skins'),
  skinCatalog: options => ipcRenderer.invoke('atlas:skin-catalog', options),
  skinPicture: id => ipcRenderer.invoke('atlas:skin-picture', id),
  skinPreview: id => ipcRenderer.invoke('atlas:skin-preview', id),
  wearSkin: (accountId, id) => ipcRenderer.invoke('atlas:wear-skin', accountId, id),
  skinSource: id => ipcRenderer.invoke('atlas:skin-source', id),
  importSkin: (name, bytes) => ipcRenderer.invoke('atlas:import-skin', name, bytes),
  applySkin: (accountId, id, model) => ipcRenderer.invoke('atlas:apply-skin', accountId, id, model),
  editSkin: (id, name) => ipcRenderer.invoke('atlas:edit-skin', id, name),
  startSignIn: () => ipcRenderer.invoke('atlas:start-signin'),
  cancelSignIn: () => ipcRenderer.invoke('atlas:cancel-signin'),
  openMicrosoft: () => ipcRenderer.invoke('atlas:open-microsoft'),
  refreshDiscord: () => ipcRenderer.invoke('atlas:refresh-discord'),
  setGameOptions: (id, patch) => ipcRenderer.invoke('atlas:set-game-options', id, patch),
  windowControl: (action) => ipcRenderer.invoke('atlas:window-control', action),
  onGameEvent: (callback) => {
    const listener = (_event, state) => callback(state);
    ipcRenderer.on('atlas:game-event', listener);
    return () => ipcRenderer.removeListener('atlas:game-event', listener);
  },
  onLogEvent: (callback) => {
    const listener = (_event, logSessions) => callback(logSessions);
    ipcRenderer.on('atlas:log-event', listener);
    return () => ipcRenderer.removeListener('atlas:log-event', listener);
  },
});
