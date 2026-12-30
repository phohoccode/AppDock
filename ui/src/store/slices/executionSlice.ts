import type {
  ActionItemInput,
  ActiveTaskDto,
  ApkInstallStatusDto,
  ApkPreInstallCheckDto,
  CatalogInfoDto,
  DryRunReportDto,
  HistoryOperationDto,
  NoticeDto,
  UndoProposalDto,
} from '../../types/ipc';
import { nextNotificationId } from '../persistence';
import {
  EMPTY_BATCH,
  type ActionCompletionState,
  type AppSliceCreator,
  type CompletedAppItem,
  type ExecutionSlice,
} from '../types';

export function initialExecutionState() {
  return {
    dryRunLoading: false,
    pendingDryRunItems: null as ActionItemInput[] | null,
    dryRunReport: null as DryRunReportDto | null,
    batchProgress: { ...EMPTY_BATCH },
    apkInstall: {
      running: false,
      label: null,
      splitCount: 0,
      outcome: null,
      detail: null,
    } as ApkInstallStatusDto,
    apkInstallCancelRequested: false,
    pendingApkInstall: null as ApkPreInstallCheckDto | null,
    activeTask: null as ActiveTaskDto | null,

    historyOperations: [] as HistoryOperationDto[],
    activeUndoProposal: null as UndoProposalDto | null,
    installedCatalogs: [] as CatalogInfoDto[],
    catalogUpdating: false,
    uadBannerDismissed: false,
  };
}

