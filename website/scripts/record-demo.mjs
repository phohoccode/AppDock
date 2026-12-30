// Records crisp, lightweight Hero demo videos (Dark & Light) directly from the production `ui/`
// using headless Microsoft Edge CDP + timestamped screencast frames + ffmpeg (H.264, yuv420p, faststart).
import { execFileSync, spawn } from 'node:child_process';
import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT_DIR = path.resolve(__dirname, '..');
const REPO_ROOT = path.resolve(ROOT_DIR, '..');
const UI_DIST = path.join(REPO_ROOT, 'ui', 'dist');
const OUT_DIR = path.join(ROOT_DIR, 'public', 'media');
const PORT = 9231;

const CANDIDATE_BROWSERS = [
  process.env.APPDOCK_BROWSER,
  'C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe',
  'C:\\Program Files\\Microsoft\\Edge\\Application\\msedge.exe',
  'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe',
  '/usr/bin/chromium',
  '/usr/bin/google-chrome',
].filter(Boolean);
const EDGE_PATH = CANDIDATE_BROWSERS.find((p) => fs.existsSync(p));
if (!EDGE_PATH) throw new Error('No Chromium/Edge executable found. Set APPDOCK_BROWSER.');

const MIME = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'application/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.ico': 'image/x-icon',
  '.woff2': 'font/woff2',
};

function startStaticUiServer() {
  return new Promise((resolve) => {
    const srv = http.createServer((req, res) => {
      const urlPath = (req.url || '/').split('?')[0];
      let filePath = path.join(UI_DIST, urlPath === '/' ? 'index.html' : urlPath);
      if (!fs.existsSync(filePath) || fs.statSync(filePath).isDirectory()) {
        filePath = path.join(UI_DIST, 'index.html');
      }
      const ext = path.extname(filePath);
      res.writeHead(200, { 'Content-Type': MIME[ext] || 'application/octet-stream' });
      fs.createReadStream(filePath).pipe(res);
    });
    srv.listen(0, '127.0.0.1', () => {
      const addr = srv.address();
      resolve({ srv, url: `http://127.0.0.1:${addr.port}/` });
    });
  });
}

// Reuse the rich Tauri mock from capture-screenshots.mjs and extend it with execute_plan & apply_tame_packages
// so the live recording demonstrates the full smooth workflow (dry-run -> progress -> checkmark -> system -> recovery).
function buildDemoMockScript() {
  const src = fs.readFileSync(path.join(__dirname, 'capture-screenshots.mjs'), 'utf8');
  const startMarker = 'const TAURI_MOCK_SCRIPT = `';
  const endMarker = '\n`;\n\nasync function sleep';
  const s = src.indexOf(startMarker);
  const e = src.indexOf(endMarker);
  if (s < 0 || e < 0) throw new Error('Could not locate TAURI_MOCK_SCRIPT in capture-screenshots.mjs');
  let baseMock = src.slice(s + startMarker.length, e);
  const uiVer = JSON.parse(fs.readFileSync(path.join(REPO_ROOT, 'ui', 'package.json'), 'utf8')).version || '1.3.0';
  baseMock = baseMock.replaceAll('${UI_PKG_VERSION}', uiVer);

  const extraHandlers = `
      if (cmd === 'execute_plan') {
        setTimeout(() => {
          emitToPage('appdock://batch-progress', {
            opId: 'op-demo-live',
            stepIndex: 1,
            totalSteps: 2,
            completedSteps: 0,
            packageId: 'com.heytap.pictorial',
            friendlyName: 'Lock Screen Magazine',
            action: 'disable',
            succeeded: 0,
            failed: 0,
            preparingSnapshot: false,
          });
        }, 120);
        setTimeout(() => {
          emitToPage('appdock://batch-progress', {
            opId: 'op-demo-live',
            stepIndex: 2,
            totalSteps: 2,
            completedSteps: 1,
            packageId: 'com.facebook.system',
            friendlyName: 'Meta App Installer',
            action: 'disable',
            succeeded: 1,
            failed: 0,
            preparingSnapshot: false,
          });
        }, 620);
        setTimeout(() => {
          emitToPage('appdock://batch-finished', {
            opId: 'op-demo-live',
            status: 'completed',
            total: 2,
            succeeded: 2,
            failed: 0,
            completedItems: [
              { packageId: 'com.heytap.pictorial', friendlyName: 'Lock Screen Magazine', action: 'disable' },
              { packageId: 'com.facebook.system', friendlyName: 'Meta App Installer', action: 'disable' },
            ],
            failures: [],
          });
        }, 1150);
        return;
      }
      if (cmd === 'apply_tame_packages') {
        emitToPage('appdock://notice', {
          level: 'success',
          en: 'Applied Balanced activity limit to 1 app.',
          vi: 'Đã áp dụng Giới hạn hoạt động (Vừa) cho 1 ứng dụng.',
        });
        return { succeeded: 1, failed: 0 };
      }
`;

  baseMock = baseMock.replace("if (cmd === 'build_dry_run') {", extraHandlers + "\n      if (cmd === 'build_dry_run') {");
  return baseMock;
}

