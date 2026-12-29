import type { Language } from '../types/ipc';
import { t } from './i18n';

export interface FriendlyInstaller {
  name: string;
  raw: string;
  known: boolean;
}

const KNOWN_INSTALLERS: Record<string, { en: string; vi: string }> = {
  'com.android.vending': { en: 'Google Play Store', vi: 'Google Play Store' },
  'com.google.android.packageinstaller': {
    en: 'Package Installer (APK)',
    vi: 'Trình cài đặt gói (APK)',
  },
  'com.android.packageinstaller': {
    en: 'Package Installer (APK)',
    vi: 'Trình cài đặt gói (APK)',
  },
  'com.android.shell': { en: 'ADB / USB Install', vi: 'Cài qua ADB / Máy tính' },
  'com.heytap.market': { en: 'OPPO App Market', vi: 'Chợ ứng dụng OPPO' },
  'com.oppo.market': { en: 'OPPO App Market', vi: 'Chợ ứng dụng OPPO' },
  'com.oplus.appmarket': { en: 'OPPO App Market', vi: 'Chợ ứng dụng OPPO' },
  'com.sec.android.app.samsungapps': { en: 'Samsung Galaxy Store', vi: 'Samsung Galaxy Store' },
  'com.xiaomi.mipicks': { en: 'Xiaomi GetApps', vi: 'Xiaomi GetApps' },
  'com.xiaomi.discover': { en: 'Xiaomi System Updater', vi: 'Cập nhật hệ thống Xiaomi' },
  'com.huawei.appmarket': { en: 'Huawei AppGallery', vi: 'Huawei AppGallery' },
  'com.vivo.appstore': { en: 'Vivo V-Appstore', vi: 'Vivo V-Appstore' },
  'com.bbk.appstore': { en: 'Vivo V-Appstore', vi: 'Vivo V-Appstore' },
  'org.fdroid.fdroid': { en: 'F-Droid', vi: 'F-Droid' },
  'com.amazon.venezia': { en: 'Amazon Appstore', vi: 'Amazon Appstore' },
  'com.aurora.store': { en: 'Aurora Store', vi: 'Aurora Store' },
  'com.facebook.system': { en: 'Meta App Installer', vi: 'Trình cài đặt Meta' },
  'com.facebook.appmanager': { en: 'Meta App Manager', vi: 'Trình quản lý Meta' },
};

export function formatInstallerName(
  installerPackage: string | null | undefined,
  lang: Language,
): FriendlyInstaller | null {
  if (!installerPackage) return null;
  const raw = installerPackage.trim();
  if (!raw) return null;
  const hit = KNOWN_INSTALLERS[raw];
  if (hit) {
    return { name: lang === 'vi' ? hit.vi : hit.en, raw, known: true };
  }
  return { name: raw, raw, known: false };
}

export function formatShortTimestamp(raw: string | null | undefined, lang: Language): string {
  if (!raw) return '-';
  const trimmed = raw.trim();
  if (!trimmed) return '-';
  // dumpsys outputs "YYYY-MM-DD HH:MM:SS"
  const m = trimmed.match(/^(\d{4})-(\d{2})-(\d{2})/);
  if (!m) return trimmed;
  const [, yyyy, mm, dd] = m;
  if (lang === 'vi') return `${dd}/${mm}/${yyyy}`;
  const months = [
    'Jan',
    'Feb',
    'Mar',
    'Apr',
    'May',
    'Jun',
    'Jul',
    'Aug',
    'Sep',
    'Oct',
    'Nov',
    'Dec',
  ];
  const monthIdx = Number.parseInt(mm, 10) - 1;
  const mon = months[monthIdx] ?? mm;
  return `${mon} ${Number.parseInt(dd, 10)}, ${yyyy}`;
}

export function recoveryCapabilityText(
  origin: 'user' | 'system' | 'updatedSystem',
  state: 'enabled' | 'disabled' | 'uninstalledForUser',
  safetyLocked: boolean,
  lang: Language,
): string {
  if (safetyLocked) {
    return t(
      lang,
      'Essential system component — locked automatically to keep your phone stable.',
      'Ứng dụng quan trọng của máy — AppDock tự khóa để tránh gây lỗi hoặc treo máy.',
    );
  }
  if (origin === 'user') {
    return t(
      lang,
      'Disabling can be reversed anytime. Removing permanently deletes app data (logins, messages, files).',
      'Tắt có thể bật lại ngay. Gỡ bỏ sẽ xóa vĩnh viễn toàn bộ dữ liệu bên trong ứng dụng.',
    );
  }
  if (state === 'uninstalledForUser') {
    return t(
      lang,
      'System app — can be restored anytime without resetting your phone.',
      'Ứng dụng hệ thống — có thể khôi phục lại bất cứ lúc nào mà không cần đặt lại máy.',
    );
  }
  return t(
    lang,
    'Can be turned back on or restored anytime in Recovery (app data is not backed up).',
    'Có thể bật lại hoặc khôi phục bất cứ lúc nào trong mục Khôi phục (không sao lưu dữ liệu bên trong).',
  );
}
