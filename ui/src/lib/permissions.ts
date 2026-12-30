import type { Language } from '../types/ipc';

export interface FriendlyPermission {
  raw: string;
  label: string;
  sensitive: boolean;
}

interface PermDef {
  en: string;
  vi: string;
  sensitive?: boolean;
}

const KNOWN_PERMISSIONS: Record<string, PermDef> = {
  // Sensitive / Privacy-critical permissions
  CAMERA: { en: 'Camera (photos & video)', vi: 'Chụp ảnh & quay video', sensitive: true },
  RECORD_AUDIO: { en: 'Microphone (record audio)', vi: 'Ghi âm (Micrô)', sensitive: true },
  ACCESS_FINE_LOCATION: { en: 'Precise location (GPS)', vi: 'Vị trí chính xác (GPS)', sensitive: true },
  ACCESS_COARSE_LOCATION: { en: 'Approximate location', vi: 'Vị trí gần đúng', sensitive: true },
  ACCESS_BACKGROUND_LOCATION: {
    en: 'Location in background',
    vi: 'Truy cập vị trí khi chạy nền',
    sensitive: true,
  },
  READ_CONTACTS: { en: 'Read contacts', vi: 'Đọc danh bạ', sensitive: true },
  WRITE_CONTACTS: { en: 'Modify contacts', vi: 'Chỉnh sửa danh bạ', sensitive: true },
  READ_CALL_LOG: { en: 'Read call history', vi: 'Đọc lịch sử cuộc gọi', sensitive: true },
  WRITE_CALL_LOG: { en: 'Modify call history', vi: 'Chỉnh sửa lịch sử cuộc gọi', sensitive: true },
  CALL_PHONE: { en: 'Make phone calls', vi: 'Gọi điện thoại trực tiếp', sensitive: true },
  ANSWER_PHONE_CALLS: { en: 'Answer phone calls', vi: 'Trả lời cuộc gọi', sensitive: true },
  READ_PHONE_STATE: { en: 'Read phone status & ID', vi: 'Xem trạng thái & thông tin máy', sensitive: true },
  READ_PHONE_NUMBERS: { en: 'Read phone numbers', vi: 'Đọc số điện thoại', sensitive: true },
  READ_SMS: { en: 'Read SMS messages', vi: 'Đọc tin nhắn SMS', sensitive: true },
  SEND_SMS: { en: 'Send SMS messages', vi: 'Gửi tin nhắn SMS', sensitive: true },
  RECEIVE_SMS: { en: 'Receive SMS messages', vi: 'Nhận tin nhắn SMS', sensitive: true },
  RECEIVE_MMS: { en: 'Receive MMS messages', vi: 'Nhận tin nhắn đa phương tiện (MMS)', sensitive: true },
  READ_CALENDAR: { en: 'Read calendar', vi: 'Đọc lịch', sensitive: true },
  WRITE_CALENDAR: { en: 'Modify calendar', vi: 'Thêm/sửa sự kiện lịch', sensitive: true },
  READ_EXTERNAL_STORAGE: { en: 'Read photos & files', vi: 'Đọc ảnh, video & tệp', sensitive: true },
  WRITE_EXTERNAL_STORAGE: { en: 'Save & edit files', vi: 'Lưu & chỉnh sửa tệp trên máy', sensitive: true },
  MANAGE_EXTERNAL_STORAGE: { en: 'Manage all files on device', vi: 'Quản lý toàn bộ tệp trên máy', sensitive: true },
  READ_MEDIA_IMAGES: { en: 'Access photos', vi: 'Truy cập ảnh', sensitive: true },
  READ_MEDIA_VIDEO: { en: 'Access videos', vi: 'Truy cập video', sensitive: true },
  READ_MEDIA_AUDIO: { en: 'Access music & audio', vi: 'Truy cập nhạc & âm thanh', sensitive: true },
  READ_MEDIA_VISUAL_USER_SELECTED: {
    en: 'Selected photos & videos',
    vi: 'Ảnh & video bạn đã chọn',
    sensitive: true,
  },
  ACCESS_MEDIA_LOCATION: {
    en: 'Read photo & video locations',
    vi: 'Đọc vị trí trong ảnh & video',
    sensitive: true,
  },
  SYSTEM_ALERT_WINDOW: {
    en: 'Display over other apps',
    vi: 'Hiển thị đè lên ứng dụng khác',
    sensitive: true,
  },
  REQUEST_INSTALL_PACKAGES: {
    en: 'Install other apps',
    vi: 'Cài đặt ứng dụng khác',
    sensitive: true,
  },
  REQUEST_DELETE_PACKAGES: {
    en: 'Request app uninstall',
    vi: 'Yêu cầu gỡ ứng dụng',
    sensitive: true,
  },
  PACKAGE_USAGE_STATS: {
    en: 'View app usage history',
    vi: 'Xem lịch sử sử dụng ứng dụng',
    sensitive: true,
  },
  QUERY_ALL_PACKAGES: {
    en: 'View all installed apps',
    vi: 'Xem danh sách ứng dụng đã cài',
    sensitive: true,
  },
  BODY_SENSORS: { en: 'Body sensors', vi: 'Cảm biến sức khỏe', sensitive: true },
  BODY_SENSORS_BACKGROUND: {
    en: 'Body sensors in background',
    vi: 'Cảm biến sức khỏe chạy nền',
    sensitive: true,
  },
  ACTIVITY_RECOGNITION: { en: 'Physical activity', vi: 'Nhận diện hoạt động thể chất', sensitive: true },
  UWB_RANGING: { en: 'Ultra-wideband nearby distance', vi: 'Đo khoảng cách gần (UWB)' },
  WRITE_SETTINGS: { en: 'Modify system settings', vi: 'Thay đổi cài đặt hệ thống', sensitive: true },

  // Common everyday permissions
  POST_NOTIFICATIONS: { en: 'Send notifications', vi: 'Gửi thông báo' },
  INTERNET: { en: 'Internet access', vi: 'Truy cập Internet' },
  ACCESS_NETWORK_STATE: { en: 'View network connection', vi: 'Xem trạng thái mạng' },
  CHANGE_NETWORK_STATE: { en: 'Change network state', vi: 'Thay đổi kết nối mạng' },
  ACCESS_WIFI_STATE: { en: 'View Wi-Fi connections', vi: 'Xem kết nối Wi-Fi' },
  CHANGE_WIFI_STATE: { en: 'Turn Wi-Fi on or off', vi: 'Bật/tắt & thay đổi Wi-Fi' },
  CHANGE_WIFI_MULTICAST_STATE: { en: 'Receive Wi-Fi multicast', vi: 'Nhận tín hiệu mạng nội bộ (Wi-Fi)' },
  BLUETOOTH: { en: 'Bluetooth access', vi: 'Kết nối Bluetooth' },
  BLUETOOTH_ADMIN: { en: 'Manage Bluetooth settings', vi: 'Quản lý cài đặt Bluetooth' },
  BLUETOOTH_CONNECT: { en: 'Connect to Bluetooth devices', vi: 'Kết nối thiết bị Bluetooth' },
  BLUETOOTH_SCAN: { en: 'Find nearby Bluetooth devices', vi: 'Tìm thiết bị Bluetooth gần đây' },
  BLUETOOTH_ADVERTISE: { en: 'Broadcast via Bluetooth', vi: 'Phát tín hiệu Bluetooth' },
  NEARBY_WIFI_DEVICES: { en: 'Find nearby Wi-Fi devices', vi: 'Tìm thiết bị Wi-Fi gần đây' },
  NFC: { en: 'NFC contactless access', vi: 'Dùng kết nối chạm NFC' },
  RECEIVE_BOOT_COMPLETED: { en: 'Run at device startup', vi: 'Tự khởi chạy khi bật máy' },
  WAKE_LOCK: { en: 'Prevent phone from sleeping', vi: 'Giữ máy không tự tắt màn hình' },
  VIBRATE: { en: 'Control vibration', vi: 'Điều khiển rung' },
  FLASHLIGHT: { en: 'Control flashlight', vi: 'Bật/tắt đèn pin' },
  FOREGROUND_SERVICE: { en: 'Run foreground service', vi: 'Chạy tác vụ nền có thông báo' },
  FOREGROUND_SERVICE_DATA_SYNC: { en: 'Sync data in background', vi: 'Đồng bộ dữ liệu chạy nền' },
  FOREGROUND_SERVICE_MEDIA_PLAYBACK: { en: 'Play media in background', vi: 'Phát nhạc/video chạy nền' },
  FOREGROUND_SERVICE_LOCATION: { en: 'Track location in background', vi: 'Định vị chạy nền' },
  REQUEST_IGNORE_BATTERY_OPTIMIZATIONS: {
    en: 'Ignore battery optimization',
    vi: 'Bỏ qua tối ưu pin để chạy nền',
  },
  SCHEDULE_EXACT_ALARM: { en: 'Set exact alarms & reminders', vi: 'Đặt báo thức & lịch nhắc chính xác' },
  USE_EXACT_ALARM: { en: 'Set exact alarms', vi: 'Đặt báo thức chính xác' },
  SET_ALARM: { en: 'Set alarm', vi: 'Đặt báo thức' },
  SET_WALLPAPER: { en: 'Change wallpaper', vi: 'Đổi hình nền' },
  USE_BIOMETRIC: { en: 'Use fingerprint / face unlock', vi: 'Dùng vân tay / khuôn mặt' },
  USE_FINGERPRINT: { en: 'Use fingerprint', vi: 'Dùng cảm biến vân tay' },
  MODIFY_AUDIO_SETTINGS: { en: 'Change audio settings', vi: 'Điều chỉnh âm thanh' },
  GET_ACCOUNTS: { en: 'View accounts on device', vi: 'Xem tài khoản trên máy' },
  MANAGE_ACCOUNTS: { en: 'Manage accounts on device', vi: 'Quản lý tài khoản trên máy' },
  AUTHENTICATE_ACCOUNTS: { en: 'Create & sign in accounts', vi: 'Xác thực tài khoản trên máy' },
  USE_CREDENTIALS: { en: 'Use account credentials', vi: 'Sử dụng đăng nhập tài khoản' },
  READ_SYNC_SETTINGS: { en: 'Read sync settings', vi: 'Xem cài đặt đồng bộ' },
  WRITE_SYNC_SETTINGS: { en: 'Toggle auto-sync', vi: 'Bật/tắt tự động đồng bộ' },
  GET_PACKAGE_SIZE: { en: 'Measure app storage size', vi: 'Xem dung lượng ứng dụng' },
  GET_TASKS: { en: 'View running apps', vi: 'Xem ứng dụng đang mở' },
  REORDER_TASKS: { en: 'Reorder running apps', vi: 'Chuyển đổi ứng dụng đang mở' },
  KILL_BACKGROUND_PROCESSES: { en: 'Close background apps', vi: 'Đóng ứng dụng chạy nền' },
  EXPAND_STATUS_BAR: { en: 'Open/close status bar', vi: 'Mở/đóng thanh thông báo' },
  INSTALL_SHORTCUT: { en: 'Add home screen shortcuts', vi: 'Tạo lối tắt ngoài màn hình chính' },
  UNINSTALL_SHORTCUT: { en: 'Remove home screen shortcuts', vi: 'Xóa lối tắt màn hình chính' },
  DOWNLOAD_WITHOUT_NOTIFICATION: { en: 'Download files silently', vi: 'Tải tệp ngầm không báo' },
  ACCESS_NOTIFICATION_POLICY: { en: 'Control Do Not Disturb', vi: 'Điều khiển chế độ Không làm phiền' },
  HIGH_SAMPLING_RATE_SENSORS: { en: 'High-speed motion sensors', vi: 'Cảm biến chuyển động độ nhạy cao' },

  // Common Google / Play / Vendor permissions (matched by full string)
  'com.android.vending.BILLING': {
    en: 'Google Play in-app purchases',
    vi: 'Thanh toán trong ứng dụng (Google Play)',
  },
  'com.android.vending.CHECK_LICENSE': {
    en: 'Verify Google Play license',
    vi: 'Kiểm tra bản quyền Google Play',
  },
  'com.google.android.c2dm.permission.RECEIVE': {
    en: 'Receive Google push notifications',
    vi: 'Nhận thông báo đẩy (Google)',
  },
  'com.google.android.gms.permission.AD_ID': {
    en: 'Access advertising ID',
    vi: 'Dùng mã định danh quảng cáo',
  },
  'com.google.android.finsky.permission.BIND_GET_INSTALL_REFERRER_SERVICE': {
    en: 'Read Play Store install source',
    vi: 'Xem nguồn tải từ Google Play',
  },
  'com.google.android.providers.gsf.permission.READ_GSERVICES': {
    en: 'Read Google services config',
    vi: 'Đọc cấu hình dịch vụ Google',
  },
};