// Smooth synthetic pointer overlay so viewers can clearly follow every action
const CURSOR_OVERLAY_SCRIPT = `
(() => {
  const ensureCursor = () => {
    if (document.getElementById('appdock-demo-cursor')) return;
    const style = document.createElement('style');
    style.textContent = \`
      #appdock-demo-cursor {
        position: fixed;
        top: 0;
        left: 0;
        width: 22px;
        height: 22px;
        pointer-events: none;
        z-index: 2147483647;
        transform: translate3d(520px, 320px, 0);
        transition: transform 520ms cubic-bezier(0.22, 1, 0.36, 1), opacity 220ms ease;
        filter: drop-shadow(0 2px 4px rgba(0,0,0,0.42));
      }
      .appdock-demo-ripple {
        position: fixed;
        width: 30px;
        height: 30px;
        margin-left: -15px;
        margin-top: -15px;
        border-radius: 9999px;
        border: 2.5px solid #2563eb;
        background: rgba(37, 99, 235, 0.22);
        pointer-events: none;
        z-index: 2147483646;
        transform: scale(0.3);
        opacity: 0.95;
        animation: appdockDemoRipple 460ms cubic-bezier(0.22, 1, 0.36, 1) forwards;
      }
      @keyframes appdockDemoRipple {
        to { transform: scale(1.7); opacity: 0; }
      }
    \`;
    document.head.appendChild(style);
    const el = document.createElement('div');
    el.id = 'appdock-demo-cursor';
    el.innerHTML = '<svg width="22" height="22" viewBox="0 0 24 24" fill="none"><path d="M5 3l14 9-6.2 1.6L10.2 20 5 3z" fill="#ffffff" stroke="#0f172a" stroke-width="1.6" stroke-linejoin="round"/></svg>';
    document.body.appendChild(el);
  };

  window.__demoMoveAndClick = async (needle, exactTextOnly = false) => {
    ensureCursor();
    const n = needle.toLowerCase();
    const btns = [...document.querySelectorAll('button')].filter((b) => {
      const r = b.getBoundingClientRect();
      return r.width > 4 && r.height > 4 && !b.disabled;
    });
    let hit = btns.find((b) => (b.textContent || '').trim().toLowerCase() === n);
    if (!hit && !exactTextOnly) {
      hit = btns.find((b) => {
        const al = (b.getAttribute('aria-label') || '').toLowerCase();
        const ti = (b.getAttribute('title') || '').toLowerCase();
        const tx = (b.textContent || '').trim().toLowerCase();
        return al.includes(n) || ti.includes(n) || tx.includes(n);
      });
    }
    if (!hit) return false;
    const rect = hit.getBoundingClientRect();
    const x = Math.round(rect.left + rect.width / 2);
    const y = Math.round(rect.top + rect.height / 2);
    const cursor = document.getElementById('appdock-demo-cursor');
    if (cursor) {
      cursor.style.transform = \`translate3d(\${x}px, \${y}px, 0)\`;
    }
    await new Promise((r) => setTimeout(r, 560));
    const ripple = document.createElement('div');
    ripple.className = 'appdock-demo-ripple';
    ripple.style.left = x + 'px';
    ripple.style.top = y + 'px';
    document.body.appendChild(ripple);
    setTimeout(() => ripple.remove(), 500);
    hit.click();
    return true;
  };
})();
`;

