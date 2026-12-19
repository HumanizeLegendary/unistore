'use strict';

const { app, BrowserWindow, Menu, dialog, ipcMain, nativeTheme, shell } = require('electron');
const { spawn, spawnSync } = require('node:child_process');
const fs = require('node:fs');
const http = require('node:http');
const net = require('node:net');
const path = require('node:path');

const APP_ID = 'io.github.HumanizeLegendary.UniStore';
// В установленном пакете/Flatpak корень задаётся через UNISTORE_ROOT.
const ROOT = process.env.UNISTORE_ROOT
  ? path.resolve(process.env.UNISTORE_ROOT)
  : path.resolve(__dirname, '..');
const BACKEND_BIN = process.env.UNISTORE_BACKEND_BIN
  ? path.resolve(process.env.UNISTORE_BACKEND_BIN)
  : path.join(ROOT, 'target', 'release', 'unistore');
const APP_ICON = [
  path.join(ROOT, 'assets', 'unistore-512.png'),
  `/usr/share/icons/hicolor/512x512/apps/${APP_ID}.png`,
  `/app/share/icons/hicolor/512x512/apps/${APP_ID}.png`,
].find((candidate) => fs.existsSync(candidate)) || path.join(ROOT, 'assets', 'unistore-512.png');

app.setName('UniStore');
// Связываем окно с установленным .desktop-файлом и иконкой в панели задач.
if (!process.env.CHROME_DESKTOP) {
  process.env.CHROME_DESKTOP = process.env.UNISTORE_ROOT
    ? `${APP_ID}.desktop`
    : 'unistore.desktop';
}
app.commandLine.appendSwitch('class', 'UniStore');

let mainWindow = null;
let backend = null;
let backendLog = [];
let backendExit = null;
let quitting = false;

function logChunk(chunk) {
  backendLog.push(chunk.toString());
  if (backendLog.length > 200) backendLog.splice(0, backendLog.length - 200);
}

function showError(message) {
  try {
    dialog.showErrorBox('UniStore', message);
  } catch (_) {
    console.error(message);
  }
}

/** Проверяет, что бинарник Rust-сервера существует; при необходимости собирает его. */
function ensureBackendBinary() {
  if (fs.existsSync(BACKEND_BIN)) return null;
  // В установленном пакете собирать нечего: cargo может отсутствовать.
  if (process.env.UNISTORE_ROOT || !fs.existsSync(path.join(ROOT, 'Cargo.toml'))) {
    return `Не найден исполняемый файл серверной части UniStore:\n${BACKEND_BIN}`;
  }
  const res = spawnSync('cargo', ['build', '--release'], {
    cwd: ROOT,
    encoding: 'utf8',
    env: process.env,
  });
  if (res.error) {
    return `Не удалось запустить cargo для сборки серверной части UniStore:\n${res.error.message}`;
  }
  if (res.status !== 0) {
    const tail = ((res.stderr || '') + (res.stdout || '')).slice(-1600);
    return `Не удалось собрать серверную часть UniStore (код ${res.status}).\n\n${tail}`;
  }
  if (!fs.existsSync(BACKEND_BIN)) {
    return 'Сборка завершилась, но бинарник target/release/unistore не найден.';
  }
  return null;
}

/** Ищет свободный локальный порт, начиная с 8765. */
function findFreePort(startPort = 8765) {
  return new Promise((resolve, reject) => {
    const tryPort = (port) => {
      const srv = net.createServer();
      srv.unref();
      srv.once('error', (err) => {
        if (err && err.code === 'EADDRINUSE' && port < startPort + 200) {
          tryPort(port + 1);
        } else {
          reject(new Error(`Не удалось подобрать свободный порт: ${err.message}`));
        }
      });
      srv.once('listening', () => {
        const { port: actual } = srv.address();
        srv.close(() => resolve(actual));
      });
      srv.listen(port, '127.0.0.1');
    };
    tryPort(startPort);
  });
}

function checkHealth(port) {
  return new Promise((resolve) => {
    const req = http.get(
      { host: '127.0.0.1', port, path: '/api/health', timeout: 800 },
      (res) => {
        res.resume();
        resolve(res.statusCode === 200);
      }
    );
    req.on('timeout', () => {
      req.destroy();
      resolve(false);
    });
    req.on('error', () => resolve(false));
  });
}

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

async function waitForHealth(port, timeoutMs = 20000) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    if (backendExit) {
      throw new Error(
        `Сервер завершился до готовности (код ${backendExit.code ?? '—'}, сигнал ${backendExit.signal ?? '—'}).`
      );
    }
    if (await checkHealth(port)) return;
    await sleep(120);
  }
  throw new Error(`Сервер не ответил на порту ${port} за ${Math.round(timeoutMs / 1000)} с.`);
}