function humanizeUnknownPermission(raw: string): string {
  const short = raw.includes('.permission.')
    ? raw.slice(raw.lastIndexOf('.permission.') + '.permission.'.length)
    : raw.includes('.')
      ? raw.slice(raw.lastIndexOf('.') + 1)
      : raw;
  const words = short
    .split(/[_\-]+/)
    .filter(Boolean)
    .map((w) => w.charAt(0).toUpperCase() + w.slice(1).toLowerCase());
  return words.length > 0 ? words.join(' ') : raw;
}

export function formatPermission(raw: string, lang: Language): FriendlyPermission {
  const exact = KNOWN_PERMISSIONS[raw];
  if (exact) {
    return {
      raw,
      label: lang === 'vi' ? exact.vi : exact.en,
      sensitive: Boolean(exact.sensitive),
    };
  }
  const stripped = raw.replace(/^android\.permission\./, '');
  const standard = KNOWN_PERMISSIONS[stripped];
  if (standard) {
    return {
      raw,
      label: lang === 'vi' ? standard.vi : standard.en,
      sensitive: Boolean(standard.sensitive),
    };
  }
  // Vendor badge/shortcut/receiver permissions
  if (raw.endsWith('.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION')) {
    return {
      raw,
      label: lang === 'vi' ? 'Nhận sự kiện nội bộ của ứng dụng' : 'Internal app event receiver',
      sensitive: false,
    };
  }
  if (raw.includes('BADGE_COUNT') || raw.includes('UPDATE_BADGE') || raw.includes('CHANGE_BADGE')) {
    return {
      raw,
      label: lang === 'vi' ? 'Hiển thị chấm số trên biểu tượng' : 'Show notification badge count',
      sensitive: false,
    };
  }
  return {
    raw,
    label: humanizeUnknownPermission(stripped),
    sensitive: false,
  };
}