async function sleep(ms) {
  return new Promise((r) => setTimeout(r, ms));
}

async function waitForEndpoint(url, timeoutMs = 15000) {
  const start = Date.now();
  while (Date.now() - start < timeoutMs) {
    try {
      const res = await fetch(url);
      if (res.ok) return await res.json();
    } catch {}
    await sleep(250);
  }
  throw new Error('Timed out waiting for ' + url);
}

class CdpClient {
  constructor(wsUrl) {
    this.ws = new WebSocket(wsUrl);
    this.id = 1;
    this.pending = new Map();
    this.handlers = new Map();
    this.ready = new Promise((resolve, reject) => {
      this.ws.addEventListener('open', resolve, { once: true });
      this.ws.addEventListener('error', reject, { once: true });
    });
    this.ws.addEventListener('message', (ev) => {
      const msg = JSON.parse(ev.data.toString());
      if (msg.id && this.pending.has(msg.id)) {
        const { resolve, reject } = this.pending.get(msg.id);
        this.pending.delete(msg.id);
        if (msg.error) reject(new Error(msg.error.message));
        else resolve(msg.result);
      } else if (msg.method && this.handlers.has(msg.method)) {
        for (const fn of this.handlers.get(msg.method)) fn(msg.params);
      }
    });
  }
  on(method, fn) {
    const arr = this.handlers.get(method) || [];
    arr.push(fn);
    this.handlers.set(method, arr);
  }
  async send(method, params = {}) {
    await this.ready;
    const id = this.id++;
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject });
      this.ws.send(JSON.stringify({ id, method, params }));
    });
  }
  close() {
    this.ws.close();
  }
}

