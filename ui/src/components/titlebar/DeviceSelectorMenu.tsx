import type { RefObject } from 'react';
import { createPortal } from 'react-dom';
import { ChevronDown, QrCode, Smartphone, Tablet, Tv, Usb, Wifi } from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { desktopApi } from '../../api/tauri';
import { formatFormFactor, isTvFormFactor, t } from '../../lib/i18n';
import { INSTANT_TRANSITION, SPRING_SNAPPY } from '../../lib/motion';
import { useAppStore } from '../../store/useAppStore';

export function DeviceSelectorMenu({
  open,
  pos,
  btnRef,
  menuRef,
  onToggle,
  onClose,
}: {
  open: boolean;
  pos: { left: number; top: number };
  btnRef: RefObject<HTMLButtonElement | null>;
  menuRef: RefObject<HTMLDivElement | null>;
  onToggle: () => void;
  onClose: () => void;
}) {
  const lang = useAppStore((s) => s.lang);
  const devices = useAppStore((s) => s.devices);
  const activeDevice = useAppStore((s) => s.activeDevice);
  const setActiveTab = useAppStore((s) => s.setActiveTab);
  const setQrPairingOpen = useAppStore((s) => s.setQrPairingOpen);
  const setLoadingPackages = useAppStore((s) => s.setLoadingPackages);
  const reduced = useAppStore((s) => s.reducedEffects);

  const connLabel = activeDevice
    ? activeDevice.connection === 'usb'
      ? 'USB'
      : 'Wi-Fi'
    : null;
  const deviceLabel = activeDevice
    ? `${activeDevice.displayName} · ${connLabel}`
    : t(lang, 'No Device', 'Chưa kết nối');

  const devBtnRef = btnRef;
  const devMenuRef = menuRef;
  const devMenuOpen = open;
  const devMenuPos = pos;
  const setDevMenuOpen = (v: boolean | ((prev: boolean) => boolean)) => {
    if (typeof v === 'function') onToggle();
    else if (!v) onClose();
    else onToggle();
  };
  const setUserMenuOpen = (_v: boolean) => {};
  const setCmdOpen = (_v: boolean) => {};

  const renderDeviceGlyph = (formFactor?: string, isTvEnv?: boolean, size = 13) => {
    if (isTvEnv || isTvFormFactor(formFactor)) {
      return <Tv size={size} strokeWidth={1.85} className="text-[var(--text-muted)] shrink-0" />;
    }
    if (formFactor === 'tablet') {
      return (
        <Tablet size={size} strokeWidth={1.85} className="text-[var(--text-muted)] shrink-0" />
      );
    }
    return (
      <Smartphone size={size} strokeWidth={1.85} className="text-[var(--text-muted)] shrink-0" />
    );
  };

  return (
        <div className="relative">
          <button
            ref={devBtnRef}
            type="button"
            aria-haspopup="menu"
            aria-expanded={devMenuOpen}
            onClick={() => {
              setDevMenuOpen((v) => !v);
              setUserMenuOpen(false);
              setCmdOpen(false);
            }}
            className="inline-flex items-center gap-2 h-[var(--control-h-md)] px-3 rounded-full bg-[var(--bg-canvas)] border border-[var(--border)] shadow-[var(--shadow-control)] hover:border-[var(--border-strong)] text-[12.5px] font-medium text-[var(--text-primary)] max-w-[264px] cursor-pointer transition-colors duration-100"
          >
            <span
              aria-hidden="true"
              className={`w-[6.5px] h-[6.5px] rounded-full shrink-0 ${
                activeDevice ? 'bg-[var(--success)]' : 'bg-[var(--text-tertiary)]'
              }`}
            />
            {activeDevice ? (
              <>
                {renderDeviceGlyph(activeDevice.formFactor, activeDevice.isTvEnvironment, 13)}
                {activeDevice.connection === 'usb' ? (
                  <Usb size={12} strokeWidth={1.85} className="text-[var(--text-muted)] shrink-0" />
                ) : (
                  <Wifi size={12} strokeWidth={1.85} className="text-[var(--accent-text)] shrink-0" />
                )}
              </>
            ) : (
              <Smartphone size={13} strokeWidth={1.85} className="text-[var(--text-muted)] shrink-0" />
            )}
            <span className="truncate leading-[1.3]">{deviceLabel}</span>
            <ChevronDown size={12} className="text-[var(--text-muted)] shrink-0" />
          </button>

          {createPortal(
            <AnimatePresence>
              {devMenuOpen && (
                <motion.div
                  key="device-dropdown"
                  ref={devMenuRef}
                  role="menu"
                  style={{ left: devMenuPos.left, top: devMenuPos.top }}
                  initial={reduced ? false : { opacity: 0, y: -4, scale: 0.98 }}
                  animate={{ opacity: 1, y: 0, scale: 1 }}
                  exit={reduced ? undefined : { opacity: 0, y: -4, scale: 0.98 }}
                  transition={reduced ? INSTANT_TRANSITION : SPRING_SNAPPY}
                  className="apple-glass-popover fixed w-[272px] rounded-[var(--radius-menu)] border p-1.5 z-50 select-none"
                >
                  {devices.map((dev) => {
                    const isCur = activeDevice?.physicalSerial === dev.physicalSerial;
                    return (
                      <button
                        key={dev.physicalSerial}
                        type="button"
                        role="menuitem"
                        onClick={() => {
                          setDevMenuOpen(false);
                          if (!isCur) {
                            setLoadingPackages(true);
                            void desktopApi.selectDevice(dev.physicalSerial);
                          }
                        }}
                        className={`w-full flex items-center justify-between gap-2 h-[var(--control-h-md)] px-2.5 rounded-[8px] border text-left text-[13px] cursor-pointer transition-colors ${
                          isCur
                            ? 'bg-[var(--accent-soft)] border-[var(--accent-border)] text-[var(--accent-text)] font-medium'
                            : 'border-transparent text-[var(--text-primary)] hover:bg-[var(--bg-control)]'
                        }`}
                      >
                        <span className="flex items-center gap-1.5 truncate leading-[1.35]">
                          {renderDeviceGlyph(dev.formFactor, dev.isTvEnvironment, 13)}
                          <span className="truncate">
                            {dev.displayName} · Android {dev.androidRelease}
                            {dev.formFactor && dev.formFactor !== 'unknown'
                              ? ` · ${formatFormFactor(dev.formFactor, lang)}`
                              : ''}
                          </span>
                        </span>
                        <span className="text-[11.5px] font-semibold text-[var(--text-muted)] shrink-0">
                          {dev.connection === 'usb' ? 'USB' : 'Wi-Fi'}
                        </span>
                      </button>
                    );
                  })}
                  {devices.length > 0 && <div className="my-1 border-t border-[var(--border)]" />}
                  <button
                    type="button"
                    role="menuitem"
                    onClick={() => {
                      setDevMenuOpen(false);
                      setQrPairingOpen(true);
                    }}
                    className="w-full flex items-center gap-2 h-[var(--control-h-md)] px-2.5 rounded-[8px] text-left text-[13px] text-[var(--text-primary)] hover:bg-[var(--bg-control)] cursor-pointer transition-colors"
                  >
                    <QrCode size={14} className="text-[var(--accent-text)] shrink-0" />
                    <span className="truncate leading-[1.35]">
                      {t(lang, 'Pair over Wi-Fi (QR Code)...', 'Ghép đôi Wi-Fi (Mã QR)...')}
                    </span>
                  </button>
                  <button
                    type="button"
                    role="menuitem"
                    onClick={() => {
                      setDevMenuOpen(false);
                      useAppStore.getState().setSettingsSection('wireless');
                      setActiveTab('settings');
                    }}
                    className="w-full flex items-center gap-2 h-[var(--control-h-md)] px-2.5 rounded-[8px] text-left text-[13px] text-[var(--text-primary)] hover:bg-[var(--bg-control)] cursor-pointer transition-colors"
                  >
                    <Wifi size={14} className="text-[var(--text-muted)] shrink-0" />
                    <span className="truncate leading-[1.35]">
                      {t(lang, 'Connect over Wi-Fi...', 'Kết nối qua Wi-Fi...')}
                    </span>
                  </button>
                </motion.div>
              )}
            </AnimatePresence>,
            document.body,
          )}
        </div>
  );
}