export function formatPermissionList(raws: string[], lang: Language): FriendlyPermission[] {
  const items = raws.map((r) => formatPermission(r, lang));
  items.sort((a, b) => {
    if (a.sensitive !== b.sensitive) return a.sensitive ? -1 : 1;
    return a.label.localeCompare(b.label, lang === 'vi' ? 'vi' : 'en');
  });
  return items;
}

export type PermissionGroupId =
  | 'camera'
  | 'microphone'
  | 'location'
  | 'contacts'
  | 'sms'
  | 'callLogs'
  | 'files'
  | 'notifications'
  | 'accessibility'
  | 'overlay'
  | 'installApps'
  | 'background'
  | 'deviceAdmin'
  | 'other';

export interface PermissionGroupInfo {
  id: PermissionGroupId;
  labelEn: string;
  labelVi: string;
}

export const PERMISSION_GROUPS: Record<PermissionGroupId, PermissionGroupInfo> = {
  camera: { id: 'camera', labelEn: 'Camera', labelVi: 'Máy ảnh' },
  microphone: { id: 'microphone', labelEn: 'Microphone', labelVi: 'Micrô' },
  location: { id: 'location', labelEn: 'Location', labelVi: 'Vị trí' },
  contacts: { id: 'contacts', labelEn: 'Contacts', labelVi: 'Danh bạ' },
  sms: { id: 'sms', labelEn: 'SMS & MMS', labelVi: 'Tin nhắn SMS/MMS' },
  callLogs: { id: 'callLogs', labelEn: 'Call Logs & Phone', labelVi: 'Cuộc gọi' },
  files: { id: 'files', labelEn: 'Files & Media', labelVi: 'Tệp & Ảnh/Video' },
  notifications: { id: 'notifications', labelEn: 'Notifications', labelVi: 'Thông báo' },
  accessibility: { id: 'accessibility', labelEn: 'Accessibility', labelVi: 'Trợ năng' },
  overlay: { id: 'overlay', labelEn: 'Display Over Apps', labelVi: 'Hiển thị đè màn hình' },
  installApps: { id: 'installApps', labelEn: 'Install Unknown Apps', labelVi: 'Cài ứng dụng khác' },
  background: { id: 'background', labelEn: 'Background Activity', labelVi: 'Chạy nền' },
  deviceAdmin: { id: 'deviceAdmin', labelEn: 'Device Admin', labelVi: 'Quản trị thiết bị' },
  other: { id: 'other', labelEn: 'Other Permissions', labelVi: 'Quyền khác' },
};

