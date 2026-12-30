import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { Copy, Minus, Plus, RefreshCw, Square, X } from 'lucide-react';
import { desktopApi } from '../api/tauri';
import { t } from '../lib/i18n';
import { useAppStore } from '../store/useAppStore';
import { AppleButton, AppleIconButton, PillBadge } from './AppleControls';
import { CommandSearchBar } from './titlebar/CommandSearchBar';
import { DeviceSelectorMenu } from './titlebar/DeviceSelectorMenu';
import { UserSelectorMenu } from './titlebar/UserSelectorMenu';

export function TitleBar() {
  const lang = useAppStore((s) => s.lang);
  const activeDevice = useAppStore((s) => s.activeDevice);
  const safetyMode = useAppStore((s) => s.safetyMode);
  const loadingPackages = useAppStore((s) => s.loadingPackages);
  const setLoadingPackages = useAppStore((s) => s.setLoadingPackages);
  const batchRunning = useAppStore((s) => s.batchProgress.running);
  const apkInstallRunning = useAppStore((s) => s.apkInstall.running);
  const windowMaximized = useAppStore((s) => s.windowMaximized);
  const setWindowMaximized = useAppStore((s) => s.setWindowMaximized);
  const pushToast = useAppStore((s) => s.pushToast);

  const [devMenuOpen, setDevMenuOpen] = useState(false);
  const [userMenuOpen, setUserMenuOpen] = useState(false);
  const [cmdOpen, setCmdOpen] = useState(false);
  const [refreshing, setRefreshing] = useState(false);
  const [devMenuPos, setDevMenuPos] = useState<{ left: number; top: number }>({ left: 14, top: 50 });
  const [userMenuPos, setUserMenuPos] = useState<{ left: number; top: number }>({ left: 220, top: 50 });
  const [cmdPos, setCmdPos] = useState<{ left: number; top: number; width: number }>({
    left: 320,
    top: 50,
    width: 440,
  });

  const devBtnRef = useRef<HTMLButtonElement>(null);
  const userBtnRef = useRef<HTMLButtonElement>(null);
  const devMenuRef = useRef<HTMLDivElement>(null);
  const userMenuRef = useRef<HTMLDivElement>(null);
  const cmdWrapRef = useRef<HTMLDivElement>(null);
  const cmdInputRef = useRef<HTMLInputElement>(null);
  const cmdDropRef = useRef<HTMLDivElement>(null);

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

  useLayoutEffect(() => {
    if (cmdOpen && cmdWrapRef.current) {
      const r = cmdWrapRef.current.getBoundingClientRect();
      setCmdPos({
        left: Math.max(8, Math.min(r.left, window.innerWidth - r.width - 8)),
        top: r.bottom + 6,
        width: Math.max(320, Math.min(r.width, window.innerWidth - 16)),
      });
    }
  }, [cmdOpen]);

  useEffect(() => {
    const onFocusSearch = () => {
      cmdInputRef.current?.focus();
      cmdInputRef.current?.select();
      setCmdOpen(true);
    };
    const onCloseCommandPalette = () => {
      setCmdOpen(false);
      if (document.activeElement === cmdInputRef.current) {
        cmdInputRef.current?.blur();
      }
    };
    window.addEventListener('appdock:focus-search', onFocusSearch);
    window.addEventListener('appdock:close-command-palette', onCloseCommandPalette);
    return () => {
      window.removeEventListener('appdock:focus-search', onFocusSearch);
      window.removeEventListener('appdock:close-command-palette', onCloseCommandPalette);
    };
  }, []);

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
      if (
        cmdWrapRef.current &&
        !cmdWrapRef.current.contains(target) &&
        (!cmdDropRef.current || !cmdDropRef.current.contains(target))
      ) {
        setCmdOpen(false);
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        setDevMenuOpen(false);
        setUserMenuOpen(false);
        setCmdOpen(false);
      }
    };
    const onResize = () => {
      setDevMenuOpen(false);
      setUserMenuOpen(false);
      setCmdOpen(false);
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

  const handleRefresh = async () => {
    if (refreshing) return;
    setRefreshing(true);
    if (activeDevice) setLoadingPackages(true);
    try {
      await desktopApi.refreshDevices();
      const s = useAppStore.getState();
      if (!s.activeDevice && s.devices.length === 0) {
        pushToast({
          level: 'info',
          en: 'No Android devices found over USB or Wi-Fi. Check your cable or Wireless debugging.',
          vi: 'Chưa tìm thấy điện thoại Android nào qua USB hoặc Wi-Fi. Hãy kiểm tra cáp hoặc Gỡ lỗi không dây.',
        });
      }
    } catch (e) {
      setLoadingPackages(false);
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    } finally {
      setRefreshing(false);
    }
  };

  const handleInstallApk = async () => {
    try {
      const files = await desktopApi.pickApkFiles();
      if (!files || files.length === 0) return;
      await desktopApi.installApks({
        paths: files,
        allowDowngrade: false,
        grantRuntimePermissions: false,
      });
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
        if ((e.target as HTMLElement).closest('button, input, [role="menu"], [role="listbox"]')) return;
        void handleToggleMaximize();
      }}
      className="h-[var(--titlebar-h)] shrink-0 bg-[var(--bg-shell)] border-b border-[var(--border)] px-3 flex items-center justify-between gap-3 select-none relative z-30"
    >
      <div className="titlebar-chrome flex items-center gap-2 min-w-0 shrink-0 transition-opacity duration-150">
        <div
          aria-hidden="true"
          className="w-[26px] h-[26px] rounded-[6px] bg-[var(--accent)] inline-flex items-center justify-center shrink-0 shadow-[inset_0_1px_0_rgba(255,255,255,0.2)]"
        >
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none">
            <rect x="3" y="3" width="7.5" height="7.5" rx="2" fill="white" />
            <path
              d="M17.25 3L21 4.4V8.2C21 10.6 19.35 12.2 17.25 13C15.15 12.2 13.5 10.6 13.5 8.2V4.4L17.25 3Z"
              fill="white"
            />
            <path
              d="M15.7 7.9L16.85 9.05L19.05 6.85"
              stroke="var(--accent)"
              strokeWidth="1.8"
              strokeLinecap="round"
              strokeLinejoin="round"
            />
            <rect x="3" y="12.5" width="7.5" height="7.5" rx="2" fill="white" />
            <rect x="13.5" y="12.5" width="7.5" height="7.5" rx="2" fill="white" />
            <rect x="3.5" y="21.2" width="17" height="2" rx="1" fill="white" />
          </svg>
        </div>

        <DeviceSelectorMenu
          open={devMenuOpen}
          pos={devMenuPos}
          btnRef={devBtnRef}
          menuRef={devMenuRef}
          onToggle={() => {
            setDevMenuOpen((v) => !v);
            setUserMenuOpen(false);
            setCmdOpen(false);
          }}
          onClose={() => setDevMenuOpen(false)}
        />

        <UserSelectorMenu
          open={userMenuOpen}
          pos={userMenuPos}
          btnRef={userBtnRef}
          menuRef={userMenuRef}
          onToggle={() => {
            setUserMenuOpen((v) => !v);
            setDevMenuOpen(false);
            setCmdOpen(false);
          }}
          onClose={() => setUserMenuOpen(false)}
        />

        <AppleIconButton
          disabled={loadingPackages || batchRunning || refreshing}
          aria-label={t(lang, 'Refresh', 'Làm mới')}
          aria-keyshortcuts="Control+R"
          title={t(
            lang,
            'Rescan connected devices and app list (Ctrl+R)',
            'Quét lại thiết bị và danh sách ứng dụng (Ctrl+R)',
          )}
          onClick={() => void handleRefresh()}
        >
          <RefreshCw
            size={14}
            strokeWidth={1.9}
            className={loadingPackages || refreshing ? 'animate-spin text-[var(--accent)]' : undefined}
          />
        </AppleIconButton>
      </div>

      <CommandSearchBar
        open={cmdOpen}
        pos={cmdPos}
        wrapRef={cmdWrapRef}
        inputRef={cmdInputRef}
        dropRef={cmdDropRef}
        onOpen={() => {
          setCmdOpen(true);
          setDevMenuOpen(false);
          setUserMenuOpen(false);
        }}
        onClose={() => setCmdOpen(false)}
      />

      {/* Right: Expert Pill + Primary Install APK + Native Window Controls */}
      <div className="titlebar-chrome flex items-center gap-1.5 shrink-0 transition-opacity duration-150">
        {safetyMode === 'expert' && (
          <PillBadge
            label={t(lang, 'Expert Mode', 'Chuyên gia')}
            tone="warning"
            className="h-[24px] px-2"
          />
        )}

        <AppleButton
          variant="primary"
          disabled={!canInstall}
          icon={<Plus size={14} strokeWidth={2.2} />}
          title={t(
            lang,
            'Install .apk or split .apks / .xapk packages onto the active device',
            'Cài đặt tệp .apk hoặc gói .apks / .xapk lên thiết bị đang chọn',
          )}
          onClick={() => void handleInstallApk()}
        >
          {t(lang, 'Install APK', 'Cài APK')}
        </AppleButton>

        {/* Native Windows right-aligned monochrome window controls (crisp 6px Windows 11 corners) */}
        <div className="flex items-center ml-1 pl-1.5 border-l border-[var(--border)] gap-0.5">
          <AppleIconButton
            aria-label={t(lang, 'Minimize', 'Thu nhỏ')}
            onClick={() => void desktopApi.window.minimize()}
            className="!rounded-[6px]"
          >
            <Minus size={14} strokeWidth={1.75} />
          </AppleIconButton>
          <AppleIconButton
            aria-label={
              windowMaximized
                ? t(lang, 'Restore Down', 'Thu gọn cửa sổ')
                : t(lang, 'Maximize', 'Phóng to')
            }
            onClick={() => void handleToggleMaximize()}
            className="!rounded-[6px]"
          >
            {windowMaximized ? (
              <Copy size={12} strokeWidth={1.75} />
            ) : (
              <Square size={12} strokeWidth={1.75} />
            )}
          </AppleIconButton>
          <AppleIconButton
            danger
            aria-label={t(lang, 'Close', 'Đóng')}
            onClick={() => void desktopApi.window.close()}
            className="!rounded-[6px]"
          >
            <X size={15} strokeWidth={1.75} />
          </AppleIconButton>
        </div>
      </div>
    </header>
  );
}
