import { useEffect, useRef, useState } from 'react';
import {
  ChevronDown,
  Copy,
  Globe,
  Minus,
  Plus,
  RefreshCw,
  Smartphone,
  Square,
  User,
  Wifi,
  X,
} from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { desktopApi } from '../api/tauri';
import { t } from '../lib/i18n';
import { INSTANT_TRANSITION, SPRING_SNAPPY } from '../lib/motion';
import { useAppStore } from '../store/useAppStore';
import { AppleButton, PillBadge } from './AppleControls';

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
  const reduced = useAppStore((s) => s.reducedEffects);
  const windowMaximized = useAppStore((s) => s.windowMaximized);
  const setWindowMaximized = useAppStore((s) => s.setWindowMaximized);
  const pushToast = useAppStore((s) => s.pushToast);

  const [devMenuOpen, setDevMenuOpen] = useState(false);
  const [userMenuOpen, setUserMenuOpen] = useState(false);
  const devRef = useRef<HTMLDivElement>(null);
  const userRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const onDown = (e: MouseEvent) => {
      if (devRef.current && !devRef.current.contains(e.target as Node)) setDevMenuOpen(false);
      if (userRef.current && !userRef.current.contains(e.target as Node)) setUserMenuOpen(false);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        setDevMenuOpen(false);
        setUserMenuOpen(false);
      }
    };
    window.addEventListener('mousedown', onDown);
    window.addEventListener('keydown', onKey);
    return () => {
      window.removeEventListener('mousedown', onDown);
      window.removeEventListener('keydown', onKey);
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
        await desktopApi.installApks(files);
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
        {/* Device Dropdown */}
        <div ref={devRef} className="relative">
          <button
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
            <Smartphone size={14} strokeWidth={1.85} className="text-[var(--text-muted)] shrink-0" />
            <span className="truncate leading-none">{deviceLabel}</span>
            <ChevronDown size={13} className="text-[var(--text-muted)] shrink-0 ml-0.5" />
          </button>

          <AnimatePresence>
            {devMenuOpen && (
              <motion.div
                key="device-dropdown"
                role="menu"
                initial={reduced ? false : { opacity: 0, y: -4, scale: 0.98 }}
                animate={{ opacity: 1, y: 0, scale: 1 }}
                exit={reduced ? undefined : { opacity: 0, y: -4, scale: 0.98 }}
                transition={reduced ? INSTANT_TRANSITION : SPRING_SNAPPY}
                className="apple-glass absolute left-0 mt-1.5 w-[276px] rounded-[var(--radius-menu)] border p-1.5 z-50"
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
                      <span className="truncate">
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
                  <Wifi size={14} className="text-[var(--text-muted)]" />
                  <span>{t(lang, 'Connect over Wi-Fi...', 'Kết nối qua Wi-Fi...')}</span>
                </button>
              </motion.div>
            )}
          </AnimatePresence>
        </div>

        {/* User / Profile Selector (shown when multi-user exists) */}
        {users.length > 1 && (
          <div ref={userRef} className="relative">
            <button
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
              <span className="truncate leading-none">{userLabel}</span>
              <ChevronDown size={13} className="text-[var(--text-muted)] shrink-0" />
            </button>

            <AnimatePresence>
              {userMenuOpen && (
                <motion.div
                  key="user-dropdown"
                  role="menu"
                  initial={reduced ? false : { opacity: 0, y: -4, scale: 0.98 }}
                  animate={{ opacity: 1, y: 0, scale: 1 }}
                  exit={reduced ? undefined : { opacity: 0, y: -4, scale: 0.98 }}
                  transition={reduced ? INSTANT_TRANSITION : SPRING_SNAPPY}
                  className="apple-glass absolute left-0 mt-1.5 w-[216px] rounded-[var(--radius-menu)] border p-1.5 z-50"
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
                        <span className="truncate">
                          {u.name} ({u.id})
                        </span>
                        {!u.accessible && (
                          <span className="text-[11px] text-[var(--text-muted)]">
                            {t(lang, 'Locked', 'Khóa')}
                          </span>
                        )}
                      </button>
                    );
                  })}
                </motion.div>
              )}
            </AnimatePresence>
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
          {t(lang, 'Refresh', 'Làm mới')}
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
          <button
            type="button"
            aria-label={t(lang, 'Minimize', 'Thu nhỏ')}
            onClick={() => void desktopApi.window.minimize()}
            className="h-[30px] w-[32px] rounded-[var(--radius-badge)] inline-flex items-center justify-center text-[var(--text-muted)] hover:bg-[var(--bg-control)] hover:text-[var(--text-primary)] cursor-pointer transition-colors"
          >
            <Minus size={14} strokeWidth={1.8} />
          </button>
          <button
            type="button"
            aria-label={
              windowMaximized
                ? t(lang, 'Restore Down', 'Thu gọn cửa sổ')
                : t(lang, 'Maximize', 'Phóng to')
            }
            onClick={() => void handleToggleMaximize()}
            className="h-[30px] w-[32px] rounded-[var(--radius-badge)] inline-flex items-center justify-center text-[var(--text-muted)] hover:bg-[var(--bg-control)] hover:text-[var(--text-primary)] cursor-pointer transition-colors"
          >
            {windowMaximized ? (
              <Copy size={11.5} strokeWidth={1.8} />
            ) : (
              <Square size={12} strokeWidth={1.8} />
            )}
          </button>
          <button
            type="button"
            aria-label={t(lang, 'Close', 'Đóng')}
            onClick={() => void desktopApi.window.close()}
            className="h-[30px] w-[32px] rounded-[var(--radius-badge)] inline-flex items-center justify-center text-[var(--text-muted)] hover:bg-[var(--danger)] hover:text-white cursor-pointer transition-colors"
          >
            <X size={15} strokeWidth={1.8} />
          </button>
        </div>
      </div>
    </header>
  );
}
