import { useState } from 'react';
import { ArrowRight, QrCode, Radar, Smartphone, Wifi } from 'lucide-react';
import { desktopApi } from '../../api/tauri';
import { t } from '../../lib/i18n';
import { useAppStore } from '../../store/useAppStore';
import type { WirelessServiceDto } from '../../types/ipc';
import {
  AppleButton,
  AppleCard,
  AppleDisclosure,
  AppleInput,
  PillBadge,
} from '../../components/AppleControls';

export function WirelessSettingsSection() {
  const lang = useAppStore((s) => s.lang);
  const activeDevice = useAppStore((s) => s.activeDevice);
  const setActiveTab = useAppStore((s) => s.setActiveTab);
  const setQrPairingOpen = useAppStore((s) => s.setQrPairingOpen);
  const pushToast = useAppStore((s) => s.pushToast);
  const qrUnavailableOnActive = activeDevice?.capabilities?.supportsQrPairing === false;

  const [wifiEndpoint, setWifiEndpoint] = useState('');
  const [pairEndpoint, setPairEndpoint] = useState('');
  const [pairCode, setPairCode] = useState('');
  const [mdnsScanning, setMdnsScanning] = useState(false);
  const [connectingWifi, setConnectingWifi] = useState(false);
  const [pairingWifi, setPairingWifi] = useState(false);
  const [discoveredServices, setDiscoveredServices] = useState<WirelessServiceDto[] | null>(null);
  const [devGuideOpen, setDevGuideOpen] = useState(false);
  const [manualOpen, setManualOpen] = useState(false);

  const handleDiscoverMdns = async () => {
    setMdnsScanning(true);
    try {
      const list = await desktopApi.discoverWirelessDevices();
      setDiscoveredServices(list);
      if (list.length === 0) {
        pushToast({
          level: 'info',
          en: 'No phones found on this Wi-Fi. Make sure "Wireless debugging" is turned on and both devices share the same Wi-Fi.',
          vi: 'Chưa thấy máy nào trong mạng Wi-Fi này. Hãy kiểm tra đã bật "Gỡ lỗi không dây" trên điện thoại và dùng chung Wi-Fi với máy tính.',
        });
      }
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    } finally {
      setMdnsScanning(false);
    }
  };

  const handleConnectWifi = async () => {
    const ep = wifiEndpoint.trim();
    if (!ep) {
      pushToast({
        level: 'error',
        en: 'Enter the address shown on your device (for example 192.168.1.42:5555).',
        vi: 'Vui lòng nhập dòng địa chỉ hiện trên máy/TV (ví dụ 192.168.1.42:5555).',
      });
      return;
    }
    setConnectingWifi(true);
    try {
      await desktopApi.connectWifi(ep);
      setWifiEndpoint('');
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    } finally {
      setConnectingWifi(false);
    }
  };

  const handlePairWifi = async () => {
    const ep = pairEndpoint.trim();
    const code = pairCode.trim();
    if (!ep || !code) {
      pushToast({
        level: 'error',
        en: 'Enter both the IP:Port address and the 6-digit code shown on your phone.',
        vi: 'Vui lòng nhập đủ địa chỉ IP:Cổng và mã 6 số hiện trên điện thoại.',
      });
      return;
    }
    setPairingWifi(true);
    try {
      await desktopApi.pairWireless(ep, code);
      setPairCode('');
      setPairEndpoint('');
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    } finally {
      setPairingWifi(false);
    }
  };

  return (
        <div>
          <h2 className="type-section-label px-1 mb-1.5">
            {t(lang, 'Wireless Connection (Wi-Fi)', 'Kết nối không dây (Wi-Fi)')}
          </h2>
          <AppleCard padded={false} className="divide-y divide-[var(--border)]">
            {/* Active Connected Device Status Strip */}
            {activeDevice && (
              <div className="px-4 py-3 bg-[var(--success-soft)]/55 flex flex-wrap items-center justify-between gap-2.5">
                <div className="flex items-center gap-2.5 min-w-0 flex-1">
                  <span
                    aria-hidden="true"
                    className="w-2.5 h-2.5 rounded-full bg-[var(--success)] shrink-0"
                  />
                  {activeDevice.connection === 'usb' ? (
                    <Smartphone size={15} className="text-[var(--success)] shrink-0" />
                  ) : (
                    <Wifi size={15} className="text-[var(--success)] shrink-0" />
                  )}
                  <div className="min-w-0 flex-1">
                    <div className="flex flex-wrap items-center gap-1.5">
                      <span className="type-subheadline font-semibold text-[var(--text-primary)] truncate">
                        {activeDevice.displayName}
                      </span>
                      <PillBadge
                        label={
                          activeDevice.connection === 'usb'
                            ? t(lang, 'Connected (USB)', 'Đang kết nối (USB)')
                            : t(lang, 'Connected (Wi-Fi)', 'Đang kết nối (Wi-Fi)')
                        }
                        tone="success"
                      />
                    </div>
                    <div className="type-footnote text-[var(--text-muted)] truncate mt-0.5">
                      {activeDevice.connection !== 'usb' && (
                        <>
                          <span className="font-mono-code text-[var(--text-secondary)]">
                            {activeDevice.transportSerial}
                          </span>
                          {' · '}
                        </>
                      )}
                      Android {activeDevice.androidRelease} (SDK {activeDevice.sdkInt})
                    </div>
                  </div>
                </div>
                <AppleButton
                  variant="secondary"
                  size="compact"
                  icon={<ArrowRight size={13} className="text-[var(--text-muted)]" />}
                  onClick={() => setActiveTab('apps')}
                >
                  {t(lang, 'Open Apps', 'Mở danh sách ứng dụng')}
                </AppleButton>
              </div>
            )}

            {/* Primary Card: Easiest Flow First (QR Code + Auto Find on Wi-Fi) */}
            <div className="px-4 py-3.5 flex flex-col gap-3">
              <div>
                <div className="type-subheadline font-semibold text-[var(--text-primary)]">
                  {t(
                    lang,
                    'Connect Your Phone Over Wi-Fi (No Cable Needed)',
                    'Kết nối điện thoại qua Wi-Fi (Không cần dây cáp)',
                  )}
                </div>
                <p className="type-footnote text-[var(--text-muted)] mt-0.5 leading-relaxed">
                  {t(
                    lang,
                    'Make sure your computer and phone are on the same Wi-Fi. For first-time setup (Android 11+), scan the QR code to pair and connect automatically.',
                    'Đảm bảo máy tính và điện thoại dùng chung một mạng Wi-Fi. Lần đầu kết nối (Android 11 trở lên), chỉ cần quét mã QR là máy tự ghép và kết nối.',
                  )}
                </p>
              </div>

              <div className="flex flex-wrap items-center gap-2">
                <AppleButton
                  variant="primary"
                  disabled={qrUnavailableOnActive}
                  title={
                    qrUnavailableOnActive
                      ? t(
                          lang,
                          'This device does not support QR code scanning. Use "Manual Connection / Android TV" below.',
                          'Thiết bị này không có camera để quét QR. Hãy mở mục "Kết nối thủ công / Android TV" ở dưới.',
                        )
                      : undefined
                  }
                  icon={<QrCode size={15} />}
                  onClick={() => setQrPairingOpen(true)}
                >
                  {t(lang, 'Connect with QR Code', 'Quét mã QR để kết nối')}
                </AppleButton>

                <AppleButton
                  variant="secondary"
                  loading={mdnsScanning}
                  icon={<Radar size={15} className="text-[var(--text-muted)]" />}
                  onClick={() => void handleDiscoverMdns()}
                >
                  {mdnsScanning
                    ? t(lang, 'Searching Wi-Fi', 'Đang tìm trên Wi-Fi')
                    : t(lang, 'Find Phone on Wi-Fi', 'Tìm máy cùng Wi-Fi')}
                </AppleButton>
              </div>

              {discoveredServices && discoveredServices.length > 0 && (
                <div className="pt-2 border-t border-[var(--border)] flex flex-col gap-1.5">
                  <div className="type-footnote font-semibold text-[var(--text-muted)]">
                    {t(
                      lang,
                      'Devices Found on Your Wi-Fi',
                      'Thiết bị tìm thấy trong cùng mạng Wi-Fi',
                    )}{' '}
                    ({discoveredServices.length})
                  </div>
                  {discoveredServices.map((svc) => (
                    <div
                      key={`${svc.kind}-${svc.endpoint}`}
                      className="flex flex-wrap items-center justify-between gap-2 py-1 text-[14px]"
                    >
                      <div className="flex items-center gap-2 min-w-0">
                        <span className="font-mono-code text-[13.5px] text-[var(--text-primary)]">
                          {svc.endpoint}
                        </span>
                        <PillBadge
                          label={
                            svc.kind === 'tlsConnect'
                              ? t(lang, 'Ready', 'Sẵn sàng')
                              : t(lang, 'Needs 6-digit Code', 'Cần nhập mã 6 số')
                          }
                          tone={svc.kind === 'tlsConnect' ? 'success' : 'warning'}
                        />
                      </div>
                      {svc.kind === 'tlsConnect' ? (
                        <AppleButton
                          variant="primary"
                          size="compact"
                          icon={<Wifi size={12.5} />}
                          onClick={() => {
                            setWifiEndpoint(svc.endpoint);
                            void desktopApi.connectWifi(svc.endpoint);
                          }}
                        >
                          {t(lang, 'Connect Now', 'Kết nối ngay')}
                        </AppleButton>
                      ) : (
                        <AppleButton
                          variant="secondary"
                          size="compact"
                          onClick={() => {
                            setPairEndpoint(svc.endpoint);
                            setManualOpen(true);
                          }}
                        >
                          {t(lang, 'Enter 6-digit Code', 'Nhập mã 6 số')}
                        </AppleButton>
                      )}
                    </div>
                  ))}
                </div>
              )}

              {/* Simple 3-step guide */}
              <ol className="rounded-[var(--radius-inner)] bg-[var(--bg-surface)] border border-[var(--hairline)] px-3.5 py-2.5 text-[12.5px] text-[var(--text-secondary)] space-y-1.5 list-decimal list-inside leading-relaxed">
                <li>
                  {t(
                    lang,
                    'On your phone, open Settings → Developer options → turn on Wireless debugging.',
                    'Trên điện thoại, mở Cài đặt → Tùy chọn nhà phát triển → bật Gỡ lỗi không dây.',
                  )}
                </li>
                <li>
                  {t(
                    lang,
                    'Click "Connect with QR Code" above, then tap "Pair device with QR code" on your phone to scan.',
                    'Bấm "Quét mã QR để kết nối" ở trên, rồi chọn "Ghép nối thiết bị bằng mã QR" trên điện thoại để quét.',
                  )}
                </li>
                <li>
                  {t(
                    lang,
                    'Connected before? Skip the QR code — just click "Find Phone on Wi-Fi" and pick your phone.',
                    'Đã từng kết nối trước đây? Không cần quét lại QR — bấm "Tìm máy cùng Wi-Fi" rồi chọn máy của bạn.',
                  )}
                </li>
              </ol>

              {/* Expandable Developer Options unlock guide for mainstream users */}
              <AppleDisclosure
                title={t(
                  lang,
                  "Can't find Developer options? See how to turn it on",
                  'Chưa thấy mục Tùy chọn nhà phát triển? Xem cách bật',
                )}
                open={devGuideOpen}
                onToggle={() => setDevGuideOpen((v) => !v)}
                titleClassName="type-footnote font-medium text-[var(--accent-text)] hover:underline"
              >
                <div className="rounded-[var(--radius-inner)] bg-[var(--bg-surface)] border border-[var(--hairline)] px-3.5 py-2.5 text-[12px] text-[var(--text-secondary)] space-y-1.5 leading-relaxed">
                  <div>
                    <strong className="text-[var(--text-primary)]">Samsung / Google Pixel:</strong>{' '}
                    {t(
                      lang,
                      'Settings → About phone → Software information → tap "Build number" 7 times.',
                      'Cài đặt → Giới thiệu điện thoại → Thông tin phần mềm → chạm liên tiếp 7 lần vào "Số bản dựng".',
                    )}
                  </div>
                  <div>
                    <strong className="text-[var(--text-primary)]">OPPO / Realme / OnePlus:</strong>{' '}
                    {t(
                      lang,
                      'Settings → About device → Version → tap "Build number" (or Version number) 7 times.',
                      'Cài đặt → Giới thiệu thiết bị → Phiên bản → chạm 7 lần vào "Số bản dựng" (hoặc Số phiên bản).',
                    )}
                  </div>
                  <div>
                    <strong className="text-[var(--text-primary)]">Xiaomi / Redmi / POCO:</strong>{' '}
                    {t(
                      lang,
                      'Settings → About phone → tap "OS version" (HyperOS / MIUI version) 7 times.',
                      'Cài đặt → Giới thiệu điện thoại → chạm 7 lần vào "Phiên bản OS" (HyperOS / MIUI).',
                    )}
                  </div>
                  <div className="text-[var(--text-muted)]">
                    {t(
                      lang,
                      'Once you see "You are now a developer!", go back to Settings → System (or Additional settings) → Developer options.',
                      'Khi thấy thông báo "Bạn đã là nhà phát triển", quay lại Cài đặt → Hệ thống (hoặc Cài đặt bổ sung) → Tùy chọn nhà phát triển.',
                    )}
                  </div>
                </div>
              </AppleDisclosure>
            </div>

            {/* Secondary Collapsible Card: Manual Entry / Android TV */}
            <div className="px-4 py-3">
              <AppleDisclosure
                title={t(
                  lang,
                  'Manual Connection / Android TV (IP address or 6-digit code)',
                  'Kết nối thủ công / Android TV (Nhập IP hoặc mã 6 số)',
                )}
                open={manualOpen}
                onToggle={() => setManualOpen((v) => !v)}
                titleClassName="type-subheadline font-medium text-[var(--text-primary)]"
              >
                <div className="pt-2 flex flex-col gap-4">
                  {/* Option A: 6-digit Pairing Code */}
                  <div className="flex flex-col gap-2">
                    <div>
                      <div className="type-footnote font-semibold text-[var(--text-primary)]">
                        {t(
                          lang,
                          'Option 1: Pair using the 6-digit code (when you cannot scan QR)',
                          'Cách 1: Ghép nối bằng mã 6 số (khi không quét được mã QR)',
                        )}
                      </div>
                      <p className="type-footnote text-[var(--text-muted)] mt-0.5 leading-relaxed">
                        {t(
                          lang,
                          'On your phone under Wireless debugging, tap "Pair device with pairing code", then enter both numbers below.',
                          'Trong mục Gỡ lỗi không dây trên điện thoại, chọn "Ghép nối bằng mã ghép nối" rồi nhập 2 thông số hiện ra vào dưới đây.',
                        )}
                      </p>
                    </div>
                    <div className="flex flex-wrap items-center gap-2">
                      <AppleInput
                        type="text"
                        mono
                        value={pairEndpoint}
                        onChange={(e) => setPairEndpoint(e.target.value)}
                        placeholder="192.168.1.42:37123"
                        containerClassName="w-[210px]"
                      />
                      <AppleInput
                        type="text"
                        mono
                        value={pairCode}
                        onChange={(e) => setPairCode(e.target.value)}
                        placeholder={t(lang, '6-digit code', 'Mã 6 số')}
                        containerClassName="w-[128px]"
                      />
                      <AppleButton
                        variant="secondary"
                        loading={pairingWifi}
                        icon={<Wifi size={15} className="text-[var(--text-muted)]" />}
                        onClick={() => void handlePairWifi()}
                      >
                        {pairingWifi ? t(lang, 'Pairing', 'Đang ghép nối') : t(lang, 'Pair', 'Ghép nối')}
                      </AppleButton>
                    </div>
                  </div>

                  {/* Option B: Direct IP:Port for Android TV / Reconnect */}
                  <div className="pt-3 border-t border-[var(--hairline)] flex flex-col gap-2">
                    <div>
                      <div className="type-footnote font-semibold text-[var(--text-primary)]">
                        {t(
                          lang,
                          'Option 2: Connect directly by address (Android TV / TV Box)',
                          'Cách 2: Kết nối trực tiếp qua địa chỉ trên màn hình (Android TV / TV Box)',
                        )}
                      </div>
                      <p className="type-footnote text-[var(--text-muted)] mt-0.5 leading-relaxed">
                        {t(
                          lang,
                          'Turn on Network or Wireless debugging in Developer options on your TV/device, then enter the IP:Port shown on screen.',
                          'Bật Gỡ lỗi mạng hoặc Gỡ lỗi không dây trong Tùy chọn nhà phát triển trên TV/máy, rồi nhập dòng địa chỉ IP:Cổng hiện trên màn hình.',
                        )}
                      </p>
                    </div>
                    <div className="flex flex-wrap items-center gap-2">
                      <AppleInput
                        type="text"
                        mono
                        value={wifiEndpoint}
                        onChange={(e) => setWifiEndpoint(e.target.value)}
                        onClear={() => setWifiEndpoint('')}
                        clearAriaLabel={t(lang, 'Clear address', 'Xóa địa chỉ')}
                        placeholder="192.168.1.42:5555"
                        containerClassName="w-[228px]"
                      />
                      <AppleButton
                        variant="primary"
                        loading={connectingWifi}
                        icon={<Wifi size={15} />}
                        onClick={() => void handleConnectWifi()}
                      >
                        {connectingWifi
                          ? t(lang, 'Connecting', 'Đang kết nối')
                          : t(lang, 'Connect', 'Kết nối')}
                      </AppleButton>
                    </div>
                  </div>
                </div>
              </AppleDisclosure>
            </div>
          </AppleCard>
        </div>
  );
}
