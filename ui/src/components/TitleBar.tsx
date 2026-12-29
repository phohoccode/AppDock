import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import {
  ChevronDown,
  Copy,
  Globe,
  Minus,
  Plus,
  RefreshCw,
  Smartphone,
  Square,
  Usb,
  User,
  Wifi,
  X,
} from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { desktopApi } from '../api/tauri';
import { t } from '../lib/i18n';
import { INSTANT_TRANSITION, SPRING_SNAPPY } from '../lib/motion';
import { useAppStore } from '../store/useAppStore';
import { AppleButton, AppleIconButton, PillBadge } from './AppleControls';

export function TitleBar() {
  const lang = useAppStore((s) => s.lang);
  const setLang = useAppStore((s) => s.setLang);
  const devices = useAppStore((s) => s.devices);
  const activeDevice = useAppStore((s) => s.activeDevice);
  const users = useAppStore((s) => s.users);
  const activeUserId = useAppStore((s) => s.activeUserId);
  const activeTab = useAppStore((s) => s.activeTab);
  const setActiveTab = useAppStore((s) => s.setActiveTab);
  const safetyMode = useAppStore((s) => s.safetyMode);
  const loadingPackages = useAppStore((s) => s.loadingPackages);
  const setLoadingPackages = useAppStore((s) => s.setLoadingPackages);
  const batchRunning = useAppStore((s) => s.batchProgress.running);
  const apkInstallRunning = useAppStore((s) => s.apkInstall.running);
  const setPendingApkInstallPaths = useAppStore((s) => s.setPendingApkInstallPaths);
  const reduced = useAppStore((s) => s.reducedEffects);
  const windowMaximized = useAppStore((s) => s.windowMaximized);
  const setWindowMaximized = useAppStore((s) => s.setWindowMaximized);
  const pushToast = useAppStore((s) => s.pushToast);

  const [devMenuOpen, setDevMenuOpen] = useState(false);
  const [userMenuOpen, setUserMenuOpen] = useState(false);
  const [devMenuPos, setDevMenuPos] = useState<{ left: number; top: number }>({ left: 14, top: 50 });
  const [userMenuPos, setUserMenuPos] = useState<{ left: number; top: number }>({ left: 220, top: 50 });
  const devBtnRef = useRef<HTMLButtonElement>(null);
  const userBtnRef = useRef<HTMLButtonElement>(null);
  const devMenuRef = useRef<HTMLDivElement>(null);
  const userMenuRef = useRef<HTMLDivElement>(null);

  useLayoutEffect(() => {
    if (devMenuOpen && devBtnRef.current) {
      const r = devBtnRef.current.getBoundingClientRect();
      setDevMenuPos({
        left: Math.max(8, Math.min(r.left, window.innerWidth - 284)),
        top: r.bottom + 6,
      });
    }
  }, [devMenuOpen]);

  useLayoutEffect(() => {
    if (userMenuOpen && userBtnRef.current) {
      const r = userBtnRef.current.getBoundingClientRect();
      setUserMenuPos({
        left: Math.max(8, Math.min(r.left, window.innerWidth - 224)),
        top: r.bottom + 6,
      });
    }
  }, [userMenuOpen]);

  useEffect(() => {
    const onDown = (e: MouseEvent) => {
      const target = e.target as Node;
      if (
        devBtnRef.current &&
        !devBtnRef.current.contains(target) &&
        (!devMenuRef.current || !devMenuRef.current.contains(target))
      ) {
        setDevMenuOpen(false);
      }
      if (
        userBtnRef.current &&
        !userBtnRef.current.contains(target) &&
        (!userMenuRef.current || !userMenuRef.current.contains(target))
      ) {
        setUserMenuOpen(false);
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        setDevMenuOpen(false);
        setUserMenuOpen(false);
      }
    };
    const onResize = () => {
      setDevMenuOpen(false);
      setUserMenuOpen(false);
    };
    window.addEventListener('mousedown', onDown);
    window.addEventListener('keydown', onKey);
    window.addEventListener('resize', onResize);
    return () => {
      window.removeEventListener('mousedown', onDown);
      window.removeEventListener('keydown', onKey);
      window.removeEventListener('resize', onResize);
    };
  }, []);

  const connLabel = activeDevice
    ? activeDevice.connection === 'usb'
      ? 'USB'
      : 'Wi-Fi'
    : '';
  const deviceLabel = activeDevice
    ? `${activeDevice.displayName} · ${connLabel}`
    : t(lang, 'No Device Connected', 'Chưa kết nối thiết bị');

  const activeUser = users.find((u) => u.id === activeUserId);
  const userLabel = activeUser
    ? `${activeUser.name} (${activeUser.id})`
    : t(lang, 'Profile', 'Hồ sơ');

  const handleRefresh = async () => {
    if (activeDevice) setLoadingPackages(true);
    try {
      await desktopApi.refreshDevices();
      if (activeTab === 'recovery') {
        await desktopApi.refreshHistory();
      }
    } catch (e) {
      setLoadingPackages(false);
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    }
  };

  const handleInstallApk = async () => {
    try {
      const files = await desktopApi.pickApkFiles();
      if (files && files.length > 0) {
        setPendingApkInstallPaths(files);
      }
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    }
  };

  const handleToggleMaximize = async () => {
    await desktopApi.window.toggleMaximize();
    const maxed = await desktopApi.window.isMaximized();
    setWindowMaximized(maxed);
  };

  const canInstall =
    Boolean(activeDevice) && !apkInstallRunning && !batchRunning && !loadingPackages;

  return (
    <header
      data-tauri-drag-region
      onDoubleClick={(e) => {
        if ((e.target as HTMLElement).closest('button, [role="menu"]')) return;
        void handleToggleMaximize();
      }}
      className="apple-glass-bar h-[52px] shrink-0 px-3.5 flex items-center justify-between gap-2 select-none relative z-30"
    >
      {/* Left: Device Selector, User Selector (multi-user), Refresh */}
      <div className="titlebar-chrome flex items-center gap-2 min-w-0 transition-opacity duration-150">
        {/* Device Dropdown (Portal escapes <header> backdrop-root for genuine glass blur) */}
        <div className="relative">
          <button
            ref={devBtnRef}
            type="button"
            aria-haspopup="menu"
            aria-expanded={devMenuOpen}
            onClick={() => {
              setDevMenuOpen((v) => !v);
              setUserMenuOpen(false);
            }}
            className="inline-flex items-center gap-2 h-[34px] px-3 rounded-[var(--radius-control)] bg-[var(--bg-card)] border border-[var(--border)] shadow-[var(--shadow-card)] hover:bg-[var(--bg-control)] text-[13.5px] font-semibold text-[var(--text-primary)] max-w-[268px] cursor-pointer transition-colors"
          >
            <span
              aria-hidden="true"
              className={`w-[7px] h-[7px] rounded-full shrink-0 ${
                activeDevice ? 'bg-[var(--success)]' : 'bg-[var(--text-muted)]/45'
              }`}
            />
            {activeDevice ? (
              activeDevice.connection === 'usb' ? (
                <Usb size={14} strokeWidth={1.9} className="text-[var(--text-muted)] shrink-0" />
              ) : (
                <Wifi size={14} strokeWidth={1.9} className="text-[var(--accent)] shrink-0" />
              )
            ) : (
              <Smartphone size={14} strokeWidth={1.85} className="text-[var(--text-muted)] shrink-0" />
            )}
            <span className="truncate leading-[1.35]">{deviceLabel}</span>
            <ChevronDown size={13} className="text-[var(--text-muted)] shrink-0 ml-0.5" />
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
                  className="apple-glass-popover fixed w-[276px] rounded-[var(--radius-menu)] border p-1.5 z-50 select-none"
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
                        className={`w-full flex items-center justify-between gap-2 h-[34px] px-2.5 rounded-[var(--radius-control)] text-left text-[13px] cursor-pointer transition-colors ${
                          isCur
                            ? 'bg-[var(--accent-soft)] text-[var(--accent)] font-semibold'
                            : 'text-[var(--text-primary)] hover:bg-[var(--bg-control)]'
                        }`}
                      >
                        <span className="truncate leading-[1.35]">
                          {dev.displayName} · Android {dev.androidRelease}
                        </span>
                        <span className="text-[11px] font-semibold text-[var(--text-muted)] shrink-0">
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
                      setActiveTab('settings');
                    }}
                    className="w-full flex items-center gap-2 h-[34px] px-2.5 rounded-[var(--radius-control)] text-left text-[13px] text-[var(--text-primary)] hover:bg-[var(--bg-control)] cursor-pointer transition-colors"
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

        {/* User / Profile Selector (shown when multi-user exists) */}
        {users.length > 1 && (
          <div className="relative">
            <button
              ref={userBtnRef}
              type="button"
              aria-haspopup="menu"
              aria-expanded={userMenuOpen}
              onClick={() => {
                setUserMenuOpen((v) => !v);
                setDevMenuOpen(false);
              }}
              className="inline-flex items-center gap-1.5 h-[34px] px-3 rounded-[var(--radius-control)] bg-[var(--bg-card)] border border-[var(--border)] shadow-[var(--shadow-card)] hover:bg-[var(--bg-control)] text-[13.5px] font-semibold text-[var(--text-primary)] max-w-[180px] cursor-pointer transition-colors"
            >
              <User size={14} strokeWidth={1.85} className="text-[var(--text-muted)] shrink-0" />
              <span className="truncate leading-[1.35]">{userLabel}</span>
              <ChevronDown size={13} className="text-[var(--text-muted)] shrink-0" />
            </button>

            {createPortal(
              <AnimatePresence>
                {userMenuOpen && (
                  <motion.div
                    key="user-dropdown"
                    ref={userMenuRef}
                    role="menu"
                    style={{ left: userMenuPos.left, top: userMenuPos.top }}
                    initial={reduced ? false : { opacity: 0, y: -4, scale: 0.98 }}
                    animate={{ opacity: 1, y: 0, scale: 1 }}
                    exit={reduced ? undefined : { opacity: 0, y: -4, scale: 0.98 }}
                    transition={reduced ? INSTANT_TRANSITION : SPRING_SNAPPY}
                    className="apple-glass-popover fixed w-[216px] rounded-[var(--radius-menu)] border p-1.5 z-50 select-none"
                  >
                    {users.map((u) => {
                      const isCur = activeUserId === u.id;
                      return (
                        <button
                          key={u.id}
                          type="button"
                          role="menuitem"
                          disabled={!u.accessible}
                          onClick={() => {
                            setUserMenuOpen(false);
                            if (!isCur) {
                              setLoadingPackages(true);
                              void desktopApi.selectUser(u.id);
                            }
                          }}
                          className={`w-full flex items-center justify-between h-[34px] px-2.5 rounded-[var(--radius-control)] text-left text-[13px] cursor-pointer disabled:opacity-45 disabled:cursor-not-allowed transition-colors ${
                            isCur
                              ? 'bg-[var(--accent-soft)] text-[var(--accent)] font-semibold'
                              : 'text-[var(--text-primary)] hover:bg-[var(--bg-control)]'
                          }`}
                        >
                          <span className="truncate leading-[1.35]">
                            {u.name} ({u.id})
                          </span>
                          {!u.accessible && (
                            <span className="text-[11px] text-[var(--text-muted)] shrink-0">
                              {t(lang, 'Locked', 'Khóa')}
                            </span>
                          )}
                        </button>
                      );
                    })}
                  </motion.div>
                )}
              </AnimatePresence>,
              document.body,
            )}
          </div>
        )}

        <AppleButton
          variant="secondary"
          disabled={loadingPackages || batchRunning}
          icon={
            <RefreshCw
              size={14}
              strokeWidth={1.85}
              className={loadingPackages ? 'animate-spin text-[var(--accent)]' : 'text-[var(--text-muted)]'}
            />
          }
          title={t(
            lang,
            'Rescan connected devices and app list (Ctrl+R)',
            'Quét lại thiết bị và danh sách ứng dụng (Ctrl+R)',
          )}
          aria-keyshortcuts="Control+R"
          onClick={() => void handleRefresh()}
        >
          <span className="hidden md:inline">{t(lang, 'Refresh', 'Làm mới')}</span>
        </AppleButton>
      </div>

      {/* Drag spacer */}
      <div data-tauri-drag-region className="flex-1 h-full min-w-[24px]" />

      {/* Right: Expert pill, Language quick toggle, Install APK, Window controls */}
      <div className="titlebar-chrome flex items-center gap-2 shrink-0 transition-opacity duration-150">
        {safetyMode === 'expert' && (
          <PillBadge label={t(lang, 'Expert Mode', 'Chuyên gia')} tone="warning" className="h-[26px] px-2.5" />
        )}

        <AppleButton
          variant="secondary"
          icon={<Globe size={14} strokeWidth={1.85} className="text-[var(--text-muted)]" />}
          title={t(lang, 'Switch to Tiếng Việt', 'Chuyển sang English')}
          onClick={() => setLang(lang === 'en' ? 'vi' : 'en')}
        >
          {lang.toUpperCase()}
        </AppleButton>

        <AppleButton
          variant="primary"
          disabled={!canInstall}
          icon={<Plus size={15} strokeWidth={2.2} />}
          title={t(
            lang,
            'Install .apk or split .apks / .xapk packages onto the active device',
            'Cài đặt tệp .apk hoặc gói .apks / .xapk lên thiết bị đang chọn',
          )}
          onClick={() => void handleInstallApk()}
        >
          {t(lang, 'Install APK', 'Cài APK')}
        </AppleButton>

        {/* Native Windows right-aligned monochrome window controls */}
        <div className="flex items-center ml-1 pl-2 border-l border-[var(--border)] gap-0.5">
          <AppleIconButton
            aria-label={t(lang, 'Minimize', 'Thu nhỏ')}
            onClick={() => void desktopApi.window.minimize()}
            className="w-[32px]"
          >
            <Minus size={14} strokeWidth={1.8} />
          </AppleIconButton>
          <AppleIconButton
            aria-label={
              windowMaximized
                ? t(lang, 'Restore Down', 'Thu gọn cửa sổ')
                : t(lang, 'Maximize', 'Phóng to')
            }
            onClick={() => void handleToggleMaximize()}
            className="w-[32px]"
          >
            {windowMaximized ? (
              <Copy size={11.5} strokeWidth={1.8} />
            ) : (
              <Square size={12} strokeWidth={1.8} />
            )}
          </AppleIconButton>
          <AppleIconButton
            danger
            aria-label={t(lang, 'Close', 'Đóng')}
            onClick={() => void desktopApi.window.close()}
            className="w-[32px]"
          >
            <X size={15} strokeWidth={1.8} />
          </AppleIconButton>
        </div>
      </div>
    </header>
  );
}
