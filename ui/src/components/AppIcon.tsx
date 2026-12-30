import { useEffect, useState } from 'react';
import {
  Bluetooth,
  Calendar,
  Camera,
  Cpu,
  CreditCard,
  FileText,
  Folder,
  Gamepad2,
  Globe,
  Mail,
  MapPin,
  MessageSquare,
  Music,
  Phone,
  Play,
  Settings,
  Shield,
  ShoppingBag,
  Wifi,
} from 'lucide-react';
import { iconUrlForKey } from '../api/tauri';
import type { PackageOrigin } from '../types/ipc';

interface AppIconProps {
  packageId: string;
  friendlyName: string;
  origin?: PackageOrigin;
  cacheKey?: string;
  size?: number;
}

const PASTEL_PALETTES = [
  'bg-[#e3f0ff] text-[#0071e3] dark:bg-[#18304c] dark:text-[#409cff]', // Blue
  'bg-[#e0f4f4] text-[#008080] dark:bg-[#163438] dark:text-[#5ac8d2]', // Teal
  'bg-[#e8f8ed] text-[#248a3d] dark:bg-[#163422] dark:text-[#30d158]', // Green
  'bg-[#fff0e0] text-[#c25500] dark:bg-[#382814] dark:text-[#ff9f0a]', // Orange
  'bg-[#f3e8fc] text-[#8944ab] dark:bg-[#301e3e] dark:text-[#bf5af2]', // Purple
  'bg-[#ffecee] text-[#d70015] dark:bg-[#3a1c1e] dark:text-[#ff453a]', // Red
  'bg-[#ececf1] text-[#636366] dark:bg-[#2c2c30] dark:text-[#98989d]', // Slate
];

function getSmartSquircle(pkg: string, origin?: PackageOrigin) {
  const lower = pkg.toLowerCase();
  const tokens = new Set(lower.split(/[^a-z0-9]+/).filter(Boolean));
  const hasToken = (...words: string[]) => words.some((w) => tokens.has(w));

  if (
    lower === 'android' ||
    hasToken('systemui', 'settings', 'overlay', 'rro', 'configupdater', 'frameworkres') ||
    lower.includes('auto_generated_rro')
  )
    return { Icon: Settings, idx: 6 };
  if (hasToken('camera', 'photo', 'photos', 'gallery', 'lrmobile', 'snapseed', 'picsart'))
    return { Icon: Camera, idx: 4 };
  if (hasToken('bluetooth')) return { Icon: Bluetooth, idx: 0 };
  if (hasToken('wifi', 'network', 'networkstack', 'connectivity', 'tethering'))
    return { Icon: Wifi, idx: 0 };
  if (hasToken('browser', 'chrome', 'webview', 'coccoc', 'firefox', 'opera', 'edge'))
    return { Icon: Globe, idx: 1 };
  if (hasToken('phone', 'dialer', 'telecom', 'calllogbackup', 'incallui'))
    return { Icon: Phone, idx: 2 };
  if (hasToken('mms', 'sms', 'messaging', 'messages', 'zalo', 'whatsapp', 'orca', 'messenger'))
    return { Icon: MessageSquare, idx: 2 };
  if (hasToken('mail', 'email', 'gmail') || lower === 'com.google.android.gm')
    return { Icon: Mail, idx: 5 };
  if (hasToken('calendar')) return { Icon: Calendar, idx: 5 };
  if (hasToken('music', 'mp3', 'nct', 'audio', 'sound', 'spotify', 'zing'))
    return { Icon: Music, idx: 4 };
  if (hasToken('youtube', 'video', 'vieon', 'iqiyi', 'tiktok', 'musically', 'trill'))
    return { Icon: Play, idx: 5 };
  if (hasToken('shopee', 'lazada', 'sendo', 'market', 'vending', 'mall', 'shop', 'appmarket'))
    return { Icon: ShoppingBag, idx: 3 };
  if (hasToken('bank', 'banking', 'pay', 'wallet', 'mbmobile', 'vnpay', 'momo'))
    return { Icon: CreditCard, idx: 1 };
  if (hasToken('maps', 'location', 'grab', 'gps')) return { Icon: MapPin, idx: 2 };
  if (hasToken('game', 'games', 'roblox', 'playgames')) return { Icon: Gamepad2, idx: 4 };
  if (hasToken('files', 'filemanager', 'drive', 'dubox', 'documentsui'))
    return { Icon: Folder, idx: 0 };
  if (hasToken('office', 'docs', 'sheets', 'slides', 'note', 'notes'))
    return { Icon: FileText, idx: 0 };
  if (hasToken('security', 'safety', 'verifier', 'permission', 'permissioncontroller', 'keystore'))
    return { Icon: Shield, idx: 1 };
  if (origin === 'system' || origin === 'updatedSystem') return { Icon: Cpu, idx: 6 };

  let hash = 0;
  for (let i = 0; i < pkg.length; i++) {
    hash = (hash * 31 + pkg.charCodeAt(i)) >>> 0;
  }
  return { Icon: null, idx: hash % 6 };
}

