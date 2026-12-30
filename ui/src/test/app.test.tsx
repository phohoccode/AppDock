import { describe, it, expect, beforeEach, vi } from 'vitest';
import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { App } from '../App';
import { createInitialStoreState, useAppStore } from '../store/useAppStore';
import { desktopApi } from '../api/tauri';
import {
  APP_VERSION,
  formatBatteryHealth,
  formatBatteryStatus,
  formatControlLabel,
  formatPrivateDnsStatus,
  formatProcessCategory,
  formatProfileLabel,
  formatTweakLabel,
  formatTweakPrevState,
} from '../lib/i18n';
import { encodeQrMatrix } from '../lib/qrcode';
import { formatPermissionList } from '../lib/permissions';
import { normalizeSearchText } from '../pages/AppsPage';
import type { DryRunReportDto, PackageRowDto } from '../types/ipc';

const MOCK_ROWS: PackageRowDto[] = [
  {
    packageId: 'android',
    friendlyName: 'Android System',
    origin: 'system',
    state: 'enabled',
    baseApkPath: '/system/framework/framework-res.apk',
    tier: 'unsafe',
    safetyLocked: true,
    lockReason: 'Core Android Framework',
    summaryEn: 'Core Android Framework; disabling causes immediate bootloop.',
    summaryVi: 'Khung hệ thống Android lõi; tắt sẽ gây treo máy ngay lập tức.',
    summaryUrls: [],
    impactEn: '',
    impactVi: '',
    neededBy: [],
    sourceLabelEn: 'AppDock Safety Engine',
    sourceLabelVi: 'Hệ thống bảo vệ AppDock',
    conflicts: [],
  },
  {
    packageId: 'com.facebook.system',
    friendlyName: 'Meta App Installer',
    origin: 'system',
    state: 'enabled',
    baseApkPath: '/system/app/MetaStub/base.apk',
    tier: 'recommended',
    safetyLocked: false,
    lockReason: null,
    summaryEn: 'Preinstalled Meta installer stub.',
    summaryVi: 'Trình cài đặt Meta cài sẵn.',
    summaryUrls: [],
    impactEn: '',
    impactVi: '',
    neededBy: [],
    sourceLabelEn: 'AppDock Built-in',
    sourceLabelVi: 'CSDL mặc định AppDock',
    conflicts: [],
  },
  {
    packageId: 'com.example.demo',
    friendlyName: 'Demo User App',
    origin: 'user',
    state: 'enabled',
    baseApkPath: '/data/app/Demo/base.apk',
    tier: 'unknown',
    safetyLocked: false,
    lockReason: null,
    summaryEn: 'Not listed in active catalogs.',
    summaryVi: 'Chưa có trong cơ sở dữ liệu.',
    summaryUrls: [],
    impactEn: '',
    impactVi: '',
    neededBy: [],
    sourceLabelEn: 'Unknown',
    sourceLabelVi: 'Chưa rõ',
    conflicts: [],
  },
];

function seedConnectedDevice() {
  const s = useAppStore.getState();
  s.onDeviceSelected({
    viewGen: 1,
    sessionGen: 1,
    device: {
      physicalSerial: 'TEST_SER',
      transportSerial: 'TEST_SER',
      displayName: 'OPPO Reno6 5G',
      manufacturer: 'OPPO',
      model: 'CPH2251',
      androidRelease: '13',
      sdkInt: 33,
      connection: 'wifi',
    },
    users: [{ id: 0, name: 'Owner', accessible: true }],
    preferredUserId: 0,
    unresolvedJournalCount: 0,
  });
  s.onPackagesLoaded({
    viewGen: 1,
    userId: 0,
    rows: MOCK_ROWS,
    counts: {
      total: 3,
      user: 1,
      system: 2,
      updatedSystem: 0,
      enabled: 3,
      disabled: 0,
      uninstalledForUser: 0,
    },
    dynamic: {
      allMandatoryVerified: true,
      unverifiedDomains: [],
      activeLauncher: 'com.android.launcher',
      activeIme: 'com.vng.inputmethod.labankey',
      activeWebview: 'com.google.android.webview',
    },
    coverage: {
      totalPackages: 3,
      classifiedPackages: 2,
      unknownPackages: 1,
      classifiedPercent: 66.7,
      recommended: 1,
      optional: 0,
      advanced: 0,
      expert: 0,
      unsafeTier: 1,
      conflictCount: 0,
    },
    elapsedMs: 145,
    roundTrips: 2,
  });
}

