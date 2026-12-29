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
  if (/camera|photo|gallery|soda|lrmobile|snapseed|picsart/.test(lower))
    return { Icon: Camera, idx: 4 };
  if (lower.includes('bluetooth')) return { Icon: Bluetooth, idx: 0 };
  if (/wifi|network|connectivity/.test(lower)) return { Icon: Wifi, idx: 0 };
  if (/browser|chrome|webview|coccoc/.test(lower)) return { Icon: Globe, idx: 1 };
  if (/phone|dialer|telecom/.test(lower)) return { Icon: Phone, idx: 2 };
  if (/mms|sms|messaging|zalo|whatsapp|orca/.test(lower)) return { Icon: MessageSquare, idx: 2 };
  if (lower.includes('mail') || lower === 'com.google.android.gm') return { Icon: Mail, idx: 5 };
  if (lower.includes('calendar')) return { Icon: Calendar, idx: 5 };
  if (/music|mp3|nct|audio|sound/.test(lower)) return { Icon: Music, idx: 4 };
  if (/youtube|video|vieon|iqiyi|tiktok|musically|trill/.test(lower)) return { Icon: Play, idx: 5 };
  if (/shopee|lazada|sendo|market|vending|mall|shop/.test(lower))
    return { Icon: ShoppingBag, idx: 3 };
  if (/bank|pay|mbmobile|credit|fintech/.test(lower)) return { Icon: CreditCard, idx: 1 };
  if (/maps|location|grab/.test(lower)) return { Icon: MapPin, idx: 2 };
  if (/game|roblox/.test(lower)) return { Icon: Gamepad2, idx: 4 };
  if (/file|drive|dubox/.test(lower)) return { Icon: Folder, idx: 0 };
  if (/office|docs|note/.test(lower)) return { Icon: FileText, idx: 0 };
  if (/security|safety|verifier|permission|keystore/.test(lower)) return { Icon: Shield, idx: 1 };
  if (
    lower === 'android' ||
    /systemui|settings|overlay|auto_generated_rro/.test(lower)
  )
    return { Icon: Settings, idx: 6 };
  if (origin === 'system' || origin === 'updatedSystem') return { Icon: Cpu, idx: 6 };

  let hash = 0;
  for (let i = 0; i < pkg.length; i++) {
    hash = (hash * 31 + pkg.charCodeAt(i)) >>> 0;
  }
  return { Icon: null, idx: hash % 6 };
}

export function AppIcon({
  packageId,
  friendlyName,
  origin,
  cacheKey,
  size = 30,
}: AppIconProps) {
  const [imgFailed, setImgFailed] = useState(false);

  // Reset fallback flag whenever cacheKey changes (e.g. reload or app update)
  useEffect(() => {
    setImgFailed(false);
  }, [cacheKey]);
  // Apple HIG continuous squircle proportion (~22.5% of icon dimension)
  const radius = Math.min(12, Math.max(6, Math.round(size * 0.225)));

  if (cacheKey && !imgFailed) {
    return (
      <img
        src={iconUrlForKey(cacheKey)}
        alt=""
        width={size}
        height={size}
        loading="lazy"
        decoding="async"
        onError={() => setImgFailed(true)}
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
