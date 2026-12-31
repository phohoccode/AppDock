import { formatPermission } from './permissions';
import type {
  ClassificationConfidence,
  ClassificationTier,
  Language,
  PackageInstallState,
  PackageOrigin,
  PackageRowDto,
} from '../types/ipc';

export function t(lang: Language, en: string, vi: string): string {
  return lang === 'vi' ? vi : en;
}

/**
 * Returns true when a package's `recommended` rating comes solely from an external
 * community feed (UAD-NG) rather than AppDock's curated high-confidence catalog.
 */
export function isCommunityRecommended(
  row: Pick<PackageRowDto, 'tier' | 'sourceKind' | 'confidence'>,
): boolean {
  return (
    row.tier === 'recommended' &&
    (row.sourceKind === 'externalUadNg' || row.confidence === 'community')
  );
}

/**
 * Strict Safe-to-Clean eligibility gate:
 * - Never includes locked, disabled, or removed packages.
 * - By default (`includeCommunity = false`), ONLY admits high-confidence / verified
 *   bloatware & telemetry from AppDock's curated clean-room catalog.
 * - When the user explicitly opts in (`includeCommunity = true`), also admits community
 *   UAD-NG `Recommended` entries (still visibly labeled as community suggestions).
 */
export function isEligibleSafeToClean(
  row: Pick<PackageRowDto, 'safetyLocked' | 'state' | 'tier' | 'sourceKind' | 'confidence'>,
  includeCommunity: boolean,
): boolean {
  if (row.safetyLocked || row.state !== 'enabled' || row.tier !== 'recommended') {
    return false;
  }
  if (isCommunityRecommended(row)) {
    return includeCommunity;
  }
  if (row.confidence != null) {
    return row.confidence === 'verified' || row.confidence === 'high';
  }
  return true;
}

/** Effective tier used by the Safety Classification filter popover. */
export function effectiveFilterTier(
  row: Pick<PackageRowDto, 'tier' | 'sourceKind' | 'confidence'>,
  includeCommunity: boolean,
): ClassificationTier {
  if (isCommunityRecommended(row) && !includeCommunity) {
    return 'optional';
  }
  return row.tier;
}

/** User-facing safety badge label distinguishing AppDock-verified vs. UAD-NG community tips. */
export function rowTierLabel(
  row: Pick<PackageRowDto, 'tier' | 'sourceKind' | 'confidence'>,
  lang: Language,
): string {
  if (isCommunityRecommended(row)) {
    return t(lang, 'Community Tip', 'Gợi ý cộng đồng');
  }
  return tierLabel(row.tier, lang);
}

/** Badge tooltip explaining provenance when a row is a community recommendation. */
export function rowTierTooltip(
  row: Pick<PackageRowDto, 'tier' | 'sourceKind' | 'confidence'>,
  lang: Language,
): string | undefined {
  if (isCommunityRecommended(row)) {
    return t(
      lang,
      'Suggested as safe to disable by the UAD-NG community. Review carefully before disabling.',
      'Được cộng đồng UAD-NG đánh giá có thể tắt. Bạn nên kiểm tra kỹ trước khi tắt.',
    );
  }
  return undefined;
}

export function confidenceLabel(
  confidence: ClassificationConfidence | undefined,
  lang: Language,
): string {
  switch (confidence) {
    case 'enforcedSafety':
      return t(lang, 'Automatic Protection', 'Bảo vệ tự động');
    case 'verified':
      return t(lang, 'Verified by AppDock', 'AppDock kiểm chứng');
    case 'high':
      return t(lang, 'High Confidence', 'Tin cậy cao');
    case 'medium':
      return t(lang, 'Medium', 'Trung bình');
    case 'community':
      return t(lang, 'Community (UAD-NG)', 'Cộng đồng (UAD-NG)');
    case 'unverified':
    default:
      return t(lang, 'Not Verified Yet', 'Chưa kiểm chứng');
  }
}