const MAX_ICON_RETRIES = 2;
const ICON_RETRY_DELAYS_MS = [250, 750];

export function AppIcon({
  packageId,
  friendlyName,
  origin,
  cacheKey,
  size = 30,
}: AppIconProps) {
  const [imgFailed, setImgFailed] = useState(false);
  const [retryCount, setRetryCount] = useState(0);
  const [retrying, setRetrying] = useState(false);

  // Reset fallback and retry state whenever cacheKey changes (e.g. reload or app update)
  useEffect(() => {
    setImgFailed(false);
    setRetryCount(0);
    setRetrying(false);
  }, [cacheKey]);

  // Bounded backoff retry so transient HTTP 503 backpressure recovers automatically
  useEffect(() => {
    if (!retrying || !cacheKey) return;
    const delay = ICON_RETRY_DELAYS_MS[Math.min(retryCount, ICON_RETRY_DELAYS_MS.length - 1)];
    const timer = setTimeout(() => {
      setRetryCount((n) => n + 1);
      setRetrying(false);
    }, delay);
    return () => clearTimeout(timer);
  }, [retrying, retryCount, cacheKey]);

  // Apple HIG continuous squircle proportion (~22.5% of icon dimension)
  const radius = Math.min(12, Math.max(6, Math.round(size * 0.225)));

  if (cacheKey && !imgFailed && !retrying) {
    const baseUrl = iconUrlForKey(cacheKey);
    const src = retryCount > 0 ? `${baseUrl}?r=${retryCount}` : baseUrl;
    return (
      <img
        src={src}
        alt=""
        width={size}
        height={size}
        loading="lazy"
        decoding="async"
        onError={() => {
          if (retryCount < MAX_ICON_RETRIES) {
            setRetrying(true);
          } else {
            setImgFailed(true);
          }
        }}
        style={{ width: size, height: size, borderRadius: radius }}
        className="shrink-0 object-cover border border-[var(--border)] bg-[var(--bg-card)]"
      />
    );
  }

  const { Icon, idx } = getSmartSquircle(packageId, origin);
  const initial = (friendlyName.match(/[A-Za-z0-9]/)?.[0] ?? 'A').toUpperCase();
  const glyphSize = Math.round(size * 0.5);

  return (
    <div
      style={{ width: size, height: size, borderRadius: radius }}
      className={`shrink-0 inline-flex items-center justify-center border border-black/5 dark:border-white/10 ${PASTEL_PALETTES[idx]}`}
      aria-hidden="true"
    >
      {Icon ? (
        <Icon size={glyphSize} strokeWidth={1.85} />
      ) : (
        <span style={{ fontSize: Math.round(size * 0.44) }} className="font-semibold leading-none">
          {initial}
        </span>
      )}
    </div>
  );
}
