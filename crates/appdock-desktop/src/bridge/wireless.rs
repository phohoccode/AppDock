//! Wireless Debugging QR pairing, manual Wi-Fi connect/pair, and USB TCP/IP bridge enablement.

use super::{BackendCmd, DesktopActor};
use crate::dto::{ActiveTaskDto, NoticeDto, QrPairingSessionDto, QrPairingStatusDto};
use appdock_adb::{
    AdbConnectionKind, QrPairingSession, QrPairingStage, wait_for_qr_pairing_and_connect,
};
use appdock_core::verify_device_physical_serial;
use std::sync::Arc;
use std::time::Duration;
use tokio_util::sync::CancellationToken;
use tracing::info;

impl DesktopActor {
    pub(super) fn cmd_start_qr_pairing(&mut self) -> Result<QrPairingSessionDto, String> {
        let Some(ref adb) = self.raw_adb else {
            return Err("ADB client unavailable in current session.".into());
        };
        if let Some(prev) = self.qr_pairing_cancel.take() {
            prev.cancel();
        }
        let session = QrPairingSession::generate();
        let timeout_secs: u32 = 120;
        let cancel = CancellationToken::new();
        self.qr_pairing_cancel = Some(cancel.clone());

        let dto = QrPairingSessionDto {
            qr_text: session.qr_text.clone(),
            service_name: session.service_name.clone(),
            timeout_secs,
        };

        let adb_clone = Arc::clone(adb);
        let sink = Arc::clone(&self.sink);
        let self_tx = self.self_tx.clone();
        tokio::spawn(async move {
            let final_stage = wait_for_qr_pairing_and_connect(
                adb_clone,
                session,
                Duration::from_secs(u64::from(timeout_secs)),
                cancel,
                move |stage| {
                    let payload = match stage {
                        QrPairingStage::WaitingForScan => QrPairingStatusDto {
                            stage: "waiting",
                            endpoint: None,
                            message_en: "Open Developer Options → Wireless Debugging → Pair device with QR code and scan.".into(),
                            message_vi: "Mở Tùy chọn nhà phát triển → Gỡ lỗi không dây → Ghép đôi thiết bị bằng mã QR để quét.".into(),
                        },
                        QrPairingStage::Pairing { endpoint } => QrPairingStatusDto {
                            stage: "pairing",
                            endpoint: Some(endpoint.clone()),
                            message_en: format!("Phone detected ({endpoint}). Authenticating..."),
                            message_vi: format!("Đã thấy điện thoại ({endpoint}). Đang ghép đôi..."),
                        },
                        QrPairingStage::Connecting { ip } => QrPairingStatusDto {
                            stage: "connecting",
                            endpoint: Some(ip.clone()),
                            message_en: format!("Paired! Connecting to {ip}..."),
                            message_vi: format!("Ghép đôi thành công! Đang kết nối tới {ip}..."),
                        },
                        QrPairingStage::Connected { endpoint } => QrPairingStatusDto {
                            stage: "connected",
                            endpoint: Some(endpoint.clone()),
                            message_en: format!("Connected wirelessly ({endpoint})!"),
                            message_vi: format!("Đã kết nối không dây thành công ({endpoint})!"),
                        },
                        QrPairingStage::PairedOnly { endpoint } => QrPairingStatusDto {
                            stage: "pairedOnly",
                            endpoint: Some(endpoint.clone()),
                            message_en: format!("Paired ({endpoint}). Click Refresh if the phone does not appear automatically."),
                            message_vi: format!("Đã ghép đôi ({endpoint}). Bấm Làm mới nếu thiết bị chưa tự hiện."),
                        },
                        QrPairingStage::Cancelled => QrPairingStatusDto {
                            stage: "cancelled",
                            endpoint: None,
                            message_en: "QR pairing cancelled.".into(),
                            message_vi: "Đã hủy ghép đôi QR.".into(),
                        },
                        QrPairingStage::Failed { message } => QrPairingStatusDto {
                            stage: "failed",
                            endpoint: None,
                            message_en: message.clone(),
                            message_vi: message,
                        },
                    };
                    if let Ok(v) = serde_json::to_value(&payload) {
                        sink.emit_json("appdock://qr-pairing-status", v);
                    }
                },
            )
            .await;

            if matches!(
                final_stage,
                QrPairingStage::Connected { .. } | QrPairingStage::PairedOnly { .. }
            ) {
                let _ = self_tx.send(BackendCmd::RefreshDevices);
            }
        });

        Ok(dto)
    }

