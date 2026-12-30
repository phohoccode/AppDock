import type { Dispatch, RefObject, SetStateAction } from 'react';
import {
  Ban,
  ChevronRight,
  Download,
  ExternalLink,
  Loader2,
  Lock,
  Moon,
  MoreHorizontal,
  Play,
  RotateCcw,
  Square,
} from 'lucide-react';
import { desktopApi } from '../../api/tauri';
import { confidenceLabel, formatBytes, originLabel, t } from '../../lib/i18n';
import {
  formatShortTimestamp,
  recoveryCapabilityText,
  type FriendlyInstaller,
} from '../../lib/installers';
import type {
  ActionItemInput,
  Language,
  PackageDetailsDto,
  PackageRowDto,
} from '../../types/ipc';
import { AppleButton, AppleDisclosure, PillBadge } from '../AppleControls';
import type { ContextMenuItem } from '../ContextMenu';
import { InspectorKvRow } from './InspectorKvRow';

export function OverviewTab({
  lang,
  row,
  details,
  detailsError,
  isInspecting,
  busy,
  lockedOrBusy,
  loadingPackages,
  batchRunning,
  summary,
  impact,
  friendlyInstaller,
  apkBytes,
  techOpen,
  setTechOpen,
  setSubTab,
  moreBtnRef,
  moreActionItems,
  moreMenuPos,
  onOpenMoreMenu,
  onExportApk,
  onRequestDryRun,
  onRetryInspect,
}: {
  lang: Language;
  row: PackageRowDto;
  details: PackageDetailsDto | undefined;
  detailsError: string | undefined;
  isInspecting: boolean;
  busy: boolean;
  lockedOrBusy: boolean;
  loadingPackages: boolean;
  batchRunning: boolean;
  summary: string;
  impact: string;
  friendlyInstaller: FriendlyInstaller | null;
  apkBytes: number | null;
  techOpen: boolean;
  setTechOpen: Dispatch<SetStateAction<boolean>>;
  setSubTab: (tab: 'overview' | 'controls') => void;
  moreBtnRef: RefObject<HTMLButtonElement | null>;
  moreActionItems: ContextMenuItem[];
  moreMenuPos: { x: number; y: number } | null;
  onOpenMoreMenu: () => void;
  onExportApk: () => Promise<void>;
  onRequestDryRun: (items: ActionItemInput[]) => void;
  onRetryInspect: () => void;
}) {
  const openMoreMenu = onOpenMoreMenu;
  const handleExportApk = onExportApk;

  return (
          <div className="flex flex-col gap-4">
            {/* Protected Banner */}
            {row.safetyLocked && (
              <div className="rounded-[var(--radius-panel)] bg-[var(--danger-soft)] border border-[color-mix(in_srgb,var(--danger)_30%,transparent)] px-3.5 py-2.5 flex items-start gap-2.5">
                <Lock size={14} className="text-[var(--danger)] shrink-0 mt-0.5" />
                <div className="min-w-0">
                  <div className="type-subheadline font-semibold text-[var(--danger)]">
                    {t(lang, 'Essential System App', 'Ứng dụng quan trọng của máy')}
                  </div>
                  {row.lockReason && (
                    <p className="type-footnote text-[var(--text-primary)] mt-0.5 leading-snug">
                      {row.lockReason}
                    </p>
                  )}
                </div>
              </div>
            )}

            {/* Samsung / Android Deep Sleep (DISABLED_UNTIL_USED) Advisory */}
            {row.state === 'disabled' && details?.deepSleeping && (
              <div className="rounded-[var(--radius-panel)] bg-[var(--caution-bg)] border border-[color-mix(in_srgb,var(--caution-text)_28%,transparent)] px-3.5 py-2.5 flex items-start gap-2.5">
                <Moon size={14} className="text-[var(--caution-text)] shrink-0 mt-0.5" />
                <div className="min-w-0 flex-1 space-y-1.5">
                  <div className="type-subheadline font-semibold text-[var(--caution-text)]">
                    {t(lang, 'In Deep Sleep Mode', 'Đang ở chế độ Nghỉ sâu')}
                  </div>
                  <p className="type-footnote text-[var(--text-primary)] leading-snug">
                    {t(
                      lang,
                      'Your phone automatically put this app into Deep Sleep to save battery, so Android blocks enabling it from a computer. Open it directly on your phone to wake it up, or remove it from Deep Sleeping Apps in Battery settings.',
                      'Điện thoại tự đưa ứng dụng này vào chế độ Nghỉ sâu để tiết kiệm pin nên Android chặn bật lại từ máy tính. Hãy mở trực tiếp trên điện thoại để đánh thức, hoặc gỡ khỏi mục Ứng dụng nghỉ sâu trong Cài đặt Pin.',
                    )}
                  </p>
                  <AppleButton
                    variant="secondary"
                    size="compact"
                    icon={<ExternalLink size={12} />}
                    onClick={() => void desktopApi.openAppInfo(row.packageId)}
                  >
                    {t(lang, 'Open App Settings on phone', 'Mở cài đặt app trên điện thoại')}
                  </AppleButton>
                </div>
              </div>
            )}

            {/* Primary Action + Secondary Utilities */}
            <section aria-label={t(lang, 'App actions', 'Thao tác ứng dụng')} className="flex flex-col gap-2">
              <div className="flex items-center gap-2">
                {row.state === 'enabled' && (
                  <AppleButton
                    variant="primary"
                    disabled={lockedOrBusy}
                    icon={<Ban size={14} />}
                    onClick={() => onRequestDryRun([{ packageId: row.packageId, action: 'disable' }])}
                    className="flex-1"
                  >
                    {t(lang, 'Disable', 'Tắt ứng dụng')}
                  </AppleButton>
                )}
                {row.state === 'disabled' && (
                  <AppleButton
                    variant="primary"
                    disabled={busy}
                    icon={<Play size={14} />}
                    onClick={() => onRequestDryRun([{ packageId: row.packageId, action: 'enable' }])}
                    className="flex-1"
                  >
                    {t(lang, 'Enable', 'Bật lại')}
                  </AppleButton>
                )}
                {row.state === 'uninstalledForUser' && row.origin !== 'user' && (
                  <AppleButton
                    variant="primary"
                    disabled={busy}
                    icon={<RotateCcw size={14} />}
                    onClick={() => onRequestDryRun([{ packageId: row.packageId, action: 'restore' }])}
                    className="flex-1"
                  >
                    {t(lang, 'Restore App', 'Khôi phục ứng dụng')}
                  </AppleButton>
                )}

                {moreActionItems.length > 0 && (
                  <AppleButton
                    ref={moreBtnRef}
                    variant="secondary"
                    aria-haspopup="menu"
                    aria-expanded={Boolean(moreMenuPos)}
                    aria-label={t(lang, 'More Actions', 'Thêm thao tác')}
                    title={t(lang, 'Uninstall or Clear Data', 'Gỡ bỏ hoặc Xóa dữ liệu')}
                    icon={<MoreHorizontal size={16} className="text-[var(--text-muted)]" />}
                    onClick={openMoreMenu}
                    className="w-[var(--control-h-md)] px-0 shrink-0"
                  />
                )}
              </div>

              {row.state !== 'uninstalledForUser' && (
                <div className="grid grid-cols-2 gap-1.5">
                  {row.state === 'enabled' && (
                    <>
                      <AppleButton
                        variant="secondary"
                        disabled={loadingPackages || batchRunning}
                        icon={<Play size={13} className="text-[var(--text-muted)]" />}
                        onClick={() => void desktopApi.launchPackage(row.packageId)}
                        className="w-full"
                      >
                        {t(lang, 'Open', 'Mở')}
                      </AppleButton>
                      <AppleButton
                        variant="secondary"
                        disabled={loadingPackages || batchRunning}
                        icon={<Square size={12} className="text-[var(--text-muted)]" />}
                        title={t(lang, 'Force stop app', 'Buộc dừng ứng dụng')}
                        onClick={() => void desktopApi.forceStopPackage(row.packageId)}
                        className="w-full"
                      >
                        {t(lang, 'Force Stop', 'Buộc dừng')}
                      </AppleButton>
                    </>
                  )}
                  <AppleButton
                    variant="secondary"
                    disabled={loadingPackages || batchRunning}
                    icon={<Download size={13} className="text-[var(--text-muted)]" />}
                    title={t(
                      lang,
                      'Saves install files only (.apk/.apks). Does not include app data.',
                      'Chỉ lưu tệp cài đặt (.apk/.apks), không bao gồm dữ liệu ứng dụng.',
                    )}
                    onClick={() => void handleExportApk()}
                    className="w-full"
                  >
                    {t(lang, 'Export APK', 'Xuất APK')}
                  </AppleButton>
                  <AppleButton
                    variant="secondary"
                    disabled={loadingPackages || batchRunning}
                    icon={<ExternalLink size={13} className="text-[var(--text-muted)]" />}
                    title={t(
                      lang,
                      'Open Android App Info screen on the phone',
                      'Mở trang Thông tin ứng dụng ngay trên điện thoại',
                    )}
                    onClick={() => void desktopApi.openAppInfo(row.packageId)}
                    className="w-full"
                  >
                    {t(lang, 'App Info', 'Cài đặt máy')}
                  </AppleButton>
                </div>
              )}
            </section>

            {/* Safety & Classification Group */}
            <section className="pt-3 border-t border-[var(--hairline)]">
              <h3 className="type-section-label mb-1.5">
                {t(lang, 'Safety & Classification', 'Đánh giá & An toàn')}
              </h3>
              {summary && (
                <p className="type-body text-[var(--text-primary)] whitespace-pre-line mb-2">
                  {summary}
                </p>
              )}
              {impact && (
                <p className="type-footnote text-[var(--text-muted)] leading-relaxed mb-2">
                  {impact}
                </p>
              )}
              <div className="inspector-kv-list">
                <InspectorKvRow
                  label={t(lang, 'Source', 'Nguồn thông tin')}
                  value={lang === 'vi' ? row.sourceLabelVi : row.sourceLabelEn}
                />
                {row.confidence && (
                  <InspectorKvRow
                    label={t(lang, 'Trust Level', 'Mức tin cậy')}
                    value={confidenceLabel(row.confidence, lang)}
                  />
                )}
              </div>
              <p className="mt-2 pt-2 border-t border-[var(--hairline)] type-footnote text-[var(--text-muted)] leading-relaxed">
                {recoveryCapabilityText(row.origin, row.state, row.safetyLocked, lang)}
              </p>
            </section>

            {/* Application Information Group */}
            <section className="pt-3 border-t border-[var(--hairline)]">
              <h3 className="type-section-label mb-1.5">
                {t(lang, 'Application Information', 'Thông tin ứng dụng')}
              </h3>

              <div className="inspector-kv-list">
                <InspectorKvRow
                  label={t(lang, 'Type', 'Loại')}
                  value={originLabel(row.origin, lang)}
                />
                <InspectorKvRow
                  label={t(lang, 'APK Size', 'Tệp APK')}
                  value={apkBytes != null ? formatBytes(apkBytes) : '—'}
                  mono
                />
                {details ? (
                  <>
                    <InspectorKvRow
                      label={t(lang, 'Version', 'Phiên bản')}
                      value={
                        details.versionName
                          ? details.versionCode != null
                            ? `${details.versionName} (${details.versionCode})`
                            : details.versionName
                          : '—'
                      }
                      mono
                    />
                    <InspectorKvRow
                      label={t(lang, 'Install Source', 'Nguồn cài đặt')}
                      value={friendlyInstaller ? friendlyInstaller.name : '-'}
                      title={friendlyInstaller?.raw}
                    />
                    {details.firstInstallTime && (
                      <InspectorKvRow
                        label={t(lang, 'Installed', 'Ngày cài')}
                        value={formatShortTimestamp(details.firstInstallTime, lang)}
                        title={details.firstInstallTime}
                      />
                    )}
                    {details.lastUpdateTime && (
                      <InspectorKvRow
                        label={t(lang, 'Updated', 'Cập nhật')}
                        value={formatShortTimestamp(details.lastUpdateTime, lang)}
                        title={details.lastUpdateTime}
                      />
                    )}
                  </>
                ) : isInspecting ? (
                  <div className="py-2 flex items-center gap-2 type-footnote text-[var(--text-muted)]">
                    <Loader2 size={14} className="animate-spin text-[var(--accent)]" />
                    <span>{t(lang, 'Loading info...', 'Đang tải thông tin...')}</span>
                  </div>
                ) : detailsError ? (
                  <div className="mt-1.5 rounded-[var(--radius-inner)] bg-[var(--danger-soft)] border border-[color-mix(in_srgb,var(--danger)_30%,transparent)] px-3 py-2 flex flex-col gap-1.5">
                    <span className="type-footnote text-[var(--danger)] break-words">
                      {t(lang, 'Could not load package details.', 'Không thể tải thông tin chi tiết.')}
                    </span>
                    <div>
                      <AppleButton
                        variant="secondary"
                        size="compact"
                        icon={<RotateCcw size={12} className="text-[var(--text-muted)]" />}
                        onClick={onRetryInspect}
                      >
                        {t(lang, 'Retry', 'Thử lại')}
                      </AppleButton>
                    </div>
                  </div>
                ) : null}
              </div>

              {details && (
                <button
                  type="button"
                  onClick={() => setSubTab('controls')}
                  className="mt-2.5 w-full py-2 px-1 border-t border-[var(--border)] hover:text-[var(--accent)] flex items-center justify-between text-[13.5px] font-medium text-[var(--text-primary)] cursor-pointer transition-colors"
                >
                  <span>
                    {t(lang, 'Permissions & Data', 'Quyền truy cập & Dữ liệu')} (
                    {details.grantedPermissions.length})
                  </span>
                  <ChevronRight size={14} className="text-[var(--text-muted)]" />
                </button>
              )}
            </section>

            {/* Dependency Analyzer Summary */}
            {details?.dependencies && (
              <section className="pt-3 border-t border-[var(--border)] flex flex-col gap-2">
                <h3 className="type-caption uppercase tracking-wide text-[var(--text-muted)]">
                  {t(lang, 'Dependencies & Coupling', 'Phụ thuộc & Liên kết')}
                </h3>
                {details.dependencies.edges.length === 0 ? (
                  <p className="type-footnote text-[var(--text-muted)]">
                    {t(
                      lang,
                      'No other apps are known to directly depend on this app.',
                      'Không phát hiện ứng dụng nào khác phụ thuộc trực tiếp vào ứng dụng này.',
                    )}
                  </p>
                ) : (
                  <ul className="flex flex-col gap-1.5 text-[12.5px]">
                    {details.dependencies.edges.slice(0, 6).map((edge, idx) => (
                      <li
                        key={`${edge.targetPackage}-${edge.direction}-${idx}`}
                        className="rounded-[var(--radius-inner)] bg-[var(--bg-elevated)] border border-[var(--border)] px-2.5 py-1.5 flex flex-col gap-0.5"
                      >
                        <div className="flex items-center justify-between gap-1.5">
                          <span className="font-mono-code text-[12px] text-[var(--text-primary)] truncate">
                            {edge.direction === 'dependsOn' ? '→ ' : '← '}
                            {edge.targetPackage}
                          </span>
                          <PillBadge
                            label={
                              edge.confidence === 'confirmedDependency'
                                ? t(lang, 'Confirmed', 'Xác nhận')
                                : edge.confidence === 'potentialDependency'
                                  ? t(lang, 'Potential', 'Tiềm ẩn')
                                  : t(lang, 'Unknown', 'Chưa rõ')
                            }
                            tone={
                              edge.confidence === 'confirmedDependency'
                                ? 'warning'
                                : edge.confidence === 'potentialDependency'
                                  ? 'neutral'
                                  : 'neutral'
                            }
                          />
                        </div>
                        <span className="text-[11.5px] text-[var(--text-muted)] leading-snug">
                          {lang === 'vi' ? edge.reasonVi : edge.reasonEn}
                        </span>
                      </li>
                    ))}
                  </ul>
                )}
              </section>
            )}

            {/* Technical Details Disclosure */}
            <section className="pt-3 border-t border-[var(--border)]">
              <AppleDisclosure
                title={t(lang, 'Technical Details', 'Chi tiết kỹ thuật')}
                open={techOpen}
                onToggle={() => setTechOpen((v) => !v)}
              >
                <div className="inspector-kv-list pl-2">
                  <InspectorKvRow label="Package ID" value={row.packageId} mono wrapValue />
                  {details?.targetSdk != null && (
                    <InspectorKvRow
                      label="Android SDK"
                      value={`Target ${details.targetSdk}${
                        details.minSdk != null ? ` · Min ${details.minSdk}` : ''
                      }`}
                    />
                  )}
                  <InspectorKvRow
                    label={t(lang, 'APK Path', 'Đường dẫn APK')}
                    value={row.baseApkPath || '-'}
                    mono
                    wrapValue
                  />
                </div>
              </AppleDisclosure>
            </section>
          </div>
  );
}