async function startBackend() {
  // Позволяет запускать Electron поверх уже работающего сервера (удобно для отладки).
  if (process.env.UNISTORE_BACKEND_URL) {
    const url = new URL(process.env.UNISTORE_BACKEND_URL);
    const port = Number(url.port || (url.protocol === 'https:' ? 443 : 80));
    await waitForHealth(port, 8000);
    return { port, external: true };
  }

  const port = await findFreePort(8765);
  backendLog = [];
  backendExit = null;
  const child = spawn(BACKEND_BIN, [], {
    cwd: ROOT,
    env: {
      ...process.env,
      UNISTORE_PORT: String(port),
      UNISTORE_NO_OPEN: '1',
    },
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  backend = child;
  child.stdout.on('data', logChunk);
  child.stderr.on('data', logChunk);
  child.on('exit', (code, signal) => {
    backendExit = { code, signal };
    if (backend === child) backend = null;
  });
  try {
    await waitForHealth(port);
  } catch (err) {
    const log = backendLog.join('').trim().slice(-1500);
    stopBackend();
    throw new Error(err.message + (log ? `\n\nЖурнал сервера:\n${log}` : ''));
  }
  return { port, external: false };
}

function stopBackend() {
  const child = backend;
  backend = null;
  if (!child || child.exitCode !== null) return;
  try {
    child.kill('SIGTERM');
  } catch (_) {
    /* ignore */
  }
  const timer = setTimeout(() => {
    try {
      if (child.exitCode === null) child.kill('SIGKILL');
    } catch (_) {
      /* ignore */
    }
  }, 1500);
  if (typeof timer.unref === 'function') timer.unref();
}

function createWindow(port) {
  const dark = nativeTheme.shouldUseDarkColors;
  mainWindow = new BrowserWindow({
    width: 1320,
    height: 860,
    minWidth: 780,
    minHeight: 560,
    show: false,
    frame: false,
    title: 'UniStore',
    icon: APP_ICON,
    backgroundColor: dark ? '#1e1e1e' : '#fafafa',
    webPreferences: {
      preload: path.join(__dirname, 'preload.js'),
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: true,
      spellcheck: false,
    },
  });

  const win = mainWindow;
  const origin = `http://127.0.0.1:${port}`;
  win.setMenuBarVisibility(false);
  win.once('ready-to-show', () => {
    if (mainWindow === win) win.show();
  });
  win.on('closed', () => {
    if (mainWindow === win) mainWindow = null;
  });

  const sendMaximized = () => {
    if (!win.isDestroyed()) win.webContents.send('window:maximized', win.isMaximized());
  };
  win.on('maximize', sendMaximized);
  win.on('unmaximize', sendMaximized);
  win.on('enter-full-screen', sendMaximized);
  win.on('leave-full-screen', sendMaximized);

  // Внешние ссылки открываем в системном браузере, а не внутри окна магазина.
  win.webContents.setWindowOpenHandler(({ url }) => {
    if (/^https?:\/\//i.test(url)) shell.openExternal(url);
    return { action: 'deny' };
  });
  win.webContents.on('will-navigate', (event, url) => {
    if (url.startsWith(origin)) return;
    event.preventDefault();
    if (/^https?:\/\//i.test(url)) shell.openExternal(url);
  });

  win.loadURL(`${origin}/`);
  return win;
}

function registerIpc() {
  const windowOf = (event) => BrowserWindow.fromWebContents(event.sender) || null;

  ipcMain.on('window:minimize', (event) => {
    const win = windowOf(event);
    if (win) win.minimize();
  });
  ipcMain.on('window:maximize', (event) => {
    const win = windowOf(event);
    if (!win) return;
    if (win.isMaximized()) win.unmaximize();
    else win.maximize();
  });
  ipcMain.on('window:close', (event) => {
    const win = windowOf(event);
    if (win) win.close();
  });
  ipcMain.handle('window:is-maximized', (event) => {
    const win = windowOf(event);
    return win ? win.isMaximized() : false;
  });
}

async function bootstrap() {
  Menu.setApplicationMenu(null);
  registerIpc();

  const buildError = ensureBackendBinary();
  if (buildError) {
    showError(buildError);
    app.quit();
    return;
  }

  let server;
  try {
    server = await startBackend();
  } catch (err) {
    showError(`Не удалось запустить UniStore.\n\n${err.message}`);
    app.quit();
    return;
  }

  nativeTheme.on('updated', () => {
    if (mainWindow && !mainWindow.isDestroyed()) {
      mainWindow.setBackgroundColor(nativeTheme.shouldUseDarkColors ? '#1e1e1e' : '#fafafa');
    }
  });

  createWindow(server.port);
}

const gotLock = app.requestSingleInstanceLock();
if (!gotLock) {
  app.quit();
} else {
  app.on('second-instance', () => {
    if (!mainWindow) return;
    if (mainWindow.isMinimized()) mainWindow.restore();
    mainWindow.show();
    mainWindow.focus();
  });

  app.whenReady().then(bootstrap).catch((err) => {
    showError(`Непредвиденная ошибка запуска UniStore:\n${err && err.stack ? err.stack : err}`);
    app.quit();
  });
}

app.on('before-quit', () => {
  quitting = true;
  stopBackend();
});

app.on('will-quit', () => {
  stopBackend();
});

// Корректно завершаем серверную часть при SIGTERM/SIGINT (выход из сессии, kill из терминала).
for (const sig of ['SIGTERM', 'SIGINT', 'SIGHUP']) {
  process.on(sig, () => {
    if (quitting) return;
    app.quit();
  });
}

app.on('window-all-closed', () => {
  app.quit();
});

process.on('exit', () => {
  if (backend && backend.exitCode === null) {
    try {
      backend.kill('SIGKILL');
    } catch (_) {
      /* ignore */
    }
  }
});

process.on('uncaughtException', (err) => {
  if (!quitting) showError(`Ошибка UniStore:\n${err && err.stack ? err.stack : err}`);
  app.quit();
});
