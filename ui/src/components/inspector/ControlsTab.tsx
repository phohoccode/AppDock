import { useState } from 'react';
import { Loader2, RotateCcw, ShieldAlert, ShieldBan, ShieldCheck } from 'lucide-react';
import { desktopApi } from '../../api/tauri';
import { formatBytes, t } from '../../lib/i18n';
import {
  PERMISSION_GROUPS,
  classifyPermissionGroup,
  formatPermission,
} from '../../lib/permissions';
import { useAppStore } from '../../store/useAppStore';
import type { ControlAction, Language, PackageDetailsDto, PackageRowDto, TameLevel } from '../../types/ipc';
import { AppleButton, PillBadge } from '../AppleControls';
import { InspectorKvRow } from './InspectorKvRow';

export function ControlsTab({
  lang,
  row,
  details,
  isRestricted,
  restricting,
  controlBusy,
  busy,
  lockedOrBusy,
  apkBytes,
  totalStorage,
  onRestrictBackground,
  onRequestControl,
}: {
  lang: Language;
  row: PackageRowDto;
  details: PackageDetailsDto | undefined;
  isRestricted: boolean;
  restricting: boolean;
  controlBusy: boolean;
  busy: boolean;
  lockedOrBusy: boolean;
  apkBytes: number | null;
  totalStorage: number | null;
  onRestrictBackground: () => Promise<void>;
  onRequestControl: (action: ControlAction) => Promise<void>;
}) {
  const st = details?.storageBytes;
  const handleRestrictBackground = onRestrictBackground;
  const requestControl = onRequestControl;
  const activeDevice = useAppStore((s) => s.activeDevice);
  const safetyMode = useAppStore((s) => s.safetyMode);
  const pushToast = useAppStore((s) => s.pushToast);
  const [tameBusy, setTameBusy] = useState(false);
  const [confirmAggressive, setConfirmAggressive] = useState(false);

  const supportsRestrictedSettings =
    !activeDevice || activeDevice.sdkInt === 0 || activeDevice.sdkInt >= 33;

  const applyTame = async (level: TameLevel, aggressiveAcknowledged = false) => {
    if (tameBusy || lockedOrBusy) return;
    if (level === 'Aggressive' && !aggressiveAcknowledged) {
      setConfirmAggressive(true);
      return;
    }
    setTameBusy(true);
    setConfirmAggressive(false);
    try {
      await desktopApi.applyTamePackages({
        packageIds: [row.packageId],
        level,
        mode: safetyMode,
        aggressiveAcknowledged,
      });
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    } finally {
      setTameBusy(false);
    }
  };

  const handleUntame = async () => {
    if (tameBusy || busy) return;
    setTameBusy(true);
    try {
      await desktopApi.untamePackages({
        packageIds: [row.packageId],
        mode: safetyMode,
        overwriteExternalDrift: false,
      });
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    } finally {
      setTameBusy(false);
    }
  };

  return (
          <div className="flex flex-col gap-4">
            {/* Risk Summary */}
            {details?.risk && (
              <section className="pb-3 border-b border-[var(--border)]">
                <div className="flex items-center justify-between gap-2">
                  <div className="flex items-center gap-1.5 text-[14px] font-semibold text-[var(--text-primary)]">
                    <ShieldAlert
                      size={14}
                      className={
                        details.risk.level === 'low'
                          ? 'text-[var(--success)]'
                          : 'text-[var(--warning)]'
                      }
                    />
                    <span>{t(lang, 'Privacy & Risk Summary', 'Mức độ riêng tư & rủi ro')}</span>
                  </div>
                  <PillBadge
                    label={
                      details.risk.level === 'high'
                        ? t(lang, 'High', 'Cao')
                        : details.risk.level === 'elevated'
                          ? t(lang, 'Attention', 'Cần chú ý')
                          : details.risk.level === 'moderate'
                            ? t(lang, 'Moderate', 'Trung bình')
                            : t(lang, 'Low', 'Thấp')
                    }
                    tone={
                      details.risk.level === 'high'
                        ? 'danger'
                        : details.risk.level === 'elevated'
                          ? 'warning'
                          : details.risk.level === 'low'
                            ? 'success'
                            : 'neutral'
                    }
                  />
                </div>
                {details.risk.findings.length === 0 ? (
                  <p className="mt-1.5 type-footnote text-[var(--text-muted)]">
                    {t(
                      lang,
                      'No notable privacy or pop-up ad signals detected.',
                      'Không phát hiện dấu hiệu quyền nhạy cảm hoặc quảng cáo nổi.',
                    )}
                  </p>
                ) : (
                  <ul className="mt-2 flex flex-col gap-2 text-[13px]">
                    {details.risk.findings.map((f) => (
                      <li key={f.code} className="leading-snug">
                        <div className="font-semibold text-[var(--text-primary)]">
                          {lang === 'vi' ? f.titleVi : f.titleEn}
                        </div>
                        <div className="text-[var(--text-muted)]">
                          {lang === 'vi' ? f.evidenceVi : f.evidenceEn}
                        </div>
                      </li>
                    ))}
                  </ul>
                )}
              </section>
            )}

            {/* Storage & Background Control */}
            <section className="pb-3 border-b border-[var(--border)] flex flex-col gap-2.5">
              <h3 className="type-caption uppercase tracking-wide text-[var(--text-muted)]">
                {t(lang, 'Storage & Background', 'Dữ liệu & Chạy ngầm')}
              </h3>
              <div className="inspector-kv-list">
                <InspectorKvRow
                  label={t(lang, 'APK File Size', 'Tệp APK')}
                  value={apkBytes != null ? formatBytes(apkBytes) : '-'}
                />
                {totalStorage != null && (
                  <InspectorKvRow
                    label={t(lang, 'Total Storage', 'Tổng dung lượng')}
                    value={formatBytes(totalStorage)}
                  />
                )}
                {st?.dataBytes != null && (
                  <InspectorKvRow
                    label={t(lang, 'User Data', 'Dữ liệu người dùng')}
                    value={formatBytes(st.dataBytes)}
                  />
                )}
                {st?.cacheBytes != null && (
                  <InspectorKvRow
                    label={t(lang, 'Cache', 'Bộ nhớ tạm')}
                    value={formatBytes(st.cacheBytes)}
                  />
                )}
                {details && (
                  <InspectorKvRow
                    label={t(lang, 'Background', 'Chạy ngầm')}
                    value={(() => {
                      const op = details.appOps?.find((o) => o.op === 'RUN_ANY_IN_BACKGROUND');
                      const appOpBlocked = op && (op.effectiveMode === 'ignore' || op.effectiveMode === 'deny');
                      const sb = details.standbyBucket;
                      if (appOpBlocked || isRestricted) {
                        return t(lang, 'Restricted in background', 'Đang bị chặn chạy nền');
                      }
                      if (sb === 'restricted') {
                        return t(lang, 'Limited in background', 'Hạn chế chạy nền');
                      }
                      if (sb === 'exempted') {
                        return t(lang, 'System priority', 'Được máy ưu tiên chạy nền');
                      }
                      return t(lang, 'Allowed in background', 'Đang cho phép chạy nền');
                    })()}
                  />
                )}
              </div>

              <div className="flex flex-wrap items-center gap-2">
                {row.state === 'enabled' && (
                  <AppleButton
                    variant="secondary"
                    className="flex-1 min-w-[122px]"
                    disabled={lockedOrBusy}
                    loading={restricting}
                    icon={<ShieldBan size={13} className="text-[var(--text-muted)]" />}
                    onClick={() => void handleRestrictBackground()}
                  >
                    {t(lang, 'Restrict Background', 'Chặn chạy ngầm')}
                  </AppleButton>
                )}
                <AppleButton
                  variant="secondary"
                  className="flex-1 min-w-[122px]"
                  disabled={controlBusy || busy || !details?.clearCacheSupported || row.safetyLocked}
                  title={
                    details?.clearCacheSupported === false
                      ? t(
                          lang,
                          'Unsupported on Android below 13.',
                          'Android dưới 13 không hỗ trợ xóa riêng bộ nhớ tạm.',
                        )
                      : undefined
                  }
                  onClick={() => void requestControl({ kind: 'clearCache' })}
                >
                  {details?.clearCacheSupported === false
                    ? t(lang, 'Cache Clear Unsupported', 'Không hỗ trợ xóa tạm')
                    : t(lang, 'Clear Cache', 'Xóa bộ nhớ tạm')}
                </AppleButton>
                <AppleButton
                  variant="danger"
                  className="flex-1 min-w-[122px]"
                  disabled={controlBusy || busy || row.safetyLocked}
                  onClick={() => void requestControl({ kind: 'clearData' })}
                >
                  {t(lang, 'Clear Data', 'Xóa dữ liệu')}
                </AppleButton>
                {supportsRestrictedSettings && row.origin === 'user' && (
                  <AppleButton
                    variant="secondary"
                    className="flex-1 min-w-[122px]"
                    disabled={controlBusy || busy || row.safetyLocked}
                    title={t(
                      lang,
                      'Standalone opt-in unlock for Android 13+ Restricted Settings toggle.',
                      'Mở khóa độc lập tùy chọn Cài đặt bị hạn chế (Android 13+).',
                    )}
                    onClick={() => void requestControl({ kind: 'allowRestrictedSettings' })}
                  >
                    {t(lang, 'Restricted Settings', 'Cài đặt bị hạn chế')}
                  </AppleButton>
                )}
              </div>

              {/* Activity Limits (Gentle / Balanced / Max + Restore Normal) */}
              {row.state === 'enabled' && (
                <div className="mt-1 pt-2.5 border-t border-[var(--border)] flex flex-col gap-2">
                  <div>
                    <span className="text-[12.5px] font-medium text-[var(--text-primary)]">
                      {t(lang, 'Activity Limits', 'Giới hạn hoạt động')}
                    </span>
                    <p className="type-footnote text-[var(--text-muted)] mt-0.5">
                      {t(
                        lang,
                        'Limit how much this app can run without disabling or deleting it.',
                        'Hạn chế từng mức mà không cần tắt hay xóa app.',
                      )}
                    </p>
                  </div>
                  <div
                    role="group"
                    aria-label={t(lang, 'Activity limit levels', 'Mức giới hạn hoạt động')}
                    className="grid grid-cols-3 items-center h-[var(--control-h-md)] p-[2px] rounded-full bg-[var(--bg-control)] border border-[var(--border)] gap-0.5"
                  >
                    {(['Gentle', 'Balanced', 'Aggressive'] as TameLevel[]).map((lvl) => {
                      const isActive = details?.tameLevel === lvl;
                      const activeCls =
                        lvl === 'Aggressive'
                          ? 'bg-[var(--bg-card)] text-[var(--danger)] shadow-[var(--shadow-control)] font-semibold'
                          : 'bg-[var(--bg-card)] text-[var(--accent-text)] shadow-[var(--shadow-control)] font-semibold';
                      return (
                        <button
                          key={lvl}
                          type="button"
                          aria-pressed={isActive}
                          disabled={tameBusy || lockedOrBusy}
                          onClick={() => void applyTame(lvl, false)}
                          className={`h-full rounded-full text-[12.5px] leading-none whitespace-nowrap transition-[background-color,color,box-shadow] duration-100 cursor-pointer disabled:opacity-45 disabled:cursor-not-allowed ${
                            isActive
                              ? activeCls
                              : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)] font-medium'
                          }`}
                        >
                          {lvl === 'Gentle'
                            ? t(lang, 'Gentle', 'Nhẹ')
                            : lvl === 'Balanced'
                              ? t(lang, 'Balanced', 'Vừa')
                              : t(lang, 'Max', 'Tối đa')}
                        </button>
                      );
                    })}
                  </div>
                  <p className="text-[11.5px] text-[var(--text-muted)] leading-snug">
                    {t(
                      lang,
                      'Gentle: less background · Balanced: blocks background & pop-ups · Max: also blocks notifications',
                      'Nhẹ: giảm nền · Vừa: chặn nền & quảng cáo nổi đè · Tối đa: chặn cả thông báo',
                    )}
                  </p>
                  {details?.tameLevel && (
                    <AppleButton
                      variant="secondary"
                      className="w-full"
                      disabled={busy}
                      loading={tameBusy}
                      icon={<RotateCcw size={13} className="text-[var(--text-muted)]" />}
                      onClick={() => void handleUntame()}
                    >
                      {t(lang, 'Restore Normal', 'Khôi phục bình thường')}
                    </AppleButton>
                  )}
                  {confirmAggressive && (
                    <div className="rounded-[var(--radius-inner)] bg-[var(--warning-soft)] border border-[color-mix(in_srgb,var(--warning)_35%,transparent)] px-2.5 py-2 flex flex-col gap-1.5 text-[12.5px]">
                      <div className="flex items-start gap-1.5 text-[var(--text-primary)]">
                        <ShieldCheck size={14} className="text-[var(--warning)] shrink-0 mt-0.5" />
                        <span>
                          {t(
                            lang,
                            'Max limit blocks notifications, foreground services, settings changes, and usage access. Original settings are saved so you can restore normal behavior anytime.',
                            'Mức Tối đa sẽ chặn thông báo, dịch vụ chạy nổi, ghi cài đặt và thống kê sử dụng. Cài đặt gốc đã được lưu lại để bạn bấm "Khôi phục bình thường" bất cứ lúc nào.',
                          )}
                        </span>
                      </div>
                      <div className="flex items-center gap-1.5 justify-end">
                        <AppleButton
                          variant="secondary"
                          size="compact"
                          onClick={() => setConfirmAggressive(false)}
                        >
                          {t(lang, 'Cancel', 'Hủy')}
                        </AppleButton>
                        <AppleButton
                          variant="danger"
                          size="compact"
                          loading={tameBusy}
                          onClick={() => void applyTame('Aggressive', true)}
                        >
                          {t(lang, 'Confirm Max Limit', 'Xác nhận mức Tối đa')}
                        </AppleButton>
                      </div>
                    </div>
                  )}
                </div>
              )}
            </section>

            {/* App Permissions */}
            <section>
              <h3 className="type-caption uppercase tracking-wide text-[var(--text-muted)] mb-2">
                {t(lang, 'App Permissions', 'Quyền truy cập')} (
                {details?.runtimePermissions?.length ?? 0})
              </h3>
              {!details ? (
                <div className="flex items-center gap-2 type-footnote text-[var(--text-muted)] py-2">
                  <Loader2 size={14} className="animate-spin text-[var(--accent)]" />
                  <span>{t(lang, 'Loading permissions...', 'Đang tải danh sách quyền...')}</span>
                </div>
              ) : (details.runtimePermissions?.length ?? 0) === 0 ? (
                <p className="type-footnote text-[var(--text-muted)]">
                  {t(
                    lang,
                    'This app does not request any sensitive permissions you need to manage.',
                    'Ứng dụng này không yêu cầu quyền nhạy cảm nào để bật/tắt.',
                  )}
                </p>
              ) : (
                <div className="inspector-kv-list">
                  {(details.runtimePermissions ?? []).map((rt) => {
                    const formatted = formatPermission(rt.name, lang);
                    const grp = PERMISSION_GROUPS[classifyPermissionGroup(rt.name)];
                    return (
                      <div key={rt.name} className="inspector-kv-row !items-center" title={rt.name}>
                        <div className="min-w-0 flex-1">
                          <div className="text-[13.5px] font-medium text-[var(--text-primary)] truncate">
                            {formatted.label}
                          </div>
                          <div className="text-[12px] text-[var(--text-muted)]">
                            {lang === 'vi' ? grp.labelVi : grp.labelEn}
                            {rt.isFixed ? ` · ${t(lang, 'System Fixed', 'Hệ thống khóa')}` : ''}
                          </div>
                        </div>
                        <AppleButton
                          variant={rt.granted ? 'toggle' : 'secondary'}
                          size="compact"
                          active={rt.granted}
                          disabled={controlBusy || busy || rt.isFixed || row.safetyLocked}
                          onClick={() =>
                            void requestControl(
                              rt.granted
                                ? { kind: 'revokeRuntimePermission', permission: rt.name }
                                : { kind: 'grantRuntimePermission', permission: rt.name },
                            )
                          }
                        >
                          {rt.granted ? t(lang, 'On', 'Bật') : t(lang, 'Off', 'Tắt')}
                        </AppleButton>
                      </div>
                    );
                  })}
                </div>
              )}
            </section>
          </div>
  );
}
