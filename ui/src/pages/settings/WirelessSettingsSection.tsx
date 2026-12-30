import { useState } from 'react';
import { Loader2, QrCode, Radar, Wifi } from 'lucide-react';
import { desktopApi } from '../../api/tauri';
import { t } from '../../lib/i18n';
import { useAppStore } from '../../store/useAppStore';
import type { WirelessServiceDto } from '../../types/ipc';
import { AppleButton, AppleCard, AppleInput, PillBadge } from '../../components/AppleControls';

export function WirelessSettingsSection() {
  const lang = useAppStore((s) => s.lang);
  const activeDevice = useAppStore((s) => s.activeDevice);
  const setQrPairingOpen = useAppStore((s) => s.setQrPairingOpen);
  const pushToast = useAppStore((s) => s.pushToast);
  const qrUnavailableOnActive = activeDevice?.capabilities?.supportsQrPairing === false;

  const [wifiEndpoint, setWifiEndpoint] = useState('');
  const [pairEndpoint, setPairEndpoint] = useState('');
  const [pairCode, setPairCode] = useState('');
  const [mdnsScanning, setMdnsScanning] = useState(false);
  const [discoveredServices, setDiscoveredServices] = useState<WirelessServiceDto[] | null>(null);

  const handleDiscoverMdns = async () => {
    setMdnsScanning(true);
    try {
      const list = await desktopApi.discoverWirelessDevices();
      setDiscoveredServices(list);
      if (list.length === 0) {
        pushToast({
          level: 'info',
          en: 'No Android Wireless Debugging devices advertised on this LAN.',
          vi: 'Không tìm thấy thiết bị bật Gỡ lỗi không dây nào trong mạng LAN.',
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
        en: 'Enter an IP:Port address (for example 192.168.1.42:5555).',
        vi: 'Vui lòng nhập địa chỉ IP:Port (ví dụ 192.168.1.42:5555).',
      });
      return;
    }
    try {
      await desktopApi.connectWifi(ep);
      setWifiEndpoint('');
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    }
  };

  const handlePairWifi = async () => {
    const ep = pairEndpoint.trim();
    const code = pairCode.trim();
    if (!ep || !code) {
      pushToast({
        level: 'error',
        en: 'Enter both the pairing IP:Port and the 6-digit pairing code.',
        vi: 'Vui lòng nhập cả địa chỉ IP:Port và mã ghép đôi 6 số.',
      });
      return;
    }
    try {
      await desktopApi.pairWireless(ep, code);
      setPairCode('');
      setPairEndpoint('');
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    }
  };

  return (
        <div>
          <h2 className="type-section-label px-1 mb-1.5">
            {t(lang, 'Wireless Connection (Wi-Fi)', 'Kết nối không dây (Wi-Fi)')}
          </h2>
          <AppleCard padded={false} className="divide-y divide-[var(--border)]">
            <div className="px-4 py-3.5 flex flex-col gap-2.5">
              <div>
                <div className="type-subheadline font-semibold text-[var(--text-primary)]">
                  {t(
                    lang,
                    'Connect over Wi-Fi / LAN (Phone, Tablet & Android TV)',
                    'Kết nối qua Wi-Fi / LAN (Điện thoại, Tablet & Android TV)',
                  )}
                </div>
                <p className="type-footnote text-[var(--text-muted)] mt-0.5 leading-relaxed">
                  {t(
                    lang,
                    'Connect over your local network via TCP/IP (enter the IP:Port shown on your device — 5555 or any custom port) or click "Scan Wi-Fi Devices" for Android 11+ Wireless Debugging.',
                    'Kết nối qua mạng nội bộ bằng TCP/IP (nhập địa chỉ IP:Cổng hiển thị trên TV/thiết bị — 5555 hoặc cổng tùy chỉnh bất kỳ) hoặc bấm "Quét thiết bị Wi-Fi" cho Gỡ lỗi không dây Android 11+.',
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
                  clearAriaLabel={t(lang, 'Clear endpoint', 'Xóa địa chỉ')}
                  placeholder="192.168.1.42:5555"
                  containerClassName="w-[228px]"
                />
                <AppleButton
                  variant="primary"
                  icon={<Wifi size={15} />}
                  onClick={() => void handleConnectWifi()}
                >
                  {t(lang, 'Connect', 'Kết nối')}
                </AppleButton>
                <AppleButton
                  variant="secondary"
                  disabled={mdnsScanning}
                  icon={
                    mdnsScanning ? (
                      <Loader2 size={15} className="animate-spin text-[var(--accent)]" />
                    ) : (
                      <Radar size={15} className="text-[var(--text-muted)]" />
                    )
                  }
                  onClick={() => void handleDiscoverMdns()}
                >
                  {mdnsScanning
                    ? t(lang, 'Scanning LAN...', 'Đang quét LAN...')
                    : t(lang, 'Scan Wi-Fi Devices', 'Quét thiết bị Wi-Fi')}
                </AppleButton>
              </div>

              {discoveredServices && discoveredServices.length > 0 && (
                <div className="mt-1 pt-2 border-t border-[var(--border)] flex flex-col gap-1.5">
                  <div className="type-footnote font-semibold text-[var(--text-muted)]">
                    {t(
                      lang,
                      'Phones Found on Your Wi-Fi',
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
                              : t(lang, 'Needs Pairing', 'Chờ ghép đôi')
                          }
                          tone={svc.kind === 'tlsConnect' ? 'success' : 'warning'}
                        />
                      </div>
                      {svc.kind === 'tlsConnect' ? (
                        <AppleButton
                          variant="secondary"
                          size="compact"
                          icon={<Wifi size={12.5} className="text-[var(--text-muted)]" />}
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
                          onClick={() => setPairEndpoint(svc.endpoint)}
                        >
                          {t(lang, 'Use for Pairing', 'Điền ghép đôi')}
                        </AppleButton>
                      )}
                    </div>
                  ))}
                </div>
              )}
            </div>

            <div className="px-4 py-3 flex flex-col gap-2">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="type-subheadline font-semibold text-[var(--text-primary)]">
                  {t(lang, 'First-Time Pairing (Android 11+)', 'Ghép đôi lần đầu (Android 11 trở lên)')}
                </div>
                <AppleButton
                  variant="secondary"
                  disabled={qrUnavailableOnActive}
                  title={
                    qrUnavailableOnActive
                      ? t(
                          lang,
                          'Active device does not report a camera or TLS Wireless Debugging; use manual IP:Port or 6-digit pairing code.',
                          'Thiết bị hiện tại không có camera hoặc không hỗ trợ ghép đôi QR; hãy nhập IP:Cổng hoặc mã 6 số.',
                        )
                      : undefined
                  }
                  icon={<QrCode size={15} className="text-[var(--accent)]" />}
                  onClick={() => setQrPairingOpen(true)}
                >
                  {t(lang, 'Pair with QR Code', 'Ghép đôi bằng mã QR')}
                </AppleButton>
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
                  icon={<Wifi size={15} className="text-[var(--text-muted)]" />}
                  onClick={() => void handlePairWifi()}
                >
                  {t(lang, 'Pair', 'Ghép đôi')}
                </AppleButton>
              </div>

              <ol className="mt-1 rounded-[var(--radius-inner)] bg-[var(--bg-surface)] border border-[var(--hairline)] px-3.5 py-2.5 text-[12px] text-[var(--text-secondary)] space-y-1 list-decimal list-inside leading-relaxed">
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
                    'Fastest way: click "Pair with QR Code", then tap "Pair device with QR code" on your phone.',
                    'Cách nhanh nhất: bấm "Ghép đôi bằng mã QR", rồi chọn "Ghép nối thiết bị bằng mã QR" trên điện thoại để quét.',
                  )}
                </li>
                <li>
                  {t(
                    lang,
                    'Or tap "Pair device with pairing code" on your phone, enter the IP:Port and 6-digit code above, then click Pair.',
                    'Hoặc chọn "Ghép nối bằng mã ghép nối" trên điện thoại, nhập IP:Cổng và Mã 6 số vào ô trên rồi bấm Ghép đôi.',
                  )}
                </li>
                <li>
                  {t(
                    lang,
                    'For Android TV / Google TV / TV Boxes without QR scanning: enable Network / Wireless Debugging in Developer Options and connect via IP:Port above (or use the 6-digit pairing code if supported).',
                    'Với Android TV / Google TV / TV Box không quét được mã QR: bật Gỡ lỗi mạng / Gỡ lỗi không dây trong Tùy chọn nhà phát triển rồi kết nối trực tiếp qua IP:Cổng phía trên (hoặc nhập mã 6 số nếu máy hỗ trợ).',
                  )}
                </li>
              </ol>
            </div>
          </AppleCard>
        </div>
  );
}