export const createExecutionSlice: AppSliceCreator<ExecutionSlice> = (set) => ({
  ...initialExecutionState(),

  setDryRunLoading: (dryRunLoading) => set({ dryRunLoading }),
  setPendingDryRunItems: (pendingDryRunItems) => set({ pendingDryRunItems }),
  setDryRunReport: (dryRunReport) =>
    set((s) => ({
      dryRunReport,
      activeUtilitySheet: dryRunReport ? null : s.activeUtilitySheet,
      pendingDryRunItems: dryRunReport ? s.pendingDryRunItems : null,
    })),
  setCancelRequested: (cancelRequested) =>
    set((s) => ({ batchProgress: { ...s.batchProgress, cancelRequested } })),
  setApkInstallCancelRequested: (apkInstallCancelRequested) => set({ apkInstallCancelRequested }),
  setPendingApkInstall: (pendingApkInstall) => set({ pendingApkInstall }),
  setUadBannerDismissed: (uadBannerDismissed) => set({ uadBannerDismissed }),
  setActiveUndoProposal: (activeUndoProposal) => set({ activeUndoProposal }),

  onBatchProgress: (p) =>
    set((s) => ({
      dryRunReport: null,
      batchProgress: {
        running: true,
        preparingSnapshot: p.preparingSnapshot,
        cancelRequested: p.kind === 'preparing' ? false : s.batchProgress.cancelRequested,
        stepIndex: p.stepIndex,
        totalSteps: p.totalSteps,
        completedSteps: p.completedSteps,
        succeeded: p.succeeded,
        failed: p.failed,
        packageId: p.packageId,
        friendlyName: p.friendlyName,
        action: p.action,
      },
    })),
  onBatchFinished: (f) =>
    set((s) => {
      const completedRaw = f.completedItems ?? [];
      const failuresRaw = f.failures ?? [];
      const primaryAction =
        completedRaw[0]?.action ?? failuresRaw[0]?.action ?? s.batchProgress.action ?? 'disable';

      const items: CompletedAppItem[] = [
        ...completedRaw.map((c) => {
          const pssKb = s.auditPssByPkg[c.packageId];
          return {
            packageId: c.packageId,
            friendlyName: c.friendlyName,
            action: c.action,
            detail: pssKb && pssKb >= 1024 ? `~${(pssKb / 1024).toFixed(0)} MB RAM` : undefined,
            status: 'succeeded' as const,
          };
        }),
        ...failuresRaw.map((fail) => ({
          packageId: fail.packageId,
          friendlyName: fail.friendlyName,
          action: fail.action ?? primaryAction,
          status: 'failed' as const,
          failureCategory: fail.category,
          errorReason: s.lang === 'vi' ? fail.reasonVi : fail.reasonEn,
          technicalDetail: fail.technicalDetail ?? null,
        })),
      ];

      const reclaimedEstKb = completedRaw.reduce(
        (sum, c) =>
          c.action === 'disable' || c.action === 'remove' || c.action === 'removeKeepData'
            ? sum + (s.auditPssByPkg[c.packageId] ?? 0)
            : sum,
        0,
      );

      const actionTitlePair = (act: string, count: number): [string, string] => {
        switch (act) {
          case 'disable':
            return [
              `Disabled ${count} app${count === 1 ? '' : 's'} successfully`,
              `Đã tắt thành công ${count} ứng dụng`,
            ];
          case 'remove':
          case 'removeKeepData':
            return [
              `Removed ${count} app${count === 1 ? '' : 's'} successfully`,
              `Đã gỡ thành công ${count} ứng dụng`,
            ];
          case 'enable':
            return [
              `Enabled ${count} app${count === 1 ? '' : 's'} successfully`,
              `Đã bật lại thành công ${count} ứng dụng`,
            ];
          case 'restore':
            return [
              `Restored ${count} app${count === 1 ? '' : 's'} successfully`,
              `Đã khôi phục thành công ${count} ứng dụng`,
            ];
          case 'resetUpdates':
            return [
              `Reset updates for ${count} app${count === 1 ? '' : 's'}`,
              `Đã gỡ bản cập nhật cho ${count} ứng dụng`,
            ];
          default:
            return [
              `Completed ${count} app${count === 1 ? '' : 's'}`,
              `Đã xử lý thành công ${count} ứng dụng`,
            ];
        }
      };

      const failedVerbPair = (act: string): [string, string] => {
        switch (act) {
          case 'disable':
            return ['disable', 'tắt'];
          case 'remove':
          case 'removeKeepData':
            return ['remove', 'gỡ bỏ'];
          case 'enable':
            return ['enable', 'bật lại'];
          case 'restore':
            return ['restore', 'khôi phục'];
          case 'resetUpdates':
            return ['reset updates for', 'gỡ bản cập nhật cho'];
          default:
            return ['update', 'xử lý'];
        }
      };

      const doneVerbPair = (act: string): [string, string] => {
        switch (act) {
          case 'disable':
            return ['Disabled', 'Đã tắt'];
          case 'remove':
          case 'removeKeepData':
            return ['Removed', 'Đã gỡ'];
          case 'enable':
            return ['Enabled', 'Đã bật lại'];
          case 'restore':
            return ['Restored', 'Đã khôi phục'];
          case 'resetUpdates':
            return ['Reset updates for', 'Đã gỡ cập nhật'];
          default:
            return ['Completed', 'Đã xử lý'];
        }
      };

      const allFailuresOemBlocked =
        failuresRaw.length > 0 &&
        failuresRaw.every(
          (fail) => fail.category === 'oemBlocked' || fail.category === 'deepSleeping',
        );

      const outcome: ActionCompletionState['outcome'] =
        f.status === 'completed'
          ? 'success'
          : f.status === 'cancelled'
            ? 'cancelled'
            : f.succeeded > 0 || allFailuresOemBlocked
              ? 'partial'
              : 'error';

      let titleEn: string;
      let titleVi: string;
      let subtitleEn: string | undefined;
      let subtitleVi: string | undefined;

      if (f.status === 'completed') {
        [titleEn, titleVi] = actionTitlePair(primaryAction, f.succeeded);
        if (primaryAction === 'disable') {
          subtitleEn = 'You can re-enable disabled apps anytime in Recovery (Ctrl+H).';
          subtitleVi = 'Bạn luôn có thể bật lại bất kỳ lúc nào tại mục Khôi phục (Ctrl+H).';
        }
      } else if (f.status === 'cancelled') {
        titleEn = `Stopped after ${f.succeeded} of ${f.total} app(s)`;
        titleVi = `Đã dừng sau ${f.succeeded}/${f.total} ứng dụng`;
        subtitleEn = `${Math.max(0, f.total - f.succeeded)} remaining app(s) were skipped safely.`;
        subtitleVi = `Đã bỏ qua an toàn ${Math.max(0, f.total - f.succeeded)} ứng dụng còn lại.`;
      } else if (f.status === 'partialFailure') {
        const [verbEn, verbVi] = failedVerbPair(primaryAction);
        const [doneEn, doneVi] = doneVerbPair(primaryAction);
        if (f.succeeded === 0 && f.failed === 1) {
          const singleName = failuresRaw[0]?.friendlyName;
          titleEn = singleName ? `Could not ${verbEn} ${singleName}` : `Could not ${verbEn} 1 app`;
          titleVi = singleName
            ? `Không thể ${verbVi} ${singleName}`
            : `Không thể ${verbVi} 1 ứng dụng`;
          subtitleEn = allFailuresOemBlocked
            ? 'This app remains unchanged on your phone.'
            : 'No changes were made to your phone.';
          subtitleVi = allFailuresOemBlocked
            ? 'Ứng dụng này vẫn giữ nguyên trạng thái trên điện thoại.'
            : 'Không có thay đổi nào được áp dụng trên điện thoại.';
        } else if (f.succeeded === 0) {
          titleEn = `Could not ${verbEn} ${f.failed} apps`;
          titleVi = `Không thể ${verbVi} ${f.failed} ứng dụng`;
          subtitleEn = 'Your phone blocked or rejected these changes. App states remain unchanged.';
          subtitleVi =
            'Các ứng dụng này bị hãng khóa hoặc từ chối thay đổi. Trạng thái trên máy vẫn giữ nguyên.';
        } else {
          titleEn = `${doneEn} ${f.succeeded} app${f.succeeded === 1 ? '' : 's'} · ${f.failed} could not be changed`;
          titleVi = `${doneVi} ${f.succeeded} ứng dụng · ${f.failed} không thể thực hiện`;
          subtitleEn =
            'Checked apps were updated; remaining items below stay unchanged on your phone.';
          subtitleVi =
            'Các ứng dụng có dấu tích đã cập nhật xong; mục còn lại vẫn giữ nguyên trạng thái cũ.';
        }
      } else {
        titleEn = `Interrupted after ${f.succeeded}/${f.total} app(s)`;
        titleVi = `Bị gián đoạn sau ${f.succeeded}/${f.total} ứng dụng`;
        subtitleEn = 'Open Recovery & Undo to verify device state.';
        subtitleVi = 'Mở Khôi phục & Hoàn tác để đối chiếu trạng thái máy.';
      }

      const canUndo =
        f.succeeded > 0 &&
        Boolean(f.opId) &&
        (primaryAction === 'disable' ||
          primaryAction === 'enable' ||
          primaryAction === 'remove' ||
          primaryAction === 'restore');

      const actionCompletion: ActionCompletionState = {
        id: nextNotificationId(),
        kind: 'batch',
        outcome,
        primaryAction,
        titleEn,
        titleVi,
        subtitleEn,
        subtitleVi,
        reclaimedEstKb: reclaimedEstKb >= 1024 ? reclaimedEstKb : undefined,
        items,
        opId: f.opId,
        canUndo,
        canRecheckAudit: Boolean(s.deviceAudit) && f.succeeded > 0,
      };

      return {
        batchProgress: { ...EMPTY_BATCH },
        selectedPackages: {},
        activeUndoProposal: null,
        actionCompletion,
        unresolvedJournalCount:
          typeof f.unresolvedJournalCount === 'number'
            ? f.unresolvedJournalCount
            : s.unresolvedJournalCount,
      };
    }),
  onApkInstall: (apkInstall) =>
    set((s) => {
      if (!apkInstall.running && apkInstall.outcome) {
        const lbl = apkInstall.label ?? 'APK';
        if (apkInstall.outcome === 'succeeded') {
          const splitNoteEn =
            apkInstall.splitCount > 1 ? `${apkInstall.splitCount} split files installed` : undefined;
          const splitNoteVi =
            apkInstall.splitCount > 1
              ? `Đã cài gói chia nhỏ (${apkInstall.splitCount} tệp)`
              : undefined;
          return {
            apkInstall,
            apkInstallCancelRequested: false,
            actionCompletion: {
              id: nextNotificationId(),
              kind: 'apkInstall',
              outcome: 'success',
              primaryAction: 'installApk',
              titleEn: 'APK Installed Successfully',
              titleVi: 'Cài đặt APK thành công',
              subtitleEn: splitNoteEn,
              subtitleVi: splitNoteVi,
              items: [
                {
                  packageId: lbl,
                  friendlyName: lbl,
                  action: 'installApk',
                  status: 'succeeded',
                },
              ],
            },
          };
        }
        const id = nextNotificationId();
        const notice: NoticeDto =
          apkInstall.outcome === 'cancelled'
            ? {
                level: 'info',
                en: `Cancelled installing ${lbl}.`,
                vi: `Đã hủy cài đặt ${lbl}.`,
              }
            : {
                level: 'error',
                en: `Install ${lbl}: ${apkInstall.detail ?? apkInstall.outcome}`,
                vi: `Cài đặt ${lbl}: ${apkInstall.detail ?? apkInstall.outcome}`,
              };
        return {
          apkInstall,
          apkInstallCancelRequested: false,
          toasts: [...s.toasts.slice(-3), { id, ...notice }],
        };
      }
      return {
        apkInstall,
        apkInstallCancelRequested: apkInstall.running ? false : s.apkInstallCancelRequested,
      };
    }),
  onTaskBusy: (task) =>
    set((s) => ({
      activeTask: task.busy ? task : s.activeTask?.kind === task.kind ? null : s.activeTask,
    })),
  onHistoryLoaded: (h) => set({ historyOperations: h.operations }),
  onJournalReconciled: (payload) =>
    set({ unresolvedJournalCount: payload?.unresolvedCount ?? 0 }),
  onCatalogStatus: (c) =>
    set({ installedCatalogs: c.installedCatalogs, catalogUpdating: c.updating }),
});