export function tierLabel(tier: ClassificationTier, lang: Language): string {
  switch (tier) {
    case 'recommended':
      return t(lang, 'Safe to Clean', 'Nên dọn');
    case 'optional':
      return t(lang, 'Optional', 'Tùy chọn');
    case 'advanced':
      return t(lang, 'Caution', 'Cẩn thận');
    case 'expert':
      return t(lang, 'High Risk', 'Cân nhắc kỹ');
    case 'unsafe':
      return t(lang, 'Protected', 'Được bảo vệ');
    case 'unknown':
      return t(lang, 'Unknown', 'Chưa rõ');
  }
}

export function stateLabel(state: PackageInstallState, lang: Language): string {
  switch (state) {
    case 'enabled':
      return t(lang, 'Active', 'Đang bật');
    case 'disabled':
      return t(lang, 'Disabled', 'Đã tắt');
    case 'uninstalledForUser':
      return t(lang, 'Removed', 'Đã gỡ');
  }
}

export function originLabel(origin: PackageOrigin, lang: Language): string {
  switch (origin) {
    case 'user':
      return t(lang, 'Installed App', 'App bạn cài');
    case 'system':
      return t(lang, 'System App', 'App hệ thống');
    case 'updatedSystem':
      return t(lang, 'System App (Updated)', 'App hệ thống (có cập nhật)');
  }
}

export function shortOriginLabel(origin: PackageOrigin, lang: Language): string {
  return origin === 'user' ? t(lang, 'Installed', 'Cài thêm') : t(lang, 'System', 'Hệ thống');
}

export function formatProfileLabel(userId: number, lang: Language): string {
  if (userId === 0) return t(lang, 'Main User', 'Người dùng chính');
  return t(lang, `User #${userId}`, `Người dùng #${userId}`);
}

export function formatBatteryStatus(raw: string | null | undefined, lang: Language): string {
  if (!raw) return '';
  switch (raw.trim().toLowerCase()) {
    case 'charging':
      return t(lang, 'Charging', 'Đang sạc');
    case 'discharging':
      return t(lang, 'On Battery', 'Đang dùng pin');
    case 'full':
      return t(lang, 'Full', 'Pin đầy');
    case 'not charging':
      return t(lang, 'Not Charging', 'Không sạc');
    default:
      return raw;
  }
}

export function formatBatteryHealth(raw: string | null | undefined, lang: Language): string {
  if (!raw) return '';
  switch (raw.trim().toLowerCase()) {
    case 'good':
      return t(lang, 'Good', 'Pin tốt');
    case 'overheat':
      return t(lang, 'Overheating', 'Pin quá nóng');
    case 'dead':
      return t(lang, 'Degraded', 'Pin chai');
    case 'over voltage':
      return t(lang, 'Over Voltage', 'Quá áp');
    case 'cold':
      return t(lang, 'Cold', 'Pin lạnh');
    default:
      return raw;
  }
}

export function formatPrivateDnsStatus(
  mode: string | null | undefined,
  specifier: string | null | undefined,
  lang: Language,
): string {
  if (!mode) return t(lang, 'Default', 'Mặc định');
  const m = mode.trim().toLowerCase();
  if (m === 'hostname' && specifier) return specifier;
  if (m === 'opportunistic') return t(lang, 'Automatic', 'Tự động');
  if (m === 'off') return t(lang, 'Off', 'Đang tắt');
  return mode;
}

export function formatProcessCategory(category: string, lang: Language): string {
  const c = category.trim().toLowerCase();
  if (c.includes('foreground')) return t(lang, 'In Use', 'Đang mở');
  if (c.includes('visible')) return t(lang, 'Visible', 'Hiển thị');
  if (c.includes('perceptible')) return t(lang, 'Active', 'Đang hoạt động');
  if (c.includes('service')) return t(lang, 'Background', 'Chạy nền');
  if (c.includes('persistent') || c.includes('native') || c.includes('system')) {
    return t(lang, 'System', 'Hệ thống');
  }
  if (c.includes('cached') || c.includes('previous')) return t(lang, 'Cached', 'Đang chờ');
  if (c.includes('backup')) return t(lang, 'Backup', 'Sao lưu');
  return category;
}

