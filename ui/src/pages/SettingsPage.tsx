import { useState } from 'react';
import {
  Ban,
  Download,
  FolderOpen,
  Loader2,
  Play,
  Radar,
  RotateCcw,
  ShieldCheck,
  Smartphone,
  Trash2,
  Usb,
  Wifi,
} from 'lucide-react';
import { desktopApi } from '../api/tauri';
import { t, UAD_NG_NOTICE_EN, UAD_NG_NOTICE_VI } from '../lib/i18n';
import { useAppStore } from '../store/useAppStore';
import type { WirelessServiceDto } from '../types/ipc';
import {
  AppleButton,
  AppleCard,
  AppleCheckbox,
  AppleDisclosure,
  AppleInput,
  AppleProgressBar,
  AppleSwitch,
  FormRow,
  PillBadge,
  SegmentedControl,
} from '../components/AppleControls';

export function SettingsPage() {
  const lang = useAppStore((s) => s.lang);
  const setLang = useAppStore((s) => s.setLang);
  const theme = useAppStore((s) => s.theme);
  const setTheme = useAppStore((s) => s.setTheme);
  const tableDensity = useAppStore((s) => s.tableDensity);
  const setTableDensity = useAppStore((s) => s.setTableDensity);
  const resetLayout = useAppStore((s) => s.resetLayout);
  const reducedEffects = useAppStore((s) => s.reducedEffects);
  const setReducedEffects = useAppStore((s) => s.setReducedEffects);
  const safetyMode = useAppStore((s) => s.safetyMode);
  const setSafetyMode = useAppStore((s) => s.setSafetyMode);
  const downgradeInSafe = useAppStore((s) => s.downgradeSystemUninstallInSafe);
  const setDowngradeInSafe = useAppStore((s) => s.setDowngradeInSafe);
  const coverage = useAppStore((s) => s.coverage);
  const catalogs = useAppStore((s) => s.installedCatalogs);
  const catalogUpdating = useAppStore((s) => s.catalogUpdating);
  const activeDevice = useAppStore((s) => s.activeDevice);
  const serverInfo = useAppStore((s) => s.serverInfo);
  const counts = useAppStore((s) => s.counts);
  const lastScanMs = useAppStore((s) => s.lastScanMs);
  const lastScanRt = useAppStore((s) => s.lastScanRoundTrips);
  const dynamic = useAppStore((s) => s.dynamicProtections);
  const iconCount = useAppStore((s) => Object.keys(s.iconStates).length);
  const pushToast = useAppStore((s) => s.pushToast);

  const [wifiEndpoint, setWifiEndpoint] = useState('');
  const [pairEndpoint, setPairEndpoint] = useState('');
  const [pairCode, setPairCode] = useState('');
  const [mdnsScanning, setMdnsScanning] = useState(false);
  const [discoveredServices, setDiscoveredServices] = useState<WirelessServiceDto[] | null>(null);
  const [tcpipPort, setTcpipPort] = useState('5555');
  const [tcpipConfirmed, setTcpipConfirmed] = useState(false);
  const [enablingTcpip, setEnablingTcpip] = useState(false);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const updateResult = useAppStore((s) => s.updateCheckResult);
  const setUpdateResult = useAppStore((s) => s.setUpdateCheckResult);

  const handleCheckUpdate = async () => {
    setCheckingUpdate(true);
    try {
      const res = await desktopApi.checkAppUpdate();
      setUpdateResult(res);
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    } finally {
      setCheckingUpdate(false);
    }
  };
  const [gplAck, setGplAck] = useState(false);
  const [licenseOpen, setLicenseOpen] = useState(false);
  const [diagOpen, setDiagOpen] = useState(false);

  const hasExternal = catalogs.some((c) => c.kind === 'externalUadNg');
  const isActiveUsb = activeDevice?.connection === 'usb';

  const handleDiscoverMdns = async () => {
    setMdnsScanning(true);
    try {
      const list = await desktopApi.discoverWirelessDevices();
      setDiscoveredServices(list);
      if (list.length === 0) {
        pushToast({
          level: 'info',
          en: 'No Android Wireless Debugging devices advertised on this LAN.',
          vi: 'Không tìm thấy thiết bị bật Gỡ lỗi không dây nào trong mạng LAN.',
        });
      }
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    } finally {
      setMdnsScanning(false);
    }
  };

  const handleEnableTcpip = async () => {
    if (!tcpipConfirmed) return;
    const portNum = Number.parseInt(tcpipPort.trim(), 10);
    if (!Number.isFinite(portNum) || portNum < 1 || portNum > 65535) {
      pushToast({
        level: 'error',
        en: 'Enter a valid connection port (1–65535, usually 5555).',
        vi: 'Vui lòng nhập cổng kết nối hợp lệ (1–65535, thường là 5555).',
      });
      return;
    }
    setEnablingTcpip(true);
    try {
      await desktopApi.enableUsbTcpip({ port: portNum, confirmed: true });
      setTcpipConfirmed(false);
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    } finally {
      setEnablingTcpip(false);
    }
  };

  const handleConnectWifi = async () => {
    const ep = wifiEndpoint.trim();
    if (!ep) {
      pushToast({
        level: 'error',
        en: 'Enter an IP:Port address (for example 192.168.1.42:5555).',
        vi: 'Vui lòng nhập địa chỉ IP:Port (ví dụ 192.168.1.42:5555).',
      });
      return;
    }
    try {
      await desktopApi.connectWifi(ep);
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    }
  };

  const handlePairWifi = async () => {
    const ep = pairEndpoint.trim();
    const code = pairCode.trim();
    if (!ep || !code) {
      pushToast({
        level: 'error',
        en: 'Enter both the pairing IP:Port and the 6-digit pairing code.',
        vi: 'Vui lòng nhập cả địa chỉ IP:Port và mã ghép đôi 6 số.',
      });
      return;
    }
    try {
      await desktopApi.pairWireless(ep, code);
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    }
  };

  const handleImportJson = async (consent: boolean) => {
    try {
      const path = await desktopApi.pickJsonFile('JSON');
      if (path) {
        await desktopApi.importUadCatalog(path, consent);
      }
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    }
  };

  return (
    <div className="flex-1 min-w-0 h-full overflow-y-auto px-5 py-5">
      <div className="max-w-[840px] mx-auto flex flex-col gap-3.5 pb-6">
        <h1 className="type-large-title text-[var(--text-primary)]">
          {t(lang, 'Settings', 'Cài đặt')}
        </h1>

        {/* 1. Appearance & Language */}
        <AppleCard>
          <h2 className="type-headline text-[var(--text-primary)] mb-3">
            {t(lang, 'Appearance & Language', 'Giao diện & Ngôn ngữ')}
          </h2>

          <div className="flex flex-col gap-2.5">
            <FormRow label={t(lang, 'Appearance', 'Chủ đề')}>
              <SegmentedControl
                layoutId="settings-theme-pill"
                ariaLabel={t(lang, 'Appearance', 'Chủ đề')}
                value={theme}
                onChange={setTheme}
                options={[
                  { value: 'system', label: t(lang, 'System', 'Hệ thống') },
                  { value: 'light', label: t(lang, 'Light', 'Sáng') },
                  { value: 'dark', label: t(lang, 'Dark', 'Tối') },
                ]}
              />
            </FormRow>
            <div className="border-t border-[var(--border)] my-0.5" />
            <FormRow label={t(lang, 'Language', 'Ngôn ngữ')}>
              <SegmentedControl
                layoutId="settings-lang-pill"
                ariaLabel={t(lang, 'Language', 'Ngôn ngữ')}
                value={lang}
                onChange={setLang}
                options={[
                  { value: 'en', label: 'English' },
                  { value: 'vi', label: 'Tiếng Việt' },
                ]}
              />
            </FormRow>
            <div className="border-t border-[var(--border)] my-0.5" />
            <FormRow label={t(lang, 'Table Density', 'Mật độ danh sách')}>
              <SegmentedControl
                layoutId="settings-density-pill"
                ariaLabel={t(lang, 'Table Density', 'Mật độ danh sách')}
                value={tableDensity}
                onChange={setTableDensity}
                options={[
                  { value: 'comfortable', label: t(lang, 'Comfortable', 'Thoải mái') },
                  { value: 'compact', label: t(lang, 'Compact', 'Gọn') },
                ]}
              />
            </FormRow>
            <div className="border-t border-[var(--border)] my-0.5" />
            <AppleSwitch
              checked={reducedEffects}
              onChange={setReducedEffects}
              label={t(lang, 'Reduce motion & transparency', 'Giảm hiệu ứng chuyển động & kính mờ')}
              description={t(
                lang,
                'Disables spring animations and frosted glass blur (recommended for low-power GPUs).',
                'Tắt hiệu ứng lò xo và kính mờ để tối ưu cho máy cấu hình thấp.',
              )}
            />
            <div className="border-t border-[var(--border)] my-0.5" />
            <FormRow label={t(lang, 'Workspace Layout', 'Bố cục cửa sổ')}>
              <AppleButton
                variant="secondary"
                size="compact"
                icon={<RotateCcw size={13} className="text-[var(--text-muted)]" />}
                onClick={() => {
                  resetLayout();
                  pushToast({
                    level: 'info',
                    en: 'Restored default sidebar, inspector width, and table columns.',
                    vi: 'Đã khôi phục bố cục thanh bên, bảng chi tiết và các cột mặc định.',
                  });
                }}
              >
                {t(lang, 'Reset Default Layout', 'Khôi phục bố cục mặc định')}
              </AppleButton>
            </FormRow>
          </div>
        </AppleCard>

        {/* 2. Safety & Protection */}
        <AppleCard>
          <h2 className="type-headline text-[var(--text-primary)] mb-3">
            {t(lang, 'Safety & Protection', 'An toàn & Bảo vệ')}
          </h2>

          <FormRow label={t(lang, 'Protection Mode', 'Chế độ bảo vệ')}>
            <SegmentedControl
              layoutId="settings-safety-pill"
              value={safetyMode}
              onChange={setSafetyMode}
              options={[
                { value: 'safe', label: t(lang, 'Safe Mode', 'An toàn') },
                { value: 'expert', label: t(lang, 'Expert Mode', 'Chuyên gia') },
              ]}
            />
          </FormRow>

          <p className="mt-2.5 text-[13px] text-[var(--text-muted)] leading-relaxed">
            {t(
              lang,
              'Safe Mode prefers disabling system apps so they can be re-enabled anytime. Critical system components stay locked in all modes.',
              'Chế độ An toàn ưu tiên tắt ứng dụng hệ thống để dễ bật lại. Các thành phần hệ thống thiết yếu luôn được khóa ở mọi chế độ.',
            )}
          </p>

          <div className="mt-3 pt-3 border-t border-[var(--border)]">
            <AppleSwitch
              checked={downgradeInSafe}
              onChange={setDowngradeInSafe}
              label={t(
                lang,
                'In Safe Mode, disable system apps instead of removing them so they are easy to restore',
                'Trong Chế độ An toàn, tự động chọn Tắt thay vì Gỡ với ứng dụng hệ thống để dễ bật lại',
              )}
            />
          </div>
        </AppleCard>

        {/* 3. Wireless Connection */}
        <AppleCard>
          <h2 className="type-headline text-[var(--text-primary)]">
            {t(lang, 'Wireless Connection', 'Kết nối không dây (Wi-Fi)')}
          </h2>
          <p className="mt-1 text-[13px] text-[var(--text-muted)]">
            {t(
              lang,
              'Connect to an Android phone over your local Wi-Fi network.',
              'Kết nối với điện thoại Android trong cùng mạng Wi-Fi nội bộ.',
            )}
          </p>

          <div className="mt-3 flex flex-wrap items-center gap-2">
            <AppleInput
              type="text"
              mono
              value={wifiEndpoint}
              onChange={(e) => setWifiEndpoint(e.target.value)}
              onClear={() => setWifiEndpoint('')}
              clearAriaLabel={t(lang, 'Clear endpoint', 'Xóa địa chỉ')}
              placeholder="192.168.1.42:5555"
              containerClassName="w-[236px]"
            />
            <AppleButton
              variant="primary"
              icon={<Wifi size={14} />}
              onClick={() => void handleConnectWifi()}
            >
              {t(lang, 'Connect', 'Kết nối')}
            </AppleButton>
            <AppleButton
              variant="secondary"
              disabled={mdnsScanning}
              icon={
                mdnsScanning ? (
                  <Loader2 size={14} className="animate-spin text-[var(--accent)]" />
                ) : (
                  <Radar size={14} className="text-[var(--text-muted)]" />
                )
              }
              onClick={() => void handleDiscoverMdns()}
            >
              {mdnsScanning
                ? t(lang, 'Scanning LAN...', 'Đang quét LAN...')
                : t(lang, 'Scan Wi-Fi Devices', 'Quét thiết bị Wi-Fi')}
            </AppleButton>
          </div>

          {discoveredServices && discoveredServices.length > 0 && (
            <div className="mt-3 rounded-[10px] bg-[var(--bg-surface)] border border-[var(--border)] p-3 flex flex-col gap-2">
              <div className="text-[12.5px] font-semibold text-[var(--text-muted)]">
                {t(
                  lang,
                  'Discovered Android Wireless Services (mDNS)',
                  'Thiết bị Gỡ lỗi không dây tìm thấy qua mDNS',
                )}{' '}
                ({discoveredServices.length})
              </div>
              {discoveredServices.map((svc) => (
                <div
                  key={`${svc.kind}-${svc.endpoint}`}
                  className="flex flex-wrap items-center justify-between gap-2 text-[13px]"
                >
                  <div className="flex items-center gap-2 min-w-0">
                    <span className="font-mono-code text-[12.5px] text-[var(--text-primary)]">
                      {svc.endpoint}
                    </span>
                    <PillBadge
                      label={
                        svc.kind === 'tlsConnect'
                          ? t(lang, 'TLS Connect', 'Sẵn sàng kết nối')
                          : t(lang, 'Awaiting Pairing', 'Chờ ghép đôi')
                      }
                      tone={svc.kind === 'tlsConnect' ? 'success' : 'warning'}
                    />
                  </div>
                  {svc.kind === 'tlsConnect' ? (
                    <AppleButton
                      variant="secondary"
                      size="compact"
                      icon={<Wifi size={13} className="text-[var(--text-muted)]" />}
                      onClick={() => {
                        setWifiEndpoint(svc.endpoint);
                        void desktopApi.connectWifi(svc.endpoint);
                      }}
                    >
                      {t(lang, 'Connect TLS', 'Kết nối TLS')}
                    </AppleButton>
                  ) : (
                    <AppleButton
                      variant="secondary"
                      size="compact"
                      onClick={() => setPairEndpoint(svc.endpoint)}
                    >
                      {t(lang, 'Use for Pairing', 'Điền ghép đôi')}
                    </AppleButton>
                  )}
                </div>
              ))}
            </div>
          )}

          <div className="mt-3.5 text-[13px] font-semibold text-[var(--text-muted)]">
            {t(lang, 'Pair New Device (Android 11+)', 'Ghép đôi thiết bị mới (Android 11+)')}
          </div>
          <div className="mt-1.5 flex flex-wrap items-center gap-2">
            <AppleInput
              type="text"
              mono
              value={pairEndpoint}
              onChange={(e) => setPairEndpoint(e.target.value)}
              placeholder="192.168.1.42:37123"
              containerClassName="w-[214px]"
            />
            <AppleInput
              type="text"
              mono
              value={pairCode}
              onChange={(e) => setPairCode(e.target.value)}
              placeholder={t(lang, '6-digit code', 'Mã 6 số')}
              containerClassName="w-[136px]"
            />
            <AppleButton
              variant="secondary"
              icon={<Wifi size={14} className="text-[var(--text-muted)]" />}
              onClick={() => void handlePairWifi()}
            >
              {t(lang, 'Pair', 'Ghép đôi')}
            </AppleButton>
          </div>

          {isActiveUsb && (
            <div className="mt-4 pt-3 border-t border-[var(--border)]">
              <div className="flex items-center gap-1.5 text-[13px] font-semibold text-[var(--text-primary)]">
                <Usb size={14} className="text-[var(--text-muted)]" />
                <span>
                  {t(
                    lang,
                    'Enable Wi-Fi Connection on Connected USB Phone',
                    'Bật kết nối Wi-Fi cho máy đang cắm cáp USB',
                  )}
                </span>
              </div>
              <p className="mt-1 text-[12px] text-[var(--text-muted)] leading-relaxed">
                {t(
                  lang,
                  'AppDock never turns on Wi-Fi debugging automatically. Confirm below to enable it until the phone restarts.',
                  'AppDock không bao giờ tự bật kết nối Wi-Fi ngầm. Xác nhận bên dưới để mở cổng kết nối cho đến khi điện thoại khởi động lại.',
                )}
              </p>
              <div className="mt-2">
                <AppleCheckbox
                  align="start"
                  checked={tcpipConfirmed}
                  onChange={setTcpipConfirmed}
                  className="text-[12.5px] text-[var(--text-primary)]"
                  label={t(
                    lang,
                    'I confirm enabling Wi-Fi connection for this USB phone on my trusted network',
                    'Tôi xác nhận bật kết nối Wi-Fi cho điện thoại này trên mạng nội bộ tin cậy',
                  )}
                />
              </div>
              <div className="mt-2 flex flex-wrap items-center gap-2">
                <AppleInput
                  type="text"
                  mono
                  value={tcpipPort}
                  onChange={(e) => setTcpipPort(e.target.value)}
                  aria-label={t(lang, 'Connection port', 'Cổng kết nối')}
                  containerClassName="w-[104px]"
                />
                <AppleButton
                  variant="secondary"
                  disabled={!tcpipConfirmed || enablingTcpip}
                  icon={
                    enablingTcpip ? (
                      <Loader2 size={14} className="animate-spin text-[var(--accent)]" />
                    ) : (
                      <Wifi size={14} className="text-[var(--text-muted)]" />
                    )
                  }
                  onClick={() => void handleEnableTcpip()}
                >
                  {t(lang, 'Enable Wi-Fi Mode', 'Bật chế độ Wi-Fi')}
                </AppleButton>
              </div>
            </div>
          )}
        </AppleCard>

        {/* 4. App Recognition Database */}
        <AppleCard>
          <div className="flex flex-wrap items-center gap-2">
            <h2 className="type-headline text-[var(--text-primary)]">
              {t(lang, 'Cleanup Suggestions', 'Danh sách gợi ý dọn dẹp')}
            </h2>
            {catalogUpdating && (
              <span className="inline-flex items-center gap-1.5 text-[12.5px] font-semibold text-[var(--accent)]">
                <Loader2 size={14} className="animate-spin" />
                {t(lang, 'Updating...', 'Đang cập nhật...')}
              </span>
            )}
          </div>
          <p className="mt-1 text-[13px] text-[var(--text-muted)]">
            {t(
              lang,
              'Helps identify which apps are safe to turn off. Built-in safety locks always take priority.',
              'Giúp gợi ý ứng dụng nào có thể tắt an toàn. Bảo vệ an toàn của AppDock luôn được ưu tiên cao nhất.',
            )}
          </p>

          {coverage.totalPackages > 0 && (
            <div className="mt-3">
              <div className="text-[13.5px] font-semibold text-[var(--text-primary)] tabular-nums">
                {coverage.classifiedPercent.toFixed(1)}%{' '}
                {t(lang, 'recognized on this device', 'đã nhận diện trên máy này')} (
                {coverage.classifiedPackages} / {coverage.totalPackages})
              </div>
              <AppleProgressBar percent={coverage.classifiedPercent} className="mt-1.5" />
            </div>
          )}

          <div className="mt-3 flex flex-col gap-2">
            {catalogs.map((cat) => (
              <div
                key={cat.kind}
                className="rounded-[10px] bg-[var(--bg-surface)] border border-[var(--border)] px-3.5 py-2.5"
              >
                <div className="flex flex-wrap items-center gap-2">
                  <span className="text-[14px] font-semibold text-[var(--text-primary)]">
                    {cat.kind === 'cleanRoom'
                      ? t(lang, 'AppDock Built-in List', 'Danh sách mặc định AppDock')
                      : t(lang, 'Community List (UAD-NG)', 'Danh sách cộng đồng (UAD-NG)')}
                  </span>
                  <PillBadge
                    label={`${cat.entryCount} ${t(lang, 'apps', 'ứng dụng')}`}
                    tone="accent"
                  />
                  {!cat.enabled && (
                    <PillBadge label={t(lang, 'Off', 'Đang tắt')} tone="neutral" />
                  )}
                </div>

                {cat.kind === 'externalUadNg' && (
                  <div className="mt-2.5 flex flex-wrap items-center gap-2">
                    <AppleButton
                      variant="primary"
                      disabled={catalogUpdating}
                      icon={<Download size={14} />}
                      onClick={() => void desktopApi.downloadUadCatalog(true)}
                    >
                      {t(lang, 'Update', 'Cập nhật')}
                    </AppleButton>
                    <AppleButton
                      variant="secondary"
                      disabled={catalogUpdating}
                      icon={<FolderOpen size={14} className="text-[var(--text-muted)]" />}
                      onClick={() => void handleImportJson(true)}
                    >
                      {t(lang, 'Import File...', 'Nhập tệp...')}
                    </AppleButton>
                    {cat.enabled ? (
                      <AppleButton
                        variant="secondary"
                        icon={<Ban size={14} className="text-[var(--text-muted)]" />}
                        onClick={() => void desktopApi.setExternalCatalogEnabled(false)}
                      >
                        {t(lang, 'Disable', 'Tạm tắt')}
                      </AppleButton>
                    ) : (
                      <AppleButton
                        variant="secondary"
                        icon={<Play size={14} className="text-[var(--text-muted)]" />}
                        onClick={() => void desktopApi.setExternalCatalogEnabled(true)}
                      >
                        {t(lang, 'Enable', 'Bật lại')}
                      </AppleButton>
                    )}
                    {cat.hasRollback && (
                      <AppleButton
                        variant="secondary"
                        icon={<RotateCcw size={14} className="text-[var(--text-muted)]" />}
                        onClick={() => void desktopApi.rollbackExternalCatalog()}
                      >
                        {t(lang, 'Rollback', 'Bản trước')}
                      </AppleButton>
                    )}
                    <AppleButton
                      variant="secondary"
                      icon={<Trash2 size={14} className="text-[var(--text-muted)]" />}
                      onClick={() => void desktopApi.removeExternalCatalog()}
                    >
                      {t(lang, 'Remove', 'Xóa')}
                    </AppleButton>
                  </div>
                )}
              </div>
            ))}
          </div>

          {!hasExternal && (
            <div className="mt-3 pt-3 border-t border-[var(--border)]">
              <div className="text-[14px] font-semibold text-[var(--text-primary)]">
                {t(
                  lang,
                  'Optional Community List (UAD-NG)',
                  'Danh sách cộng đồng tùy chọn (UAD-NG)',
                )}
              </div>
              <p className="mt-1 text-[12.5px] text-[var(--text-muted)] leading-relaxed">
                {lang === 'vi' ? UAD_NG_NOTICE_VI : UAD_NG_NOTICE_EN}
              </p>
              <div className="mt-2">
                <AppleCheckbox
                  align="start"
                  checked={gplAck}
                  onChange={setGplAck}
                  className="text-[13px] text-[var(--text-primary)]"
                  label={t(
                    lang,
                    'I accept the GPL-3.0 license and consent to load UAD-NG data locally',
                    'Tôi đồng ý giấy phép GPL-3.0 để tải/nạp dữ liệu UAD-NG cục bộ',
                  )}
                />
              </div>
              <div className="mt-2.5 flex flex-wrap items-center gap-2">
                <AppleButton
                  variant="primary"
                  disabled={!gplAck || catalogUpdating}
                  icon={<Download size={14} />}
                  onClick={() => void desktopApi.downloadUadCatalog(true)}
                >
                  {t(lang, 'Download Latest', 'Tải bản mới nhất')}
                </AppleButton>
                <AppleButton
                  variant="secondary"
                  disabled={!gplAck || catalogUpdating}
                  icon={<FolderOpen size={14} className="text-[var(--text-muted)]" />}
                  onClick={() => void handleImportJson(true)}
                >
                  {t(lang, 'Import Local JSON...', 'Nhập tệp JSON...')}
                </AppleButton>
              </div>
            </div>
          )}

          {/* License & Coverage Details */}
          <AppleDisclosure
            className="mt-3"
            title={t(lang, 'License & Coverage Details', 'Chi tiết giấy phép & độ phủ')}
            open={licenseOpen}
            onToggle={() => setLicenseOpen((v) => !v)}
          >
            <div className="pl-4 flex flex-col gap-1 text-[12px] text-[var(--text-muted)] tabular-nums">
              {coverage.totalPackages > 0 && (
                <div>
                  {t(lang, 'Safe to Clean', 'Nên dọn')}: {coverage.recommended} ·{' '}
                  {t(lang, 'Optional', 'Tùy chọn')}: {coverage.optional} ·{' '}
                  {t(lang, 'Caution', 'Cẩn thận')}: {coverage.advanced} ·{' '}
                  {t(lang, 'High Risk', 'Cân nhắc kỹ')}: {coverage.expert} ·{' '}
                  {t(lang, 'Protected', 'Được bảo vệ')}: {coverage.unsafeTier} ·{' '}
                  {t(lang, 'Unknown', 'Chưa rõ')}: {coverage.unknownPackages}
                </div>
              )}
              {catalogs.map((cat) => (
                <div key={cat.kind}>
                  {cat.displayName} ({cat.version}) · {cat.license} ·{' '}
                  {lang === 'vi' ? cat.signatureVi : cat.signatureEn} · SHA-256:{' '}
                  <span className="font-mono-code text-[11.5px]">{cat.sha256Short}</span>
                </div>
              ))}
            </div>
          </AppleDisclosure>
        </AppleCard>

        {/* 5. Collapsible Technical Diagnostics */}
        <AppleCard>
          <AppleDisclosure
            title={t(lang, 'Diagnostics & Connection Details', 'Chẩn đoán & Chi tiết kết nối')}
            titleClassName="type-headline text-[var(--text-primary)]"
            open={diagOpen}
            onToggle={() => setDiagOpen((v) => !v)}
          >
            <div className="mt-1 flex flex-col gap-2 text-[13px] text-[var(--text-muted)]">
              <div className="flex items-center gap-2 text-[var(--text-primary)] font-semibold">
                {serverInfo ? (
                  <>
                    <ShieldCheck size={15} className="text-[var(--success)]" />
                    <span className="font-mono-code text-[12.5px]">
                      ADB {serverInfo.addr} (v{serverInfo.protocolVersion})
                    </span>
                  </>
                ) : (
                  <>
                    <Smartphone size={15} className="text-[var(--text-muted)]" />
                    <span>{t(lang, 'ADB not connected', 'Chưa kết nối ADB')}</span>
                  </>
                )}
              </div>

              {lastScanMs != null && lastScanRt != null && (
                <div className="tabular-nums">
                  {t(lang, 'Last scan', 'Lần quét gần nhất')}: {counts.total}{' '}
                  {t(lang, 'apps', 'ứng dụng')} · {lastScanMs} ms ({lastScanRt}{' '}
                  {t(lang, 'ADB requests', 'lượt truy vấn ADB')})
                </div>
              )}

              {dynamic && (
                <div className="text-[12.5px]">
                  {t(lang, 'Home screen', 'Màn hình chính')}:{' '}
                  <span className="font-mono-code text-[11.5px]">
                    {dynamic.activeLauncher ?? '—'}
                  </span>{' '}
                  · {t(lang, 'Keyboard', 'Bàn phím')}:{' '}
                  <span className="font-mono-code text-[11.5px]">
                    {dynamic.activeIme ?? '—'}
                  </span>
                </div>
              )}

              <div className="flex flex-wrap items-center gap-3 pt-1">
                <span className="text-[12.5px] tabular-nums">
                  {t(lang, 'Saved app icons', 'Biểu tượng đã lưu tạm')}: {iconCount}{' '}
                  {t(lang, 'loaded', 'đang dùng')}
                </span>
                <AppleButton
                  variant="secondary"
                  icon={<Trash2 size={14} className="text-[var(--text-muted)]" />}
                  onClick={() => void desktopApi.clearIconCache()}
                >
                  {t(lang, 'Clear Saved Icons', 'Dọn biểu tượng tạm')}
                </AppleButton>
              </div>

              <p className="text-[12px] leading-relaxed">
                {t(
                  lang,
                  'AppDock connects as a pure-Rust ADB client and never kills or restarts an existing ADB server.',
                  'AppDock kết nối trực tiếp qua Pure-Rust ADB và không bao giờ tắt hay khởi động lại ADB server đang chạy.',
                )}
              </p>
            </div>
          </AppleDisclosure>
        </AppleCard>

        {/* 6. Software Updates (User-Initiated, Zero Telemetry) */}
        <AppleCard>
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <h2 className="type-headline text-[var(--text-primary)]">
                {t(lang, 'Software Updates', 'Cập nhật phần mềm')}
              </h2>
              <p className="mt-0.5 text-[12.5px] text-[var(--text-muted)]">
                {t(
                  lang,
                  'Checks GitHub Releases only when you click. Never downloads or runs installers automatically.',
                  'Chỉ kiểm tra GitHub Releases khi bạn nhấn nút. Không bao giờ tự tải hoặc chạy tệp cài đặt.',
                )}
              </p>
            </div>
            <AppleButton
              variant="secondary"
              disabled={checkingUpdate}
              icon={
                checkingUpdate ? (
                  <Loader2 size={14} className="animate-spin text-[var(--accent)]" />
                ) : (
                  <Download size={14} className="text-[var(--text-muted)]" />
                )
              }
              onClick={() => void handleCheckUpdate()}
            >
              {checkingUpdate
                ? t(lang, 'Checking...', 'Đang kiểm tra...')
                : t(lang, 'Check for Updates', 'Kiểm tra cập nhật')}
            </AppleButton>
          </div>
          {updateResult && (
            <div className="mt-3 rounded-[10px] bg-[var(--bg-surface)] border border-[var(--border)] px-3 py-2.5 text-[12.5px] flex flex-col gap-1">
              <div className="font-semibold text-[var(--text-primary)]">
                {updateResult.updateAvailable
                  ? t(
                      lang,
                      `Update available: ${updateResult.latestVersion} (current ${updateResult.currentVersion})`,
                      `Có bản mới: ${updateResult.latestVersion} (hiện tại ${updateResult.currentVersion})`,
                    )
                  : t(
                      lang,
                      `You are up to date (${updateResult.currentVersion})`,
                      `Bạn đang dùng bản mới nhất (${updateResult.currentVersion})`,
                    )}
              </div>
              {updateResult.changelogExcerpt && (
                <p className="text-[var(--text-muted)] whitespace-pre-line leading-snug">
                  {updateResult.changelogExcerpt}
                </p>
              )}
              <div className="text-[11.5px] text-[var(--text-muted)] break-all">
                {updateResult.releaseUrl}
              </div>
            </div>
          )}
        </AppleCard>
      </div>
    </div>
  );
}
