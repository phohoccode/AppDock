import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { Loader2, QrCode, RefreshCw, TriangleAlert, Wifi, X } from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { desktopApi } from '../api/tauri';
import { t } from '../lib/i18n';
import { INSTANT_TRANSITION, SPRING_SHEET, TRANSITION_FAST_FADE } from '../lib/motion';
import { encodeQrMatrix } from '../lib/qrcode';
import { useFocusTrap } from '../lib/useFocusTrap';
import { useAppStore } from '../store/useAppStore';
import { AppleButton, AppleIconButton } from './AppleControls';
import { SuccessCheckmark } from './SuccessCheckmark';

function QrCodeSvg({ text }: { text: string }) {
  const matrix = useMemo(() => encodeQrMatrix(text), [text]);
  const size = matrix.length;
  const quiet = 4;
  const total = size + quiet * 2;

  const rects = useMemo(() => {
    const out: Array<{ x: number; y: number }> = [];
    for (let y = 0; y < size; y++) {
      for (let x = 0; x < size; x++) {
        if (matrix[y][x]) out.push({ x: x + quiet, y: y + quiet });
      }
    }
    return out;
  }, [matrix, size]);

  return (
    <svg
      role="img"
      aria-label="Android Wireless Debugging QR Code"
      viewBox={`0 0 ${total} ${total}`}
      width={208}
      height={208}
      shapeRendering="crispEdges"
      className="rounded-[10px] border border-[var(--border)] bg-white shrink-0"
    >
      <rect width={total} height={total} fill="#ffffff" />
      {rects.map((r) => (
        <rect key={`${r.x}-${r.y}`} x={r.x} y={r.y} width={1} height={1} fill="#000000" />
      ))}
    </svg>
  );
}

