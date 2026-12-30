import { useState } from 'react';
import { Download, Loader2 } from 'lucide-react';
import { desktopApi } from '../../api/tauri';
import { t } from '../../lib/i18n';
import { useAppStore } from '../../store/useAppStore';
import { AppleButton, AppleCard } from '../../components/AppleControls';
import { SimpleMarkdown } from '../../components/SimpleMarkdown';

export function DiagnosticsSettingsSection() {
  const lang = useAppStore((s) => s.lang);
  const updateResult = useAppStore((s) => s.updateCheckResult);
  const setUpdateResult = useAppStore((s) => s.setUpdateCheckResult);
  const pushToast = useAppStore((s) => s.pushToast);

  const [checkingUpdate, setCheckingUpdate] = useState(false);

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

  return (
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
                    'Checks for new versions only when you click. Never downloads installers automatically.',
                    'Chỉ kiểm tra phiên bản mới khi bạn nhấn nút và không bao giờ tự tải về máy.',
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
              <div className="pt-3 border-t border-[var(--border)] text-[13.5px] flex flex-col gap-2.5">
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
                  <SimpleMarkdown
                    content={updateResult.changelogExcerpt}
                    onOpenLink={(url) => void desktopApi.openExternalUrl(url)}
                  />
                )}
                {updateResult.releaseUrl && (
                  <div className="pt-1">
                    <button
                      type="button"
                      onClick={() => void desktopApi.openExternalUrl(updateResult.releaseUrl)}
                      className="text-[12.5px] text-[var(--accent-text)] hover:underline break-all text-left cursor-pointer"
                    >
                      {updateResult.releaseUrl}
                    </button>
                  </div>
                )}
              </div>
            )}
          </div>
        </AppleCard>
  );
}
