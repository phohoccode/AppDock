import { describe, it, expect, beforeEach, vi } from 'vitest';
import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { App } from '../App';
import { createInitialStoreState, useAppStore } from '../store/useAppStore';
import { desktopApi } from '../api/tauri';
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
    expect(within(dialog).getByRole('button', { name: 'Stopping...' })).toBeDisabled();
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

    expect(screen.getByText('1 selected')).toBeInTheDocument();
    const region = screen.getByRole('region', { name: /selected apps actions/i });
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

    expect(screen.getByText(/2000 total/i)).toBeInTheDocument();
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

    // Ctrl+K focuses search input
    fireEvent.keyDown(window, { key: 'k', ctrlKey: true });
    const searchInput = screen.getByPlaceholderText('Search apps...');
    expect(document.activeElement).toBe(searchInput);

    // While typing inside search input, Ctrl+3 must NOT navigate away
    fireEvent.keyDown(searchInput, { key: '3', ctrlKey: true });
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
    expect(within(progDialog).getByRole('button', { name: 'Stopping...' })).toBeDisabled();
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

    await user.click(screen.getByRole('button', { name: /Scan Wi-Fi Devices/i }));
    expect(mdnsSpy).toHaveBeenCalledTimes(1);
    expect(await screen.findByText('192.168.1.50:41234')).toBeInTheDocument();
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

    await user.click(screen.getByRole('button', { name: /Clear Data\.\.\./i }));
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

    expect(screen.getByText('App Knowledge Database')).toBeInTheDocument();
    expect(
      screen.getByText(/Reference only - never disables or removes apps automatically/i),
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
    await user.click(within(menu).getByRole('menuitem', { name: /Uninstall App\.\.\./i }));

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
      within(lockedMenu).getByRole('menuitem', { name: /Uninstall App\.\.\./i }),
    ).toBeDisabled();
    expect(
      within(lockedMenu).getByRole('menuitem', { name: /Clear App Data\.\.\./i }),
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
    expect(await screen.findByText('84%')).toBeInTheDocument();
    expect(screen.getByText('arm64-v8a')).toBeInTheDocument();
    // Removed bloat controls are absent
    expect(screen.queryByText(/Display Scaling/i)).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /Bootloader/i })).not.toBeInTheDocument();

    // Trigger AdGuard DNS preset -> confirm executes sealed plan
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

    // 1. Primary segmented control has EXACTLY 3 tabs: All, Home Screen, Safe to Clean
    const primaryTabs = screen.getByRole('tablist', { name: /Primary app views/i });
    const tabs = within(primaryTabs).getAllByRole('tab');
    expect(tabs).toHaveLength(3);
    expect(tabs[0]).toHaveTextContent(/^All$/);
    expect(tabs[1]).toHaveTextContent(/^Home Screen/);
    expect(tabs[2]).toHaveTextContent(/^Safe to Clean/);

    // 2. Select All Safe is NOT rendered on the All tab
    expect(screen.queryByRole('button', { name: /Select All Safe/i })).not.toBeInTheDocument();

    // 3. Compact icon buttons work cleanly
    await user.click(screen.getByRole('button', { name: 'Show Inspector' }));
    expect(useAppStore.getState().inspectorOpen).toBe(true);
    await user.click(screen.getByRole('button', { name: 'Hide Inspector' }));
    expect(useAppStore.getState().inspectorOpen).toBe(false);

    // 4. Filter Popover exposes 3 clean groups, counts active filters, and resets cleanly
    await user.click(screen.getByRole('button', { name: /Filters/i }));
    const pop = await screen.findByRole('dialog', { name: /Application Filters/i });
    expect(within(pop).getByText(/Application Type/i)).toBeInTheDocument();
    expect(within(pop).getByText(/^Status$/i)).toBeInTheDocument();
    expect(within(pop).getByText(/Safety Classification/i)).toBeInTheDocument();
    expect(within(pop).queryByText(/Risk Indicators/i)).not.toBeInTheDocument();

    await user.click(within(pop).getByRole('tab', { name: 'User' }));
    await user.click(within(pop).getByRole('button', { name: 'Active' }));
    expect(screen.getByLabelText(/2 active filters/i)).toBeInTheDocument();
    expect(screen.getByText('Demo User App')).toBeInTheDocument();
    expect(screen.queryByText('Meta App Installer')).not.toBeInTheDocument();

    await user.click(within(pop).getByRole('button', { name: /Reset Filters/i }));
    await user.keyboard('{Escape}');

    // 5. Switching to Safe to Clean tab reveals contextual bottom bar; protected & unknown apps are NEVER selected
    await user.click(tabs[2]);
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

    // 2. Apps toolbar: SegmentedControl, SearchField shell, Filter button all share --control-h-md
    const primaryTabs = screen.getByRole('tablist', { name: /Primary app views/i });
    const searchInput = screen.getByRole('textbox', { name: 'Search apps' });
    const filterBtn = screen.getByRole('button', { name: /Filters/i });
    expect(primaryTabs.className).toContain('h-[var(--control-h-md)]');
    expect(searchInput.parentElement?.className).toContain('h-[var(--control-h-md)]');
    expect(filterBtn.className).toContain('h-[var(--control-h-md)]');

    // 3. SelectionBar: Clear + batch action buttons all share --control-h-md
    const selBar = screen.getByRole('region', { name: /Selected apps actions/i });
    for (const btn of within(selBar).getAllByRole('button')) {
      expect(btn.className).toContain('h-[var(--control-h-md)]');
    }

    // 4. SettingsPage: Wi-Fi inputs & buttons, Pair inputs & button, and UAD Update + More all share --control-h-md
    await user.click(screen.getByRole('button', { name: 'Settings' }));
    const wifiInput = screen.getByPlaceholderText('192.168.1.42:5555');
    const connectBtn = screen.getByRole('button', { name: /^Connect$/i });
    const scanBtn = screen.getByRole('button', { name: /Scan Wi-Fi Devices/i });
    const pairBtn = screen.getByRole('button', { name: /^Pair$/i });
    const updateBtn = screen.getByRole('button', { name: /^Update$/i });
    const catalogMoreBtn = screen.getByRole('button', { name: /Community dictionary options/i });
    expect(wifiInput.parentElement?.className).toContain('h-[var(--control-h-md)]');
    for (const btn of [connectBtn, scanBtn, pairBtn, updateBtn, catalogMoreBtn]) {
      expect(btn.className).toContain('h-[var(--control-h-md)]');
    }

    // 5. SystemPage: Header actions and Custom Private DNS input + Set Host all share --control-h-md
    await user.click(screen.getByRole('button', { name: 'System' }));
    const rebootBtn = screen.getByRole('button', { name: /^Reboot$/i });
    const refreshHealthBtn = screen.getByRole('button', { name: /Refresh Health/i });
    const customDnsInput = screen.getByRole('textbox', { name: /Custom Private DNS hostname/i });
    const setHostBtn = screen.getByRole('button', { name: /Set Host/i });
    expect(customDnsInput.parentElement?.className).toContain('h-[var(--control-h-md)]');
    for (const btn of [rebootBtn, refreshHealthBtn, setHostBtn]) {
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

    // 1. In All tab, community-recommended app is labeled Optional (UAD), never Safe to Clean
    expect(screen.getByText('Optional (UAD)')).toBeInTheDocument();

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

    // 3. Opting in via Include UAD-NG (+1) reveals DebugLoggerUI while keeping its Optional (UAD) badge
    await user.click(screen.getByRole('button', { name: /Include UAD-NG \(\+1\)/i }));
    expect(within(primaryTabs).getByRole('tab', { name: /Safe to Clean \(2\)/i })).toBeInTheDocument();
    expect(screen.getByText('DebugLoggerUI')).toBeInTheDocument();
    expect(screen.getByText('Optional (UAD)')).toBeInTheDocument();

    // 4. Switching back to AppDock Only hides it again
    await user.click(screen.getByRole('button', { name: /AppDock Only/i }));
    expect(screen.queryByText('DebugLoggerUI')).not.toBeInTheDocument();
  });

  it('displays © phohoccode GitHub link and GitHub release version in Sidebar footer', async () => {
    const user = userEvent.setup();
    const openSpy = vi.spyOn(desktopApi, 'openExternalUrl').mockResolvedValue();

    render(<App />);

    const ghBtn = screen.getByRole('button', { name: /© phohoccode/i });
    const verBtn = screen.getByRole('button', { name: /v2\.1\.0/i });
    expect(ghBtn).toBeInTheDocument();
    expect(verBtn).toBeInTheDocument();

    await user.click(ghBtn);
    expect(openSpy).toHaveBeenCalledWith('https://github.com/phohoccode/AppDock');

    act(() => {
      useAppStore.getState().setUpdateCheckResult({
        currentVersion: '2.1.0',
        latestVersion: 'v2.2.0',
        updateAvailable: true,
        releaseUrl: 'https://github.com/phohoccode/AppDock/releases/tag/v2.2.0',
        changelogExcerpt: 'New release',
        publishedAt: '2026-12-29T00:00:00Z',
        sourceNote: 'GitHub Releases API',
      });
    });

    const updatedVerBtn = screen.getByRole('button', { name: /v2\.1\.0 → v2\.2\.0/i });
    await user.click(updatedVerBtn);
    expect(openSpy).toHaveBeenCalledWith(
      'https://github.com/phohoccode/AppDock/releases/tag/v2.2.0',
    );
  });
});
