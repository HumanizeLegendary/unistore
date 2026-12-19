'use strict';

const { contextBridge, ipcRenderer } = require('electron');

// Минимальный безопасный мост для кнопок окна и определения оконного режима.
contextBridge.exposeInMainWorld('unistore', {
  isElectron: true,
  platform: process.platform,
  minimize: () => ipcRenderer.send('window:minimize'),
  toggleMaximize: () => ipcRenderer.send('window:maximize'),
  close: () => ipcRenderer.send('window:close'),
  isMaximized: () => ipcRenderer.invoke('window:is-maximized'),
  onMaximizeChange: (callback) => {
    ipcRenderer.on('window:maximized', (_event, maximized) => {
      try {
        callback(Boolean(maximized));
      } catch (_) {
        /* ignore */
      }
    });
  },
});
