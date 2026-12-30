import { useEffect, useRef } from 'react';
import { Info, X } from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { INSTANT_TRANSITION, SPRING_SNAPPY } from '../lib/motion';
import { playFeedbackSound } from '../lib/soundEffects';
import { useAppStore } from '../store/useAppStore';
import { AppleIconButton } from './AppleControls';
import { ErrorCrossmark, SuccessCheckmark } from './SuccessCheckmark';

export function ToastStack() {
  const toasts = useAppStore((s) => s.toasts);
  const dismissToast = useAppStore((s) => s.dismissToast);
  const lang = useAppStore((s) => s.lang);
  const reduced = useAppStore((s) => s.reducedEffects);
  const soundEnabled = useAppStore((s) => s.soundEnabled);

  // Independent per-toast timers so new toasts never reset the lifetime of existing toasts.
  const timersRef = useRef<Map<number, number>>(new Map());
  const soundedRef = useRef<Set<number>>(new Set());

  useEffect(() => {
    const activeIds = new Set(toasts.map((toast) => toast.id));

    for (const [id, timerId] of timersRef.current.entries()) {
      if (!activeIds.has(id)) {
        window.clearTimeout(timerId);
        timersRef.current.delete(id);
      }
    }

    for (const toast of toasts) {
      if (!soundedRef.current.has(toast.id)) {
        soundedRef.current.add(toast.id);
        if (soundEnabled && !reduced && (toast.level === 'success' || toast.level === 'error')) {
          playFeedbackSound(toast.level);
        }
      }
      if (!timersRef.current.has(toast.id)) {
        const ms = toast.level === 'error' ? 9500 : 4500;
        const timerId = window.setTimeout(() => {
          timersRef.current.delete(toast.id);
          dismissToast(toast.id);
        }, ms);
        timersRef.current.set(toast.id, timerId);
      }
    }
  }, [toasts, dismissToast, soundEnabled, reduced]);

  useEffect(() => {
    const map = timersRef.current;
    return () => {
      for (const timerId of map.values()) {
        window.clearTimeout(timerId);
      }
      map.clear();
    };
  }, []);

  return (
    <div
      aria-live="polite"
      className="fixed bottom-4 right-4 z-50 flex flex-col gap-2 max-w-[400px] pointer-events-none"
    >
      <AnimatePresence>
        {toasts.map((toast) => {
          const msg = lang === 'vi' ? toast.vi : toast.en;
          const isSuccess = toast.level === 'success';
          const isError = toast.level === 'error';

          return (
            <motion.div
              key={toast.id}
              initial={reduced ? false : { opacity: 0, y: 12, scale: 0.96 }}
              animate={{ opacity: 1, y: 0, scale: 1 }}
              exit={reduced ? undefined : { opacity: 0, y: 8, scale: 0.96 }}
              transition={reduced ? INSTANT_TRANSITION : SPRING_SNAPPY}
              className={`apple-glass-popover pointer-events-auto flex items-start gap-2.5 px-3 py-2.5 rounded-[var(--radius-menu)] border text-[13px] overflow-hidden ${
                isSuccess
                  ? 'border-[color-mix(in_srgb,var(--success)_38%,transparent)]'
                  : isError
                    ? 'border-[var(--danger-border)]'
                    : ''
              }`}
            >
              {isSuccess ? (
                <SuccessCheckmark size="sm" className="mt-0.5" />
              ) : isError ? (
                <ErrorCrossmark size="sm" className="mt-0.5" />
              ) : (
                <Info size={16} strokeWidth={2} className="text-[var(--accent)] shrink-0 mt-0.5" />
              )}
              <span className="text-[var(--text-primary)] leading-snug flex-1 min-w-0 break-words">
                {msg}
              </span>
              <AppleIconButton
                size="sm"
                aria-label="Dismiss"
                className="shrink-0"
                onClick={() => dismissToast(toast.id)}
              >
                <X size={14} />
              </AppleIconButton>
            </motion.div>
          );
        })}
      </AnimatePresence>
    </div>
  );
}