export function QrPairingModal() {
  const lang = useAppStore((s) => s.lang);
  const open = useAppStore((s) => s.qrPairingOpen);
  const setOpen = useAppStore((s) => s.setQrPairingOpen);
  const session = useAppStore((s) => s.qrPairingSession);
  const setSession = useAppStore((s) => s.setQrPairingSession);
  const status = useAppStore((s) => s.qrPairingStatus);
  const setStatus = useAppStore((s) => s.setQrPairingStatus);
  const reduced = useAppStore((s) => s.reducedEffects);
  const pushToast = useAppStore((s) => s.pushToast);

  const [starting, setStarting] = useState(false);
  const sheetRef = useRef<HTMLDivElement>(null);
  useFocusTrap(sheetRef, open);

  const startSession = useCallback(async () => {
    setStarting(true);
    setStatus(null);
    try {
      const s = await desktopApi.startQrPairing();
      setSession(s);
    } catch (e) {
      setStatus({
        stage: 'failed',
        endpoint: null,
        messageEn: String(e),
        messageVi: String(e),
      });
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    } finally {
      setStarting(false);
    }
  }, [setSession, setStatus, pushToast]);

  const handleClose = useCallback(() => {
    const st = useAppStore.getState().qrPairingStatus?.stage;
    if (!st || st === 'waiting' || st === 'pairing' || st === 'connecting') {
      void desktopApi.cancelQrPairing().catch(() => undefined);
    }
    setOpen(false);
  }, [setOpen]);

  useEffect(() => {
    if (!open) return;
    void startSession();
  }, [open, startSession]);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        handleClose();
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [open, handleClose]);

  useEffect(() => {
    if (!open || status?.stage !== 'connected') return;
    const timer = window.setTimeout(() => {
      setOpen(false);
    }, 1400);
    return () => window.clearTimeout(timer);
  }, [open, status?.stage, setOpen]);

  const stage = status?.stage ?? 'waiting';
  const isTerminal =
    stage === 'connected' || stage === 'pairedOnly' || stage === 'failed' || stage === 'cancelled';

  const statusMessage = status
    ? lang === 'vi'
      ? status.messageVi
      : status.messageEn
    : t(
        lang,
        'Waiting for your phone to scan this QR code...',
        'Đang chờ điện thoại quét mã QR này...',
      );

  return (
    <AnimatePresence>
      {open && (
        <div
          key="qr-pairing-dialog"
          role="dialog"
          aria-modal="true"
          aria-labelledby="qr-pairing-title"
          className="fixed inset-0 z-50 flex items-center justify-center p-4"
        >
          <motion.div
            initial={reduced ? false : { opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={reduced ? undefined : { opacity: 0 }}
            transition={reduced ? INSTANT_TRANSITION : TRANSITION_FAST_FADE}
            onClick={handleClose}
            className="apple-scrim fixed inset-0"
          />

          <motion.div
            ref={sheetRef}
            tabIndex={-1}
            initial={reduced ? false : { opacity: 0, scale: 0.96, y: 10 }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            exit={reduced ? undefined : { opacity: 0, scale: 0.96, y: 8 }}
            transition={reduced ? INSTANT_TRANSITION : SPRING_SHEET}
            className="apple-glass-sheet relative z-10 w-full max-w-[460px] flex flex-col rounded-[var(--radius-sheet)] border p-5 focus:outline-none"
          >
            <div className="flex items-start justify-between gap-2">
              <div className="flex items-center gap-2.5">
                <QrCode size={17} className="text-[var(--accent-text)] shrink-0" />
                <div>
                  <h2 id="qr-pairing-title" className="type-title-3 text-[var(--text-primary)]">
                    {t(lang, 'Pair over Wi-Fi (QR Code)', 'Ghép đôi Wi-Fi bằng mã QR')}
                  </h2>
                  <p className="type-footnote text-[var(--text-muted)]">
                    {t(
                      lang,
                      'Android 11+ Wireless Debugging · Same Wi-Fi network',
                      'Android 11+ Gỡ lỗi không dây · Chung mạng Wi-Fi',
                    )}
                  </p>
                </div>
              </div>
              <AppleIconButton
                size="sm"
                aria-label={t(lang, 'Close', 'Đóng')}
                onClick={handleClose}
              >
                <X size={15} />
              </AppleIconButton>
            </div>

            <div className="mt-4 flex flex-col items-center gap-3">
              {starting || !session ? (
                <div className="w-[208px] h-[208px] rounded-[var(--radius-panel)] border border-[var(--border)] bg-[var(--bg-elevated)] flex flex-col items-center justify-center gap-2 text-[var(--text-muted)]">
                  <Loader2 size={20} className="animate-spin text-[var(--accent-text)]" />
                  <span className="type-footnote">
                    {t(lang, 'Preparing QR...', 'Đang tạo mã QR...')}
                  </span>
                </div>
              ) : (
                <QrCodeSvg text={session.qrText} />
              )}

              {/* Live Status Strip */}
              <div
                aria-live="polite"
                className={`w-full rounded-[var(--radius-inner)] px-3 py-2 border flex items-center gap-2 text-[13px] ${
                  stage === 'connected'
                    ? 'bg-[var(--success-soft)] border-[color-mix(in_srgb,var(--success)_30%,transparent)] text-[var(--success)]'
                    : stage === 'failed' || stage === 'pairedOnly'
                      ? 'bg-[var(--warning-soft)] border-[color-mix(in_srgb,var(--warning)_30%,transparent)] text-[var(--warning)]'
                      : 'bg-[var(--bg-elevated)] border-[var(--border)] text-[var(--text-primary)]'
                }`}
              >
                {stage === 'connected' ? (
                  <SuccessCheckmark size="sm" />
                ) : stage === 'failed' || stage === 'pairedOnly' ? (
                  <TriangleAlert size={14} className="shrink-0" />
                ) : stage === 'pairing' || stage === 'connecting' ? (
                  <Loader2 size={14} className="animate-spin text-[var(--accent-text)] shrink-0" />
                ) : (
                  <Wifi size={14} className="text-[var(--accent-text)] shrink-0" />
                )}
                <span className="min-w-0 leading-snug">{statusMessage}</span>
              </div>

              {/* Concise 3-step guide */}
              <ol className="w-full rounded-[var(--radius-inner)] bg-[var(--bg-elevated)] border border-[var(--hairline)] px-3.5 py-2.5 text-[12.5px] text-[var(--text-secondary)] space-y-1 list-decimal list-inside">
                <li>
                  {t(
                    lang,
                    'On your phone, open Developer options → Wireless debugging.',
                    'Trên điện thoại, mở Tùy chọn nhà phát triển → Gỡ lỗi không dây.',
                  )}
                </li>
                <li>
                  {t(
                    lang,
                    'Tap "Pair device with QR code" and point the camera here.',
                    'Chọn "Ghép nối thiết bị bằng mã QR" rồi đưa camera vào mã trên.',
                  )}
                </li>
                <li>
                  {t(
                    lang,
                    'AppDock pairs and connects automatically once scanned.',
                    'AppDock sẽ tự động kết nối ngay sau khi điện thoại quét xong.',
                  )}
                </li>
              </ol>
            </div>

            <div className="mt-4 flex items-center justify-between gap-2">
              <AppleButton
                variant="secondary"
                disabled={starting}
                icon={<RefreshCw size={14} className="text-[var(--text-muted)]" />}
                onClick={() => void startSession()}
              >
                {t(lang, 'New QR Code', 'Tạo mã mới')}
              </AppleButton>
              <AppleButton
                variant={stage === 'connected' ? 'primary' : 'secondary'}
                onClick={handleClose}
              >
                {isTerminal ? t(lang, 'Done', 'Xong') : t(lang, 'Cancel', 'Hủy')}
              </AppleButton>
            </div>
          </motion.div>
        </div>
      )}
    </AnimatePresence>
  );
}