describe('AppDock Desktop v2 UI interaction & safety gates', () => {
  beforeEach(() => {
    vi.restoreAllMocks();
    vi.spyOn(desktopApi, 'inspectPackage').mockResolvedValue();
    vi.spyOn(desktopApi, 'requestPackageIcon').mockResolvedValue();
    vi.spyOn(desktopApi, 'refreshHistory').mockResolvedValue();
    useAppStore.setState(
      createInitialStoreState({
        lang: 'en',
        theme: 'light',
        reducedEffects: true,
      }),
    );
    seedConnectedDevice();
  });

  it('switches language between English and Vietnamese and toggles Dark Mode in Settings', async () => {
    const user = userEvent.setup();
    render(<App />);

    expect(screen.getByRole('heading', { name: 'Apps' })).toBeInTheDocument();

    // Navigate to Settings, switch to Vietnamese and Dark Mode
    await user.click(screen.getByRole('button', { name: 'Settings' }));
    expect(screen.getByRole('heading', { name: 'Settings' })).toBeInTheDocument();

    await user.click(screen.getByRole('tab', { name: 'Tiếng Việt' }));
    expect(screen.getByRole('heading', { name: 'Cài đặt' })).toBeInTheDocument();

    await user.click(screen.getByRole('tab', { name: 'Tối' }));
    expect(document.documentElement.classList.contains('dark')).toBe(true);
  });

  it('enforces mandatory user-data-loss acknowledgment before enabling Apply Changes in Review modal', async () => {
    const user = userEvent.setup();
    const dryRunReport: DryRunReportDto = {
      planId: 'plan-123',
      deviceModel: 'CPH2251',
      userId: 0,
      executableSteps: [
        {
          packageId: 'com.example.demo',
          friendlyName: 'Demo User App',
          effectiveAction: 'remove',
          reversibility: 'irreversibleUserDataLoss',
          adbCommands: ['pm uninstall --user 0 com.example.demo'],
        },
      ],
      blockedItems: [],
      warnings: [
        {
          en: 'Removing Demo User App permanently deletes its app data.',
          vi: 'Gỡ Demo User App sẽ xóa vĩnh viễn dữ liệu bên trong.',
        },
      ],
      requiresExpertAck: false,
      requiresSystemUninstallAck: false,
      requiresUserDataLossAck: true,
    };

    const execSpy = vi.spyOn(desktopApi, 'executePlan').mockResolvedValue();
    useAppStore.getState().setDryRunReport(dryRunReport);
    render(<App />);

    const applyBtn = screen.getByRole('button', { name: /Apply Changes \(1\)/i });
    expect(applyBtn).toBeDisabled();

    const ackBox = screen.getByLabelText(/permanently deletes their data/i);
    await user.click(ackBox);
    expect(applyBtn).toBeEnabled();

    await user.click(applyBtn);
    await waitFor(() => {
      expect(execSpy).toHaveBeenCalledWith({
        planId: 'plan-123',
        expertModeAcknowledged: false,
        systemUninstallAcknowledged: false,
        userDataLossAcknowledged: true,
        captureSnapshotFirst: true,
      });
    });
  });

  it('shows live step-by-step progress modal and calls cancelActiveBatch immediately when Stop is clicked', async () => {
    const user = userEvent.setup();
    const cancelSpy = vi.spyOn(desktopApi, 'cancelActiveBatch').mockResolvedValue(true);

    useAppStore.getState().onBatchProgress({
      kind: 'step',
      preparingSnapshot: false,
      stepIndex: 4,
      totalSteps: 14,
      completedSteps: 3,
      succeeded: 3,
      failed: 0,
      packageId: 'com.example.demo',
      friendlyName: 'Demo User App',
      action: 'remove',
    });

    render(<App />);
    const dialog = screen.getByRole('dialog');
    expect(within(dialog).getByText('Removing 4 / 14')).toBeInTheDocument();
    expect(within(dialog).getByText('21%')).toBeInTheDocument();
    expect(within(dialog).getByText('3 done')).toBeInTheDocument();

    await user.click(within(dialog).getByRole('button', { name: 'Stop' }));
    expect(cancelSpy).toHaveBeenCalledTimes(1);
    expect(within(dialog).getByRole('button', { name: 'Stopping' })).toBeDisabled();
  });

  it('shows contextual SelectionBar actions and triggers dry-run without allowing locked packages', async () => {
    const user = userEvent.setup();
    const dryRunSpy = vi.spyOn(desktopApi, 'buildDryRun').mockResolvedValue({
      planId: 'plan-batch',
      deviceModel: 'CPH2251',
      userId: 0,
      executableSteps: [],
      blockedItems: [],
      warnings: [],
      requiresExpertAck: false,
      requiresSystemUninstallAck: false,
      requiresUserDataLossAck: false,
    });

    // Attempt to select locked package 'android' -> must be ignored by store
    useAppStore.getState().toggleSelectPackage('android');
    expect(useAppStore.getState().selectedPackages['android']).toBeUndefined();

    useAppStore.getState().toggleSelectPackage('com.facebook.system');
    render(<App />);

    const region = screen.getByRole('region', { name: /selected apps actions/i });
    expect(within(region).getByText('1 selected')).toBeInTheDocument();
    await user.click(within(region).getByRole('button', { name: 'Disable' }));

    await waitFor(() => {
      expect(dryRunSpy).toHaveBeenCalledWith({
        mode: 'safe',
        downgradeSystemUninstall: true,
        items: [{ packageId: 'com.facebook.system', action: 'disable' }],
      });
    });
  });

  it('handles 2,000-package dataset filtering and search cleanly without lag', async () => {
    const user = userEvent.setup();
    const bigRows: PackageRowDto[] = Array.from({ length: 2000 }, (_, i) => ({
      ...MOCK_ROWS[1],
      packageId: `com.synthetic.pkg${i}`,
      friendlyName: i === 1500 ? 'Target Special Utility' : `Synthetic App ${i}`,
      origin: i % 3 === 0 ? 'user' : 'system',
      tier: i % 5 === 0 ? 'recommended' : 'unknown',
    }));

    const t0 = performance.now();
    useAppStore.getState().onPackagesLoaded({
      viewGen: 1,
      userId: 0,
      rows: bigRows,
      counts: {
        total: 2000,
        user: 667,
        system: 1333,
        updatedSystem: 0,
        enabled: 2000,
        disabled: 0,
        uninstalledForUser: 0,
      },
      dynamic: useAppStore.getState().dynamicProtections!,
      coverage: useAppStore.getState().coverage,
      elapsedMs: 120,
      roundTrips: 2,
    });
    render(<App />);
    const searchInput = screen.getByPlaceholderText('Search apps...');
    await user.type(searchInput, 'Target Special');
    const elapsed = performance.now() - t0;

    expect(screen.getAllByText(/2000 total/i).length).toBeGreaterThanOrEqual(1);
    expect(elapsed).toBeLessThan(2000);
  });

  it('drops stale viewGen events when device/user view generation advances', () => {
    const s = useAppStore.getState();
    expect(s.activeViewGen).toBe(1);
    s.onDeviceSelected({
      viewGen: 2,
      sessionGen: 2,
      device: s.activeDevice!,
      users: s.users,
      preferredUserId: 0,
      unresolvedJournalCount: 0,
    });
    s.onPackagesLoaded({
      viewGen: 1,
      userId: 0,
      rows: MOCK_ROWS,
      counts: s.counts,
      dynamic: s.dynamicProtections!,
      coverage: s.coverage,
      elapsedMs: 100,
      roundTrips: 2,
    });
    expect(useAppStore.getState().rows).toHaveLength(0);
  });

  it('persists System/Light/Dark preferences in localStorage', async () => {
    const user = userEvent.setup();
    window.localStorage.clear();
    render(<App />);

    await user.click(screen.getByRole('button', { name: 'Settings' }));
    await user.click(screen.getByRole('tab', { name: 'Dark' }));
    expect(document.documentElement.classList.contains('dark')).toBe(true);
    expect(window.localStorage.getItem('appdock.ui.prefs.v2')).toContain('"theme":"dark"');

    await user.click(screen.getByRole('tab', { name: 'System' }));
    expect(window.localStorage.getItem('appdock.ui.prefs.v2')).toContain('"theme":"system"');
  });

  it('supports desktop keyboard shortcuts and respects open modals and text inputs', async () => {
    const user = userEvent.setup();
    render(<App />);

    // Sidebar exposes exactly 3 core destinations (Apps, System, Settings)
    const nav = screen.getByRole('navigation', { name: 'Main navigation' });
    expect(within(nav).getAllByRole('button')).toHaveLength(3);

    // Ctrl+H opens Recovery & Undo sheet; Escape closes it without closing Inspector
    fireEvent.keyDown(window, { key: 'h', ctrlKey: true });
    expect(await screen.findByRole('dialog', { name: /Recovery & Undo/i })).toBeInTheDocument();
    await user.keyboard('{Escape}');
    await waitFor(() =>
      expect(screen.queryByRole('dialog', { name: /Recovery & Undo/i })).not.toBeInTheDocument(),
    );

    // Ctrl+3 switches to Settings, Ctrl+1 returns to Apps
    fireEvent.keyDown(window, { key: '3', ctrlKey: true });
    await waitFor(() =>
      expect(screen.getByRole('heading', { name: 'Settings' })).toBeInTheDocument(),
    );

    fireEvent.keyDown(window, { key: '1', ctrlKey: true });
    await waitFor(() => expect(screen.getByRole('heading', { name: 'Apps' })).toBeInTheDocument());

    // Ctrl+I toggles Inspector closed
    expect(useAppStore.getState().inspectorOpen).toBe(true);
    fireEvent.keyDown(window, { key: 'i', ctrlKey: true });
    expect(useAppStore.getState().inspectorOpen).toBe(false);

    // Ctrl+K focuses search input and opens Quick Commands
    fireEvent.keyDown(window, { key: 'k', ctrlKey: true });
    const searchInput = screen.getByPlaceholderText('Search apps...');
    expect(document.activeElement).toBe(searchInput);

    // Shortcuts listed in Quick Commands (Ctrl+2, Ctrl+3, Ctrl+I, Ctrl+H) MUST work while search input is focused,
    // including on Vietnamese keyboard layouts where `e.key` is `â`/`ê` and `e.code` is `Digit2`/`Digit3`
    fireEvent.keyDown(searchInput, { key: 'â', code: 'Digit2', ctrlKey: true });
    expect(useAppStore.getState().activeTab).toBe('system');

    fireEvent.keyDown(searchInput, { key: 'ê', code: 'Digit3', ctrlKey: true });
    expect(useAppStore.getState().activeTab).toBe('settings');

    // Inside regular form inputs (non-command-palette), Ctrl+1 must NOT navigate away
    const formInput = document.createElement('input');
    document.body.appendChild(formInput);
    try {
      formInput.focus();
      fireEvent.keyDown(formInput, { key: '1', code: 'Digit1', ctrlKey: true });
      expect(useAppStore.getState().activeTab).toBe('settings');
    } finally {
      formInput.remove();
    }

    fireEvent.keyDown(window, { key: '1', code: 'Digit1', ctrlKey: true });
    expect(useAppStore.getState().activeTab).toBe('apps');

    // When modal is open, global shortcuts must be ignored
    act(() => {
      useAppStore.getState().setDryRunReport({
        planId: 'plan-shortcut-guard',
        deviceModel: 'CPH2251',
        userId: 0,
        executableSteps: [],
        blockedItems: [],
        warnings: [],
        requiresExpertAck: false,
        requiresSystemUninstallAck: false,
        requiresUserDataLossAck: false,
      });
    });
    await waitFor(() => expect(screen.getByRole('dialog')).toBeInTheDocument());
    fireEvent.keyDown(window, { key: '3', ctrlKey: true });
    expect(useAppStore.getState().activeTab).toBe('apps');
    await user.keyboard('{Escape}');
  });

  it('opens ContextMenu on right-click, locks protected apps, and routes mutations through buildDryRun', async () => {
    const user = userEvent.setup();
    const dryRunSpy = vi.spyOn(desktopApi, 'buildDryRun').mockResolvedValue({
      planId: 'plan-ctx',
      deviceModel: 'CPH2251',
      userId: 0,
      executableSteps: [],
      blockedItems: [],
      warnings: [],
      requiresExpertAck: false,
      requiresSystemUninstallAck: false,
      requiresUserDataLossAck: false,
    });

    Object.defineProperty(HTMLElement.prototype, 'getBoundingClientRect', {
      configurable: true,
      value: () => ({ width: 800, height: 600, top: 0, left: 0, bottom: 600, right: 800 }),
    });
    Object.defineProperty(HTMLElement.prototype, 'offsetHeight', {
      configurable: true,
      value: 600,
    });
    Object.defineProperty(HTMLElement.prototype, 'clientHeight', {
      configurable: true,
      value: 600,
    });

    render(<App />);

    const grid = screen.getByRole('grid', { name: /Installed applications/i });
    fireEvent.keyDown(grid, { key: 'ArrowDown' });
    expect(useAppStore.getState().focusedPackage).toBe('com.facebook.system');
    fireEvent.keyDown(grid, { key: 'ArrowUp' });
    expect(useAppStore.getState().focusedPackage).toBe('com.example.demo');
    fireEvent.keyDown(grid, { key: ' ' });
    expect(useAppStore.getState().selectedPackages['com.example.demo']).toBe(true);
    fireEvent.keyDown(grid, { key: 'Escape' });
    expect(useAppStore.getState().selectedPackages).toEqual({});

    // Right-click protected Android System row -> Disable & Remove MUST be disabled
    const lockedRow = screen.getByText('Android System').closest('[role="row"]')!;
    fireEvent.contextMenu(lockedRow, { clientX: 200, clientY: 200 });
    const lockedMenu = await screen.findByRole('menu', { name: /Actions for Android System/i });
    expect(within(lockedMenu).getByRole('menuitem', { name: /Disable App/i })).toBeDisabled();
    expect(within(lockedMenu).getByRole('menuitem', { name: /Remove App/i })).toBeDisabled();
    await user.keyboard('{Escape}');

    // Right-click unlocked Meta App Installer row -> Disable routes through buildDryRun
    const safeRow = screen.getByText('Meta App Installer').closest('[role="row"]')!;
    fireEvent.contextMenu(safeRow, { clientX: 220, clientY: 260 });
    const safeMenu = await screen.findByRole('menu', { name: /Actions for Meta App Installer/i });
    await user.click(within(safeMenu).getByRole('menuitem', { name: /Disable App/i }));

    await waitFor(() => {
      expect(dryRunSpy).toHaveBeenCalledWith({
        mode: 'safe',
        downgradeSystemUninstall: true,
        items: [{ packageId: 'com.facebook.system', action: 'disable' }],
      });
    });
  });

  it('traps focus inside ReviewChangesModal and restores focus on close', async () => {
    const user = userEvent.setup();
    render(<App />);
    const settingsBtn = screen.getByRole('button', { name: 'Settings' });
    settingsBtn.focus();
    expect(document.activeElement).toBe(settingsBtn);

    act(() => {
      useAppStore.getState().setDryRunReport({
        planId: 'plan-focus',
        deviceModel: 'CPH2251',
        userId: 0,
        executableSteps: [],
        blockedItems: [],
        warnings: [],
        requiresExpertAck: false,
        requiresSystemUninstallAck: false,
        requiresUserDataLossAck: false,
      });
    });

    const dialog = await screen.findByRole('dialog');
    expect(dialog.contains(document.activeElement)).toBe(true);

    await user.keyboard('{Escape}');
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
    expect(document.activeElement).toBe(settingsBtn);
  });

  it('clears Inspector spinner on ADB error and lets user retry cleanly', async () => {
    const user = userEvent.setup();
    const inspectSpy = vi.spyOn(desktopApi, 'inspectPackage').mockResolvedValue();
    render(<App />);

    act(() => {
      useAppStore.getState().onPackageDetailsError({
        viewGen: 1,
        packageId: 'com.facebook.system',
        error: 'ADB timeout',
      });
    });

    expect(await screen.findByText(/Could not load package details/i)).toBeInTheDocument();
    expect(screen.queryByText(/Loading info/i)).not.toBeInTheDocument();

    const retryBtn = screen.getByRole('button', { name: /Retry/i });
    await user.click(retryBtn);
    expect(inspectSpy).toHaveBeenCalledWith('com.facebook.system');
  });

  it('gates UAD-NG onboarding on AppsPage behind explicit GPL-3.0 consent checkbox', async () => {
    const user = userEvent.setup();
    const dlSpy = vi.spyOn(desktopApi, 'downloadUadCatalog').mockResolvedValue();
    render(<App />);

    const banner = screen.getByRole('region', { name: /Optional UAD-NG Community List/i });
    const dlBtn = within(banner).getByRole('button', { name: /Download UAD-NG/i });
    expect(dlBtn).toBeDisabled();

    await user.click(within(banner).getByRole('checkbox', { name: /GNU GPL-3\.0/i }));
    expect(dlBtn).toBeEnabled();

    await user.click(dlBtn);
    expect(dlSpy).toHaveBeenCalledWith(true);

    await user.click(within(banner).getByRole('button', { name: /Dismiss/i }));
    await waitFor(() =>
      expect(
        screen.queryByRole('region', { name: /Optional UAD-NG Community List/i }),
      ).not.toBeInTheDocument(),
    );
  });

  it('installs picked APK immediately with safe defaults and allows canceling active APK install', async () => {
    const user = userEvent.setup();
    vi.spyOn(desktopApi, 'pickApkFiles').mockResolvedValue(['C:\\tmp\\demo.apk']);
    const installSpy = vi.spyOn(desktopApi, 'installApks').mockResolvedValue();
    const cancelSpy = vi.spyOn(desktopApi, 'cancelActiveBatch').mockResolvedValue(true);

    render(<App />);

    await user.click(screen.getByRole('button', { name: /Install APK/i }));
    await waitFor(() => {
      expect(installSpy).toHaveBeenCalledWith({
        paths: ['C:\\tmp\\demo.apk'],
        allowDowngrade: false,
        grantRuntimePermissions: false,
      });
    });

    act(() => {
      useAppStore.getState().onApkInstall({
        running: true,
        label: 'demo.apk',
        splitCount: 1,
        outcome: null,
        detail: null,
      });
    });
    const progDialog = await screen.findByRole('dialog');
    await user.click(within(progDialog).getByRole('button', { name: 'Stop' }));
    expect(cancelSpy).toHaveBeenCalledTimes(1);
    expect(within(progDialog).getByRole('button', { name: 'Stopping' })).toBeDisabled();
    expect(within(progDialog).getByRole('button', { name: 'Stopping' })).toHaveAttribute(
      'aria-busy',
      'true',
    );
  });

  it('shows pre-install confirmation modal when APK is already installed and passes allowDowngrade on downgrade', async () => {
    const user = userEvent.setup();
    vi.spyOn(desktopApi, 'pickApkFiles').mockResolvedValue(['C:\\tmp\\termux.xapk']);
    const inspectSpy = vi.spyOn(desktopApi, 'inspectApkForInstall').mockResolvedValue({
      paths: ['C:\\tmp\\termux.xapk'],
      sourceLabel: 'termux.xapk',
      splitCount: 5,
      totalBytes: 42 * 1024 * 1024,
      packageId: 'com.termux',
      appLabel: 'Termux',
      apkVersionCode: 100,
      apkVersionName: '0.117',
      alreadyInstalled: true,
      installedLabel: 'Termux',
      installedState: 'enabled',
      installedVersionCode: 118,
      installedVersionName: '0.118.1',
      comparison: 'downgrade',
    });
    const installSpy = vi.spyOn(desktopApi, 'installApks').mockResolvedValue();

    render(<App />);

    await user.click(screen.getByRole('button', { name: /Install APK/i }));
    await waitFor(() => expect(inspectSpy).toHaveBeenCalledWith(['C:\\tmp\\termux.xapk']));
    expect(installSpy).not.toHaveBeenCalled();

    const dialog = await screen.findByRole('dialog');
    expect(within(dialog).getByText(/Older version than installed/i)).toBeInTheDocument();
    expect(within(dialog).getByText(/v0\.118\.1 \(118\)/)).toBeInTheDocument();
    expect(within(dialog).getByText(/v0\.117 \(100\)/)).toBeInTheDocument();

    await user.click(within(dialog).getByRole('button', { name: /Try downgrade/i }));
    await waitFor(() => {
      expect(installSpy).toHaveBeenCalledWith({
        paths: ['C:\\tmp\\termux.xapk'],
        allowDowngrade: true,
        grantRuntimePermissions: false,
      });
    });
  });

  it('exposes mDNS Wi-Fi scan cleanly in SettingsPage', async () => {
    const user = userEvent.setup();
    const mdnsSpy = vi.spyOn(desktopApi, 'discoverWirelessDevices').mockResolvedValue([
      {
        instanceName: 'adb-tls-1',
        ip: '192.168.1.50',
        port: 41234,
        endpoint: '192.168.1.50:41234',
        kind: 'tlsConnect',
      },
    ]);

    useAppStore.setState({ activeTab: 'settings' });
    render(<App />);

    await user.click(screen.getByRole('button', { name: /Wireless & QR/i }));
    await user.click(screen.getByRole('button', { name: /Find Phone on Wi-Fi/i }));
    expect(mdnsSpy).toHaveBeenCalledTimes(1);
    expect(await screen.findByText('192.168.1.50:41234')).toBeInTheDocument();

    // Expandable Developer options guide explains Build number steps cleanly
    expect(screen.queryByText(/Samsung \/ Google Pixel:/i)).not.toBeInTheDocument();
    await user.click(
      screen.getByRole('button', { name: /Can't find Developer options\? See how to turn it on/i }),
    );
    expect(await screen.findByText(/Samsung \/ Google Pixel:/i)).toBeInTheDocument();
  });

  it('shows all removed system apps beyond 40 and dismissible Undo banner in 2-tab RecoverySheet', async () => {
    const user = userEvent.setup();
    const removedRows: PackageRowDto[] = Array.from({ length: 45 }, (_, i) => ({
      ...MOCK_ROWS[1],
      packageId: `com.oem.removed${i}`,
      friendlyName: `Removed Sys ${i}`,
      origin: 'system',
      state: 'uninstalledForUser',
    }));
    useAppStore.setState({
      rows: removedRows,
      activeUndoProposal: {
        opId: 'op-1',
        reversibleItems: [{ packageId: 'com.facebook.system', action: 'enable' }],
        nonReversibleNotes: [],
      },
      activeUtilitySheet: 'recovery',
    });

    render(<App />);
    const dialog = await screen.findByRole('dialog', { name: /Recovery & Undo/i });
    const tabs = within(dialog).getAllByRole('tab');
    expect(tabs).toHaveLength(2);

    expect(within(dialog).queryByText('Removed Sys 44')).not.toBeInTheDocument();
    await user.click(
      within(dialog).getByRole('button', { name: /Show all removed system apps \(\+5\)/i }),
    );
    expect(within(dialog).getByText('Removed Sys 44')).toBeInTheDocument();

    await user.click(within(dialog).getByRole('button', { name: /Dismiss undo summary/i }));
    expect(useAppStore.getState().activeUndoProposal).toBeNull();
  });

  it('reports clipboard error honestly when navigator.clipboard.writeText rejects', async () => {
    const user = userEvent.setup();
    Object.defineProperty(navigator, 'clipboard', {
      configurable: true,
      value: { writeText: vi.fn().mockRejectedValue(new Error('Permission denied')) },
    });

    render(<App />);
    await user.click(screen.getByTitle(/Click to copy app ID/i));
    expect(await screen.findByText(/Could not copy com\.facebook\.system/i)).toBeInTheDocument();
  });

  it('matches Vietnamese diacritics and punctuation variants in search and updates row label live on icon event', async () => {
    expect(normalizeSearchText('PC-Covid')).toBe('pc covid');
    expect(normalizeSearchText('Trình Duyệt')).toBe('trinh duyet');
    expect(normalizeSearchText('Đang bật')).toBe('dang bat');

    useAppStore.setState({
      rows: [
        {
          ...MOCK_ROWS[1],
          packageId: 'com.mic.bluezone',
          friendlyName: 'Mic Bluezone',
          origin: 'user',
          hasLauncher: true,
        },
        {
          ...MOCK_ROWS[1],
          packageId: 'com.heytap.browser',
          friendlyName: 'Trình Duyệt',
          origin: 'system',
          hasLauncher: true,
        },
      ],
    });

    act(() => {
      useAppStore.getState().onIconEvent({
        viewGen: 0,
        packageId: 'com.mic.bluezone',
        status: 'ready',
        cacheKey: 'stale-key',
        sizeBytes: 100,
        appLabel: 'WRONG STALE',
      });
      useAppStore.getState().onIconEvent({
        viewGen: 1,
        packageId: 'com.mic.bluezone',
        status: 'ready',
        cacheKey: 'real-key',
        sizeBytes: 28_274_981,
        appLabel: 'PC-Covid',
      });
    });

    const updated = useAppStore.getState().rows.find((r) => r.packageId === 'com.mic.bluezone');
    expect(updated?.friendlyName).toBe('PC-Covid');

    const user = userEvent.setup();
    render(<App />);

    expect(screen.getByRole('tab', { name: /Home Screen \(2\)/i })).toBeInTheDocument();

    const searchInput = screen.getByPlaceholderText('Search apps...');
    await user.type(searchInput, 'PC Covid');
    await waitFor(() => {
      expect(screen.getByText('com.mic.bluezone')).toBeInTheDocument();
    });

    await user.clear(searchInput);
    await user.type(searchInput, 'trinh duyet');
    await waitFor(() => {
      expect(screen.getByText('com.heytap.browser')).toBeInTheDocument();
    });
  });

  it('renders TitleBar dropdown in document.body portal and syncs activeDevice connection on onDevicesUpdated', async () => {
    const user = userEvent.setup();
    render(<App />);

    act(() => {
      const dev = useAppStore.getState().activeDevice!;
      useAppStore.getState().onDevicesUpdated({
        devices: [{ ...dev, connection: 'wifi', transportSerial: '192.168.1.50:5555' }],
        unauthorizedSerials: [],
      });
    });
    expect(useAppStore.getState().activeDevice?.connection).toBe('wifi');

    const header = document.querySelector('header')!;
    await user.click(screen.getByRole('button', { name: /OPPO Reno6 5G · Wi-Fi/i }));
    const menu = await screen.findByRole('menu');
    expect(header.contains(menu)).toBe(false);
    expect(document.body.contains(menu)).toBe(true);
  });

  it('maps Android permissions into plain-language Vietnamese and sorts sensitive permissions first', () => {
    const mapped = formatPermissionList(
      [
        'android.permission.POST_NOTIFICATIONS',
        'android.permission.SYSTEM_ALERT_WINDOW',
        'com.android.vending.BILLING',
        'com.google.android.gms.permission.AD_ID',
      ],
      'vi',
    );
    expect(mapped[0].raw).toBe('android.permission.SYSTEM_ALERT_WINDOW');
    expect(mapped[0].sensitive).toBe(true);
    expect(mapped[0].label).toBe('Hiển thị đè lên ứng dụng khác');
    expect(mapped.some((p) => p.label === 'Gửi thông báo')).toBe(true);
  });

  it('shows streamlined 2-tab Inspector (Overview & Permissions & Data) and gates Clear Data behind mandatory acknowledgment', async () => {
    const user = userEvent.setup();
    const ctrlSpy = vi.spyOn(desktopApi, 'buildControlPlan').mockResolvedValue({
      planId: 'ctrl-clear-1',
      packageId: 'com.facebook.system',
      userId: 0,
      deviceModel: 'OPPO Reno6 5G',
      actionLabel: 'ClearData',
      previousState: 'data_bytes=4096',
      irreversible: true,
      requiresDataLossAck: true,
      requiresExpertAck: false,
      warningEn: 'PERMANENTLY deletes all app data.',
      warningVi: 'XÓA VĨNH VIỄN toàn bộ dữ liệu.',
      adbCommands: ['pm clear --user 0 com.facebook.system'],
    });
    const execSpy = vi.spyOn(desktopApi, 'executeControlPlan').mockResolvedValue('cleared');

    act(() => {
      useAppStore.getState().onPackageDetails({
        viewGen: 1,
        details: {
          packageId: 'com.facebook.system',
          versionName: '1.0',
          versionCode: 1,
          totalApkSizeBytes: 1024,
          installerPackage: 'com.android.vending',
          lastUpdateTime: '2026-12-01',
          grantedPermissions: ['android.permission.POST_NOTIFICATIONS'],
          declaredPermissions: ['android.permission.POST_NOTIFICATIONS'],
          installPermissions: [],
          runtimePermissions: [
            {
              name: 'android.permission.POST_NOTIFICATIONS',
              granted: true,
              flags: [],
              isFixed: false,
            },
          ],
          deniedPermissions: [],
          storageBytes: { appBytes: 2048, dataBytes: 4096, cacheBytes: 512 },
          clearCacheSupported: false,
          risk: {
            packageId: 'com.facebook.system',
            level: 'low',
            score: 0,
            popupAdCandidate: false,
            findings: [],
          },
        },
      });
    });

    render(<App />);

    // Friendly installer shown in Overview
    expect(screen.getByText('Google Play Store')).toBeInTheDocument();

    // Inspector has exactly 2 tabs: Overview and Permissions & Data
    const inspTabs = screen.getByRole('tablist', { name: /Inspector sections/i });
    expect(within(inspTabs).getAllByRole('tab')).toHaveLength(2);

    // Permissions & Data tab renders runtime permissions, Clear Cache unsupported, and Clear Data gate
    await user.click(within(inspTabs).getByRole('tab', { name: 'Permissions & Data' }));
    expect(await screen.findByText(/Privacy & Risk Summary/i)).toBeInTheDocument();
    expect(screen.getByText(/Send notifications/i)).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /Cache Clear Unsupported/i })).toBeDisabled();

    await user.click(screen.getByRole('button', { name: /^Clear Data$/i }));
    await waitFor(() => expect(ctrlSpy).toHaveBeenCalledTimes(1));

    const dialog = await screen.findByRole('dialog');
    const applyBtn = within(dialog).getByRole('button', { name: /Apply Change/i });
    expect(applyBtn).toBeDisabled();
    await user.click(
      within(dialog).getByRole('checkbox', { name: /permanently deletes app data/i }),
    );
    expect(applyBtn).toBeEnabled();
    await user.click(applyBtn);
    await waitFor(() => {
      expect(execSpy).toHaveBeenCalledWith({
        planId: 'ctrl-clear-1',
        dataLossAcknowledged: true,
        expertAcknowledged: false,
      });
    });
  });

  it('explains App Knowledge Database clearly in SettingsPage and groups UAD-NG Disable/Remove into overflow menu', async () => {
    const user = userEvent.setup();
    const disableSpy = vi.spyOn(desktopApi, 'setExternalCatalogEnabled').mockResolvedValue();
    const removeSpy = vi.spyOn(desktopApi, 'removeExternalCatalog').mockResolvedValue();

    useAppStore.setState({
      activeTab: 'settings',
      installedCatalogs: [
        {
          kind: 'cleanRoom',
          displayName: 'AppDock Built-in',
          version: '2026.12.2',
          license: 'Apache-2.0',
          entryCount: 412,
          enabled: true,
          hasRollback: false,
          sha256Short: 'aaaa1111',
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
          sha256Short: 'bbbb2222',
          signatureEn: 'Community',
          signatureVi: 'Cộng đồng',
        },
      ],
    });

    render(<App />);

    await user.click(screen.getByRole('button', { name: /App Descriptions/i }));
    expect(screen.getByText('App Descriptions & Safety Guide')).toBeInTheDocument();
    expect(
      screen.getByText(/Reference only — never disables or removes apps automatically/i),
    ).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Update' })).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: /Community dictionary options/i }));
    const menu = await screen.findByRole('menu', { name: /Community dictionary options/i });
    expect(within(menu).getAllByRole('menuitem')).toHaveLength(2);
    await user.click(within(menu).getByRole('menuitem', { name: /Disable Temporarily/i }));
    expect(disableSpy).toHaveBeenCalledWith(false);

    await user.click(screen.getByRole('button', { name: /Community dictionary options/i }));
    const menu2 = await screen.findByRole('menu', { name: /Community dictionary options/i });
    await user.click(within(menu2).getByRole('menuitem', { name: /Remove Community Dictionary/i }));
    expect(removeSpy).toHaveBeenCalledTimes(1);
  });

  it('supports user-initiated Software Update check in SettingsPage without auto-execution', async () => {
    const user = userEvent.setup();
    vi.spyOn(desktopApi, 'checkAppUpdate').mockResolvedValue({
      currentVersion: '1.0.0',
      latestVersion: 'v2.1.0',
      updateAvailable: true,
      releaseUrl: 'https://github.com/phohoccode/AppDock/releases/tag/v2.1.0',
      changelogExcerpt: '- Added Privacy Inspector',
      publishedAt: '2026-12-29T00:00:00Z',
      sourceNote: 'GitHub Releases API',
    });

    useAppStore.setState({ activeTab: 'settings' });
    render(<App />);
    await user.click(screen.getByRole('button', { name: /Software Updates/i }));
    await user.click(screen.getByRole('button', { name: /Check for Updates/i }));
    expect(await screen.findByText(/Update available: v2\.1\.0/i)).toBeInTheDocument();
  });

  it('collapses Sidebar via button and Ctrl+\\ and resizes Inspector while preserving selection', async () => {
    const user = userEvent.setup();
    window.localStorage.clear();
    Object.defineProperty(window, 'innerWidth', { configurable: true, writable: true, value: 1440 });
    useAppStore.getState().toggleSelectPackage('com.facebook.system');
    render(<App />);

    const aside = screen.getByRole('complementary', { name: /Sidebar/i });
    expect(aside).toHaveAttribute('data-collapsed', 'false');

    await user.click(screen.getByRole('button', { name: /Collapse sidebar/i }));
    expect(aside).toHaveAttribute('data-collapsed', 'true');
    fireEvent.keyDown(window, { key: '\\', ctrlKey: true });
    expect(aside).toHaveAttribute('data-collapsed', 'false');

    const sep = screen.getByRole('separator', { name: /Resize inspector panel/i });
    fireEvent.mouseDown(sep, { clientX: 1080 });
    fireEvent.mouseMove(window, { clientX: 1020 });
    fireEvent.mouseUp(window);
    expect(useAppStore.getState().inspectorWidth).toBe(420);
    expect(useAppStore.getState().selectedPackages['com.facebook.system']).toBe(true);
  });

  it('switches Inspector to overlay drawer on narrow windows (960px) and closes on Escape', async () => {
    const user = userEvent.setup();
    Object.defineProperty(window, 'innerWidth', { configurable: true, writable: true, value: 960 });
    render(<App />);

    expect(
      screen.queryByRole('separator', { name: /Resize inspector panel/i }),
    ).not.toBeInTheDocument();
    const inspector = screen.getByRole('complementary', { name: /Application Inspector/i });
    expect(inspector.className).toContain('fixed');

    await user.keyboard('{Escape}');
    await waitFor(() => expect(useAppStore.getState().inspectorOpen).toBe(false));

    Object.defineProperty(window, 'innerWidth', { configurable: true, writable: true, value: 1440 });
  });

  it('routes Inspector More Actions destructive items through Safety Engine and disables them on protected apps', async () => {
    const user = userEvent.setup();
    const dryRunSpy = vi.spyOn(desktopApi, 'buildDryRun').mockResolvedValue({
      planId: 'plan-more-rm',
      deviceModel: 'CPH2251',
      userId: 0,
      executableSteps: [],
      blockedItems: [],
      warnings: [],
      requiresExpertAck: false,
      requiresSystemUninstallAck: false,
      requiresUserDataLossAck: false,
    });

    render(<App />);

    await user.click(screen.getByRole('button', { name: /More Actions/i }));
    const menu = await screen.findByRole('menu', { name: /More app actions/i });
    await user.click(within(menu).getByRole('menuitem', { name: /^Uninstall App$/i }));

    await waitFor(() => {
      expect(dryRunSpy).toHaveBeenCalledWith({
        mode: 'safe',
        downgradeSystemUninstall: true,
        items: [{ packageId: 'com.facebook.system', action: 'remove' }],
      });
    });

    act(() => {
      useAppStore.getState().setFocusedPackage('android', true);
    });
    await user.click(screen.getByRole('button', { name: /More Actions/i }));
    const lockedMenu = await screen.findByRole('menu', { name: /More app actions/i });
    expect(
      within(lockedMenu).getByRole('menuitem', { name: /^Uninstall App$/i }),
    ).toBeDisabled();
    expect(
      within(lockedMenu).getByRole('menuitem', { name: /^Clear App Data$/i }),
    ).toBeDisabled();
  });

  it('benchmarks virtualized table render, search, sort, and inspector toggle across 500, 2,000, and 5,000 packages', () => {
    const sizes = [500, 2000, 5000] as const;
    const metrics: Array<{
      count: number;
      renderMs: number;
      searchMs: number;
      sortMs: number;
      inspectorToggleMs: number;
    }> = [];

    for (const count of sizes) {
      const fixture: PackageRowDto[] = Array.from({ length: count }, (_, i) => ({
        ...MOCK_ROWS[1],
        packageId: `com.bench.app${i}`,
        friendlyName: i === count - 10 ? 'Benchmark Needle App' : `Bench Utility ${i}`,
        origin: i % 4 === 0 ? 'user' : 'system',
        state: i % 10 === 0 ? 'disabled' : 'enabled',
        tier: i % 5 === 0 ? 'recommended' : i % 3 === 0 ? 'advanced' : 'unknown',
      }));

      useAppStore.setState(
        createInitialStoreState({ lang: 'en', theme: 'light', reducedEffects: true }),
      );
      seedConnectedDevice();
      useAppStore.getState().onPackagesLoaded({
        viewGen: 1,
        userId: 0,
        rows: fixture,
        counts: {
          total: count,
          user: Math.ceil(count / 4),
          system: count - Math.ceil(count / 4),
          updatedSystem: 0,
          enabled: count - Math.ceil(count / 10),
          disabled: Math.ceil(count / 10),
          uninstalledForUser: 0,
        },
        dynamic: useAppStore.getState().dynamicProtections!,
        coverage: useAppStore.getState().coverage,
        elapsedMs: 100,
        roundTrips: 1,
      });

      const tRender0 = performance.now();
      const { unmount } = render(<App />);
      const renderMs = performance.now() - tRender0;

      const tSearch0 = performance.now();
      act(() => {
        useAppStore.getState().setSearchQuery('Benchmark Needle');
      });
      const searchMs = performance.now() - tSearch0;

      act(() => {
        useAppStore.getState().setSearchQuery('');
      });

      const tSort0 = performance.now();
      act(() => {
        useAppStore.getState().toggleSort('tier');
      });
      const sortMs = performance.now() - tSort0;

      const tInsp0 = performance.now();
      act(() => {
        useAppStore.getState().setInspectorOpen(false);
        useAppStore.getState().setInspectorOpen(true);
      });
      const inspectorToggleMs = performance.now() - tInsp0;

      metrics.push({
        count,
        renderMs: Math.round(renderMs * 10) / 10,
        searchMs: Math.round(searchMs * 10) / 10,
        sortMs: Math.round(sortMs * 10) / 10,
        inspectorToggleMs: Math.round(inspectorToggleMs * 10) / 10,
      });
      unmount();
    }

    console.info('BENCHMARK_TABLE_METRICS=' + JSON.stringify(metrics));
    for (const m of metrics) {
      expect(m.searchMs).toBeLessThan(2000);
      expect(m.sortMs).toBeLessThan(2000);
    }
  });

  it('navigates to streamlined SystemPage, shows Device Health, catches Popup Ad Culprit, and confirms Private DNS via TweakReviewModal', async () => {
    const user = userEvent.setup();
    vi.spyOn(desktopApi, 'probeDeviceHealth').mockResolvedValue({
      batteryLevel: 84,
      batteryTempC: 32.5,
      batteryVoltageMv: 4180,
      batteryStatus: 'Discharging',
      batteryHealth: 'Good',
      memTotalKb: 8_000_000,
      memAvailableKb: 3_200_000,
      dataTotalKb: 120_000_000,
      dataFreeKb: 42_000_000,
      securityPatch: '2026-10-05',
      abi: 'arm64-v8a',
      hardware: 'mt6877',
      wmPhysicalSize: '1080x2400',
      wmOverrideSize: null,
      wmPhysicalDensity: 480,
      wmOverrideDensity: null,
      privateDnsMode: 'opportunistic',
      privateDnsSpecifier: null,
      windowAnimationScale: 1.0,
      transitionAnimationScale: 1.0,
      animatorDurationScale: 1.0,
    });
    vi.spyOn(desktopApi, 'findPopupAdCulprit').mockResolvedValue({
      focusedPackage: 'com.example.demo',
      focusedActivity: 'com.example.demo/.AdActivity',
      overlayWindows: [
        { packageId: 'com.example.demo', windowType: 'APPLICATION_OVERLAY', isVisible: true },
      ],
    });
    const buildTweakSpy = vi.spyOn(desktopApi, 'buildTweakPlan').mockResolvedValue({
      planId: 'tweak-dns-1',
      deviceModel: 'OPPO Reno6 5G',
      actionLabel: 'SetPrivateDns(hostname: dns.adguard-dns.com)',
      previousState: 'mode=opportunistic, host=none',
      warningEn: 'Enables DNS-over-TLS ad blocking.',
      warningVi: 'Bật DNS-over-TLS chặn quảng cáo.',
      adbCommands: [
        'settings put global private_dns_mode hostname',
        'settings put global private_dns_specifier dns.adguard-dns.com',
      ],
    });
    const execTweakSpy = vi.spyOn(desktopApi, 'executeTweakPlan').mockResolvedValue();

    render(<App />);

    await user.click(screen.getByRole('button', { name: 'System' }));
    await user.click(screen.getByRole('button', { name: /Device Health/i }));
    expect((await screen.findAllByText('84%')).length).toBeGreaterThanOrEqual(1);
    expect(screen.getByText('arm64-v8a')).toBeInTheDocument();
    // Removed bloat controls are absent
    expect(screen.queryByText(/Display Scaling/i)).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /Bootloader/i })).not.toBeInTheDocument();

    // Trigger AdGuard DNS preset -> confirm executes sealed plan
    await user.click(screen.getByRole('button', { name: /Private DNS & Speed/i }));
    await user.click(screen.getByRole('button', { name: 'AdGuard DNS' }));
    expect(buildTweakSpy).toHaveBeenCalledWith({
      kind: 'setPrivateDns',
      mode: 'hostname',
      hostname: 'dns.adguard-dns.com',
    });
    const tweakDialog = await screen.findByRole('dialog', { name: /Confirm System Tweak/i });
    await user.click(within(tweakDialog).getByRole('button', { name: /Apply Tweak/i }));
    await waitFor(() => {
      expect(execTweakSpy).toHaveBeenCalledWith('tweak-dns-1');
    });

    // Catch popup ad culprit and jump directly to Apps Inspector
    await user.click(screen.getByRole('button', { name: /Pop-up Ad Finder/i }));
    await user.click(screen.getByRole('button', { name: /Scan Now/i }));
    expect(await screen.findByText('com.example.demo/.AdActivity')).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Inspect App' }));

    expect(await screen.findByRole('heading', { name: 'Apps' })).toBeInTheDocument();
    expect(useAppStore.getState().focusedPackage).toBe('com.example.demo');
    expect(useAppStore.getState().inspectorOpen).toBe(true);
  });

  it('supports batch Restrict Background from SelectionBar through safety-gated IPC', async () => {
    const user = userEvent.setup();
    const restrictSpy = vi.spyOn(desktopApi, 'batchRestrictBackground').mockResolvedValue({
      succeeded: ['com.example.demo'],
      blocked: [],
      failed: [],
    });

    act(() => {
      useAppStore.getState().toggleSelectPackage('com.example.demo');
    });

    render(<App />);

    const bar = screen.getByRole('region', { name: /Selected apps actions/i });
    await user.click(within(bar).getByRole('button', { name: /Restrict Background/i }));

    await waitFor(() => {
      expect(restrictSpy).toHaveBeenCalledWith({
        packageIds: ['com.example.demo'],
        mode: 'safe',
      });
    });
  });

  it('offers 1-click Switch to Expert Mode when Safe Mode downgrades system uninstall to Disable', async () => {
    const user = userEvent.setup();
    const dryRunSpy = vi.spyOn(desktopApi, 'buildDryRun').mockResolvedValue({
      planId: 'expert-plan-2',
      deviceModel: 'OPPO Reno6 5G',
      userId: 0,
      executableSteps: [
        {
          packageId: 'com.facebook.system',
          friendlyName: 'Meta App Installer',
          effectiveAction: 'remove',
          reversibility: 'reversibleViaInstallExisting',
          adbCommands: ['pm uninstall --user 0 com.facebook.system'],
        },
      ],
      blockedItems: [],
      warnings: [],
      requiresExpertAck: true,
      requiresSystemUninstallAck: true,
      requiresUserDataLossAck: false,
    });

    act(() => {
      useAppStore.getState().setPendingDryRunItems([
        { packageId: 'com.facebook.system', action: 'remove' },
      ]);
      useAppStore.getState().setDryRunReport({
        planId: 'safe-downgraded-1',
        deviceModel: 'OPPO Reno6 5G',
        userId: 0,
        executableSteps: [
          {
            packageId: 'com.facebook.system',
            friendlyName: 'Meta App Installer',
            effectiveAction: 'disable',
            reversibility: 'reversibleViaEnable',
            adbCommands: ['pm disable-user --user 0 com.facebook.system'],
          },
        ],
        blockedItems: [],
        warnings: [
          {
            en: 'Safe Mode downgraded system uninstall to Disable.',
            vi: 'Chế độ An toàn đã chuyển gỡ app hệ thống sang Tắt.',
          },
        ],
        requiresExpertAck: false,
        requiresSystemUninstallAck: false,
        requiresUserDataLossAck: false,
      });
    });

    render(<App />);
    const switchBtn = await screen.findByRole('button', { name: /Switch to Expert Mode/i });
    await user.click(switchBtn);

    await waitFor(() => {
      expect(useAppStore.getState().safetyMode).toBe('expert');
      expect(dryRunSpy).toHaveBeenCalledWith({
        mode: 'expert',
        downgradeSystemUninstall: true,
        items: [{ packageId: 'com.facebook.system', action: 'remove' }],
      });
    });
  });

  it('enforces Apple HIG Minimal Toolbar: 3 primary tabs, 3-group Filter Popover, and contextual Safe Selection without protected apps', async () => {
    const user = userEvent.setup();

    act(() => {
      useAppStore.getState().setInspectorOpen(false);
    });
    render(<App />);

    // 1. Primary Facet Tree Quick Views has EXACTLY 3 tabs: All, Home Screen, Safe to Clean
    const primaryTabs = screen.getByRole('tablist', { name: /Primary app views/i });
    const tabs = within(primaryTabs).getAllByRole('tab');
    expect(tabs).toHaveLength(3);
    expect(tabs[0]).toHaveTextContent(/^All\s*3$/);
    expect(tabs[1]).toHaveTextContent(/^Home Screen/);
    expect(tabs[2]).toHaveTextContent(/^Safe to Clean/);

    // 2. Select All Safe is NOT rendered on the All tab
    expect(screen.queryByRole('button', { name: /Select All Safe/i })).not.toBeInTheDocument();

    // 3. Compact icon buttons work cleanly
    await user.click(screen.getByRole('button', { name: 'Show Inspector' }));
    expect(useAppStore.getState().inspectorOpen).toBe(true);
    await user.click(screen.getByRole('button', { name: 'Hide Inspector' }));
    expect(useAppStore.getState().inspectorOpen).toBe(false);

    // 4. Filter Popover stays hidden while Facet Tree is open (no duplicate UI),
    //    inline Reset button appears in Facet Tree when filters are active,
    //    and Filter Popover appears as 3-group fallback when Facet Tree is collapsed
    expect(screen.queryByRole('button', { name: /Filters/i })).not.toBeInTheDocument();
    const facetAside = screen.getByRole('complementary', { name: /App Filters Tree/i });
    await user.click(within(facetAside).getByRole('button', { name: /^Installed/i }));
    const inlineResetBtn = within(facetAside).getByRole('button', { name: /^Reset$/i });
    await user.click(inlineResetBtn);
    expect(useAppStore.getState().originFilter).toBe('all');

    await user.click(screen.getByRole('button', { name: /Collapse sidebar/i }));
    await user.click(screen.getByRole('button', { name: /Filters/i }));
    const pop = await screen.findByRole('dialog', { name: /Application Filters/i });
    expect(within(pop).getByText(/Application Type/i)).toBeInTheDocument();
    expect(within(pop).getByText(/^Status$/i)).toBeInTheDocument();
    expect(within(pop).getByText(/Safety Classification/i)).toBeInTheDocument();
    expect(within(pop).queryByText(/Risk Indicators/i)).not.toBeInTheDocument();

    await user.click(within(pop).getByRole('tab', { name: 'Installed' }));
    await user.click(within(pop).getByRole('button', { name: 'Active' }));
    expect(screen.getByLabelText(/2 active filters/i)).toBeInTheDocument();
    expect(screen.getByText('Demo User App')).toBeInTheDocument();
    expect(screen.queryByText('Meta App Installer')).not.toBeInTheDocument();

    await user.click(within(pop).getByRole('button', { name: /Reset Filters/i }));
    await user.keyboard('{Escape}');
    await user.click(screen.getByRole('button', { name: /Expand sidebar/i }));

    // 5. Switching to Safe to Clean tab reveals contextual bottom bar; protected & unknown apps are NEVER selected
    const restoredTabs = within(
      screen.getByRole('tablist', { name: /Primary app views/i }),
    ).getAllByRole('tab');
    await user.click(restoredTabs[2]);
    const safeRegion = await screen.findByRole('region', { name: /Safe to clean suggestions/i });
    await user.click(within(safeRegion).getByRole('button', { name: /Select All Safe/i }));

    act(() => {
      useAppStore.getState().selectAllSafeRecommended(['android', 'com.example.demo']);
    });
    expect(useAppStore.getState().selectedPackages).toEqual({ 'com.facebook.system': true });
    expect(screen.getByRole('region', { name: /Selected apps actions/i })).toBeInTheDocument();
  });

  it('enforces enlarged unified heights across side-by-side action rows', async () => {
    const user = userEvent.setup();
    vi.spyOn(desktopApi, 'probeDeviceHealth').mockResolvedValue({
      batteryLevel: 82,
      batteryTempC: 31.2,
      batteryVoltageMv: 4120,
      batteryStatus: 'Discharging',
      batteryHealth: 'Good',
      memTotalKb: 8 * 1024 * 1024,
      memAvailableKb: 3 * 1024 * 1024,
      dataTotalKb: 128 * 1024 * 1024,
      dataFreeKb: 42 * 1024 * 1024,
      abi: 'arm64-v8a',
      hardware: 'qcom',
      securityPatch: '2026-03-01',
      wmPhysicalSize: '1080x2400',
      wmOverrideSize: null,
      wmPhysicalDensity: 440,
      wmOverrideDensity: null,
      privateDnsMode: 'off',
      privateDnsSpecifier: null,
      windowAnimationScale: 1,
      transitionAnimationScale: 1,
      animatorDurationScale: 1,
    });

    act(() => {
      useAppStore.setState({
        installedCatalogs: [
          {
            kind: 'cleanRoom',
            displayName: 'AppDock Built-in',
            version: '1.0.0',
            license: 'Apache-2.0',
            entryCount: 412,
            enabled: true,
            hasRollback: false,
            sha256Short: 'abcdef12',
            signatureEn: 'Embedded',
            signatureVi: 'Tích hợp sẵn',
          },
          {
            kind: 'externalUadNg',
            displayName: 'UAD-NG',
            version: '2026-03',
            license: 'GPL-3.0',
            entryCount: 5400,
            enabled: true,
            hasRollback: false,
            sha256Short: '12345678',
            signatureEn: 'TLS + Schema',
            signatureVi: 'TLS + Schema',
          },
        ],
      });
      useAppStore.getState().toggleSelectPackage('com.example.demo');
    });

    render(<App />);

    // 1. TitleBar controls all share --control-h-md
    const titleBarControls = [
      screen.getByRole('button', { name: /OPPO Reno6 5G/i }),
      screen.getByRole('button', { name: 'Refresh' }),
      screen.getByRole('button', { name: /Install APK/i }),
      screen.getByRole('button', { name: 'Minimize' }),
      screen.getByRole('button', { name: 'Maximize' }),
      screen.getByRole('button', { name: 'Close' }),
    ];
    for (const el of titleBarControls) {
      expect(el.className).toContain('h-[var(--control-h-md)]');
    }

    // 2. TitleBar Omni-Command search shell & Apps Command Strip all share --control-h-md
    const searchInput = screen.getByRole('textbox', { name: 'Search apps' });
    const collapseBtn = screen.getByRole('button', { name: /Collapse sidebar/i });
    const inspectorToggleBtn = screen.getByRole('button', { name: /Hide Inspector/i });
    expect(searchInput.parentElement?.className).toContain('h-[var(--control-h-md)]');
    for (const btn of [collapseBtn, inspectorToggleBtn]) {
      expect(btn.className).toContain('h-[var(--control-h-md)]');
    }
    await user.click(collapseBtn);
    const filterBtn = screen.getByRole('button', { name: /Filters/i });
    expect(filterBtn.className).toContain('h-[var(--control-h-md)]');
    await user.click(screen.getByRole('button', { name: /Expand sidebar/i }));

    // 3. SelectionBar: Clear + batch action buttons all share --control-h-md
    const selBar = screen.getByRole('region', { name: /Selected apps actions/i });
    for (const btn of within(selBar).getAllByRole('button')) {
      expect(btn.className).toContain('h-[var(--control-h-md)]');
    }

    // 4. SettingsPage: Wi-Fi primary actions, Developer guide toggle, Manual Connection inputs & buttons, and UAD Update + More all share --control-h-md
    await user.click(screen.getByRole('button', { name: 'Settings' }));
    await user.click(screen.getByRole('button', { name: /Wireless & QR/i }));
    const qrBtn = screen.getByRole('button', { name: /Connect with QR Code/i });
    const scanBtn = screen.getByRole('button', { name: /Find Phone on Wi-Fi/i });
    for (const btn of [qrBtn, scanBtn]) {
      expect(btn.className).toContain('h-[var(--control-h-md)]');
    }
    await user.click(screen.getByRole('button', { name: /Manual Connection \/ Android TV/i }));
    const wifiInput = screen.getByPlaceholderText('192.168.1.42:5555');
    const connectBtn = screen.getByRole('button', { name: /^Connect$/i });
    const pairBtn = screen.getByRole('button', { name: /^Pair$/i });
    expect(wifiInput.parentElement?.className).toContain('h-[var(--control-h-md)]');
    for (const btn of [connectBtn, pairBtn]) {
      expect(btn.className).toContain('h-[var(--control-h-md)]');
    }
    await user.click(screen.getByRole('button', { name: /App Descriptions/i }));
    const updateBtn = screen.getByRole('button', { name: /^Update$/i });
    const catalogMoreBtn = screen.getByRole('button', { name: /Community dictionary options/i });
    for (const btn of [updateBtn, catalogMoreBtn]) {
      expect(btn.className).toContain('h-[var(--control-h-md)]');
    }

    // 5. SystemPage: Header Reboot and Custom Private DNS input + Set Host all share --control-h-md
    await user.click(screen.getByRole('button', { name: 'System' }));
    await user.click(screen.getByRole('button', { name: /Private DNS & Speed/i }));
    const rebootBtn = screen.getByRole('button', { name: /^Reboot$/i });
    const customDnsInput = screen.getByRole('textbox', { name: /Custom DNS server/i });
    const setHostBtn = screen.getByRole('button', { name: /Set Host/i });
    expect(customDnsInput.parentElement?.className).toContain('h-[var(--control-h-md)]');
    for (const btn of [rebootBtn, setHostBtn]) {
      expect(btn.className).toContain('h-[var(--control-h-md)]');
    }

    // 6. ProgressModal Completion Dialog footer: Scan Again, Undo, Done all share --control-h-md
    act(() => {
      useAppStore.getState().setActionCompletion({
        id: 99,
        kind: 'batch',
        outcome: 'success',
        primaryAction: 'disable',
        titleEn: 'Disabled 1 app successfully',
        titleVi: 'Đã tắt thành công 1 ứng dụng',
        items: [
          {
            packageId: 'com.facebook.system',
            friendlyName: 'Meta App Installer',
            action: 'disable',
            status: 'succeeded',
          },
        ],
        opId: 'op-height-check',
        canUndo: true,
        canRecheckAudit: true,
      });
    });
    const compDialog = await screen.findByRole('dialog', {
      name: /Disabled 1 app successfully/i,
    });
    for (const btn of [
      within(compDialog).getByRole('button', { name: /Scan Again/i }),
      within(compDialog).getByRole('button', { name: /Undo/i }),
      within(compDialog).getByRole('button', { name: /^Done$/i }),
    ]) {
      expect(btn.className).toContain('h-[var(--control-h-md)]');
    }
    await user.click(within(compDialog).getByRole('button', { name: /^Done$/i }));

    // 7. ReviewChangesModal footer: Cancel & Apply Changes share --control-h-md
    act(() => {
      useAppStore.getState().setDryRunReport({
        planId: 'plan-height-check',
        deviceModel: 'OPPO Reno6 5G',
        userId: 0,
        executableSteps: [
          {
            packageId: 'com.facebook.system',
            friendlyName: 'Meta App Installer',
            effectiveAction: 'disable',
            reversibility: 'reversibleViaEnable',
            adbCommands: ['pm disable-user --user 0 com.facebook.system'],
          },
        ],
        blockedItems: [],
        warnings: [],
        requiresExpertAck: false,
        requiresSystemUninstallAck: false,
        requiresUserDataLossAck: false,
      });
    });
    const revDialog = await screen.findByRole('dialog');
    for (const btn of [
      within(revDialog).getByRole('button', { name: /Cancel/i }),
      within(revDialog).getByRole('button', { name: /Apply Changes/i }),
    ]) {
      expect(btn.className).toContain('h-[var(--control-h-md)]');
    }
  });

  it('excludes UAD-NG community Recommended entries from Safe to Clean by default and labels them Optional (UAD)', async () => {
    const user = userEvent.setup();
    const communityRow: PackageRowDto = {
      packageId: 'com.debug.loggerui',
      friendlyName: 'DebugLoggerUI',
      origin: 'system',
      state: 'enabled',
      baseApkPath: '/system/app/DebugLoggerUI/base.apk',
      tier: 'recommended',
      confidence: 'community',
      sourceKind: 'externalUadNg',
      safetyLocked: false,
      lockReason: null,
      summaryEn: 'Community-listed logging utility.',
      summaryVi: 'Tiện ích ghi log từ danh mục cộng đồng.',
      summaryUrls: [],
      impactEn: 'Community recommendation.',
      impactVi: 'Khuyến nghị cộng đồng.',
      neededBy: [],
      sourceLabelEn: 'UAD-NG (GPL-3.0, user-imported)',
      sourceLabelVi: 'UAD-NG (GPL-3.0, người dùng nạp)',
      conflicts: [],
    };
    const verifiedRow: PackageRowDto = {
      ...MOCK_ROWS[1],
      confidence: 'verified',
      sourceKind: 'appDockCatalog',
    };

    act(() => {
      useAppStore.getState().onPackagesLoaded({
        viewGen: 2,
        userId: 0,
        rows: [MOCK_ROWS[0], verifiedRow, communityRow, MOCK_ROWS[2]],
        counts: {
          total: 4,
          user: 1,
          system: 3,
          updatedSystem: 0,
          enabled: 4,
          disabled: 0,
          uninstalledForUser: 0,
        },
        dynamic: {
          allMandatoryVerified: true,
          unverifiedDomains: [],
          activeLauncher: 'com.android.launcher',
          activeIme: 'com.vng.inputmethod.labankey',
          activeWebview: 'com.google.android.webview',
        },
        coverage: {
          totalPackages: 4,
          classifiedPackages: 3,
          unknownPackages: 1,
          classifiedPercent: 75,
          recommended: 2,
          optional: 0,
          advanced: 0,
          expert: 0,
          unsafeTier: 1,
          conflictCount: 0,
        },
        elapsedMs: 100,
        roundTrips: 2,
      });
      useAppStore.getState().setInspectorOpen(false);
    });

    render(<App />);

    // 1. In All tab, community-recommended app is labeled Community Tip, never Safe to Clean
    expect(screen.getByText('Community Tip')).toBeInTheDocument();

    // 2. Safe to Clean tab count is strictly 1 (only verified AppDock bloatware)
    const primaryTabs = screen.getByRole('tablist', { name: /Primary app views/i });
    const safeTab = within(primaryTabs).getByRole('tab', { name: /Safe to Clean \(1\)/i });
    await user.click(safeTab);

    expect(screen.getByText('Meta App Installer')).toBeInTheDocument();
    expect(screen.queryByText('DebugLoggerUI')).not.toBeInTheDocument();

    // Select All Safe never selects the hidden community row
    act(() => {
      useAppStore
        .getState()
        .selectAllSafeRecommended(['com.facebook.system', 'com.debug.loggerui']);
    });
    expect(useAppStore.getState().selectedPackages).toEqual({ 'com.facebook.system': true });
    act(() => {
      useAppStore.getState().clearSelection();
    });

    // 3. Opting in via Show Community Tips (+1) reveals DebugLoggerUI while keeping its Community Tip badge
    await user.click(screen.getByRole('button', { name: /Show Community Tips \(\+1\)/i }));
    expect(within(primaryTabs).getByRole('tab', { name: /Safe to Clean \(2\)/i })).toBeInTheDocument();
    expect(screen.getByText('DebugLoggerUI')).toBeInTheDocument();
    expect(screen.getByText('Community Tip')).toBeInTheDocument();

    // 4. Switching back to Verified Only hides it again
    await user.click(screen.getByRole('button', { name: /Verified Only/i }));
    expect(screen.queryByText('DebugLoggerUI')).not.toBeInTheDocument();
  });

  it('displays © phohoccode GitHub link and GitHub release version in Sidebar footer', async () => {
    const user = userEvent.setup();
    const openSpy = vi.spyOn(desktopApi, 'openExternalUrl').mockResolvedValue();

    render(<App />);

    const ghBtn = screen.getByRole('button', { name: /© phohoccode/i });
    const verBtn = screen.getByRole('button', {
      name: new RegExp(`v${APP_VERSION.replace(/\./g, '\\.')}`, 'i'),
    });
    expect(ghBtn).toBeInTheDocument();
    expect(verBtn).toBeInTheDocument();

    await user.click(ghBtn);
    expect(openSpy).toHaveBeenCalledWith('https://github.com/phohoccode/AppDock');

    act(() => {
      useAppStore.getState().setUpdateCheckResult({
        currentVersion: '1.0.0',
        latestVersion: 'v1.1.0',
        updateAvailable: true,
        releaseUrl: 'https://github.com/phohoccode/AppDock/releases/tag/v1.1.0',
        changelogExcerpt: 'New release',
        publishedAt: '2026-12-30T00:00:00Z',
        sourceNote: 'GitHub Releases API',
      });
    });

    const updatedVerBtn = screen.getByRole('button', { name: /v1\.0\.0 → v1\.1\.0/i });
    await user.click(updatedVerBtn);
    expect(openSpy).toHaveBeenCalledWith(
      'https://github.com/phohoccode/AppDock/releases/tag/v1.1.0',
    );
  });

  it('encodes valid ISO/IEC 18004 QR matrix with finder patterns for Android Wireless Debugging payload', () => {
    const payload = 'WIFI:T:ADB;S:appdock-1a2b3c;P:A9K2M4X8;;';
    const matrix = encodeQrMatrix(payload);
    const n = matrix.length;
    expect(n).toBeGreaterThanOrEqual(29);
    expect(matrix.every((row) => row.length === n)).toBe(true);

    // Top-left 7x7 finder outer border must all be dark, center 3x3 dark, ring at offset 1 light
    for (let i = 0; i < 7; i++) {
      expect(matrix[0][i]).toBe(true);
      expect(matrix[6][i]).toBe(true);
      expect(matrix[i][0]).toBe(true);
      expect(matrix[i][6]).toBe(true);
      // Top-right finder border
      expect(matrix[0][n - 7 + i]).toBe(true);
      // Bottom-left finder border
      expect(matrix[n - 7][i]).toBe(true);
    }
    expect(matrix[1][1]).toBe(false);
    expect(matrix[3][3]).toBe(true);
  });

  it('runs Smart Lag & Bloatware Doctor in SystemPage, routes bloatware to Safety Engine, and shows Before -> After delta', async () => {
    const user = userEvent.setup();
    vi.spyOn(desktopApi, 'probeDeviceHealth').mockResolvedValue({
      batteryLevel: 80,
      batteryTempC: 31,
      batteryVoltageMv: 4100,
      batteryStatus: 'Discharging',
      batteryHealth: 'Good',
      memTotalKb: 8_000_000,
      memAvailableKb: 2_000_000,
      dataTotalKb: 120_000_000,
      dataFreeKb: 50_000_000,
      securityPatch: null,
      abi: 'arm64-v8a',
      hardware: 'qcom',
      wmPhysicalSize: '1080x2400',
      wmOverrideSize: null,
      wmPhysicalDensity: 480,
      wmOverrideDensity: null,
      privateDnsMode: 'off',
      privateDnsSpecifier: null,
      windowAnimationScale: 1,
      transitionAnimationScale: 1,
      animatorDurationScale: 1,
    });
    const auditSpy = vi
      .spyOn(desktopApi, 'runDeviceAudit')
      .mockResolvedValueOnce({
        memTotalKb: 8_000_000,
        memAvailableKb: 2_000_000,
        activeServicesCount: 18,
        totalReclaimableKb: 96 * 1024,
        bloatRamHogs: [
          {
            packageId: 'com.facebook.system',
            friendlyName: 'Meta App Installer',
            tier: 'recommended',
            pssKb: 96 * 1024,
            hasBackgroundService: true,
            recommendedAction: 'disable',
            reasonEn: 'Recommended bloatware using 96 MB RAM & active background service',
            reasonVi: 'Bloatware nên dọn chiếm 96 MB RAM & chạy dịch vụ nền',
          },
        ],
        adwareSuspects: [],
        backgroundDrainers: [],
      })
      .mockResolvedValueOnce({
        memTotalKb: 8_000_000,
        memAvailableKb: 2_250_000,
        activeServicesCount: 14,
        totalReclaimableKb: 0,
        bloatRamHogs: [],
        adwareSuspects: [],
        backgroundDrainers: [],
      });
    const dryRunSpy = vi.spyOn(desktopApi, 'buildDryRun').mockResolvedValue({
      planId: 'doctor-plan-1',
      deviceModel: 'OPPO Reno6 5G',
      userId: 0,
      executableSteps: [],
      blockedItems: [],
      warnings: [],
      requiresExpertAck: false,
      requiresSystemUninstallAck: false,
      requiresUserDataLossAck: false,
    });

    useAppStore.setState({ activeTab: 'system' });
    render(<App />);

    await user.click(screen.getByRole('button', { name: /Diagnose Phone/i }));
    await waitFor(() => expect(auditSpy).toHaveBeenCalledTimes(1));
    expect(await screen.findByText('Meta App Installer')).toBeInTheDocument();

    // Recommended bloat hog is pre-checked -> Review & Disable routes through buildDryRun
    await user.click(screen.getByRole('button', { name: /Review & Disable \(1\)/i }));
    await waitFor(() => {
      expect(dryRunSpy).toHaveBeenCalledWith({
        mode: 'safe',
        downgradeSystemUninstall: true,
        items: [{ packageId: 'com.facebook.system', action: 'disable' }],
      });
    });

    // Scan Again shows Before -> After RAM & Service delta
    await user.click(screen.getByRole('button', { name: /Scan Again/i }));
    await waitFor(() => expect(auditSpy).toHaveBeenCalledTimes(2));
    expect((await screen.findAllByText(/\+244 MB/i)).length).toBeGreaterThanOrEqual(1);
    expect(screen.getByText(/18 → 14 \(-4\)/i)).toBeInTheDocument();
  });

  it('starts and stops Live Ad Trap in SystemPage and respects safetyLocked guards on timeline hits', async () => {
    const user = userEvent.setup();
    vi.spyOn(desktopApi, 'probeDeviceHealth').mockResolvedValue({
      batteryLevel: 90,
      batteryTempC: 30,
      batteryVoltageMv: 4200,
      batteryStatus: 'Charging',
      batteryHealth: 'Good',
      memTotalKb: 8_000_000,
      memAvailableKb: 3_000_000,
      dataTotalKb: 100_000_000,
      dataFreeKb: 40_000_000,
      securityPatch: null,
      abi: null,
      hardware: null,
      wmPhysicalSize: null,
      wmOverrideSize: null,
      wmPhysicalDensity: null,
      wmOverrideDensity: null,
      privateDnsMode: null,
      privateDnsSpecifier: null,
      windowAnimationScale: null,
      transitionAnimationScale: null,
      animatorDurationScale: null,
    });
    const startSpy = vi.spyOn(desktopApi, 'startLiveAdTrap').mockResolvedValue();
    const stopSpy = vi.spyOn(desktopApi, 'stopLiveAdTrap').mockResolvedValue();

    useAppStore.setState({ activeTab: 'system' });
    render(<App />);

    await user.click(screen.getByRole('button', { name: /Pop-up Ad Finder/i }));
    await user.click(screen.getByRole('button', { name: /Watch for Ads \(30s\)/i }));
    expect(startSpy).toHaveBeenCalledWith(30);

    act(() => {
      useAppStore.getState().onAdTrapEvent({
        running: true,
        remainingSecs: 24,
        hit: {
          timestamp: '14:22:05',
          packageId: 'com.sneaky.adapp',
          friendlyName: 'Sneaky Ad App',
          kind: 'overlay',
          detail: 'APPLICATION_OVERLAY',
          safetyLocked: false,
        },
      });
      useAppStore.getState().onAdTrapEvent({
        running: true,
        remainingSecs: 23,
        hit: {
          timestamp: '14:22:06',
          packageId: 'android',
          friendlyName: 'Android System',
          kind: 'foreground',
          detail: 'android/.SystemUi',
          safetyLocked: true,
        },
      });
    });

    expect(await screen.findByText('Sneaky Ad App')).toBeInTheDocument();
    expect(screen.getByText('Android System')).toBeInTheDocument();
    // Only Sneaky Ad App gets Disable/Remove buttons; safetyLocked Android System does not
    expect(screen.getAllByRole('button', { name: 'Disable' })).toHaveLength(1);
    expect(screen.getAllByRole('button', { name: 'Remove' })).toHaveLength(1);

    await user.click(screen.getByRole('button', { name: /Stop \(23s\)/i }));
    expect(stopSpy).toHaveBeenCalledTimes(1);
  });

  it('shows OTA Bloatware Guard strip in AppsPage, routes Review & Re-disable through Safety Engine, and supports dismiss', async () => {
    const user = userEvent.setup();
    const dryRunSpy = vi.spyOn(desktopApi, 'buildDryRun').mockResolvedValue({
      planId: 'ota-plan-1',
      deviceModel: 'OPPO Reno6 5G',
      userId: 0,
      executableSteps: [],
      blockedItems: [],
      warnings: [],
      requiresExpertAck: false,
      requiresSystemUninstallAck: false,
      requiresUserDataLossAck: false,
    });

    act(() => {
      useAppStore.getState().onOtaDrift({
        viewGen: 1,
        items: [
          {
            packageId: 'com.facebook.system',
            friendlyName: 'Meta App Installer',
            previousAction: 'Disable',
            actedAt: '2026-12-28T10:00:00Z',
          },
        ],
      });
    });

    render(<App />);

    const otaBanner = screen.getByRole('region', { name: /Re-enabled Apps Alert/i });
    expect(within(otaBanner).getByText(/1 previously disabled app\(s\) turned back on/i)).toBeInTheDocument();

    await user.click(within(otaBanner).getByRole('button', { name: /Review & Re-disable/i }));
    await waitFor(() => {
      expect(dryRunSpy).toHaveBeenCalledWith({
        mode: 'safe',
        downgradeSystemUninstall: true,
        items: [{ packageId: 'com.facebook.system', action: 'disable' }],
      });
    });

    await user.click(within(otaBanner).getByRole('button', { name: /Dismiss OTA alert/i }));
    expect(screen.queryByRole('region', { name: /Re-enabled Apps Alert/i })).not.toBeInTheDocument();
  });

  it('opens QrPairingModal from SettingsPage, renders QR SVG, updates live status, and cancels on Escape', async () => {
    const user = userEvent.setup();
    const startQrSpy = vi.spyOn(desktopApi, 'startQrPairing').mockResolvedValue({
      qrText: 'WIFI:T:ADB;S:appdock-abc123;P:Z9X8C7V6;;',
      serviceName: 'appdock-abc123',
      timeoutSecs: 120,
    });
    const cancelQrSpy = vi.spyOn(desktopApi, 'cancelQrPairing').mockResolvedValue();

    useAppStore.setState({ activeTab: 'settings' });
    render(<App />);

    await user.click(screen.getByRole('button', { name: /Wireless & QR/i }));
    await user.click(screen.getByRole('button', { name: /Connect with QR Code/i }));
    await waitFor(() => expect(startQrSpy).toHaveBeenCalledTimes(1));

    const dialog = await screen.findByRole('dialog', { name: /Pair over Wi-Fi \(QR Code\)/i });
    expect(within(dialog).getByRole('img', { name: /Android Wireless Debugging QR Code/i })).toBeInTheDocument();

    act(() => {
      useAppStore.getState().onQrPairingStatus({
        stage: 'pairing',
        endpoint: '192.168.1.50:37123',
        messageEn: 'Pairing with 192.168.1.50:37123...',
        messageVi: 'Đang ghép đôi với 192.168.1.50:37123...',
      });
    });
    expect(await within(dialog).findByText(/Pairing with 192\.168\.1\.50:37123/i)).toBeInTheDocument();

    await user.keyboard('{Escape}');
    await waitFor(() => expect(cancelQrSpy).toHaveBeenCalledTimes(1));
    expect(useAppStore.getState().qrPairingOpen).toBe(false);
  });

  it('immediately removes disabled apps from Smart Lag Doctor & shows celebratory Completion Dialog with itemized apps', async () => {
    const user = userEvent.setup();
    vi.spyOn(desktopApi, 'probeDeviceHealth').mockResolvedValue({
      batteryLevel: 85,
      batteryTempC: 31,
      batteryVoltageMv: 4180,
      batteryStatus: 'Discharging',
      batteryHealth: 'Good',
      memTotalKb: 8_000_000,
      memAvailableKb: 3_000_000,
      dataTotalKb: 120_000_000,
      dataFreeKb: 50_000_000,
      securityPatch: null,
      abi: 'arm64-v8a',
      hardware: 'qcom',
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
    vi.spyOn(desktopApi, 'runDeviceAudit').mockResolvedValue({
      memTotalKb: 8_000_000,
      memAvailableKb: 3_000_000,
      activeServicesCount: 15,
      totalReclaimableKb: 96 * 1024,
      bloatRamHogs: [
        {
          packageId: 'com.facebook.system',
          friendlyName: 'Meta App Installer',
          tier: 'recommended',
          pssKb: 96 * 1024,
          hasBackgroundService: true,
          recommendedAction: 'disable',
          reasonEn: 'Recommended bloatware using 96 MB RAM',
          reasonVi: 'Bloatware chiếm 96 MB RAM',
        },
      ],
      adwareSuspects: [],
      backgroundDrainers: [],
    });

    useAppStore.setState({
      activeTab: 'system',
      activeUndoProposal: {
        opId: 'stale-op',
        reversibleItems: [{ packageId: 'com.facebook.system', action: 'enable' }],
        nonReversibleNotes: [],
      },
    });
    render(<App />);

    // Active DNS & Animation Speed presets reflect live deviceHealth state in DNS tool
    await user.click(screen.getByRole('button', { name: /Private DNS & Speed/i }));
    expect(await screen.findByText('dns.adguard-dns.com')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'AdGuard DNS' })).toHaveAttribute(
      'aria-pressed',
      'true',
    );
    expect(screen.getByRole('button', { name: /0\.5× Faster/i })).toHaveAttribute(
      'aria-pressed',
      'true',
    );

    await user.click(screen.getByRole('button', { name: /Speed & RAM/i }));
    await user.click(screen.getByRole('button', { name: /Diagnose Phone/i }));
    expect(await screen.findByText('Meta App Installer')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /Review & Disable \(1\)/i })).toBeInTheDocument();

    // Simulate backend verified delta + batch completion
    act(() => {
      useAppStore.getState().onPackageDelta({
        viewGen: 1,
        packageId: 'com.facebook.system',
        present: true,
        origin: 'system',
        state: 'disabled',
      });
      useAppStore.getState().onBatchFinished({
        opId: 'op-disable-1',
        status: 'completed',
        total: 1,
        succeeded: 1,
        failed: 0,
        completedItems: [
          {
            packageId: 'com.facebook.system',
            friendlyName: 'Meta App Installer',
            action: 'disable',
          },
        ],
        failures: [],
      });
    });

    // Completion dialog appears listing the disabled app & estimated RAM freed
    const doneDialog = await screen.findByRole('dialog', {
      name: /Disabled 1 app successfully/i,
    });
    expect(within(doneDialog).getByText('Meta App Installer')).toBeInTheDocument();
    expect(within(doneDialog).getByText(/Est\. ~96 MB RAM freed/i)).toBeInTheDocument();
    expect(within(doneDialog).getByRole('button', { name: /Scan Again/i })).toBeInTheDocument();
    expect(within(doneDialog).getByRole('button', { name: /Undo/i })).toBeInTheDocument();

    // Stale Undo proposal was automatically cleared and bloatRamHogs is now empty
    expect(useAppStore.getState().activeUndoProposal).toBeNull();
    expect(useAppStore.getState().deviceAudit?.bloatRamHogs).toHaveLength(0);

    await user.click(within(doneDialog).getByRole('button', { name: 'Done' }));
    await waitFor(() =>
      expect(screen.queryByRole('dialog', { name: /Disabled 1 app successfully/i })).not.toBeInTheDocument(),
    );
    expect(screen.getByText(/Your phone looks clean/i)).toBeInTheDocument();
  });

  it('formats raw Android tweak, control, process, DNS, and battery strings into plain Vietnamese and English', () => {
    expect(formatTweakLabel('SetPrivateDns:hostname=dns.adguard-dns.com', 'vi')).toBe(
      'Bật DNS chặn quảng cáo (dns.adguard-dns.com)',
    );
    expect(formatTweakLabel('SetAnimationScales:0.50/0.50/0.50', 'vi')).toBe(
      'Tăng tốc hiệu ứng màn hình (0.5×)',
    );
    expect(formatTweakLabel('SafeReboot:reboot', 'en')).toBe('Reboot Phone');
    expect(formatTweakPrevState('mode=opportunistic, host=none', 'vi')).toBe('Tự động');
    expect(formatTweakPrevState('1.00/1.00/1.00', 'vi')).toBe('1.0× (Mặc định)');

    expect(formatControlLabel('ClearData', 'vi')).toBe('Xóa toàn bộ dữ liệu ứng dụng');
    expect(formatControlLabel('GrantPerm:android.permission.CAMERA', 'vi')).toContain('Cấp quyền:');
    expect(formatControlLabel('RevokePerm:android.permission.POST_NOTIFICATIONS', 'en')).toContain(
      'Turn off permission:',
    );

    expect(formatProcessCategory('Foreground', 'vi')).toBe('Đang mở');
    expect(formatProcessCategory('Services', 'vi')).toBe('Chạy nền');
    expect(formatBatteryStatus('Discharging', 'vi')).toBe('Đang dùng pin');
    expect(formatBatteryHealth('Good', 'vi')).toBe('Pin tốt');
    expect(formatPrivateDnsStatus('opportunistic', null, 'vi')).toBe('Tự động');
    expect(formatProfileLabel(0, 'vi')).toBe('Người dùng chính');
  });

  it('syncs Force Stop, cross-tab Restrict Background, Live Ad Trap state, and APK Install completion card', async () => {
    const user = userEvent.setup();
    vi.spyOn(desktopApi, 'probeDeviceHealth').mockResolvedValue({
      batteryLevel: 80,
      batteryTempC: 30,
      batteryVoltageMv: 4100,
      batteryStatus: 'Charging',
      batteryHealth: 'Good',
      memTotalKb: 8_000_000,
      memAvailableKb: 3_000_000,
      dataTotalKb: 100_000_000,
      dataFreeKb: 40_000_000,
      securityPatch: null,
      abi: null,
      hardware: null,
      wmPhysicalSize: null,
      wmOverrideSize: null,
      wmPhysicalDensity: null,
      wmOverrideDensity: null,
      privateDnsMode: null,
      privateDnsSpecifier: null,
      windowAnimationScale: null,
      transitionAnimationScale: null,
      animatorDurationScale: null,
    });

    useAppStore.setState({
      activeTab: 'system',
      runningProcesses: [
        { packageId: 'com.example.demo', pid: 1234, pssKb: 80_000, category: 'Services' },
      ],
      adTrapHits: [
        {
          timestamp: '22:05:00',
          packageId: 'com.facebook.system',
          friendlyName: 'Meta App Installer',
          kind: 'overlay',
          detail: 'APPLICATION_OVERLAY',
          safetyLocked: false,
        },
      ],
    });

    render(<App />);

    // 1. Force Stop event removes process immediately from Top RAM section inside Speed & RAM
    expect(screen.getByRole('button', { name: /Speed & RAM/i })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /Top RAM Apps/i })).not.toBeInTheDocument();
    expect(screen.getByText('Demo User App')).toBeInTheDocument();
    act(() => {
      useAppStore.getState().onPackageStopped({ viewGen: 1, packageId: 'com.example.demo' });
    });
    await waitFor(() => expect(screen.queryByText('Demo User App')).not.toBeInTheDocument());

    // 2. Live Ad Trap updates culprit row to Disabled pill when package-delta arrives
    await user.click(screen.getByRole('button', { name: /Pop-up Ad Finder/i }));
    expect(screen.getByRole('button', { name: 'Disable' })).toBeInTheDocument();
    act(() => {
      useAppStore.getState().onPackageDelta({
        viewGen: 1,
        packageId: 'com.facebook.system',
        present: true,
        origin: 'system',
        state: 'disabled',
      });
    });
    expect(screen.queryByRole('button', { name: 'Disable' })).not.toBeInTheDocument();
    expect(screen.getByText('Disabled')).toBeInTheDocument();

    // 3. Multi-app Restrict Background persists across tabs & opens Completion Card
    act(() => {
      useAppStore.getState().recordRestrictBackgroundResult(
        {
          succeeded: ['com.example.demo', 'com.facebook.system'],
          blocked: [],
          failed: [],
        },
        { showCompletionModal: true },
      );
    });
    const restrictDialog = await screen.findByRole('dialog', {
      name: /Restricted background activity for 2 app/i,
    });
    await user.click(within(restrictDialog).getByRole('button', { name: 'Done' }));
    expect(useAppStore.getState().restrictedPackages['com.example.demo']).toBe(true);

    // 4. APK install success transitions ProgressModal into celebratory completion card
    act(() => {
      useAppStore.getState().onApkInstall({
        running: false,
        label: 'awesome-app.apk',
        splitCount: 1,
        outcome: 'succeeded',
        detail: null,
      });
    });
    const apkDialog = await screen.findByRole('dialog', {
      name: /APK Installed Successfully/i,
    });
    expect(within(apkDialog).getByText('awesome-app.apk')).toBeInTheDocument();
    await user.click(within(apkDialog).getByRole('button', { name: 'Done' }));
  });

  it('supports Concept C Modern Native Desktop workflows: Omni-Command Palette, Facet Tree, and right-docked Inspector toggle', async () => {
    const user = userEvent.setup();
    Object.defineProperty(window, 'innerWidth', { configurable: true, writable: true, value: 1440 });
    render(<App />);

    // 1. Facet Tree filters by origin cleanly
    const facetTree = screen.getByRole('complementary', { name: /App Filters Tree/i });
    await user.click(within(facetTree).getByRole('button', { name: /Installed/i }));
    expect(useAppStore.getState().originFilter).toBe('user');
    await user.click(within(facetTree).getByRole('button', { name: /Installed/i }));
    expect(useAppStore.getState().originFilter).toBe('all');

    // 2. Right-docked Inspector toggles cleanly via Ctrl+I (no bottom/side switcher clutter)
    expect(useAppStore.getState().inspectorOpen).toBe(true);
    expect(screen.queryByRole('button', { name: /Dock details at bottom/i })).not.toBeInTheDocument();
    fireEvent.keyDown(window, { key: 'i', ctrlKey: true });
    expect(useAppStore.getState().inspectorOpen).toBe(false);
    fireEvent.keyDown(window, { key: 'i', ctrlKey: true });
    expect(useAppStore.getState().inspectorOpen).toBe(true);

    // 3. Ctrl+K opens Raycast-style Omni-Command dropdown and executes quick jump to Ad Trap
    fireEvent.keyDown(window, { key: 'k', ctrlKey: true });
    const palette = await screen.findByRole('listbox', { name: /Quick Commands/i });
    await user.click(within(palette).getByRole('option', { name: /Open Popup Ad Watcher/i }));
    expect(useAppStore.getState().activeTab).toBe('system');
    expect(useAppStore.getState().systemTool).toBe('adtrap');
  });

  it('supports tri-state Select All checkbox in Apps table (skipping Protected & Unsafe) and clears when indeterminate', async () => {
    const user = userEvent.setup();
    const unsafeUnlocked: PackageRowDto = {
      ...MOCK_ROWS[1],
      packageId: 'com.android.sdksandbox',
      friendlyName: 'Android Sdksandbox',
      tier: 'unsafe',
      safetyLocked: false,
    };

    act(() => {
      useAppStore.getState().onPackagesLoaded({
        viewGen: 2,
        userId: 0,
        rows: [MOCK_ROWS[0], MOCK_ROWS[1], MOCK_ROWS[2], unsafeUnlocked],
        counts: {
          total: 4,
          user: 1,
          system: 3,
          updatedSystem: 0,
          enabled: 4,
          disabled: 0,
          uninstalledForUser: 0,
        },
        dynamic: useAppStore.getState().dynamicProtections!,
        coverage: useAppStore.getState().coverage,
        elapsedMs: 50,
        roundTrips: 1,
      });
    });

    render(<App />);

    // 1. Clicking Select All selects only the 2 eligible apps (skips locked 'android' and tier='unsafe' 'com.android.sdksandbox')
    const selectAllBox = screen.getByRole('checkbox', { name: /Select all 2 eligible apps/i });
    expect(selectAllBox).toHaveAttribute('aria-checked', 'false');

    await user.click(selectAllBox);
    expect(useAppStore.getState().selectedPackages).toEqual({
      'com.facebook.system': true,
      'com.example.demo': true,
    });
    expect(
      screen.getByRole('checkbox', { name: /Clear all selected apps \(2\)/i }),
    ).toHaveAttribute('aria-checked', 'true');

    // 2. Unchecking 1 row puts header checkbox into mixed (indeterminate) state; clicking it clears all selection
    act(() => {
      useAppStore.getState().toggleSelectPackage('com.example.demo');
    });
    const mixedBox = screen.getByRole('checkbox', { name: /Clear all selected apps \(1\)/i });
    expect(mixedBox).toHaveAttribute('aria-checked', 'mixed');

    await user.click(mixedBox);
    expect(useAppStore.getState().selectedPackages).toEqual({});
  });

  it('renders GitHub release changelogExcerpt as formatted Markdown in Settings Software Updates', async () => {
    const user = userEvent.setup();
    const openSpy = vi.spyOn(desktopApi, 'openExternalUrl').mockResolvedValue();

    act(() => {
      useAppStore.getState().setActiveTab('settings');
      useAppStore.getState().setUpdateCheckResult({
        currentVersion: '1.0.0',
        latestVersion: 'v1.0.0',
        updateAvailable: false,
        releaseUrl: 'https://github.com/phohoccode/AppDock/releases/tag/v1.0.0',
        changelogExcerpt: [
          '### Highlights',
          '- **Official v1.0.0 Release:** Built with `v1.0.0` and [Release Notes](https://github.com/phohoccode/AppDock/releases).',
          '> Portable ZIP verified with `SHA256SUMS.txt`.',
        ].join('\n'),
        publishedAt: '2026-12-30T00:00:00Z',
        sourceNote: 'GitHub Releases API',
      });
    });

    render(<App />);

    // Switch Settings left sub-nav to Software Updates
    const updatesNav = screen.getByRole('button', { name: /Software Updates/i });
    await user.click(updatesNav);

    // Heading, list item, bold text, and inline code rendered as semantic HTML (no raw ### or **)
    const heading = screen.getByRole('heading', { name: 'Highlights' });
    expect(heading).toBeInTheDocument();
    expect(screen.queryByText(/### Highlights/)).not.toBeInTheDocument();
    expect(screen.queryByText(/\*\*Official v1\.0\.0 Release:\*\*/)).not.toBeInTheDocument();

    const boldNode = screen.getByText('Official v1.0.0 Release:');
    expect(boldNode.tagName).toBe('STRONG');

    const codeNode = screen.getByText('SHA256SUMS.txt');
    expect(codeNode.tagName).toBe('CODE');

    // Inline markdown link and footer release URL both open via desktopApi.openExternalUrl
    await user.click(screen.getByRole('button', { name: 'Release Notes' }));
    expect(openSpy).toHaveBeenCalledWith('https://github.com/phohoccode/AppDock/releases');

    await user.click(
      screen.getByRole('button', {
        name: 'https://github.com/phohoccode/AppDock/releases/tag/v1.0.0',
      }),
    );
    expect(openSpy).toHaveBeenCalledWith(
      'https://github.com/phohoccode/AppDock/releases/tag/v1.0.0',
    );
  });

  it('displays Google TV form factor, includes Leanback apps in Home Screen filter, and adapts capability-aware UI', async () => {
    const user = userEvent.setup();
    vi.spyOn(desktopApi, 'probeDeviceHealth').mockResolvedValue({
      batteryLevel: null,
      batteryStatus: null,
      batteryHealth: null,
      batteryTempC: null,
      batteryVoltageMv: null,
      memTotalKb: 2_097_152,
      memAvailableKb: 900_000,
      dataTotalKb: 8_388_608,
      dataFreeKb: 3_145_728,
      abi: 'armeabi-v7a',
      hardware: 'amlogic',
      securityPatch: '2026-01-01',
      wmPhysicalSize: '1920x1080',
      wmOverrideSize: null,
      wmPhysicalDensity: 320,
      wmOverrideDensity: null,
      privateDnsMode: 'off',
      privateDnsSpecifier: null,
      windowAnimationScale: 1,
      transitionAnimationScale: 1,
      animatorDurationScale: 1,
    });

    act(() => {
      const s = useAppStore.getState();
      s.onDeviceSelected({
        viewGen: 10,
        sessionGen: 1,
        device: {
          physicalSerial: 'GTV_SER_1',
          transportSerial: '192.168.1.90:5555',
          displayName: 'Google Chromecast',
          manufacturer: 'Google',
          model: 'Chromecast',
          androidRelease: '12',
          sdkInt: 31,
          connection: 'wifi',
          formFactor: 'googleTv',
          isTvEnvironment: true,
          capabilities: {
            featuresProbed: true,
            hasLeanback: true,
            hasLiveTv: false,
            hasTvTuner: false,
            hasHdmiCec: true,
            hasTouchscreen: false,
            hasTelephony: false,
            hasCamera: false,
            hasEthernet: false,
            hasBattery: false,
            supportsWirelessAdbTls: null,
            supportsQrPairing: false,
            supportsPrivateDns: false,
          },
        },
        users: [{ id: 0, name: 'Owner', accessible: true }],
        preferredUserId: 0,
        unresolvedJournalCount: 0,
      });
      s.onPackagesLoaded({
        viewGen: 10,
        userId: 0,
        rows: [
          {
            packageId: 'com.netflix.ninja',
            friendlyName: 'Netflix TV',
            origin: 'user',
            state: 'enabled',
            hasLauncher: true,
            hasLeanbackLauncher: true,
            baseApkPath: '/data/app/com.netflix.ninja/base.apk',
            tier: 'optional',
            safetyLocked: false,
            lockReason: null,
            summaryEn: 'Netflix TV',
            summaryVi: 'Netflix TV',
            summaryUrls: [],
            impactEn: '',
            impactVi: '',
            neededBy: [],
            sourceLabelEn: 'AppDock Built-in',
            sourceLabelVi: 'AppDock',
            conflicts: [],
          },
          {
            packageId: 'com.android.tv.settings',
            friendlyName: 'TV Settings',
            origin: 'system',
            state: 'enabled',
            hasLauncher: false,
            hasLeanbackLauncher: false,
            baseApkPath: '/system/priv-app/TvSettings/TvSettings.apk',
            tier: 'unsafe',
            safetyLocked: true,
            lockReason: 'Android TV / Google TV System Settings',
            summaryEn: 'TV Settings',
            summaryVi: 'TV Settings',
            summaryUrls: [],
            impactEn: '',
            impactVi: '',
            neededBy: [],
            sourceLabelEn: 'Safety Engine',
            sourceLabelVi: 'Safety Engine',
            conflicts: [],
          },
        ],
        counts: {
          total: 2,
          user: 1,
          system: 1,
          updatedSystem: 0,
          enabled: 2,
          disabled: 0,
          uninstalledForUser: 0,
        },
        dynamic: {
          allMandatoryVerified: true,
          unverifiedDomains: [],
          activeLauncher: 'com.google.android.apps.tv.launcherx',
          activeIme: 'com.google.android.inputmethod.latin',
          activeWebview: 'com.google.android.webview',
        },
        coverage: {
          totalPackages: 2,
          classifiedPackages: 2,
          unknownPackages: 0,
          classifiedPercent: 100,
          recommended: 0,
          optional: 1,
          advanced: 0,
          expert: 0,
          unsafeTier: 1,
          conflictCount: 0,
        },
        elapsedMs: 42,
        roundTrips: 1,
      });
    });

    render(<App />);

    // Home Screen filter includes Leanback-only Netflix TV app (count = 1)
    const homeTab = screen.getByRole('tab', { name: /Home Screen/i });
    expect(homeTab).toHaveTextContent('(1)');

    // Switch to System -> Device Health shows Google TV type & AC Power (not empty battery)
    await user.click(screen.getByRole('button', { name: /^System$/i }));
    await user.click(screen.getByRole('button', { name: /Device Health/i }));
    expect(screen.getAllByText(/Google TV/i).length).toBeGreaterThan(0);
    expect(screen.getByText(/AC Power/i)).toBeInTheDocument();

    // Private DNS panel shows unsupported notice when supportsPrivateDns === false
    await user.click(screen.getByRole('button', { name: /Private DNS/i }));
    expect(screen.getByText(/not supported on this device/i)).toBeInTheDocument();

    // Settings -> Wireless disables QR Code pairing when supportsQrPairing === false
    await user.click(screen.getByRole('button', { name: /^Settings$/i }));
    await user.click(screen.getByRole('button', { name: /Wireless/i }));
    expect(screen.getByRole('button', { name: /Connect with QR Code/i })).toBeDisabled();
  });

  it('shows clear Vietnamese OEM-locked completion notice instead of 0-succeeded partial jargon', async () => {
    const user = userEvent.setup();
    act(() => {
      useAppStore.getState().setLang('vi');
    });
    render(<App />);

    // Case 1: 0 succeeded, 1 OEM-blocked disable (App Market)
    act(() => {
      useAppStore.getState().onBatchFinished({
        opId: 'op-oem-1',
        status: 'partialFailure',
        total: 1,
        succeeded: 0,
        failed: 1,
        completedItems: [],
        failures: [
          {
            packageId: 'com.heytap.market',
            friendlyName: 'App Market',
            action: 'disable',
            outcome: 'failed',
            category: 'oemBlocked',
            reasonEn:
              "Your phone's manufacturer blocks disabling this system app from a computer — it remains active.",
            reasonVi:
              'Hãng điện thoại khóa không cho tắt ứng dụng hệ thống này từ máy tính — ứng dụng vẫn đang bật như cũ.',
            technicalDetail:
              'Post-condition mismatch: command returned 0, expected state Disabled but device still reports Enabled',
          },
        ],
      });
    });

    const dialog = await screen.findByRole('dialog');
    expect(within(dialog).getByText('Không thể tắt App Market')).toBeInTheDocument();
    expect(within(dialog).queryByText(/Hoàn tất một phần/i)).not.toBeInTheDocument();
    expect(within(dialog).getByText('Hãng khóa')).toBeInTheDocument();
    expect(
      within(dialog).getByText(/Hãng điện thoại khóa không cho tắt ứng dụng hệ thống này/i),
    ).toBeInTheDocument();

    // Technical detail stays hidden by default until user expands the disclosure
    expect(within(dialog).queryByText(/Post-condition mismatch/i)).not.toBeInTheDocument();
    await user.click(within(dialog).getByRole('button', { name: /Xem chi tiết kỹ thuật/i }));
    expect(within(dialog).getByText(/Post-condition mismatch/i)).toBeInTheDocument();

    // Case 2: True partial (1 succeeded + 1 OEM-blocked)
    act(() => {
      useAppStore.getState().onBatchFinished({
        opId: 'op-oem-2',
        status: 'partialFailure',
        total: 2,
        succeeded: 1,
        failed: 1,
        completedItems: [
          { packageId: 'com.heytap.mall', friendlyName: 'OPPO Store', action: 'disable' },
        ],
        failures: [
          {
            packageId: 'com.heytap.market',
            friendlyName: 'App Market',
            action: 'disable',
            outcome: 'failed',
            category: 'oemBlocked',
            reasonEn: 'Blocked by manufacturer.',
            reasonVi: 'Hãng điện thoại khóa không cho tắt ứng dụng hệ thống này.',
          },
        ],
      });
    });
    expect(
      await within(dialog).findByText('Đã tắt 1 ứng dụng · 1 không thể thực hiện'),
    ).toBeInTheDocument();
  });

  it('enforces risk-semantic button colors and unified System/Inspector card action sizes', async () => {
    const user = userEvent.setup();
    vi.spyOn(desktopApi, 'probeDeviceHealth').mockResolvedValue({
      batteryLevel: 85,
      batteryTempC: 30.0,
      batteryVoltageMv: 4100,
      batteryStatus: 'Discharging',
      batteryHealth: 'Good',
      memTotalKb: 8 * 1024 * 1024,
      memAvailableKb: 3 * 1024 * 1024,
      dataTotalKb: 128 * 1024 * 1024,
      dataFreeKb: 42 * 1024 * 1024,
      abi: 'arm64-v8a',
      hardware: 'qcom',
      securityPatch: '2026-03-01',
      wmPhysicalSize: '1080x2400',
      wmOverrideSize: null,
      wmPhysicalDensity: 440,
      wmOverrideDensity: null,
      privateDnsMode: 'off',
      privateDnsSpecifier: null,
      windowAnimationScale: 1,
      transitionAnimationScale: 1,
      animatorDurationScale: 1,
    });

    act(() => {
      useAppStore.getState().setLang('en');
      useAppStore.setState({
        focusedPackage: 'com.example.demo',
        inspectorOpen: true,
        detailsCache: {
          'com.example.demo': {
            packageId: 'com.example.demo',
            versionName: '1.0.0',
            versionCode: 1,
            installerPackage: 'com.android.vending',
            firstInstallTime: null,
            lastUpdateTime: null,
            totalApkSizeBytes: 1024 * 1024,
            storageBytes: { appBytes: 1024 * 1024, dataBytes: 512, cacheBytes: 256 },
            clearCacheSupported: true,
            appOps: [],
            standbyBucket: 'active',
            grantedPermissions: [],
            runtimePermissions: [],
            tameLevel: null,
          },
        },
      });
    });

    render(<App />);

    // Inspector OverviewTab: restrained 3-role palette (Disable = primary accent, Force Stop = neutral secondary)
    const disableBtn = screen.getByRole('button', { name: /^Disable$/i });
    const forceStopBtn = screen.getByRole('button', { name: /^Force Stop$/i });
    expect(disableBtn.className).toContain('bg-[var(--accent)]');
    expect(forceStopBtn.className).toContain('bg-[var(--bg-control)]');

    // Inspector ControlsTab: Data/Background buttons & Activity Limits segmented track share 32px height & restrained 3-role colors
    await user.click(screen.getByRole('tab', { name: /Permissions & Data/i }));
    const restrictBtn = screen.getByRole('button', { name: /^Restrict Background$/i });
    const clearCacheBtn = screen.getByRole('button', { name: /^Clear Cache$/i });
    const clearDataBtn = screen.getByRole('button', { name: /^Clear Data$/i });
    const limitsGroup = screen.getByRole('group', { name: /Activity limit levels/i });
    const gentleBtn = within(limitsGroup).getByRole('button', { name: /^Gentle$/i });
    const balancedBtn = within(limitsGroup).getByRole('button', { name: /^Balanced$/i });
    const maxBtn = within(limitsGroup).getByRole('button', { name: /^Max$/i });

    for (const btn of [restrictBtn, clearCacheBtn, clearDataBtn]) {
      expect(btn.className).toContain('h-[var(--control-h-md)]');
    }
    expect(limitsGroup.className).toContain('h-[var(--control-h-md)]');
    expect(restrictBtn.className).toContain('bg-[var(--bg-control)]');
    expect(clearCacheBtn.className).toContain('bg-[var(--bg-control)]');
    expect(clearDataBtn.className).toContain('bg-[var(--danger-soft)]');
    expect(gentleBtn).toHaveAttribute('aria-pressed', 'false');
    expect(balancedBtn).toHaveAttribute('aria-pressed', 'false');
    expect(maxBtn).toHaveAttribute('aria-pressed', 'false');

    // Toast error normalization strips raw Rust prefixes, localizes Vietnamese, and deduplicates identical toasts
    act(() => {
      useAppStore.getState().setLang('vi');
      useAppStore.getState().pushToast({
        level: 'error',
        en: "Invalid core state: Transport error during 'pm clear --user 0 com.example.demo' timed out after 20s",
        vi: "Invalid core state: Transport error during 'pm clear --user 0 com.example.demo' timed out after 20s",
      });
      useAppStore.getState().pushToast({
        level: 'error',
        en: "Invalid core state: Transport error during 'pm clear --user 0 com.example.demo' timed out after 20s",
        vi: "Invalid core state: Transport error during 'pm clear --user 0 com.example.demo' timed out after 20s",
      });
    });
    const toastsAfterDup = useAppStore.getState().toasts;
    expect(toastsAfterDup).toHaveLength(1);
    expect(toastsAfterDup[0].vi).toContain('mất nhiều thời gian hơn dự kiến');
    expect(toastsAfterDup[0].vi).not.toContain('Invalid core state');
    act(() => {
      useAppStore.getState().setLang('en');
    });

    // SystemPage: Multi-Profile Audit stays hidden on single-profile devices, appears with unified size when 2+ profiles exist
    await user.click(screen.getByRole('button', { name: /^System$/i }));
    const rebootBtn = screen.getByRole('button', { name: /^Reboot$/i });
    const diagnoseBtn = screen.getByRole('button', { name: /Diagnose Phone/i });
    const scanRamBtn = screen.getByRole('button', { name: /Scan RAM/i });
    expect(screen.queryByRole('button', { name: /Audit Profiles/i })).not.toBeInTheDocument();

    act(() => {
      useAppStore.setState({
        users: [
          { id: 0, name: 'Owner', accessible: true },
          { id: 999, name: 'Dual Apps', accessible: true },
        ],
      });
    });
    const auditProfilesBtn = await screen.findByRole('button', { name: /Audit Profiles/i });

    expect(rebootBtn.className).toContain('bg-[var(--bg-control)]');
    expect(diagnoseBtn.className).toContain('bg-[var(--accent)]');
    expect(auditProfilesBtn.className).toContain('bg-[var(--bg-control)]');
    expect(scanRamBtn.className).toContain('bg-[var(--bg-control)]');

    for (const btn of [diagnoseBtn, auditProfilesBtn, scanRamBtn]) {
      expect(btn.className).toContain('h-[var(--control-h-md)]');
      expect(btn.className).toContain('min-w-[144px]');
    }

    await user.click(screen.getByRole('button', { name: /Device Health/i }));
    const healthBtn = screen.getByRole('button', { name: /Run Health Check/i });
    expect(healthBtn.className).toContain('h-[var(--control-h-md)]');
    expect(healthBtn.className).toContain('min-w-[144px]');
    expect(healthBtn.className).toContain('bg-[var(--accent)]');
  });

  it('persists Text Size preference on document root and renders animated Error/Warning completion badges', async () => {
    const user = userEvent.setup();
    render(<App />);

    await user.click(screen.getByRole('button', { name: /^Settings$/i }));
    const textSizeGroup = screen.getByRole('tablist', { name: /Text Size/i });
    await user.click(within(textSizeGroup).getByRole('tab', { name: /^Large$/i }));

    expect(useAppStore.getState().fontScale).toBe('large');
    expect(document.documentElement.dataset.fontScale).toBe('large');
    const saved = JSON.parse(window.localStorage.getItem('appdock.ui.prefs.v2') ?? '{}');
    expect(saved.fontScale).toBe('large');

    // Error completion dialog renders animated ErrorCrossmark
    act(() => {
      useAppStore.getState().setActionCompletion({
        id: 201,
        kind: 'batch',
        outcome: 'error',
        primaryAction: 'disable',
        titleEn: 'Could not disable Demo App',
        titleVi: 'Không thể tắt Demo App',
        items: [],
        canUndo: false,
        canRecheckAudit: false,
      });
    });
    const errDialog = await screen.findByRole('dialog');
    expect(errDialog.querySelector('[data-status-icon="error"]')).toBeInTheDocument();

    // Partial completion dialog renders animated WarningBadgeMotion
    act(() => {
      useAppStore.getState().setActionCompletion({
        id: 202,
        kind: 'batch',
        outcome: 'partial',
        primaryAction: 'disable',
        titleEn: 'Disabled 1 app · 1 failed',
        titleVi: 'Đã tắt 1 ứng dụng · 1 lỗi',
        items: [],
        canUndo: false,
        canRecheckAudit: false,
      });
    });
    const warnDialog = await screen.findByRole('dialog');
    expect(warnDialog.querySelector('[data-status-icon="partial"]')).toBeInTheDocument();
  });

  it('persists Feedback Sounds toggle, removes duplicate Recovery row in Settings, and shows clear toast on empty Refresh', async () => {
    const user = userEvent.setup();
    vi.spyOn(desktopApi, 'refreshDevices').mockResolvedValue();

    act(() => {
      useAppStore.setState({ activeDevice: null, devices: [] });
    });
    render(<App />);

    // Refresh with no device connected gives explicit feedback toast instead of silence
    await user.click(screen.getByRole('button', { name: 'Refresh' }));
    expect(await screen.findByText(/No Android devices found over USB or Wi-Fi/i)).toBeInTheDocument();

    // Settings -> General has Feedback Sounds switch (persisted) and no duplicate Recovery row
    await user.click(screen.getByRole('button', { name: /^Settings$/i }));
    expect(screen.queryByText(/Restore removed system apps or undo recent operations/i)).not.toBeInTheDocument();
    const soundSwitch = screen.getByRole('switch', { name: /Feedback Sounds/i });
    expect(soundSwitch).toHaveAttribute('aria-checked', 'true');
    await user.click(soundSwitch);
    expect(useAppStore.getState().soundEnabled).toBe(false);
    const saved = JSON.parse(window.localStorage.getItem('appdock.ui.prefs.v2') ?? '{}');
    expect(saved.soundEnabled).toBe(false);
  });

  it('displays Deep Sleep badge and Open App Settings action for auto-disabled Samsung apps', async () => {
    const user = userEvent.setup();
    const openInfoSpy = vi.spyOn(desktopApi, 'openAppInfo').mockResolvedValue();

    render(<App />);

    act(() => {
      useAppStore.getState().onBatchFinished({
        opId: 'op-deep-sleep',
        status: 'partialFailure',
        succeeded: 0,
        failed: 1,
        total: 1,
        completedItems: [],
        failures: [
          {
            packageId: 'com.rsupport.rs.activity.rsupport.aas2',
            friendlyName: 'Smart Tutor',
            action: 'enable',
            outcome: 'failed',
            category: 'deepSleeping',
            reasonEn:
              'This app is in Deep Sleep mode (auto-disabled by your phone to save battery). Open it directly on your phone to wake it up.',
            reasonVi:
              'Ứng dụng đang ở chế độ Nghỉ sâu (điện thoại tự cho ngủ để tiết kiệm pin).',
            technicalDetail:
              'DEEP_SLEEPING_APP (enabled=4 / auto_disabler): java.lang.SecurityException: Shell cannot change component state',
          },
        ],
      });
    });

    const dialog = await screen.findByRole('dialog');
    expect(within(dialog).getByText('Deep Sleep')).toBeInTheDocument();
    const openBtn = within(dialog).getByRole('button', { name: /Open App Settings/i });
    await user.click(openBtn);
    expect(openInfoSpy).toHaveBeenCalledWith('com.rsupport.rs.activity.rsupport.aas2');
  });
});
