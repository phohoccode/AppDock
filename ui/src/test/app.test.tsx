import { describe, it, expect, beforeEach, vi } from 'vitest';
import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { App } from '../App';
import { useAppStore } from '../store/useAppStore';
import { desktopApi } from '../api/tauri';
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
    useAppStore.setState({
      lang: 'en',
      theme: 'light',
      reducedEffects: true,
      activeTab: 'apps',
      safetyMode: 'safe',
      activeViewGen: 0,
      loadingPackages: false,
      searchQuery: '',
      categoryFilter: 'all',
      selectedPackages: {},
      focusedPackage: null,
      dryRunLoading: false,
      dryRunReport: null,
      batchProgress: {
        running: false,
        preparingSnapshot: false,
        cancelRequested: false,
        stepIndex: 0,
        totalSteps: 0,
        completedSteps: 0,
        succeeded: 0,
        failed: 0,
        packageId: null,
        friendlyName: null,
        action: null,
      },
      toasts: [],
    });
    seedConnectedDevice();
  });

  it('switches language between English and Vietnamese and toggles Dark Mode', async () => {
    const user = userEvent.setup();
    render(<App />);

    expect(screen.getByRole('heading', { name: 'Apps' })).toBeInTheDocument();

    // Switch language via TitleBar button
    await user.click(screen.getByRole('button', { name: 'EN' }));
    expect(screen.getByRole('heading', { name: 'Ứng dụng' })).toBeInTheDocument();

    // Navigate to Settings and switch to Dark Mode
    await user.click(screen.getByRole('button', { name: 'Cài đặt' }));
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

    // Check required data-loss confirmation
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

    // Select an active recommended package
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

  it('toggles Reduced Effects class on document root and dismisses Review modal with Escape', async () => {
    const user = userEvent.setup();
    useAppStore.setState({ reducedEffects: false });
    render(<App />);

    await user.click(screen.getByRole('button', { name: 'Settings' }));
    const checkbox = screen.getByRole('checkbox', { name: /reduce motion & transparency/i });
    expect(document.documentElement.classList.contains('reduced-effects')).toBe(false);

    await user.click(checkbox);
    expect(document.documentElement.classList.contains('reduced-effects')).toBe(true);

    // Open Review modal and dismiss via Escape key
    act(() => {
      useAppStore.getState().setDryRunReport({
        planId: 'plan-esc',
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
    await user.keyboard('{Escape}');
    await waitFor(() => expect(useAppStore.getState().dryRunReport).toBeNull());
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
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
    // Advance viewGen to 2
    s.onDeviceSelected({
      viewGen: 2,
      sessionGen: 2,
      device: s.activeDevice!,
      users: s.users,
      preferredUserId: 0,
      unresolvedJournalCount: 0,
    });
    // Stale packages-loaded from viewGen=1 MUST be ignored!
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

  it('persists System/Light/Dark preferences in localStorage and resolves System mode cleanly', async () => {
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

    // Ctrl+2 switches to Recovery
    fireEvent.keyDown(window, { key: '2', ctrlKey: true });
    await waitFor(() => expect(screen.getByRole('heading', { name: 'Recovery' })).toBeInTheDocument());

    // Ctrl+1 returns to Apps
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

    // While typing inside search input, Ctrl+2 must NOT navigate away
    fireEvent.keyDown(searchInput, { key: '2', ctrlKey: true });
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
    fireEvent.keyDown(window, { key: '4', ctrlKey: true });
    expect(useAppStore.getState().activeTab).toBe('apps');
    await user.keyboard('{Escape}');
  });

  it('opens Liquid Glass ContextMenu on right-click, locks protected apps, and routes mutations through buildDryRun', async () => {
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

    // Mock scroll viewport dimensions for @tanstack/react-virtual in jsdom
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

    // Verify keyboard ↑/↓ & Space row navigation inside virtualized table
    // Sorted by packageId: ['android', 'com.example.demo', 'com.facebook.system']
    // onPackagesLoaded auto-focuses the first unlocked row ('com.example.demo' or 'com.facebook.system')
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
});