    pub(super) async fn cmd_connect_wifi(&mut self, endpoint: &str) {
        let Some(ref adb) = self.raw_adb else {
            return;
        };
        self.emit(
            "appdock://task-busy",
            &ActiveTaskDto {
                kind: "connectingWifi",
                subject: Some(endpoint.to_string()),
                busy: true,
            },
        );
        let res = adb.connect_wifi(endpoint).await;
        self.emit(
            "appdock://task-busy",
            &ActiveTaskDto {
                kind: "connectingWifi",
                subject: None,
                busy: false,
            },
        );
        match res {
            Ok(msg) => {
                info!(endpoint, msg, "Wireless ADB connected");
                self.emit(
                    "appdock://notice",
                    &NoticeDto::success(
                        format!("Connected over Wi-Fi ({endpoint})."),
                        format!("Đã kết nối qua Wi-Fi ({endpoint})."),
                    ),
                );
                self.cmd_refresh_devices().await;
            }
            Err(e) => self.emit(
                "appdock://notice",
                &NoticeDto::error_for_action(
                    "Could not connect over Wi-Fi",
                    "Không thể kết nối qua Wi-Fi",
                    e,
                ),
            ),
        }
    }

    pub(super) async fn cmd_pair_wireless(&mut self, endpoint: &str, code: &str) {
        let Some(ref adb) = self.raw_adb else {
            return;
        };
        self.emit(
            "appdock://task-busy",
            &ActiveTaskDto {
                kind: "pairingWifi",
                subject: Some(endpoint.to_string()),
                busy: true,
            },
        );
        let res = adb.pair_wireless(endpoint, code).await;
        self.emit(
            "appdock://task-busy",
            &ActiveTaskDto {
                kind: "pairingWifi",
                subject: None,
                busy: false,
            },
        );
        match res {
            Ok(msg) => {
                info!(endpoint, msg, "Wireless Debugging paired");
                self.emit(
                    "appdock://notice",
                    &NoticeDto::success(
                        format!("Paired wireless device ({endpoint})."),
                        format!("Đã ghép đôi thiết bị không dây ({endpoint})."),
                    ),
                );
            }
            Err(e) => self.emit(
                "appdock://notice",
                &NoticeDto::error_for_action(
                    "Could not pair wireless device",
                    "Không thể ghép đôi thiết bị không dây",
                    e,
                ),
            ),
        }
    }

    pub(super) async fn cmd_enable_usb_tcpip(
        &mut self,
        port: u16,
        confirmed: bool,
    ) -> Result<String, String> {
        if !confirmed {
            return Err(
                "Explicit user confirmation is required before enabling ADB over TCP/IP.".into(),
            );
        }
        if port == 0 {
            return Err("TCP/IP port must be non-zero.".into());
        }
        let Some(ref adb) = self.raw_adb else {
            return Err("ADB client unavailable in current session.".into());
        };
        let Some(dev) = self.selected_device.clone() else {
            return Err("Connect a USB Android device first.".into());
        };
        if dev.connection != AdbConnectionKind::Usb {
            return Err(
                "Active device is not connected over USB. Plug in USB to enable TCP/IP mode."
                    .into(),
            );
        }
        let live_serial = verify_device_physical_serial(
            self.transport.as_ref(),
            &dev.transport_serial,
            Duration::from_secs(8),
            CancellationToken::new(),
        )
        .await
        .map_err(|e| format!("Failed to verify device identity before enabling TCP/IP: {e}"))?;
        if live_serial != dev.physical_serial {
            return Err(format!(
                "Device identity mismatch: expected '{}', got '{}'. Aborted.",
                dev.physical_serial, live_serial
            ));
        }

        let reply = adb
            .enable_tcpip(&dev.transport_serial, port)
            .await
            .map_err(|e| format!("Failed to enable TCP/IP on port {port}: {e}"))?;
        let notice_en = format!(
            "Enabled Wi-Fi connection (port {port}) on {}.",
            dev.display_name
        );
        self.emit(
            "appdock://notice",
            &NoticeDto::success(
                notice_en.clone(),
                format!(
                    "Đã bật kết nối Wi-Fi (cổng {port}) trên {}.",
                    dev.display_name
                ),
            ),
        );
        Ok(if reply.is_empty() { notice_en } else { reply })
    }
}
