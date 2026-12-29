import { useAppStore } from '../store/useAppStore';
import type { NavTab, PackageRowDto, ThemeMode } from '../types/ipc';

/**
 * Dev-only preview fixture hydrator (`import.meta.env.DEV` tree-shaken out of production builds).
 * Used strictly for visual QA screenshots and Chromium scroll/search performance benchmarking
 * when `?preview=1` is passed to the local Vite dev server.
 */
export function maybeHydrateDevPreview() {
  if (typeof window === 'undefined') return;
  const params = new URLSearchParams(window.location.search);
  if (params.get('preview') !== '1') return;

  const theme = (params.get('theme') as ThemeMode) || 'dark';
  const lang = params.get('lang') === 'en' ? 'en' : 'vi';
  const tab = (params.get('tab') as NavTab) || 'apps';
  const count = Math.max(20, Number.parseInt(params.get('count') || '400', 10) || 400);

  const seedRows: PackageRowDto[] = [
    {
      packageId: 'com.heytap.pictorial',
      friendlyName: 'Tạp chí màn hình khóa',
      origin: 'system',
      state: 'enabled',
      baseApkPath: '/system_ext/priv-app/Pictorial/Pictorial.apk',
      tier: 'recommended',
      confidence: 'verified',
      sourceKind: 'appDockCatalog',
      safetyLocked: false,
      lockReason: null,
      summaryEn: 'Lock-screen magazine carousel that loads promotional wallpapers in the background.',
      summaryVi: 'Tự động tải ảnh và tin tức quảng cáo ngoài màn hình khóa.',
      summaryUrls: [],
      impactEn: 'Safe to disable. Standard wallpapers continue working normally.',
      impactVi: 'Tắt an toàn. Hình nền tĩnh của máy vẫn hoạt động bình thường.',
      neededBy: [],
      sourceLabelEn: 'AppDock Verified List',
      sourceLabelVi: 'Danh sách kiểm chứng AppDock',
      conflicts: [],
      hasLauncher: false,
      apkSizeBytes: 38_400_000,
    },
    {
      packageId: 'com.facebook.system',
      friendlyName: 'Meta App Installer',
      origin: 'system',
      state: 'enabled',
      baseApkPath: '/system/app/FBInstaller/FBInstaller.apk',
      tier: 'recommended',
      confidence: 'verified',
      sourceKind: 'appDockCatalog',
      safetyLocked: false,
      lockReason: null,
      summaryEn: 'Preinstalled background helper used to silently update Meta apps outside Google Play.',
      summaryVi: 'Dịch vụ cài sẵn chạy nền để tự cập nhật ứng dụng Meta ngoài Google Play.',
      summaryUrls: [],
      impactEn: 'Safe to disable. Facebook and Instagram still update via Google Play.',
      impactVi: 'Tắt an toàn. Facebook và Instagram vẫn cập nhật bình thường qua Play Store.',
      neededBy: [],
      sourceLabelEn: 'AppDock Verified List',
      sourceLabelVi: 'Danh sách kiểm chứng AppDock',
      conflicts: [],
      hasLauncher: false,
      apkSizeBytes: 14_200_000,
    },
    {
      packageId: 'com.heytap.mcs',
      friendlyName: 'HeyTap Push Service',
      origin: 'system',
      state: 'enabled',
      baseApkPath: '/system/app/MCS/MCS.apk',
      tier: 'optional',
      confidence: 'community',
      sourceKind: 'externalUadNg',
      safetyLocked: false,
      lockReason: null,
      summaryEn: 'Push notification broker for OPPO/HeyTap services.',
      summaryVi: 'Dịch vụ nhận thông báo cho các ứng dụng của OPPO/HeyTap.',
      summaryUrls: [],
      impactEn: 'Disabling may stop notifications from OPPO App Market.',
      impactVi: 'Tắt có thể ngừng thông báo từ Chợ ứng dụng OPPO.',
      neededBy: [],
      sourceLabelEn: 'UAD-NG Community List',
      sourceLabelVi: 'Danh sách cộng đồng UAD-NG',
      conflicts: [],
      hasLauncher: false,
      apkSizeBytes: 9_800_000,
    },
    {
      packageId: 'com.google.android.apps.photos',
      friendlyName: 'Google Photos',
      origin: 'updatedSystem',
      state: 'enabled',
      baseApkPath: '/data/app/Photos/base.apk',
      tier: 'optional',
      confidence: 'high',
      sourceKind: 'appDockCatalog',
      safetyLocked: false,
      lockReason: null,
      summaryEn: 'Cloud photo backup and gallery app by Google.',
      summaryVi: 'Ứng dụng thư viện và sao lưu ảnh lên đám mây của Google.',
      summaryUrls: [],
      impactEn: 'Keep if you back up photos to Google account.',
      impactVi: 'Giữ lại nếu bạn dùng tính năng sao lưu ảnh Google.',
      neededBy: [],
      sourceLabelEn: 'AppDock Verified List',
      sourceLabelVi: 'Danh sách kiểm chứng AppDock',
      conflicts: [],
      hasLauncher: true,
      apkSizeBytes: 128_500_000,
    },
    {
      packageId: 'com.coloros.smartsidebar',
      friendlyName: 'Thanh bên thông minh',
      origin: 'system',
      state: 'disabled',
      baseApkPath: '/system_ext/app/SmartSidebar/SmartSidebar.apk',
      tier: 'optional',
      confidence: 'high',
      sourceKind: 'appDockCatalog',
      safetyLocked: false,
      lockReason: null,
      summaryEn: 'Floating edge shortcut bar in ColorOS.',
      summaryVi: 'Thanh công cụ trượt từ cạnh màn hình của ColorOS.',
      summaryUrls: [],
      impactEn: 'Safe to disable if you do not use the floating sidebar.',
      impactVi: 'Tắt an toàn nếu bạn không dùng thanh trượt cạnh.',
      neededBy: [],
      sourceLabelEn: 'AppDock Verified List',
      sourceLabelVi: 'Danh sách kiểm chứng AppDock',
      conflicts: [],
      hasLauncher: false,
      apkSizeBytes: 18_600_000,
    },
    {
      packageId: 'com.android.systemui',
      friendlyName: 'Giao diện hệ thống',
      origin: 'system',
      state: 'enabled',
      baseApkPath: '/system_ext/priv-app/SystemUI/SystemUI.apk',
      tier: 'unsafe',
      confidence: 'enforcedSafety',
      sourceKind: 'hardBlocklist',
      safetyLocked: true,
      lockReason: 'Thành phần giao diện lõi Android (thanh trạng thái, màn hình khóa).',
      summaryEn: 'Core Android System UI providing status bar, navigation, and lock screen.',
      summaryVi: 'Giao diện cốt lõi của Android quản lý thanh trạng thái, điều hướng và màn hình khóa.',
      summaryUrls: [],
      impactEn: 'Never disable or remove.',
      impactVi: 'Không bao giờ tắt hoặc gỡ bỏ.',
      neededBy: [],
      sourceLabelEn: 'Core Android Protection',
      sourceLabelVi: 'Bảo vệ lõi Android (không cho thay đổi)',
      conflicts: [],
      hasLauncher: false,
      apkSizeBytes: 64_100_000,
    },
    {
      packageId: 'com.zhiliaoapp.musically',
      friendlyName: 'TikTok',
      origin: 'user',
      state: 'enabled',
      baseApkPath: '/data/app/TikTok/base.apk',
      tier: 'unknown',
      confidence: 'unverified',
      sourceKind: 'uncataloged',
      safetyLocked: false,
      lockReason: null,
      summaryEn: 'Short-form video app installed by user.',
      summaryVi: 'Ứng dụng video ngắn bạn tự cài đặt.',
      summaryUrls: [],
      impactEn: 'Removing deletes local drafts and login data.',
      impactVi: 'Gỡ bỏ sẽ xóa bản nháp và dữ liệu đăng nhập trong máy.',
      neededBy: [],
      sourceLabelEn: 'Not listed yet',
      sourceLabelVi: 'Chưa có mô tả',
      conflicts: [],
      hasLauncher: true,
      apkSizeBytes: 194_300_000,
    },
    {
      packageId: 'com.oplus.vip',
      friendlyName: 'OPlus Member',
      origin: 'system',
      state: 'enabled',
      baseApkPath: '/system/app/OPlusVip/OPlusVip.apk',
      tier: 'recommended',
      confidence: 'verified',
      sourceKind: 'appDockCatalog',
      safetyLocked: false,
      lockReason: null,
      summaryEn: 'Promotional membership service bundled on OPPO devices.',
      summaryVi: 'Ứng dụng thành viên và khuyến mãi cài sẵn của OPPO.',
      summaryUrls: [],
      impactEn: 'Safe to disable.',
      impactVi: 'Tắt an toàn.',
      neededBy: [],
      sourceLabelEn: 'AppDock Verified List',
      sourceLabelVi: 'Danh sách kiểm chứng AppDock',
      conflicts: [],
      hasLauncher: true,
      apkSizeBytes: 24_700_000,
    },
    {
      packageId: 'com.coloros.weather2',
      friendlyName: 'Thời tiết ColorOS',
      origin: 'system',
      state: 'enabled',
      baseApkPath: '/system/app/Weather/Weather.apk',
      tier: 'advanced',
      confidence: 'medium',
      sourceKind: 'appDockCatalog',
      safetyLocked: false,
      lockReason: null,
      summaryEn: 'Built-in weather widget and background forecast updater.',
      summaryVi: 'Ứng dụng và tiện ích thời tiết mặc định chạy nền cập nhật dự báo.',
      summaryUrls: [],
      impactEn: 'Disabling removes the home screen weather widget.',
      impactVi: 'Tắt sẽ làm mất tiện ích thời tiết ngoài màn hình chính.',
      neededBy: [],
      sourceLabelEn: 'AppDock Verified List',
      sourceLabelVi: 'Danh sách kiểm chứng AppDock',
      conflicts: [],
      hasLauncher: true,
      apkSizeBytes: 42_100_000,
    },
  ];

  const rows: PackageRowDto[] = [...seedRows];
  for (let i = seedRows.length; i < count; i++) {
    const mod = i % 6;
    const padded = String(i).padStart(4, '0');
    rows.push({
      packageId: `com.vendor.module${padded}`,
      friendlyName:
        mod === 0
          ? `Ứng dụng đối tác ${padded}`
          : mod === 1
            ? `Ứng dụng hệ thống ${padded}`
            : `Ứng dụng người dùng ${padded}`,
      origin: mod === 2 || mod === 3 ? 'user' : 'system',
      state: i % 15 === 0 ? 'disabled' : 'enabled',
      baseApkPath: `/system/app/Mod${i}/base.apk`,
      tier:
        mod === 0
          ? 'recommended'
          : mod === 1
            ? 'optional'
            : mod === 4
              ? 'advanced'
              : mod === 5
                ? 'unsafe'
                : 'unknown',
      confidence: mod === 0 ? 'verified' : mod === 5 ? 'enforcedSafety' : 'unverified',
      sourceKind: mod === 0 ? 'appDockCatalog' : mod === 5 ? 'hardBlocklist' : 'uncataloged',
      safetyLocked: mod === 5,
      lockReason: mod === 5 ? 'Thành phần hệ thống lõi được bảo vệ.' : null,
      summaryEn: 'Sample fixture package for UI verification and scroll benchmark.',
      summaryVi: 'Ứng dụng mẫu phục vụ kiểm thử giao diện và đo hiệu năng cuộn.',
      summaryUrls: [],
      impactEn: '',
      impactVi: '',
      neededBy: [],
      sourceLabelEn: mod === 0 ? 'AppDock Verified List' : 'Not listed yet',
      sourceLabelVi: mod === 0 ? 'Danh sách kiểm chứng AppDock' : 'Chưa có mô tả',
      conflicts: [],
      hasLauncher: mod === 2 || mod === 3,
      apkSizeBytes: ((i % 45) + 4) * 1_048_576,
    });
  }

  const s = useAppStore.getState();
  s.setLang(lang);
  s.setTheme(theme);
  s.setActiveTab(tab);
  s.onDevicesUpdated({
    devices: [
      {
        physicalSerial: 'RENO65G-PREVIEW',
        transportSerial: 'RENO65G-PREVIEW',
        displayName: 'OPPO Reno6 5G',
        manufacturer: 'OPPO',
        model: 'CPH2251',
        androidRelease: '13',
        sdkInt: 33,
        connection: 'usb',
      },
    ],
    unauthorizedSerials: [],
  });
  s.onDeviceSelected({
    viewGen: 1,
    sessionGen: 1,
    device: {
      physicalSerial: 'RENO65G-PREVIEW',
      transportSerial: 'RENO65G-PREVIEW',
      displayName: 'OPPO Reno6 5G',
      manufacturer: 'OPPO',
      model: 'CPH2251',
      androidRelease: '13',
      sdkInt: 33,
      connection: 'usb',
    },
    users: [{ id: 0, name: 'Chính', accessible: true }],
    preferredUserId: 0,
    unresolvedJournalCount: 0,
  });
  s.onPackagesLoaded({
    viewGen: 1,
    userId: 0,
    rows,
    counts: {
      total: rows.length,
      user: rows.filter((r) => r.origin === 'user').length,
      system: rows.filter((r) => r.origin === 'system').length,
      updatedSystem: rows.filter((r) => r.origin === 'updatedSystem').length,
      enabled: rows.filter((r) => r.state === 'enabled').length,
      disabled: rows.filter((r) => r.state === 'disabled').length,
      uninstalledForUser: 0,
    },
    dynamic: {
      allMandatoryVerified: true,
      unverifiedDomains: [],
      activeLauncher: 'com.android.launcher',
      activeIme: 'com.google.android.inputmethod.latin',
      activeWebview: 'com.google.android.webview',
    },
    coverage: {
      totalPackages: rows.length,
      classifiedPackages: Math.round(rows.length * 0.94),
      unknownPackages: Math.round(rows.length * 0.06),
      classifiedPercent: 94.2,
      recommended: 18,
      optional: 56,
      advanced: 40,
      expert: 12,
      unsafeTier: 28,
      conflictCount: 0,
    },
    elapsedMs: 142,
    roundTrips: 2,
  });
  s.onCatalogStatus({
    installedCatalogs: [
      {
        kind: 'cleanRoom',
        displayName: 'AppDock Built-in',
        version: '2026.12.2',
        license: 'Apache-2.0',
        entryCount: 412,
        enabled: true,
        hasRollback: false,
        sha256Short: '8f1c9a2e',
        signatureEn: 'Built-in',
        signatureVi: 'Tích hợp sẵn',
      },
      {
        kind: 'externalUadNg',
        displayName: 'UAD-NG Community',
        version: '2026.12.29',
        license: 'GPL-3.0',
        entryCount: 5423,
        enabled: true,
        hasRollback: true,
        sha256Short: '3d9b4a10',
        signatureEn: 'Community',
        signatureVi: 'Cộng đồng',
      },
    ],
    updating: false,
  });
  s.onPackageDetails({
    viewGen: 1,
    details: {
      packageId: 'com.heytap.pictorial',
      versionName: '13.4.2',
      versionCode: 130402,
      minSdk: 28,
      targetSdk: 33,
      firstInstallTime: '2024-03-14 09:12:00',
      lastUpdateTime: '2026-11-08 18:22:00',
      totalApkSizeBytes: 38_400_000,
      installerPackage: 'com.heytap.market',
      grantedPermissions: [
        'android.permission.POST_NOTIFICATIONS',
        'android.permission.ACCESS_NETWORK_STATE',
      ],
      runtimePermissions: [
        {
          name: 'android.permission.POST_NOTIFICATIONS',
          granted: true,
          flags: [],
          isFixed: false,
        },
        {
          name: 'android.permission.READ_MEDIA_IMAGES',
          granted: false,
          flags: [],
          isFixed: false,
        },
      ],
      storageBytes: {
        appBytes: 51_200_000,
        dataBytes: 12_800_000,
        cacheBytes: 24_500_000,
      },
      clearCacheSupported: true,
      standbyBucket: 'active',
      risk: {
        packageId: 'com.heytap.pictorial',
        level: 'low',
        score: 10,
        popupAdCandidate: false,
        findings: [],
      },
    },
  });
  s.setFocusedPackage('com.heytap.pictorial', true);
  s.setDeviceHealth({
    batteryLevel: 86,
    batteryTempC: 32.4,
    batteryVoltageMv: 4195,
    batteryStatus: 'Discharging',
    batteryHealth: 'Good',
    memTotalKb: 8_192_000,
    memAvailableKb: 3_780_000,
    dataTotalKb: 118_000_000,
    dataFreeKb: 46_200_000,
    securityPatch: '2026-01-01',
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
  });
  s.setAuditBaseline(3_420_000, 63);
  s.setDeviceAudit({
    memTotalKb: 8_192_000,
    memAvailableKb: 3_780_000,
    activeServicesCount: 57,
    totalReclaimableKb: 263 * 1024,
    bloatRamHogs: [
      {
        packageId: 'com.heytap.pictorial',
        friendlyName: 'Tạp chí màn hình khóa',
        tier: 'recommended',
        pssKb: 77 * 1024,
        hasBackgroundService: true,
        recommendedAction: 'disable',
        reasonEn: 'Using 77 MB RAM while running in the background',
        reasonVi: 'Đang ngốn 77 MB RAM và tự chạy nền',
      },
      {
        packageId: 'com.heytap.mcs',
        friendlyName: 'HeyTap Push Service',
        tier: 'optional',
        pssKb: 124 * 1024,
        hasBackgroundService: true,
        recommendedAction: 'disable',
        reasonEn: 'Using 124 MB RAM while running in the background',
        reasonVi: 'Đang ngốn 124 MB RAM và tự chạy nền',
      },
      {
        packageId: 'com.oplus.vip',
        friendlyName: 'OPlus Member',
        tier: 'recommended',
        pssKb: 62 * 1024,
        hasBackgroundService: false,
        recommendedAction: 'disable',
        reasonEn: 'Using 62 MB RAM right now',
        reasonVi: 'Đang chiếm 62 MB RAM',
      },
    ],
    adwareSuspects: [],
    backgroundDrainers: [
      {
        packageId: 'com.zhiliaoapp.musically',
        friendlyName: 'TikTok',
        tier: 'unknown',
        pssKb: 148 * 1024,
        hasBackgroundService: true,
        recommendedAction: 'restrict',
        reasonEn: 'Using 148 MB RAM in the background — restrict to save RAM while keeping the app',
        reasonVi: 'Đang chiếm 148 MB RAM dù không mở — nên chặn chạy nền để giữ lại ứng dụng',
      },
    ],
  });
  s.setRunningProcesses([
    { packageId: 'com.zhiliaoapp.musically', pid: 8142, pssKb: 148 * 1024, category: 'Services' },
    { packageId: 'com.google.android.apps.photos', pid: 9021, pssKb: 128 * 1024, category: 'Cached' },
    { packageId: 'com.heytap.mcs', pid: 4110, pssKb: 124 * 1024, category: 'Services' },
    { packageId: 'com.heytap.pictorial', pid: 6320, pssKb: 77 * 1024, category: 'Services' },
    { packageId: 'com.android.systemui', pid: 2110, pssKb: 215 * 1024, category: 'Persistent' },
  ]);

  if (params.get('ota') === '1') {
    s.onOtaDrift({
      viewGen: 1,
      items: [
        {
          packageId: 'com.heytap.pictorial',
          friendlyName: 'Tạp chí màn hình khóa',
          previousAction: 'Disable',
          actedAt: '2026-12-28T10:00:00Z',
        },
      ],
    });
  }
}