export function formatTweakLabel(raw: string, lang: Language): string {
  const s = raw.trim();
  const dnsHost = s.match(/^SetPrivateDns[:(]\s*hostname\s*[=:]\s*([^\s)]+)\)?$/i);
  if (dnsHost) {
    return t(
      lang,
      `Enable Private DNS (${dnsHost[1]})`,
      `Bật DNS chặn quảng cáo (${dnsHost[1]})`,
    );
  }
  if (/^SetPrivateDns[:(]\s*opportunistic\)?$/i.test(s)) {
    return t(lang, 'Set Private DNS to Automatic', 'Chuyển Private DNS sang Tự động');
  }
  if (/^SetPrivateDns[:(]\s*off\)?$/i.test(s)) {
    return t(lang, 'Turn Off Private DNS', 'Tắt Private DNS');
  }
  const anim = s.match(/^SetAnimationScales[:(]\s*([0-9.]+)/i);
  if (anim) {
    const num = Number.parseFloat(anim[1]);
    if (Number.isFinite(num)) {
      if (num === 0) return t(lang, 'Turn Off Screen Animations (0×)', 'Tắt hiệu ứng màn hình (0×)');
      if (Math.abs(num - 0.5) < 0.05) {
        return t(lang, 'Faster Screen Animations (0.5×)', 'Tăng tốc hiệu ứng màn hình (0.5×)');
      }
      if (Math.abs(num - 1) < 0.05) {
        return t(lang, 'Default Screen Animations (1.0×)', 'Đặt hiệu ứng màn hình về mặc định (1.0×)');
      }
      return t(lang, `Screen Animation Speed (${num.toFixed(1)}×)`, `Tốc độ hiệu ứng màn hình (${num.toFixed(1)}×)`);
    }
  }
  if (/^SafeReboot/i.test(s)) {
    return t(lang, 'Reboot Phone', 'Khởi động lại điện thoại');
  }
  return s;
}

export function formatTweakPrevState(raw: string | null | undefined, lang: Language): string | null {
  if (!raw) return null;
  const s = raw.trim();
  if (!s) return null;
  const dnsMatch = s.match(/^mode=([^,]+),\s*host=(.+)$/i);
  if (dnsMatch) {
    const mode = dnsMatch[1].trim();
    const host = dnsMatch[2].trim();
    return formatPrivateDnsStatus(mode, host === 'none' ? null : host, lang);
  }
  const animMatch = s.match(/^([0-9.]+)\/([0-9.]+)\/([0-9.]+)$/);
  if (animMatch) {
    const num = Number.parseFloat(animMatch[1]);
    if (Number.isFinite(num)) {
      if (num === 0) return t(lang, '0× (Off)', '0× (Đang tắt)');
      if (Math.abs(num - 1) < 0.05) return t(lang, '1.0× (Default)', '1.0× (Mặc định)');
      return `${num.toFixed(1)}×`;
    }
  }
  if (s.toLowerCase() === 'online') return t(lang, 'Connected', 'Đang kết nối');
  return s;
}

export function formatControlLabel(raw: string, lang: Language): string {
  const s = raw.trim();
  if (s === 'ClearData') {
    return t(lang, 'Clear All App Data', 'Xóa toàn bộ dữ liệu ứng dụng');
  }
  if (s === 'ClearCache') {
    return t(lang, 'Clear App Cache', 'Xóa bộ nhớ tạm');
  }
  if (s === 'AllowRestrictedSettings') {
    return t(
      lang,
      'Allow Restricted Settings (Android 13+)',
      'Mở khóa Cài đặt bị hạn chế (Android 13+)',
    );
  }
  const grantMatch = s.match(/^GrantPerm:(.+)$/i);
  if (grantMatch) {
    const perm = formatPermission(grantMatch[1].trim(), lang).label;
    return t(lang, `Allow permission: ${perm}`, `Cấp quyền: ${perm}`);
  }
  const revokeMatch = s.match(/^RevokePerm:(.+)$/i);
  if (revokeMatch) {
    const perm = formatPermission(revokeMatch[1].trim(), lang).label;
    return t(lang, `Turn off permission: ${perm}`, `Tắt quyền: ${perm}`);
  }
  return s;
}

