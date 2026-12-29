import { useMemo, useRef, useState } from 'react';
import {
  Ban,
  ChevronRight,
  Download,
  History,
  Loader2,
  MoreHorizontal,
  Play,
  Radar,
  Trash2,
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
  AppleIconButton,
  AppleInput,
  AppleProgressBar,
  AppleSwitch,
  FormRow,
  PillBadge,
  SegmentedControl,
} from '../components/AppleControls';
import { ContextMenu, type ContextMenuItem } from '../components/ContextMenu';

export function SettingsPage() {
  const lang = useAppStore((s) => s.lang);
  const setLang = useAppStore((s) => s.setLang);
  const theme = useAppStore((s) => s.theme);
  const setTheme = useAppStore((s) => s.setTheme);
  const safetyMode = useAppStore((s) => s.safetyMode);
  const setSafetyMode = useAppStore((s) => s.setSafetyMode);
  const includeCommunitySafeToClean = useAppStore((s) => s.includeCommunitySafeToClean);
  const setIncludeCommunitySafeToClean = useAppStore((s) => s.setIncludeCommunitySafeToClean);
  const setActiveUtilitySheet = useAppStore((s) => s.setActiveUtilitySheet);
  const coverage = useAppStore((s) => s.coverage);
  const catalogs = useAppStore((s) => s.installedCatalogs);
  const catalogUpdating = useAppStore((s) => s.catalogUpdating);
  const updateResult = useAppStore((s) => s.updateCheckResult);
  const setUpdateResult = useAppStore((s) => s.setUpdateCheckResult);
  const pushToast = useAppStore((s) => s.pushToast);

  const [wifiEndpoint, setWifiEndpoint] = useState('');
  const [pairEndpoint, setPairEndpoint] = useState('');
  const [pairCode, setPairCode] = useState('');
  const [mdnsScanning, setMdnsScanning] = useState(false);
  const [discoveredServices, setDiscoveredServices] = useState<WirelessServiceDto[] | null>(null);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [gplAck, setGplAck] = useState(false);
  const [catalogMenuPos, setCatalogMenuPos] = useState<{ x: number; y: number } | null>(null);
  const catalogMoreBtnRef = useRef<HTMLButtonElement>(null);

  const externalCatalog = catalogs.find((c) => c.kind === 'externalUadNg') ?? null;
  const hasExternal = Boolean(externalCatalog);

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

  const externalCatalogMenuItems: ContextMenuItem[] = useMemo(() => {
    if (!externalCatalog) return [];
    return [
      externalCatalog.enabled
        ? {
            id: 'cat-disable',
            label: t(lang, 'Disable Temporarily', 'Tạm tắt từ điển này'),
            icon: <Ban size={14} className="text-[var(--text-muted)]" />,
            onSelect: () => void desktopApi.setExternalCatalogEnabled(false),
          }
        : {
            id: 'cat-enable',
            label: t(lang, 'Enable Dictionary', 'Bật lại từ điển này'),
            icon: <Play size={14} className="text-[var(--text-muted)]" />,
            onSelect: () => void desktopApi.setExternalCatalogEnabled(true),
          },
      {
        id: 'cat-remove',
        label: t(lang, 'Remove Community Dictionary', 'Xóa từ điển cộng đồng'),
        icon: <Trash2 size={14} />,
        danger: true,
        dividerBefore: true,
        onSelect: () => void desktopApi.removeExternalCatalog(),
      },
    ];
  }, [externalCatalog, lang]);

  const openCatalogMoreMenu = () => {
    const r = catalogMoreBtnRef.current?.getBoundingClientRect();
    if (!r) return;
    setCatalogMenuPos({ x: r.right - 238, y: r.bottom + 6 });
  };

  return (
    <div className="flex-1 min-w-0 h-full overflow-y-auto px-6 py-5">
      <div className="max-w-[760px] mx-auto flex flex-col gap-5 pb-8">
        <h1 className="type-large-title text-[var(--text-primary)]">
          {t(lang, 'Settings', 'Cài đặt')}
        </h1>

        {/* 1. General & Safety */}
        <div>
          <h2 className="type-section-label px-1 mb-1.5">
            {t(lang, 'General & Safety', 'Chung & An toàn')}
          </h2>
          <AppleCard padded={false} className="divide-y divide-[var(--border)]">
            <div className="px-4 py-3">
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
            </div>
            <div className="px-4 py-3">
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
            </div>
            <div className="px-4 py-3 flex flex-col gap-1.5">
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
              <p className="type-footnote text-[var(--text-muted)] leading-relaxed">
                {t(
                  lang,
                  'Safe Mode disables system apps so they can be re-enabled anytime. Expert Mode allows uninstalling non-essential system apps. Critical components always stay locked.',
                  'Chế độ An toàn chỉ tắt ứng dụng hệ thống để dễ bật lại. Chế độ Chuyên gia cho phép gỡ app hệ thống không thiết yếu. Thành phần lõi luôn bị khóa.',
                )}
              </p>
            </div>
            <button
              type="button"
              onClick={() => {
                setActiveUtilitySheet('recovery');
                void desktopApi.refreshHistory();
              }}
              className="w-full px-4 py-3 flex items-center justify-between gap-3 text-left hover:bg-[var(--bg-row-hover)] transition-colors cursor-pointer"
            >
              <div className="flex items-center gap-2.5 min-w-0">
                <History size={15} className="text-[var(--text-muted)] shrink-0" />
                <div className="min-w-0">
                  <div className="type-body font-medium text-[var(--text-primary)]">
                    {t(lang, 'Recovery & Undo', 'Khôi phục & Hoàn tác')}
                  </div>
                  <div className="type-footnote text-[var(--text-muted)] truncate">
                    {t(
                      lang,
                      'Restore removed system apps or undo recent operations.',
                      'Khôi phục ứng dụng hệ thống đã gỡ hoặc hoàn tác các thao tác gần đây.',
                    )}
                  </div>
                </div>
              </div>
              <ChevronRight size={15} className="text-[var(--text-muted)] shrink-0" />
            </button>
          </AppleCard>
        </div>

        {/* 2. Wireless Connection */}
        <div>
          <h2 className="type-section-label px-1 mb-1.5">
            {t(lang, 'Wireless Connection (Wi-Fi)', 'Kết nối không dây (Wi-Fi)')}
          </h2>
          <AppleCard padded={false} className="divide-y divide-[var(--border)]">
            <div className="px-4 py-3 flex flex-col gap-2.5">
              <div className="flex flex-wrap items-center gap-2">
                <AppleInput
                  type="text"
                  mono
                  value={wifiEndpoint}
                  onChange={(e) => setWifiEndpoint(e.target.value)}
                  onClear={() => setWifiEndpoint('')}
                  clearAriaLabel={t(lang, 'Clear endpoint', 'Xóa địa chỉ')}
                  placeholder="192.168.1.42:5555"
                  containerClassName="w-[228px]"
                />
                <AppleButton
                  variant="primary"
                  icon={<Wifi size={15} />}
                  onClick={() => void handleConnectWifi()}
                >
                  {t(lang, 'Connect', 'Kết nối')}
                </AppleButton>
                <AppleButton
                  variant="secondary"
                  disabled={mdnsScanning}
                  icon={
                    mdnsScanning ? (
                      <Loader2 size={15} className="animate-spin text-[var(--accent)]" />
                    ) : (
                      <Radar size={15} className="text-[var(--text-muted)]" />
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
                <div className="mt-1 pt-2 border-t border-[var(--border)] flex flex-col gap-1.5">
                  <div className="type-footnote font-semibold text-[var(--text-muted)]">
                    {t(
                      lang,
                      'Discovered Wireless Debugging Services (mDNS)',
                      'Thiết bị Gỡ lỗi không dây tìm thấy qua mDNS',
                    )}{' '}
                    ({discoveredServices.length})
                  </div>
                  {discoveredServices.map((svc) => (
                    <div
                      key={`${svc.kind}-${svc.endpoint}`}
                      className="flex flex-wrap items-center justify-between gap-2 py-1 text-[14px]"
                    >
                      <div className="flex items-center gap-2 min-w-0">
                        <span className="font-mono-code text-[13.5px] text-[var(--text-primary)]">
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
                          icon={<Wifi size={12.5} className="text-[var(--text-muted)]" />}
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
            </div>

            <div className="px-4 py-3 flex flex-col gap-2">
              <div className="type-subheadline font-semibold text-[var(--text-primary)]">
                {t(lang, 'Pair New Device (Android 11+)', 'Ghép đôi thiết bị mới (Android 11+)')}
              </div>
              <div className="flex flex-wrap items-center gap-2">
                <AppleInput
                  type="text"
                  mono
                  value={pairEndpoint}
                  onChange={(e) => setPairEndpoint(e.target.value)}
                  placeholder="192.168.1.42:37123"
                  containerClassName="w-[210px]"
                />
                <AppleInput
                  type="text"
                  mono
                  value={pairCode}
                  onChange={(e) => setPairCode(e.target.value)}
                  placeholder={t(lang, '6-digit code', 'Mã 6 số')}
                  containerClassName="w-[128px]"
                />
                <AppleButton
                  variant="secondary"
                  icon={<Wifi size={15} className="text-[var(--text-muted)]" />}
                  onClick={() => void handlePairWifi()}
                >
                  {t(lang, 'Pair', 'Ghép đôi')}
                </AppleButton>
              </div>
            </div>
          </AppleCard>
        </div>

        {/* 3. App Knowledge Database */}
        <div>
          <div className="flex items-center justify-between px-1 mb-1.5">
            <h2 className="type-section-label">
              {t(lang, 'App Knowledge Database', 'Từ điển nhận diện ứng dụng')}
            </h2>
            {catalogUpdating && (
              <span className="inline-flex items-center gap-1.5 text-[13px] font-semibold text-[var(--accent)]">
                <Loader2 size={13} className="animate-spin" />
                {t(lang, 'Updating...', 'Đang cập nhật...')}
              </span>
            )}
          </div>

          <AppleCard padded={false} className="divide-y divide-[var(--border)]">
            <div className="px-4 py-3 flex flex-col gap-2.5">
              <p className="type-footnote text-[var(--text-muted)] leading-relaxed">
                {t(
                  lang,
                  'Explains what each app does and assigns safety labels (Safe to Clean, Caution, Protected) in the Apps list. Reference only - never disables or removes apps automatically.',
                  'Giải thích chức năng từng ứng dụng và gắn nhãn an toàn (Nên dọn, Cẩn thận, Được bảo vệ) trong bảng Ứng dụng. Từ điển chỉ dùng để tra cứu - không tự ý tắt hay gỡ app.',
                )}
              </p>

              {coverage.totalPackages > 0 && (
                <div>
                  <div className="flex items-center justify-between gap-2 text-[13.5px] font-medium text-[var(--text-primary)] tabular-nums">
                    <span>
                      {t(lang, 'Recognized on this phone', 'Độ nhận diện trên máy này')}
                    </span>
                    <span className="text-[var(--text-muted)]">
                      {coverage.classifiedPackages} / {coverage.totalPackages} (
                      {coverage.classifiedPercent.toFixed(1)}%)
                    </span>
                  </div>
                  <AppleProgressBar percent={coverage.classifiedPercent} height={4} className="mt-1.5" />
                </div>
              )}
            </div>

            {catalogs.map((cat) => {
              const isCleanRoom = cat.kind === 'cleanRoom';
              const title = isCleanRoom
                ? t(lang, 'AppDock Built-in Dictionary', 'Từ điển mặc định AppDock')
                : t(lang, 'Community Dictionary (UAD-NG)', 'Từ điển cộng đồng (UAD-NG)');
              const subtitle = isCleanRoom
                ? `${t(lang, 'Built-in', 'Tích hợp sẵn')} · ${cat.license} · ${cat.entryCount.toLocaleString()} ${t(lang, 'reference entries', 'mục tra cứu')}`
                : `${t(lang, 'Optional community', 'Nguồn mở bổ sung')} · ${cat.license} · ${cat.entryCount.toLocaleString()} ${t(lang, 'reference entries', 'mục tra cứu')}`;

              return (
                <div
                  key={cat.kind}
                  className="px-4 py-3 flex flex-wrap items-center justify-between gap-3"
                >
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      <span className="type-body font-medium text-[var(--text-primary)]">
                        {title}
                      </span>
                      {!cat.enabled && (
                        <PillBadge label={t(lang, 'Off', 'Đang tắt')} tone="neutral" />
                      )}
                    </div>
                    <div className="type-footnote text-[var(--text-muted)] tabular-nums mt-0.5">
                      {subtitle}
                    </div>
                  </div>

                  {isCleanRoom ? (
                    <span className="type-footnote font-medium text-[var(--text-muted)] shrink-0">
                      {t(lang, 'Always On', 'Luôn bật')}
                    </span>
                  ) : (
                    <div className="flex items-center gap-1.5 shrink-0">
                      <AppleButton
                        variant="secondary"
                        disabled={catalogUpdating}
                        icon={<Download size={15} className="text-[var(--text-muted)]" />}
                        onClick={() => void desktopApi.downloadUadCatalog(true)}
                      >
                        {t(lang, 'Update', 'Cập nhật')}
                      </AppleButton>
                      <AppleIconButton
                        ref={catalogMoreBtnRef}
                        active={Boolean(catalogMenuPos)}
                        aria-haspopup="menu"
                        aria-expanded={Boolean(catalogMenuPos)}
                        aria-label={t(
                          lang,
                          'Community dictionary options',
                          'Tùy chọn từ điển cộng đồng',
                        )}
                        title={t(lang, 'Disable or Remove', 'Tạm tắt hoặc Xóa')}
                        onClick={openCatalogMoreMenu}
                      >
                        <MoreHorizontal size={16} />
                      </AppleIconButton>
                    </div>
                  )}
                </div>
              );
            })}

            {hasExternal && (
              <div className="px-4 py-3">
                <AppleSwitch
                  checked={includeCommunitySafeToClean}
                  onChange={setIncludeCommunitySafeToClean}
                  label={t(
                    lang,
                    'Include UAD-NG suggestions in Safe to Clean',
                    'Gộp gợi ý cộng đồng (UAD-NG) vào mục Nên dọn',
                  )}
                  description={t(
                    lang,
                    'By default, Safe to Clean only lists verified AppDock bloatware and telemetry. UAD-NG entries stay labeled Optional (UAD) until you opt in.',
                    'Mặc định tab Nên dọn chỉ gồm bloatware/telemetry độ tin cậy cao của AppDock. Gợi ý từ UAD-NG được tách riêng với nhãn Tùy chọn (UAD) trừ khi bạn bật tùy chọn này.',
                  )}
                />
              </div>
            )}

            {!hasExternal && (
              <div className="px-4 py-3 flex flex-col gap-2">
                <div className="type-body font-medium text-[var(--text-primary)]">
                  {t(
                    lang,
                    'Add Community Dictionary (UAD-NG)',
                    'Tải thêm Từ điển cộng đồng (UAD-NG)',
                  )}
                </div>
                <p className="type-footnote text-[var(--text-muted)] leading-relaxed">
                  {lang === 'vi' ? UAD_NG_NOTICE_VI : UAD_NG_NOTICE_EN}
                </p>
                <AppleCheckbox
                  align="start"
                  checked={gplAck}
                  onChange={setGplAck}
                  className="text-[13.5px] text-[var(--text-primary)]"
                  label={t(
                    lang,
                    'I accept the GPL-3.0 license and consent to load UAD-NG data locally',
                    'Tôi đồng ý giấy phép GPL-3.0 để tải từ điển UAD-NG về máy',
                  )}
                />
                <div className="pt-0.5">
                  <AppleButton
                    variant="primary"
                    disabled={!gplAck || catalogUpdating}
                    icon={<Download size={15} />}
                    onClick={() => void desktopApi.downloadUadCatalog(true)}
                  >
                    {t(lang, 'Download Latest', 'Tải bản mới nhất')}
                  </AppleButton>
                </div>
              </div>
            )}
          </AppleCard>
        </div>

        {/* 4. Software Updates */}
        <AppleCard padded={false}>
          <div className="px-4 py-3 flex flex-col gap-2.5">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div>
                <div className="type-body font-medium text-[var(--text-primary)]">
                  {t(lang, 'Software Updates', 'Cập nhật phần mềm')}
                </div>
                <p className="type-footnote text-[var(--text-muted)] mt-0.5">
                  {t(
                    lang,
                    'Checks GitHub Releases only when you click. Never downloads installers automatically.',
                    'Chỉ kiểm tra GitHub Releases khi bạn nhấn nút. Không bao giờ tự tải tệp cài đặt.',
                  )}
                </p>
              </div>
              <AppleButton
                variant="secondary"
                disabled={checkingUpdate}
                icon={
                  checkingUpdate ? (
                    <Loader2 size={15} className="animate-spin text-[var(--accent)]" />
                  ) : (
                    <Download size={15} className="text-[var(--text-muted)]" />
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
              <div className="pt-2 border-t border-[var(--border)] text-[13.5px] flex flex-col gap-1">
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
                <div className="text-[12.5px] text-[var(--text-muted)] break-all">
                  {updateResult.releaseUrl}
                </div>
              </div>
            )}
          </div>
        </AppleCard>
      </div>

      {/* Overflow Menu for Community Dictionary (UAD-NG) */}
      <ContextMenu
        open={Boolean(catalogMenuPos)}
        x={catalogMenuPos?.x ?? 0}
        y={catalogMenuPos?.y ?? 0}
        ariaLabel={t(lang, 'Community dictionary options', 'Tùy chọn từ điển cộng đồng')}
        items={externalCatalogMenuItems}
        onClose={() => setCatalogMenuPos(null)}
      />
    </div>
  );
}