export function classifyPermissionGroup(raw: string): PermissionGroupId {
  const p = raw.toUpperCase();
  if (p.includes('CAMERA')) return 'camera';
  if (p.includes('RECORD_AUDIO') || p.includes('MICROPHONE')) return 'microphone';
  if (p.includes('LOCATION')) return 'location';
  if (p.includes('CONTACTS')) return 'contacts';
  if (p.includes('SMS') || p.includes('MMS')) return 'sms';
  if (p.includes('CALL_LOG') || p.includes('CALL_PHONE') || p.includes('ANSWER_PHONE')) return 'callLogs';
  if (p.includes('STORAGE') || p.includes('READ_MEDIA_')) return 'files';
  if (p.includes('NOTIFICATION')) return 'notifications';
  if (p.includes('ACCESSIBILITY')) return 'accessibility';
  if (p.includes('SYSTEM_ALERT_WINDOW')) return 'overlay';
  if (p.includes('REQUEST_INSTALL_PACKAGES')) return 'installApps';
  if (p.includes('DEVICE_ADMIN') || p.includes('BIND_DEVICE_ADMIN')) return 'deviceAdmin';
  if (
    p.includes('BOOT_COMPLETED') ||
    p.includes('WAKE_LOCK') ||
    p.includes('FOREGROUND_SERVICE') ||
    p.includes('BATTERY_OPTIMIZATIONS') ||
    p.includes('BACKGROUND')
  ) {
    return 'background';
  }
  return 'other';
}
