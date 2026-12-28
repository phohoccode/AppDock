import { useState } from 'react';
import {
  Ban,
  ChevronDown,
  ChevronRight,
  Download,
  FolderOpen,
  Loader2,
  Play,
  RotateCcw,
  ShieldCheck,
  Smartphone,
  Trash2,
  Wifi,
} from 'lucide-react';
import { desktopApi } from '../api/tauri';
import { t, UAD_NG_NOTICE_EN, UAD_NG_NOTICE_VI } from '../lib/i18n';
import { useAppStore } from '../store/useAppStore';
import {
  AppleButton,
  AppleCard,
  FormRow,
  PillBadge,
  SegmentedControl,
} from '../components/AppleControls';

export function SettingsPage() {
  const lang = useAppStore((s) => s.lang);
  const setLang = useAppStore((s) => s.setLang);
  const theme = useAppStore((s) => s.theme);
  const setTheme = useAppStore((s) => s.setTheme);
  const reducedEffects = useAppStore((s) => s.reducedEffects);
  const setReducedEffects = useAppStore((s) => s.setReducedEffects);
  const safetyMode = useAppStore((s) => s.safetyMode);
  const setSafetyMode = useAppStore((s) => s.setSafetyMode);
  const downgradeInSafe = useAppStore((s) => s.downgradeSystemUninstallInSafe);
  const setDowngradeInSafe = useAppStore((s) => s.setDowngradeInSafe);
  const coverage = useAppStore((s) => s.coverage);
  const catalogs = useAppStore((s) => s.installedCatalogs);
  const catalogUpdating = useAppStore((s) => s.catalogUpdating);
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
  const [gplAck, setGplAck] = useState(false);
  const [licenseOpen, setLicenseOpen] = useState(false);
  const [diagOpen, setDiagOpen] = useState(false);

  const hasExternal = catalogs.some((c) => c.kind === 'externalUadNg');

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
            <label className="flex items-center gap-2 type-body text-[var(--text-primary)] cursor-pointer pt-0.5">
              <input
                type="checkbox"
                checked={reducedEffects}
                onChange={(e) => setReducedEffects(e.target.checked)}
                className="w-4 h-4 rounded accent-[var(--accent)] cursor-pointer"
              />
              <span>
                {t(
                  lang,
                  'Reduce motion & transparency (recommended for low-power GPUs)',
                  'Giảm hiệu ứng chuyển động & kính mờ (phù hợp máy cấu hình thấp)',
                )}
              </span>
            </label>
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

          <label className="mt-2.5 flex items-center gap-2 text-[13.5px] text-[var(--text-primary)] cursor-pointer">
            <input
              type="checkbox"
              checked={downgradeInSafe}
              onChange={(e) => setDowngradeInSafe(e.target.checked)}
              className="w-4 h-4 rounded accent-[var(--accent)] cursor-pointer"
            />
            <span>
              {t(
                lang,
                'In Safe Mode, convert system app removal to Disable automatically',
                'Trong Chế độ An toàn, tự chuyển lệnh gỡ ứng dụng hệ thống sang Tắt (Disable)',
              )}
            </span>
          </label>
        </AppleCard>

        {/* 3. Wireless Connection */}
        <AppleCard>
          <h2 className="text-[15.5px] font-semibold text-[var(--text-primary)]">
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
            <input
              type="text"
              value={wifiEndpoint}
              onChange={(e) => setWifiEndpoint(e.target.value)}
              placeholder="192.168.1.42:5555"
              className="h-[34px] w-[230px] px-3 rounded-[8px] bg-[var(--bg-card)] border border-[var(--border)] focus:border-[var(--accent)] text-[13.5px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:outline-none"
            />
            <AppleButton
              variant="primary"
              icon={<Wifi size={14} />}
              onClick={() => void handleConnectWifi()}
            >
              {t(lang, 'Connect', 'Kết nối')}
            </AppleButton>
          </div>

          <div className="mt-3.5 text-[13px] font-semibold text-[var(--text-muted)]">
            {t(lang, 'Pair New Device (Android 11+)', 'Ghép đôi thiết bị mới (Android 11+)')}
          </div>
          <div className="mt-1.5 flex flex-wrap items-center gap-2">
            <input
              type="text"
              value={pairEndpoint}
              onChange={(e) => setPairEndpoint(e.target.value)}
              placeholder="192.168.1.42:37123"
              className="h-[34px] w-[210px] px-3 rounded-[8px] bg-[var(--bg-card)] border border-[var(--border)] focus:border-[var(--accent)] text-[13.5px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:outline-none"
            />
            <input
              type="text"
              value={pairCode}
              onChange={(e) => setPairCode(e.target.value)}
              placeholder={t(lang, '6-digit code', 'Mã 6 số')}
              className="h-[34px] w-[130px] px-3 rounded-[8px] bg-[var(--bg-card)] border border-[var(--border)] focus:border-[var(--accent)] text-[13.5px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:outline-none"
            />
            <AppleButton
              variant="secondary"
              icon={<Wifi size={14} className="text-[var(--text-muted)]" />}
              onClick={() => void handlePairWifi()}
            >
              {t(lang, 'Pair', 'Ghép đôi')}
            </AppleButton>
          </div>
        </AppleCard>

        {/* 4. App Recognition Database */}
        <AppleCard>
          <div className="flex flex-wrap items-center gap-2">
            <h2 className="text-[15.5px] font-semibold text-[var(--text-primary)]">
              {t(lang, 'App Recognition Database', 'Cơ sở dữ liệu nhận diện ứng dụng')}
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
              'Helps identify which apps are safe to disable. Built-in safety locks always take priority.',
              'Giúp nhận diện ứng dụng nào có thể tắt an toàn. Lớp bảo vệ lõi luôn được ưu tiên cao nhất.',
            )}
          </p>

          {coverage.totalPackages > 0 && (
            <div className="mt-3">
              <div className="text-[13.5px] font-semibold text-[var(--text-primary)] tabular-nums">
                {coverage.classifiedPercent.toFixed(1)}%{' '}
                {t(lang, 'recognized on this device', 'đã nhận diện trên máy này')} (
                {coverage.classifiedPackages} / {coverage.totalPackages})
              </div>
              <div className="mt-1.5 h-[7px] w-full rounded-full bg-[var(--bg-control)] overflow-hidden">
                <div
                  style={{ width: `${Math.min(100, Math.max(0, coverage.classifiedPercent))}%` }}
                  className="h-full rounded-full bg-[var(--accent)] transition-[width] duration-300"
                />
              </div>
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
                      ? t(lang, 'AppDock Built-in Database', 'Cơ sở dữ liệu mặc định AppDock')
                      : t(lang, 'Community Database (UAD-NG)', 'Cơ sở dữ liệu cộng đồng (UAD-NG)')}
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
                  'Optional Community Database (UAD-NG)',
                  'Cơ sở dữ liệu cộng đồng tùy chọn (UAD-NG)',
                )}
              </div>
              <p className="mt-1 text-[12.5px] text-[var(--text-muted)] leading-relaxed">
                {lang === 'vi' ? UAD_NG_NOTICE_VI : UAD_NG_NOTICE_EN}
              </p>
              <label className="mt-2 flex items-start gap-2 text-[13px] text-[var(--text-primary)] cursor-pointer">
                <input
                  type="checkbox"
                  checked={gplAck}
                  onChange={(e) => setGplAck(e.target.checked)}
                  className="mt-0.5 w-4 h-4 rounded accent-[var(--accent)] cursor-pointer shrink-0"
                />
                <span>
                  {t(
                    lang,
                    'I accept the GPL-3.0 license and consent to load UAD-NG data locally',
                    'Tôi đồng ý giấy phép GPL-3.0 để tải/nạp dữ liệu UAD-NG cục bộ',
                  )}
                </span>
              </label>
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
          <div className="mt-3">
            <button
              type="button"
              onClick={() => setLicenseOpen((v) => !v)}
              className="inline-flex items-center gap-1 text-[13px] font-semibold text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer"
            >
              {licenseOpen ? <ChevronDown size={14} /> : <ChevronRight size={14} />}
              <span>{t(lang, 'License & Coverage Details', 'Chi tiết giấy phép & độ phủ')}</span>
            </button>
            {licenseOpen && (
              <div className="mt-2 pl-4 flex flex-col gap-1 text-[12px] text-[var(--text-muted)] tabular-nums">
                {coverage.totalPackages > 0 && (
                  <div>
                    {t(lang, 'Safe to Clean', 'Nên dọn')}: {coverage.recommended} ·{' '}
                    {t(lang, 'Optional', 'Tùy chọn')}: {coverage.optional} ·{' '}
                    {t(lang, 'Advanced', 'Nâng cao')}: {coverage.advanced} ·{' '}
                    {t(lang, 'Expert', 'Chuyên sâu')}: {coverage.expert} ·{' '}
                    {t(lang, 'Protected', 'Hệ thống lõi')}: {coverage.unsafeTier} ·{' '}
                    {t(lang, 'Unknown', 'Chưa rõ')}: {coverage.unknownPackages}
                  </div>
                )}
                {catalogs.map((cat) => (
                  <div key={cat.kind}>
                    {cat.displayName} ({cat.version}) · {cat.license} ·{' '}
                    {lang === 'vi' ? cat.signatureVi : cat.signatureEn} · SHA-256:{' '}
                    {cat.sha256Short}
                  </div>
                ))}
              </div>
            )}
          </div>
        </AppleCard>

        {/* 5. Collapsible Technical Diagnostics */}
        <AppleCard>
          <button
            type="button"
            onClick={() => setDiagOpen((v) => !v)}
            className="inline-flex items-center gap-1.5 text-[14.5px] font-semibold text-[var(--text-primary)] cursor-pointer"
          >
            {diagOpen ? <ChevronDown size={15} /> : <ChevronRight size={15} />}
            <span>
              {t(lang, 'Diagnostics & Connection Details', 'Chẩn đoán & Chi tiết kết nối')}
            </span>
          </button>

          {diagOpen && (
            <div className="mt-3 flex flex-col gap-2 text-[13px] text-[var(--text-muted)]">
              <div className="flex items-center gap-2 text-[var(--text-primary)] font-semibold">
                {serverInfo ? (
                  <>
                    <ShieldCheck size={15} className="text-[var(--success)]" />
                    <span>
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
                  {t(lang, 'Home screen', 'Màn hình chính')}: {dynamic.activeLauncher ?? '—'} ·{' '}
                  {t(lang, 'Keyboard', 'Bàn phím')}: {dynamic.activeIme ?? '—'}
                </div>
              )}

              <div className="flex flex-wrap items-center gap-3 pt-1">
                <span className="text-[12.5px] tabular-nums">
                  {t(lang, 'Cached app icons', 'Icon ứng dụng đã lưu đệm')}: {iconCount}{' '}
                  {t(lang, 'loaded', 'đang nạp')}
                </span>
                <AppleButton
                  variant="secondary"
                  icon={<Trash2 size={14} className="text-[var(--text-muted)]" />}
                  onClick={() => void desktopApi.clearIconCache()}
                >
                  {t(lang, 'Clear Icon Cache', 'Xóa cache icon')}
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
          )}
        </AppleCard>
      </div>
    </div>
  );
}
