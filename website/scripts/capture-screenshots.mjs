// Scratch helper to capture ultra-crisp 2x screenshots from the unmodified production `ui/`
// via headless Microsoft Edge CDP without modifying a single byte of `ui/` or `crates/`.
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT_DIR = path.resolve(__dirname, '..');
const REPO_ROOT = path.resolve(ROOT_DIR, '..');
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
const UI_PKG_VERSION = (() => {
  try {
    return JSON.parse(fs.readFileSync(path.join(REPO_ROOT, 'ui', 'package.json'), 'utf8')).version || '1.0.0';
  } catch {
    return '1.0.0';
  }
})();
const UI_DIST = path.join(REPO_ROOT, 'ui', 'dist');
const OUT_DIR = path.join(ROOT_DIR, 'src', 'assets', 'screenshots');
const PORT = 9229;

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

fs.mkdirSync(OUT_DIR, { recursive: true });

// Mock Tauri v2 internals injected before page scripts run so unmodified `ui/` boots cleanly
// with realistic OPPO Reno6 5G data, zero invoke errors, and crisp v${UI_PKG_VERSION} layout.
const TAURI_MOCK_SCRIPT = `
(() => {
  const callbacks = new Map();
  let cbId = 1;
  const eventListeners = new Map();

  const emitToPage = (eventName, payload) => {
    const ids = eventListeners.get(eventName) || [];
    for (const id of ids) {
      const fn = callbacks.get(id);
      if (fn) {
        try { fn({ event: eventName, id, payload }); } catch {}
      }
    }
  };

  const ROWS = [
    {
      packageId: 'android',
      friendlyName: 'Android System',
      origin: 'system',
      state: 'enabled',
      hasLauncher: false,
      baseApkPath: '/system/framework/framework-res.apk',
      tier: 'unsafe',
      confidence: 'enforcedSafety',
      sourceKind: 'hardBlocklist',
      safetyLocked: true,
      lockReason: 'Core Android Framework (framework-res); disabling causes immediate bootloop.',
      summaryEn: 'Core Android OS framework. Permanently locked by AppDock Safety Engine.',
      summaryVi: 'Khung hệ thống Android cốt lõi. Luôn được khóa bởi AppDock Safety Engine.',
      summaryUrls: [],
      impactEn: 'Modifying this package is impossible in any mode.',
      impactVi: 'Không thể vô hiệu hóa hoặc gỡ bỏ ở mọi chế độ.',
      neededBy: [],
      sourceLabelEn: 'AppDock Safety Engine (Hard Blocklist)',
      sourceLabelVi: 'AppDock Safety Engine (Danh sách chặn cứng)',
      conflicts: [],
    },
    {
      packageId: 'com.google.android.webview',
      friendlyName: 'Android System WebView',
      origin: 'updatedSystem',
      state: 'enabled',
      hasLauncher: false,
      baseApkPath: '/product/app/WebViewGoogle/WebViewGoogle.apk',
      tier: 'unsafe',
      confidence: 'enforcedSafety',
      sourceKind: 'dynamicProtection',
      safetyLocked: true,
      lockReason: 'Locked by Dynamic Protection: active system WebView provider.',
      summaryEn: 'Active system WebView rendering engine dynamically locked while in use.',
      summaryVi: 'Nhà cung cấp WebView hệ thống đang hoạt động.',
      summaryUrls: [],
      impactEn: 'Dynamically protected by live probe so apps cannot crash.',
      impactVi: 'Được bảo vệ động trực tiếp.',
      neededBy: [],
      sourceLabelEn: 'AppDock Safety Engine (Live Dynamic Protection)',
      sourceLabelVi: 'AppDock Safety Engine (Bảo vệ động trực tiếp)',
      conflicts: [],
    },
    {
      packageId: 'com.heytap.pictorial',
      friendlyName: 'Lock Screen Magazine',
      origin: 'system',
      state: 'enabled',
      hasLauncher: false,
      baseApkPath: '/my_heytap/app/Pictorial/Pictorial.apk',
      tier: 'recommended',
      confidence: 'high',
      sourceKind: 'appDockCatalog',
      safetyLocked: false,
      lockReason: null,
      summaryEn: 'Lockscreen Magazine / wallpaper carousel promotional service (HeyTap Pictorial).',
      summaryVi: 'Dịch vụ tạp chí màn hình khóa và quảng cáo hình nền (HeyTap Pictorial).',
      summaryUrls: [],
      impactEn: 'Safe to disable; standard static wallpapers continue working normally and lockscreen recommendations stop.',
      impactVi: 'An toàn để tắt; hình nền tĩnh hoạt động bình thường và ngừng gợi ý màn hình khóa.',
      neededBy: [],
      sourceLabelEn: 'appdock-cleanroom-baseline (Apache-2.0, OEM/SDK rule)',
      sourceLabelVi: 'appdock-cleanroom-baseline (Apache-2.0, luật OEM/SDK)',
      conflicts: [],
    },
    {
      packageId: 'com.heytap.market',
      friendlyName: 'App Market',
      origin: 'updatedSystem',
      state: 'enabled',
      hasLauncher: true,
      baseApkPath: '/my_heytap/app/Market/Market.apk',
      tier: 'recommended',
      confidence: 'high',
      sourceKind: 'appDockCatalog',
      safetyLocked: false,
      lockReason: null,
      summaryEn: 'OPPO / Realme / OnePlus OEM App Market (HeyTap store).',
      summaryVi: 'Kho ứng dụng App Market (HeyTap) của OPPO/Realme.',
      summaryUrls: [],
      impactEn: 'Safe to disable if you use Google Play Store instead; stops OEM store recommendations.',
      impactVi: 'An toàn để tắt nếu dùng Play Store; giảm thông báo quảng cáo từ App Market.',
      neededBy: [],
      sourceLabelEn: 'appdock-cleanroom-baseline (Apache-2.0, OEM/SDK rule)',
      sourceLabelVi: 'appdock-cleanroom-baseline (Apache-2.0, luật OEM/SDK)',
      conflicts: [],
    },
    {
      packageId: 'com.facebook.system',
      friendlyName: 'Meta App Installer',
      origin: 'system',
      state: 'enabled',
      hasLauncher: false,
      baseApkPath: '/system_ext/priv-app/FacebookInstaller/base.apk',
      tier: 'recommended',
      confidence: 'verified',
      sourceKind: 'appDockCatalog',
      safetyLocked: false,
      lockReason: null,
      summaryEn: 'Preinstalled Meta background installer stub.',
      summaryVi: 'Trình cài đặt nền cài sẵn của Meta.',
      summaryUrls: [],
      impactEn: 'Safe to disable; Facebook and Instagram still update normally via Google Play.',
      impactVi: 'An toàn để tắt; Facebook và Instagram vẫn cập nhật bình thường qua Play Store.',
      neededBy: [],
      sourceLabelEn: 'appdock-cleanroom-baseline (Apache-2.0)',
      sourceLabelVi: 'appdock-cleanroom-baseline (Apache-2.0)',
      conflicts: [],
    },
    {
      packageId: 'com.facebook.appmanager',
      friendlyName: 'Meta App Manager',
      origin: 'system',
      state: 'enabled',
      hasLauncher: false,
      baseApkPath: '/system_ext/app/FacebookAppManager/base.apk',
      tier: 'recommended',
      confidence: 'verified',
      sourceKind: 'appDockCatalog',
      safetyLocked: false,
      lockReason: null,
      summaryEn: 'Background update service for preinstalled Meta apps.',
      summaryVi: 'Dịch vụ cập nhật nền cho ứng dụng Meta cài sẵn.',
      summaryUrls: [],
      impactEn: 'Safe to disable without affecting user-installed Meta apps.',
      impactVi: 'An toàn để tắt mà không ảnh hưởng ứng dụng Meta.',
      neededBy: [],
      sourceLabelEn: 'appdock-cleanroom-baseline (Apache-2.0)',
      sourceLabelVi: 'appdock-cleanroom-baseline (Apache-2.0)',
      conflicts: [],
    },
    {
      packageId: 'com.oplus.crashbox',
      friendlyName: 'CrashBox',
      origin: 'system',
      state: 'enabled',
      hasLauncher: false,
      baseApkPath: '/system_ext/priv-app/CrashBox/CrashBox.apk',
      tier: 'recommended',
      confidence: 'high',
      sourceKind: 'appDockCatalog',
      safetyLocked: false,
      lockReason: null,
      summaryEn: 'OPlus crash diagnostic log collector.',
      summaryVi: 'Dịch vụ thu thập nhật ký lỗi OPlus CrashBox.',
      summaryUrls: [],
      impactEn: 'Stops OEM crash log collection; does not affect normal app operation.',
      impactVi: 'Tắt thu thập nhật ký lỗi của hãng; không ảnh hưởng sử dụng bình thường.',
      neededBy: [],
      sourceLabelEn: 'appdock-cleanroom-baseline (Apache-2.0)',
      sourceLabelVi: 'appdock-cleanroom-baseline (Apache-2.0)',
      conflicts: [],
    },
    {
      packageId: 'com.oplus.statistics.rom',
      friendlyName: 'User Experience Program',
      origin: 'system',
      state: 'enabled',
      hasLauncher: false,
      baseApkPath: '/system_ext/priv-app/DCS/DCS.apk',
      tier: 'recommended',
      confidence: 'high',
      sourceKind: 'appDockCatalog',
      safetyLocked: false,
      lockReason: null,
      summaryEn: 'OPlus / OPPO ROM usage analytics and telemetry service.',
      summaryVi: 'Dịch vụ thu thập thống kê sử dụng ROM OPlus/OPPO.',
      summaryUrls: [],
      impactEn: 'Stops OEM analytics reporting with zero impact on core apps.',
      impactVi: 'Ngừng gửi thống kê sử dụng của hãng.',
      neededBy: [],
      sourceLabelEn: 'appdock-cleanroom-baseline (Apache-2.0)',
      sourceLabelVi: 'appdock-cleanroom-baseline (Apache-2.0)',
      conflicts: [],
    },
    {
      packageId: 'com.nearme.gamecenter',
      friendlyName: 'Game Center',
      origin: 'updatedSystem',
      state: 'uninstalledForUser',
      hasLauncher: true,
      baseApkPath: '/my_heytap/app/GameCenter/GameCenter.apk',
      tier: 'recommended',
      confidence: 'high',
      sourceKind: 'appDockCatalog',
      safetyLocked: false,
      lockReason: null,
      summaryEn: 'OEM promotional game store and recommendation hub.',
      summaryVi: 'Kho trò chơi quảng bá cài sẵn của hãng.',
      summaryUrls: [],
      impactEn: 'Removed for current profile; restorable anytime via Recovery.',
      impactVi: 'Đã gỡ cho hồ sơ hiện tại; có thể khôi phục bất cứ lúc nào.',
      neededBy: [],
      sourceLabelEn: 'appdock-cleanroom-baseline (Apache-2.0)',
      sourceLabelVi: 'appdock-cleanroom-baseline (Apache-2.0)',
      conflicts: [],
    },
    {
      packageId: 'com.heytap.quickgame',
      friendlyName: 'Instant Games',
      origin: 'system',
      state: 'uninstalledForUser',
      hasLauncher: false,
      baseApkPath: '/my_heytap/app/QuickGame/QuickGame.apk',
      tier: 'recommended',
      confidence: 'high',
      sourceKind: 'appDockCatalog',
      safetyLocked: false,
      lockReason: null,
      summaryEn: 'Instant mini-game launcher preload.',
      summaryVi: 'Trình chạy mini-game cài sẵn.',
      summaryUrls: [],
      impactEn: 'Restorable anytime in Recovery & Undo.',
      impactVi: 'Có thể khôi phục lại trong Khôi phục & Hoàn tác.',
      neededBy: [],
      sourceLabelEn: 'appdock-cleanroom-baseline (Apache-2.0)',
      sourceLabelVi: 'appdock-cleanroom-baseline (Apache-2.0)',
      conflicts: [],
    },
    {
      packageId: 'com.debug.loggerui',
      friendlyName: 'DebugLoggerUI',
      origin: 'system',
      state: 'enabled',
      hasLauncher: false,
      baseApkPath: '/system_ext/app/DebugLoggerUI/DebugLoggerUI.apk',
      tier: 'recommended',
      confidence: 'community',
      sourceKind: 'externalUadNg',
      safetyLocked: false,
      lockReason: null,
      summaryEn: 'System graphics & network debug logger (UAD-NG community entry).',
      summaryVi: 'Công cụ ghi log đồ họa & mạng (gợi ý cộng đồng UAD-NG).',
      summaryUrls: [],
      impactEn: 'Community recommendation (category: Misc). Separated from Safe to Clean by default.',
      impactVi: 'Khuyến nghị cộng đồng. Được tách riêng khỏi Nên dọn theo mặc định.',
      neededBy: [],
      sourceLabelEn: 'UAD-NG (GPL-3.0, user-imported)',
      sourceLabelVi: 'UAD-NG (GPL-3.0, người dùng nạp)',
      conflicts: [],
    },
    {
      packageId: 'com.android.chrome',
      friendlyName: 'Google Chrome',
      origin: 'updatedSystem',
      state: 'enabled',
      hasLauncher: true,
      baseApkPath: '/data/app/com.android.chrome/base.apk',
      tier: 'optional',
      confidence: 'verified',
      sourceKind: 'appDockCatalog',
      safetyLocked: false,
      lockReason: null,
      summaryEn: 'Google Chrome web browser.',
      summaryVi: 'Trình duyệt web Google Chrome.',
      summaryUrls: [],
      impactEn: 'Safe to disable if you use another default browser (WebView is separate on Android 10+).',
      impactVi: 'An toàn để tắt nếu dùng trình duyệt khác.',
      neededBy: [],
      sourceLabelEn: 'appdock-cleanroom-baseline (Apache-2.0)',
      sourceLabelVi: 'appdock-cleanroom-baseline (Apache-2.0)',
      conflicts: [],
    },
    {
      packageId: 'com.google.android.youtube',
      friendlyName: 'YouTube',
      origin: 'updatedSystem',
      state: 'enabled',
      hasLauncher: true,
      baseApkPath: '/data/app/com.google.android.youtube/base.apk',
      tier: 'optional',
      confidence: 'verified',
      sourceKind: 'appDockCatalog',
      safetyLocked: false,
      lockReason: null,
      summaryEn: 'Official YouTube video player.',
      summaryVi: 'Ứng dụng xem video YouTube.',
      summaryUrls: [],
      impactEn: 'Optional user-facing media app.',
      impactVi: 'Ứng dụng giải trí tùy chọn.',
      neededBy: [],
      sourceLabelEn: 'appdock-cleanroom-baseline (Apache-2.0)',
      sourceLabelVi: 'appdock-cleanroom-baseline (Apache-2.0)',
      conflicts: [],
    },
    {
      packageId: 'com.coloros.weather2',
      friendlyName: 'Weather',
      origin: 'system',
      state: 'enabled',
      hasLauncher: true,
      baseApkPath: '/my_product/app/Weather/Weather.apk',
      tier: 'optional',
      confidence: 'high',
      sourceKind: 'appDockCatalog',
      safetyLocked: false,
      lockReason: null,
      summaryEn: 'ColorOS built-in weather app and clock widget source.',
      summaryVi: 'Ứng dụng Thời tiết mặc định trên ColorOS.',
      summaryUrls: [],
      impactEn: 'Disabling removes built-in weather widgets on the Home screen.',
      impactVi: 'Tắt sẽ ẩn tiện ích thời tiết mặc định trên màn hình chính.',
      neededBy: [],
      sourceLabelEn: 'appdock-cleanroom-baseline (Apache-2.0)',
      sourceLabelVi: 'appdock-cleanroom-baseline (Apache-2.0)',
      conflicts: [],
    },
    {
      packageId: 'com.android.vendors.bridge.softsim',
      friendlyName: 'Bridge Softsim',
      origin: 'system',
      state: 'enabled',
      hasLauncher: false,
      baseApkPath: '/system_ext/app/SoftSimBridge/base.apk',
      tier: 'advanced',
      confidence: 'high',
      sourceKind: 'appDockCatalog',
      safetyLocked: false,
      lockReason: null,
      summaryEn: 'Virtual SIM / SoftSIM bridge service.',
      summaryVi: 'Dịch vụ cầu nối SIM ảo / SoftSIM (eSIM).',
      summaryUrls: [],
      impactEn: 'Required for virtual SIM / eSIM features. Protected by conservative baseline override.',
      impactVi: 'Cần thiết cho eSIM / SIM ảo.',
      neededBy: [],
      sourceLabelEn: 'appdock-cleanroom-baseline (Apache-2.0)',
      sourceLabelVi: 'appdock-cleanroom-baseline (Apache-2.0)',
      conflicts: [],
    },
    {
      packageId: 'com.google.android.gms',
      friendlyName: 'Google Play Services',
      origin: 'updatedSystem',
      state: 'enabled',
      hasLauncher: false,
      baseApkPath: '/data/app/com.google.android.gms/base.apk',
      tier: 'expert',
      confidence: 'verified',
      sourceKind: 'appDockCatalog',
      safetyLocked: false,
      lockReason: null,
      summaryEn: 'Core Google APIs, authentication, push messaging, and Play Protect.',
      summaryVi: 'Dịch vụ Google Play lõi.',
      summaryUrls: [],
      impactEn: 'Disabling breaks Play Store, Google sign-in, Maps, and most push notifications.',
      impactVi: 'Tắt sẽ làm lỗi Play Store, đăng nhập Google và thông báo đẩy.',
      neededBy: [],
      sourceLabelEn: 'appdock-cleanroom-baseline (Apache-2.0)',
      sourceLabelVi: 'appdock-cleanroom-baseline (Apache-2.0)',
      conflicts: [],
    },
    {
      packageId: 'com.spotify.music',
      friendlyName: 'Spotify',
      origin: 'user',
      state: 'enabled',
      hasLauncher: true,
      baseApkPath: '/data/app/com.spotify.music/base.apk',
      tier: 'unknown',
      confidence: 'unverified',
      sourceKind: 'uncataloged',
      safetyLocked: false,
      lockReason: null,
      summaryEn: 'User-installed application.',
      summaryVi: 'Ứng dụng người dùng cài đặt.',
      summaryUrls: [],
      impactEn: 'Uninstalling removes app data permanently.',
      impactVi: 'Gỡ ứng dụng người dùng sẽ xóa dữ liệu bên trong.',
      neededBy: [],
      sourceLabelEn: 'Not in any active catalog',
      sourceLabelVi: 'Chưa có trong cơ sở dữ liệu',
      conflicts: [],
    },
  ];

  const SIZES = {
    'android': 42_100_000,
    'com.google.android.webview': 198_400_000,
    'com.heytap.pictorial': 36_600_000,
    'com.heytap.market': 66_100_000,
    'com.facebook.system': 13_500_000,
    'com.facebook.appmanager': 11_100_000,
    'com.oplus.crashbox': 4_300_000,
    'com.oplus.statistics.rom': 41_900_000,
    'com.nearme.gamecenter': 52_400_000,
    'com.heytap.quickgame': 18_200_000,
    'com.debug.loggerui': 693_000,
    'com.android.chrome': 177_800_000,
    'com.google.android.youtube': 142_600_000,
    'com.coloros.weather2': 40_100_000,
    'com.android.vendors.bridge.softsim': 98_000,
    'com.google.android.gms': 256_000_000,
    'com.spotify.music': 89_500_000,
  };

  window.__TAURI_INTERNALS__ = {
    metadata: {
      currentWindow: { label: 'main' },
      currentWebview: { label: 'main', windowLabel: 'main' },
    },
    transformCallback(callback, once = false) {
      const id = cbId++;
      callbacks.set(id, (...args) => {
        if (once) callbacks.delete(id);
        return callback(...args);
      });
      return id;
    },
    unregisterCallback(id) {
      callbacks.delete(id);
    },
    async invoke(cmd, args = {}) {
      if (cmd === 'plugin:event|listen') {
        const list = eventListeners.get(args.event) || [];
        list.push(args.handler);
        eventListeners.set(args.event, list);
        return args.handler;
      }
      if (cmd === 'plugin:event|unlisten') return;
      if (cmd === 'plugin:window|is_maximized') return false;
      if (cmd === 'get_catalog_status') {
        return {
          updating: false,
          installedCatalogs: [
            {
              kind: 'cleanRoom',
              displayName: 'AppDock Built-in Dictionary',
              version: '1.0.0',
              license: 'Apache-2.0',
              entryCount: 416,
              enabled: true,
              hasRollback: false,
              sha256Short: '8f3c91a2',
              signatureEn: 'Embedded Clean-Room Baseline',
              signatureVi: 'Tích hợp sẵn (Clean-Room)',
            },
            {
              kind: 'externalUadNg',
              displayName: 'Community Dictionary (UAD-NG)',
              version: '2026.12',
              license: 'GPL-3.0',
              entryCount: 5412,
              enabled: true,
              hasRollback: false,
              sha256Short: 'c42d18e7',
              signatureEn: 'TLS + Schema Checked',
              signatureVi: 'Kiểm tra TLS & Schema',
            },
          ],
        };
      }
      if (cmd === 'check_app_update') {
        return {
          currentVersion: '${UI_PKG_VERSION}',
          latestVersion: 'v${UI_PKG_VERSION}',
          updateAvailable: false,
          releaseUrl: 'https://github.com/phohoccode/AppDock/releases',
          changelogExcerpt: '',
          publishedAt: '2026-12-29T00:00:00Z',
          sourceNote: 'GitHub Releases API',
        };
      }
      if (cmd === 'refresh_devices') {
        setTimeout(() => {
          emitToPage('appdock://device-selected', {
            viewGen: 1,
            sessionGen: 1,
            device: {
              physicalSerial: 'RENO65G001',
              transportSerial: 'RENO65G001',
              displayName: 'OPPO Reno6 5G',
              manufacturer: 'OPPO',
              model: 'CPH2251',
              androidRelease: '13',
              sdkInt: 33,
              connection: 'usb',
            },
            users: [{ id: 0, name: 'Owner', accessible: true }],
            preferredUserId: 0,
            unresolvedJournalCount: 0,
          });
          emitToPage('appdock://packages-loaded', {
            viewGen: 1,
            userId: 0,
            rows: ROWS,
            counts: {
              total: 369,
              user: 24,
              system: 312,
              updatedSystem: 33,
              enabled: 367,
              disabled: 0,
              uninstalledForUser: 2,
            },
            dynamic: {
              allMandatoryVerified: true,
              unverifiedDomains: [],
              activeLauncher: 'com.android.launcher',
              activeIme: 'com.vng.inputmethod.labankey',
              activeWebview: 'com.google.android.webview',
            },
            coverage: {
              totalPackages: 369,
              classifiedPackages: 326,
              unknownPackages: 43,
              classifiedPercent: 88.3,
              recommended: 18,
              optional: 46,
              advanced: 82,
              expert: 112,
              unsafeTier: 68,
              conflictCount: 4,
            },
            elapsedMs: 142,
            roundTrips: 2,
          });
          for (const r of ROWS) {
            emitToPage('appdock://icon-event', {
              viewGen: 1,
              packageId: r.packageId,
              status: 'unavailable',
              cacheKey: null,
              sizeBytes: SIZES[r.packageId] || 12_400_000,
              appLabel: r.friendlyName,
            });
          }
        }, 40);
        return;
      }
      if (cmd === 'inspect_package') {
        const pid = args.packageId;
        setTimeout(() => {
          emitToPage('appdock://package-details', {
            viewGen: 1,
            details: {
              packageId: pid,
              versionName: pid === 'com.heytap.pictorial' ? '13.4.2' : '14.2.0',
              versionCode: 130402,
              minSdk: 29,
              targetSdk: 33,
              firstInstallTime: '2024-03-14 09:12:00',
              lastUpdateTime: '2026-11-08 14:22:00',
              totalApkSizeBytes: SIZES[pid] || 18_000_000,
              installerPackage: pid === 'com.spotify.music' ? 'com.android.vending' : 'com.heytap.market',
              grantedPermissions: [
                'android.permission.INTERNET',
                'android.permission.ACCESS_NETWORK_STATE',
                'android.permission.POST_NOTIFICATIONS',
              ],
              runtimePermissions: [
                { name: 'android.permission.POST_NOTIFICATIONS', granted: true, flags: [], isFixed: false },
                { name: 'android.permission.ACCESS_COARSE_LOCATION', granted: true, flags: [], isFixed: false },
                { name: 'android.permission.READ_PHONE_STATE', granted: false, flags: [], isFixed: false },
              ],
              appOps: [
                { op: 'RUN_ANY_IN_BACKGROUND', uidMode: null, pkgMode: 'allow', effectiveMode: 'allow', lastAccess: null, lastReject: null },
              ],
              standbyBucket: 'active',
              storageBytes: {
                appBytes: SIZES[pid] || 18_000_000,
                dataBytes: 8_400_000,
                cacheBytes: 24_200_000,
              },
              clearCacheSupported: true,
              risk: {
                packageId: pid,
                level: pid === 'com.heytap.pictorial' ? 'elevated' : 'low',
                score: pid === 'com.heytap.pictorial' ? 42 : 8,
                popupAdCandidate: pid === 'com.heytap.pictorial',
                findings: pid === 'com.heytap.pictorial'
                  ? [{
                      code: 'OVERLAY_BG',
                      severity: 'elevated',
                      titleEn: 'Lockscreen promotional surface',
                      titleVi: 'Hiển thị nội dung quảng bá màn hình khóa',
                      evidenceEn: 'Runs background carousel updates on lockscreen.',
                      evidenceVi: 'Tự tải và hiển thị nội dung trên màn hình khóa.',
                    }]
                  : [],
              },
            },
          });
        }, 30);
        return;
      }
      if (cmd === 'probe_device_health') {
        return {
          batteryLevel: 84,
          batteryTempC: 31.2,
          batteryVoltageMv: 4190,
          batteryStatus: 'Discharging',
          batteryHealth: 'Good',
          memTotalKb: 8_192_000,
          memAvailableKb: 3_932_000,
          dataTotalKb: 117_964_800,
          dataFreeKb: 63_753_420,
          securityPatch: '2026-11-05',
          abi: 'arm64-v8a',
          hardware: 'mt6877',
          wmPhysicalSize: '1080x2400',
          wmOverrideSize: null,
          wmPhysicalDensity: 480,
          wmOverrideDensity: null,
          privateDnsMode: 'hostname',
          privateDnsSpecifier: 'dns.adguard-dns.com',
          windowAnimationScale: 0.5,
          transitionAnimationScale: 0.5,
          animatorDurationScale: 0.5,
        };
      }
      if (cmd === 'find_popup_ad_culprit') {
        return {
          focusedPackage: 'com.heytap.pictorial',
          focusedActivity: 'com.heytap.pictorial/.LockAdOverlayActivity',
          overlayWindows: [
            { packageId: 'com.heytap.pictorial', windowType: 'APPLICATION_OVERLAY', isVisible: true },
          ],
        };
      }
      if (cmd === 'run_device_audit') {
        return {
          memTotalKb: 8_192_000,
          memAvailableKb: 3_932_000,
          activeServicesCount: 42,
          totalReclaimableKb: 492_800,
          bloatRamHogs: [
            {
              packageId: 'com.heytap.pictorial',
              friendlyName: 'Lock Screen Magazine',
              tier: 'recommended',
              pssKb: 174_200,
              hasBackgroundService: true,
              recommendedAction: 'disable',
              reasonEn: 'Preinstalled wallpaper carousel running continuously in background.',
              reasonVi: 'Dịch vụ tạp chí màn hình khóa chạy nền liên tục.',
            },
            {
              packageId: 'com.heytap.market',
              friendlyName: 'App Market',
              tier: 'recommended',
              pssKb: 158_400,
              hasBackgroundService: true,
              recommendedAction: 'disable',
              reasonEn: 'Preinstalled app store keeping background update & promo services active.',
              reasonVi: 'Kho ứng dụng cài sẵn chạy ngầm dịch vụ cập nhật và quảng bá.',
            },
            {
              packageId: 'com.facebook.system',
              friendlyName: 'Meta App Installer',
              tier: 'recommended',
              pssKb: 96_200,
              hasBackgroundService: true,
              recommendedAction: 'disable',
              reasonEn: 'Background installer helper preloaded on device.',
              reasonVi: 'Dịch vụ cài đặt ngầm đi kèm sẵn trên máy.',
            },
          ],
          adwareSuspects: [],
          backgroundDrainers: [
            {
              packageId: 'com.oplus.crashbox',
              friendlyName: 'CrashBox',
              tier: 'recommended',
              pssKb: 64_000,
              hasBackgroundService: true,
              recommendedAction: 'restrict',
              reasonEn: 'Diagnostic log uploader waking in the background.',
              reasonVi: 'Dịch vụ thu thập nhật ký chạy nền.',
            },
          ],
          runningProcesses: [
            { packageId: 'com.android.systemui', pid: 2699, pssKb: 268185, category: 'Persistent' },
            { packageId: 'com.heytap.pictorial', pid: 14210, pssKb: 174200, category: 'Background' },
            { packageId: 'com.android.chrome', pid: 16922, pssKb: 162400, category: 'Cached' },
            { packageId: 'com.google.android.youtube', pid: 1821, pssKb: 148900, category: 'Cached' },
          ],
        };
      }
      if (cmd === 'get_oem_assistant_report') {
        return {
          romLabel: 'ColorOS 13',
          formFactorLabel: 'Phone',
          advisories: [],
        };
      }
      if (cmd === 'load_running_processes') {
        return [
          { packageId: 'com.android.systemui', pid: 2699, pssKb: 268185, category: 'Persistent' },
          { packageId: 'com.heytap.pictorial', pid: 14210, pssKb: 174200, category: 'Background' },
          { packageId: 'com.android.chrome', pid: 16922, pssKb: 162400, category: 'Cached' },
          { packageId: 'com.google.android.youtube', pid: 1821, pssKb: 148900, category: 'Cached' },
        ];
      }
      if (cmd === 'build_dry_run') {
        return {
          planId: 'plan-demo-01',
          deviceModel: 'OPPO Reno6 5G',
          userId: 0,
          executableSteps: [
            {
              packageId: 'com.heytap.pictorial',
              friendlyName: 'Lock Screen Magazine',
              effectiveAction: 'disable',
              reversibility: 'reversibleViaEnable',
              adbCommands: ['pm disable-user --user 0 com.heytap.pictorial'],
            },
            {
              packageId: 'com.facebook.system',
              friendlyName: 'Meta App Installer',
              effectiveAction: 'disable',
              reversibility: 'reversibleViaEnable',
              adbCommands: ['pm disable-user --user 0 com.facebook.system'],
            },
          ],
          blockedItems: [
            {
              packageId: 'com.google.android.webview',
              friendlyName: 'Android System WebView',
              explanation: 'Locked by Dynamic Protection: active system WebView provider.',
            },
          ],
          warnings: [
            {
              en: 'Safe Mode chose Disable for system apps so you can re-enable them anytime.',
              vi: 'Chế độ An toàn chọn Tắt cho ứng dụng hệ thống để bạn dễ bật lại bất cứ lúc nào.',
            },
          ],
          requiresExpertAck: false,
          requiresSystemUninstallAck: false,
          requiresUserDataLossAck: false,
        };
      }
      if (cmd === 'list_culprit_bisect_sessions' || cmd === 'list_pre_ota_snapshots' || cmd === 'discover_wireless_devices') {
        return [];
      }
      if (cmd === 'refresh_history') {
        setTimeout(() => {
          emitToPage('appdock://history-loaded', {
            operations: [
              {
                opId: 'op-101',
                createdAt: '2026-12-29T13:34:00Z',
                userId: 0,
                completed: true,
                hasReversible: true,
                items: [
                  { packageId: 'com.nearme.gamecenter', friendlyName: 'Game Center', action: 'UninstallForUser', beforeState: 'SystemEnabled', failed: false },
                  { packageId: 'com.heytap.quickgame', friendlyName: 'Instant Games', action: 'UninstallForUser', beforeState: 'SystemEnabled', failed: false },
                ],
              },
              {
                opId: 'op-100',
                createdAt: '2026-12-29T10:26:00Z',
                userId: 0,
                completed: true,
                hasReversible: true,
                items: [
                  { packageId: 'com.oplus.crashbox', friendlyName: 'CrashBox', action: 'Disable', beforeState: 'SystemEnabled', failed: false },
                ],
              },
            ],
          });
        }, 30);
        return;
      }
      return null;
    },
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
      }
    });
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

async function capture(cdp, filename) {
  await sleep(450);
  const { data } = await cdp.send('Page.captureScreenshot', { format: 'png' });
  const out = path.join(OUT_DIR, filename);
  fs.writeFileSync(out, Buffer.from(data, 'base64'));
  console.log('Saved', filename);
}

async function main() {
  const { srv, url: uiUrl } = await startStaticUiServer();
  const userDataDir = path.join(process.env.TEMP || 'C:\\Temp', 'appdock-cdp-ui-' + Date.now());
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
    cdp.ws.addEventListener('message', (ev) => {
      const msg = JSON.parse(ev.data.toString());
      if (msg.method === 'Runtime.exceptionThrown') {
        console.error('PAGE EXCEPTION:', msg.params.exceptionDetails?.text, msg.params.exceptionDetails?.exception?.description);
      }
    });
    await cdp.send('Emulation.setDeviceMetricsOverride', {
      width: 1080,
      height: 675,
      deviceScaleFactor: 2,
      mobile: false,
    });
    await cdp.send('Page.addScriptToEvaluateOnNewDocument', {
      source: TAURI_MOCK_SCRIPT + `\nlocalStorage.setItem('appdock.ui.prefs.v2', JSON.stringify({ lang: 'en', theme: 'dark', reducedEffects: true, sidebarCollapsed: false, inspectorOpen: true, inspectorWidth: 324, includeCommunitySafeToClean: false }));`,
    });

    await cdp.send('Page.navigate', { url: uiUrl });
    await sleep(1600);

    // 1. Apps Workspace (Dark Mode, tighter 1080x675 2x framing for razor-sharp readability)
    await capture(cdp, 'apps-dark.png');

    // Helper: click button by exact text first, then aria-label/title/substring
    const clickByMatch = async (needle, exactTextOnly = false) => {
      await cdp.send('Runtime.evaluate', {
        expression: `(() => {
          const n = ${JSON.stringify(needle.toLowerCase())};
          const btns = [...document.querySelectorAll('button')];
          const exact = btns.find(b => (b.textContent || '').trim().toLowerCase() === n);
          if (exact) { exact.click(); return true; }
          if (${exactTextOnly}) return false;
          const hit = btns.find(b => {
            const al = (b.getAttribute('aria-label') || '').toLowerCase();
            const ti = (b.getAttribute('title') || '').toLowerCase();
            const tx = (b.textContent || '').trim().toLowerCase();
            return al.includes(n) || ti.includes(n) || tx.includes(n);
          });
          if (hit) hit.click();
          return Boolean(hit);
        })()`,
      });
    };

    // 1b. Permissions & Activity Limits (Dark Mode — ControlsTab in Inspector)
    await clickByMatch('permissions & data', true);
    await sleep(400);
    await cdp.send('Runtime.evaluate', {
      expression: `(() => {
        const aside = document.querySelector('aside:last-of-type .overflow-y-auto, [aria-label*="Inspector"] .overflow-y-auto');
        if (aside) aside.scrollTop = 135;
      })()`,
    });
    await sleep(250);
    await capture(cdp, 'controls-dark.png');
    await clickByMatch('overview', true);
    await sleep(300);

    // 2. Review Changes Modal (Dark Mode, tight 960x600 2x modal framing)
    await cdp.send('Emulation.setDeviceMetricsOverride', {
      width: 960,
      height: 600,
      deviceScaleFactor: 2,
      mobile: false,
    });
    await clickByMatch('disable', true);
    await sleep(450);
    await clickByMatch('technical commands');
    await sleep(350);
    await capture(cdp, 'safety-review.png');
    await clickByMatch('cancel', true);
    await sleep(300);

    // 3. Recovery View / Sheet (Dark Mode, tight 960x600 2x modal framing)
    await clickByMatch('recovery');
    await sleep(500);
    await capture(cdp, 'recovery-sheet.png');
    await cdp.send('Runtime.evaluate', {
      expression: `(() => {
        const dialog = document.querySelector('[role="dialog"]');
        dialog?.querySelector('button[aria-label="Close"]')?.click();
      })()`,
    });
    await sleep(300);

    // Restore 1080x675 2x for workspace captures
    await cdp.send('Emulation.setDeviceMetricsOverride', {
      width: 1080,
      height: 675,
      deviceScaleFactor: 2,
      mobile: false,
    });

    // 4. System Tools (Dark Mode — Speed & RAM + Pop-up Ad Finder)
    await clickByMatch('system');
    await sleep(500);
    await clickByMatch('speed & ram');
    await sleep(350);
    await clickByMatch('diagnose phone', true);
    await sleep(500);
    await capture(cdp, 'speed-ram-dark.png');

    await clickByMatch('pop-up ad');
    await sleep(350);
    await clickByMatch('scan now', true);
    await sleep(450);
    await capture(cdp, 'system-dark.png');

    await clickByMatch('settings');
    await sleep(450);
    await clickByMatch('wireless');
    await sleep(350);
    await capture(cdp, 'settings-dark.png');

    // 5. Switch to Light Mode via theme toggle button in rail, capture Settings / System / Apps / Modals Light
    await cdp.send('Runtime.evaluate', {
      expression: `(() => {
        const btns = [...document.querySelectorAll('aside button, nav button, button')];
        const themeBtn = btns.find(b => {
          const al = (b.getAttribute('aria-label') || '').toLowerCase();
          const ti = (b.getAttribute('title') || '').toLowerCase();
          return al.includes('theme') || al.includes('light') || al.includes('mode') || ti.includes('theme') || ti.includes('light');
        });
        if (themeBtn) themeBtn.click();
        else document.documentElement.classList.remove('dark');
      })()`,
    });
    await sleep(400);
    await clickByMatch('settings');
    await sleep(450);
    await clickByMatch('wireless');
    await sleep(350);
    await capture(cdp, 'settings-light.png');

    await clickByMatch('system');
    await sleep(450);
    await clickByMatch('speed & ram');
    await sleep(400);
    await capture(cdp, 'speed-ram-light.png');

    await clickByMatch('pop-up ad');
    await sleep(350);
    await capture(cdp, 'system-light.png');

    await clickByMatch('apps');
    await sleep(450);
    await capture(cdp, 'apps-light.png');

    await clickByMatch('permissions & data', true);
    await sleep(400);
    await cdp.send('Runtime.evaluate', {
      expression: `(() => {
        const aside = document.querySelector('aside:last-of-type .overflow-y-auto, [aria-label*="Inspector"] .overflow-y-auto');
        if (aside) aside.scrollTop = 135;
      })()`,
    });
    await sleep(250);
    await capture(cdp, 'controls-light.png');
    await clickByMatch('overview', true);
    await sleep(300);

    await cdp.send('Emulation.setDeviceMetricsOverride', {
      width: 960,
      height: 600,
      deviceScaleFactor: 2,
      mobile: false,
    });
    await clickByMatch('disable', true);
    await sleep(450);
    await clickByMatch('technical commands');
    await sleep(350);
    await capture(cdp, 'safety-review-light.png');
    await clickByMatch('cancel', true);
    await sleep(300);

    await clickByMatch('recovery');
    await sleep(500);
    await capture(cdp, 'recovery-sheet-light.png');

    cdp.close();
  } finally {
    edge.kill();
    srv.close();
    try { fs.rmSync(userDataDir, { recursive: true, force: true }); } catch {}
  }
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