async function recordTheme(uiUrl, theme, demoMockScript) {
  const userDataDir = path.join(process.env.TEMP || 'C:\\Temp', `appdock-cdp-rec-${theme}-${Date.now()}`);
  const framesDir = path.join(process.env.TEMP || 'C:\\Temp', `appdock-frames-${theme}-${Date.now()}`);
  fs.mkdirSync(framesDir, { recursive: true });
  fs.mkdirSync(OUT_DIR, { recursive: true });

  const edge = spawn(
    EDGE_PATH,
    [
      '--headless=new',
      '--disable-gpu',
      '--no-first-run',
      '--no-default-browser-check',
      `--remote-debugging-port=${PORT}`,
      `--user-data-dir=${userDataDir}`,
      '--window-size=1280,800',
      'about:blank',
    ],
    { stdio: 'ignore' },
  );

  try {
    const targets = await waitForEndpoint(`http://127.0.0.1:${PORT}/json/list`);
    const pageTarget = targets.find((t) => t.type === 'page');
    const cdp = new CdpClient(pageTarget.webSocketDebuggerUrl);

    await cdp.send('Page.enable');
    await cdp.send('Runtime.enable');
    await cdp.send('Emulation.setDeviceMetricsOverride', {
      width: 1080,
      height: 675,
      deviceScaleFactor: 1.5,
      mobile: false,
    });
    await cdp.send('Page.addScriptToEvaluateOnNewDocument', {
      source:
        demoMockScript +
        '\n' +
        CURSOR_OVERLAY_SCRIPT +
        `\nlocalStorage.setItem('appdock.ui.prefs.v2', JSON.stringify({ lang: 'en', theme: ${JSON.stringify(theme)}, fontScale: 'normal', reducedEffects: false, sidebarCollapsed: false, inspectorOpen: true, inspectorWidth: 324, includeCommunitySafeToClean: false }));`,
    });

    await cdp.send('Page.navigate', { url: uiUrl });
    await sleep(1600);

    const frames = [];
    let frameIndex = 0;
    let recording = true;

    cdp.on('Page.screencastFrame', async (params) => {
      if (!recording) return;
      const idx = frameIndex++;
      const file = path.join(framesDir, `f_${String(idx).padStart(5, '0')}.png`);
      fs.writeFileSync(file, Buffer.from(params.data, 'base64'));
      frames.push({
        file,
        ts: typeof params.metadata?.timestamp === 'number' ? params.metadata.timestamp : Date.now() / 1000,
      });
      try {
        await cdp.send('Page.screencastFrameAck', { sessionId: params.sessionId });
      } catch {}
    });

    await cdp.send('Page.startScreencast', {
      format: 'png',
      maxWidth: 1620,
      maxHeight: 1012,
      everyNthFrame: 1,
    });

    // Capture a clean opening beat on Apps workspace
    const runAction = async (needle, exact = false, pauseAfterMs = 900) => {
      await cdp.send('Runtime.evaluate', {
        expression: `window.__demoMoveAndClick(${JSON.stringify(needle)}, ${exact})`,
        awaitPromise: true,
      });
      await sleep(pauseAfterMs);
    };

    await sleep(900);
    // 1. Filter Safe to Clean
    await runAction('safe to clean', false, 950);
    // 2. Click Disable -> Review Changes safety gate slides in smoothly
    await runAction('disable', true, 1450);
    // 3. Apply Changes -> animated progress + SuccessCheckmark
    await runAction('apply changes', false, 2000);
    // 4. Dismiss completion dialog
    await runAction('done', true, 650);
    // 5. Switch to System -> Speed & RAM scan
    await runAction('system', false, 650);
    await runAction('speed & ram', false, 400);
    await runAction('diagnose phone', true, 1250);
    // 6. Switch to Pop-up Ad Finder -> Scan Now
    await runAction('pop-up ad', false, 550);
    await runAction('scan now', true, 1200);
    // 7. Open Recovery & Undo
    await runAction('recovery', false, 1500);

    recording = false;
    await cdp.send('Page.stopScreencast');
    cdp.close();

    if (frames.length < 5) {
      throw new Error(`Too few frames captured for ${theme}: ${frames.length}`);
    }

    // Build exact real-time ffconcat playlist from screencast timestamps
    const concatPath = path.join(framesDir, 'frames.txt');
    const lines = ['ffconcat version 1.0'];
    for (let i = 0; i < frames.length; i++) {
      const f = frames[i];
      const next = frames[i + 1];
      let dur = next ? next.ts - f.ts : 0.7;
      dur = Math.max(0.016, Math.min(2.5, dur));
      lines.push(`file '${f.file.replace(/\\/g, '/')}'`);
      lines.push(`duration ${dur.toFixed(4)}`);
    }
    lines.push(`file '${frames[frames.length - 1].file.replace(/\\/g, '/')}'`);
    fs.writeFileSync(concatPath, lines.join('\n'), 'utf8');

    const outMp4 = path.join(OUT_DIR, `hero-demo-${theme}.mp4`);
    execFileSync(
      'ffmpeg',
      [
        '-y',
        '-f',
        'concat',
        '-safe',
        '0',
        '-i',
        concatPath,
        '-vf',
        'scale=1280:800:flags=lanczos,fps=30,format=yuv420p',
        '-c:v',
        'libx264',
        '-preset',
        'slow',
        '-crf',
        '24',
        '-movflags',
        '+faststart',
        '-an',
        outMp4,
      ],
      { stdio: 'pipe' },
    );

    const sizeKb = (fs.statSync(outMp4).size / 1024).toFixed(1);
    console.log(`Recorded ${path.basename(outMp4)} (${frames.length} raw frames -> ${sizeKb} KB)`);
  } finally {
    edge.kill();
    try { fs.rmSync(userDataDir, { recursive: true, force: true }); } catch {}
    try { fs.rmSync(framesDir, { recursive: true, force: true }); } catch {}
  }
}

async function main() {
  const { srv, url: uiUrl } = await startStaticUiServer();
  const demoMockScript = buildDemoMockScript();
  try {
    await recordTheme(uiUrl, 'dark', demoMockScript);
    await recordTheme(uiUrl, 'light', demoMockScript);
  } finally {
    srv.close();
  }
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