export function actionLabel(action: string, lang: Language): string {
  switch (action) {
    case 'disable':
    case 'Disable':
      return t(lang, 'Disable', 'Tắt');
    case 'enable':
    case 'Enable':
      return t(lang, 'Enable', 'Bật lại');
    case 'remove':
    case 'UninstallForUser':
      return t(lang, 'Remove', 'Gỡ bỏ');
    case 'removeKeepData':
    case 'uninstallKeepData':
    case 'UninstallForUser(keep_data)':
      return t(lang, 'Remove (Keep Data)', 'Gỡ bỏ (Giữ dữ liệu)');
    case 'restore':
    case 'RestoreExisting':
      return t(lang, 'Restore', 'Khôi phục');
    case 'resetUpdates':
    case 'UninstallSystemUpdate':
      return t(lang, 'Reset Updates', 'Gỡ cập nhật');
    default:
      return action;
  }
}

export function historyActionLabel(raw: string, lang: Language): string {
  if (raw.startsWith('UninstallForUser')) return t(lang, 'Removed', 'Đã gỡ');
  if (raw === 'Disable') return t(lang, 'Disabled', 'Đã tắt');
  if (raw === 'Enable') return t(lang, 'Enabled', 'Đã bật lại');
  if (raw === 'RestoreExisting') return t(lang, 'Restored', 'Đã khôi phục');
  if (raw === 'UninstallSystemUpdate') return t(lang, 'Reset updates', 'Gỡ cập nhật');
  return t(lang, 'Updated', 'Đã cập nhật');
}

export function formatFormFactor(
  formFactor: string | null | undefined,
  lang: Language,
): string {
  switch (formFactor) {
    case 'phone':
      return t(lang, 'Phone', 'Điện thoại');
    case 'tablet':
      return t(lang, 'Tablet', 'Máy tính bảng');
    case 'androidTv':
      return 'Android TV';
    case 'googleTv':
      return 'Google TV';
    case 'tvBox':
      return 'TV Box';
    default:
      return t(lang, 'Unknown', 'Chưa xác định');
  }
}

export function isTvFormFactor(formFactor: string | null | undefined): boolean {
  return formFactor === 'androidTv' || formFactor === 'googleTv' || formFactor === 'tvBox';
}

export function progressVerb(action: string | null, lang: Language): string {
  switch (action) {
    case 'remove':
    case 'removeKeepData':
      return t(lang, 'Removing', 'Đang gỡ bỏ');
    case 'disable':
      return t(lang, 'Disabling', 'Đang tắt');
    case 'enable':
      return t(lang, 'Enabling', 'Đang bật lại');
    case 'restore':
      return t(lang, 'Restoring', 'Đang khôi phục');
    case 'resetUpdates':
      return t(lang, 'Resetting updates', 'Đang gỡ cập nhật');
    default:
      return t(lang, 'Processing', 'Đang xử lý');
  }
}

export function formatBytes(bytes: number): string {
  if (bytes >= 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024 * 1024)).toFixed(1)} GB`;
  if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  if (bytes >= 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${bytes} B`;
}

export function formatFriendlyDate(iso: string, lang: Language): string {
  const parsed = new Date(iso);
  if (Number.isNaN(parsed.getTime())) return iso;
  const pad = (n: number) => String(n).padStart(2, '0');
  const hh = pad(parsed.getHours());
  const mm = pad(parsed.getMinutes());
  if (lang === 'vi') {
    return `${pad(parsed.getDate())}/${pad(parsed.getMonth() + 1)}/${parsed.getFullYear()} · ${hh}:${mm}`;
  }
  const months = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
  return `${months[parsed.getMonth()]} ${pad(parsed.getDate())}, ${parsed.getFullYear()} · ${hh}:${mm}`;
}

export const APP_VERSION = '1.3.1';
export const APPDOCK_REPO_URL = 'https://github.com/phohoccode/AppDock';
export const APPDOCK_RELEASES_URL = 'https://github.com/phohoccode/AppDock/releases';

export const UAD_NG_NOTICE_EN =
  'Download plain-language descriptions for 5,000+ Android apps from the UAD-NG community (GPL-3.0). Reference only — never disables or removes apps on its own.';
export const UAD_NG_NOTICE_VI =
  'Tải thêm mô tả cho hơn 5.000 ứng dụng Android từ cộng đồng UAD-NG (giấy phép GPL-3.0). Chỉ dùng để giải thích ứng dụng làm gì — không bao giờ tự ý tắt hay gỡ app.';
