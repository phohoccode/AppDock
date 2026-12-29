export type Language = 'en' | 'vi';
export type ThemeMode = 'system' | 'light' | 'dark';
export type NavTab = 'apps' | 'system' | 'recovery' | 'profiles' | 'settings';
export type SafetyMode = 'safe' | 'expert';
export type CategoryFilter = 'all' | 'launcher' | 'safeToClean';
export type OriginFilter = 'all' | 'user' | 'system';
export type StatusFilter = 'all' | 'enabled' | 'disabled' | 'uninstalledForUser';
export type SortColumn =
  | 'packageId'
  | 'apkSize'
  | 'type'
  | 'version'
  | 'lastUpdate'
  | 'storage'
  | 'userData'
  | 'cache'
  | 'state'
  | 'tier';
export type TableDensity = 'comfortable' | 'compact';
export type OptionalColumnId =
  | 'apkSize'
  | 'type'
  | 'version'
  | 'installer'
  | 'firstInstall'
  | 'lastUpdate'
  | 'storage'
  | 'userData'
  | 'cache';
export type ResizableColumnId = OptionalColumnId | 'status' | 'safety';
export type TableColumnVisibility = Record<OptionalColumnId, boolean>;
export type TableColumnWidths = Record<ResizableColumnId, number>;
export type ClassificationTier =
  | 'recommended'
  | 'optional'
  | 'advanced'
  | 'expert'
  | 'unsafe'
  | 'unknown';
export type PackageOrigin = 'user' | 'system' | 'updatedSystem';
export type PackageInstallState = 'enabled' | 'disabled' | 'uninstalledForUser';

export interface ServerInfoDto {
  addr: string;
  protocolVersion: number;
  ownership: string;
}

export interface DeviceDto {
  physicalSerial: string;
  transportSerial: string;
  displayName: string;
  manufacturer: string;
  model: string;
  androidRelease: string;
  sdkInt: number;
  connection: 'usb' | 'wifi' | 'wifiTls';
}

export interface UserDto {
  id: number;
  name: string;
  accessible: boolean;
}

export interface DynamicProtectionDto {
  allMandatoryVerified: boolean;
  unverifiedDomains: string[];
  activeLauncher: string | null;
  activeIme: string | null;
  activeWebview: string | null;
}

export interface CountsDto {
  total: number;
  user: number;
  system: number;
  updatedSystem: number;
  enabled: number;
  disabled: number;
  uninstalledForUser: number;
}

export interface ConflictDto {
  resolutionEn: string;
  resolutionVi: string;
}

export interface PackageRowDto {
  packageId: string;
  friendlyName: string;
  origin: PackageOrigin;
  state: PackageInstallState;
  hasLauncher?: boolean;
  baseApkPath: string;
  tier: ClassificationTier;
  safetyLocked: boolean;
  lockReason: string | null;
  summaryEn: string;
  summaryVi: string;
  summaryUrls: string[];
  impactEn: string;
  impactVi: string;
  neededBy: string[];
  sourceLabelEn: string;
  sourceLabelVi: string;
  conflicts: ConflictDto[];
}

export interface PackageStorageBytesDto {
  appBytes: number | null;
  dataBytes: number | null;
  cacheBytes: number | null;
}

export interface StorageOverviewDto {
  supported: boolean;
  packages: Record<string, PackageStorageBytesDto>;
  dataFreeKb: number | null;
  dataTotalKb: number | null;
}

export interface RuntimePermissionStateDto {
  name: string;
  granted: boolean;
  flags: string[];
  isFixed: boolean;
}

export interface AppOpEntryDto {
  op: string;
  uidMode: string | null;
  pkgMode: string | null;
  effectiveMode: string;
  lastAccess: string | null;
  lastReject: string | null;
}

export type StandbyBucket = 'active' | 'workingSet' | 'frequent' | 'rare' | 'restricted';
export type RiskLevel = 'low' | 'moderate' | 'elevated' | 'high';

export interface RiskFindingDto {
  code: string;
  severity: RiskLevel;
  titleEn: string;
  titleVi: string;
  evidenceEn: string;
  evidenceVi: string;
}

export interface AppRiskReportDto {
  packageId: string;
  level: RiskLevel;
  score: number;
  popupAdCandidate: boolean;
  findings: RiskFindingDto[];
}

export interface RiskSignalsDto {
  accessibilityPackages: string[];
  notificationListenerPackages: string[];
  deviceAdminPackages: string[];
}

export type ManagedAppOp =
  | 'systemAlertWindow'
  | 'requestInstallPackages'
  | 'runInBackground'
  | 'runAnyInBackground'
  | 'postNotification'
  | 'writeSettings'
  | 'getUsageStats'
  | 'startForeground';

export type AppOpMode = 'allow' | 'ignore' | 'deny' | 'default' | 'foreground';

export type ControlAction =
  | { kind: 'grantRuntimePermission'; permission: string }
  | { kind: 'revokeRuntimePermission'; permission: string }
  | { kind: 'setAppOp'; op: ManagedAppOp; mode: AppOpMode }
  | { kind: 'setStandbyBucket'; bucket: StandbyBucket }
  | { kind: 'clearCache' }
  | { kind: 'clearData' };

export interface ControlPlanPreviewDto {
  planId: string;
  packageId: string;
  userId: number;
  deviceModel: string;
  actionLabel: string;
  previousState: string | null;
  irreversible: boolean;
  requiresDataLossAck: boolean;
  requiresExpertAck: boolean;
  warningEn: string | null;
  warningVi: string | null;
  adbCommands: string[];
}

export interface CuratedProfileSummaryDto {
  id: string;
  version: string;
  nameEn: string;
  nameVi: string;
  descriptionEn: string;
  descriptionVi: string;
  riskNoteEn: string;
  riskNoteVi: string;
  provenance: string;
  targetRom: string | null;
  candidateCount: number;
  matchedOnDevice: number;
  matchedPackages: string[];
}

export interface UpdateCheckResultDto {
  currentVersion: string;
  latestVersion: string;
  updateAvailable: boolean;
  releaseUrl: string;
  changelogExcerpt: string;
  publishedAt: string | null;
  sourceNote: string;
}

export interface DeviceHealthSnapshotDto {
  batteryLevel: number | null;
  batteryTempC: number | null;
  batteryVoltageMv: number | null;
  batteryStatus: string | null;
  batteryHealth: string | null;
  memTotalKb: number | null;
  memAvailableKb: number | null;
  dataTotalKb: number | null;
  dataFreeKb: number | null;
  securityPatch: string | null;
  abi: string | null;
  hardware: string | null;
  wmPhysicalSize: string | null;
  wmOverrideSize: string | null;
  wmPhysicalDensity: number | null;
  wmOverrideDensity: number | null;
  privateDnsMode: string | null;
  privateDnsSpecifier: string | null;
  windowAnimationScale: number | null;
  transitionAnimationScale: number | null;
  animatorDurationScale: number | null;
}

export interface OverlayWindowEntryDto {
  packageId: string;
  windowType: string;
  isVisible: boolean;
}

export interface ForegroundOverlayReportDto {
  focusedPackage: string | null;
  focusedActivity: string | null;
  overlayWindows: OverlayWindowEntryDto[];
}

export interface RunningProcessRamDto {
  packageId: string;
  pid: number | null;
  pssKb: number;
  category: string;
}

export type PrivateDnsMode = 'off' | 'opportunistic' | 'hostname';
export type RebootTarget = 'normal' | 'recovery' | 'bootloader';

export type SystemTweakAction =
  | { kind: 'setPrivateDns'; mode: PrivateDnsMode; hostname: string | null }
  | { kind: 'setAnimationScales'; window: number; transition: number; animator: number }
  | { kind: 'setDisplayDensity'; dpi: number }
  | { kind: 'resetDisplayOverrides' }
  | { kind: 'safeReboot'; target: RebootTarget };

export interface TweakPlanPreviewDto {
  planId: string;
  deviceModel: string;
  actionLabel: string;
  previousState: string | null;
  warningEn: string | null;
  warningVi: string | null;
  adbCommands: string[];
}

export interface BatchRestrictReportDto {
  succeeded: string[];
  blocked: Array<{ packageId: string; reason: string }>;
  failed: Array<{ packageId: string; reason: string }>;
}

export interface PackageDetailsDto {
  packageId: string;
  versionName: string | null;
  versionCode: number | null;
  minSdk?: number | null;
  targetSdk?: number | null;
  firstInstallTime?: string | null;
  totalApkSizeBytes: number | null;
  installerPackage: string | null;
  lastUpdateTime: string | null;
  grantedPermissions: string[];
  declaredPermissions?: string[];
  installPermissions?: string[];
  runtimePermissions?: RuntimePermissionStateDto[];
  deniedPermissions?: string[];
  appOps?: AppOpEntryDto[];
  standbyBucket?: StandbyBucket | null;
  storageBytes?: PackageStorageBytesDto | null;
  clearCacheSupported?: boolean;
  risk?: AppRiskReportDto | null;
}

export interface CoverageDto {
  totalPackages: number;
  classifiedPackages: number;
  unknownPackages: number;
  classifiedPercent: number;
  recommended: number;
  optional: number;
  advanced: number;
  expert: number;
  unsafeTier: number;
  conflictCount: number;
}

export interface CatalogInfoDto {
  kind: 'cleanRoom' | 'externalUadNg';
  displayName: string;
  version: string;
  license: string;
  entryCount: number;
  enabled: boolean;
  hasRollback: boolean;
  sha256Short: string;
  signatureEn: string;
  signatureVi: string;
}

export interface DryRunStepDto {
  packageId: string;
  friendlyName: string;
  effectiveAction: string;
  reversibility: string;
  adbCommands: string[];
}

export interface BlockedItemDto {
  packageId: string;
  friendlyName: string;
  explanation: string;
}

export interface WarningDto {
  en: string;
  vi: string;
}

export interface DryRunReportDto {
  planId: string;
  deviceModel: string;
  userId: number;
  executableSteps: DryRunStepDto[];
  blockedItems: BlockedItemDto[];
  warnings: WarningDto[];
  requiresExpertAck: boolean;
  requiresSystemUninstallAck: boolean;
  requiresUserDataLossAck: boolean;
}

export interface BatchProgressDto {
  kind: 'preparing' | 'step';
  preparingSnapshot: boolean;
  stepIndex: number;
  totalSteps: number;
  completedSteps: number;
  succeeded: number;
  failed: number;
  packageId: string | null;
  friendlyName: string | null;
  action: string | null;
}

export interface BatchFinishedDto {
  opId: string;
  status: 'completed' | 'cancelled' | 'partialFailure' | 'interrupted' | 'running';
  total: number;
  succeeded: number;
  failed: number;
  unresolvedJournalCount?: number;
}

export interface WirelessServiceDto {
  instanceName: string;
  ip: string;
  port: number;
  endpoint: string;
  kind: 'tlsConnect' | 'tlsPairing';
}

export interface PackageDetailsErrorDto {
  viewGen: number;
  packageId: string;
  error: string;
}

export interface InstallApksInput {
  paths: string[];
  allowDowngrade: boolean;
  grantRuntimePermissions: boolean;
}

export interface SnapshotDto {
  snapshotId: string;
  labelEn: string;
  labelVi: string;
  createdAt: string;
  userId: number;
  packageCount: number;
}

export interface ActionItemInput {
  packageId: string;
  action: string;
}

export interface SnapshotDiffDto {
  snapshotId: string;
  stateChanges: Array<{
    packageId: string;
    friendlyName: string;
    liveState: string;
    snapshotState: string;
  }>;
  unrestorableUserApps: Array<{
    packageId: string;
    friendlyName: string;
    reason: string;
  }>;
  restoreItems: ActionItemInput[];
}

export interface HistoryOperationDto {
  opId: string;
  createdAt: string;
  userId: number;
  completed: boolean;
  hasReversible: boolean;
  items: Array<{
    packageId: string;
    friendlyName: string;
    action: string;
    beforeState: string;
  }>;
}

export interface UndoProposalDto {
  opId: string;
  reversibleItems: ActionItemInput[];
  nonReversibleNotes: string[];
}

export interface ProfileEvalDto {
  profileName: string;
  readyCount: number;
  alreadySatisfiedCount: number;
  notInstalledCount: number;
  portabilityWarnings: WarningDto[];
  planItems: ActionItemInput[];
}

export interface NoticeDto {
  level: 'info' | 'success' | 'error';
  en: string;
  vi: string;
}

export interface ActiveTaskDto {
  kind: 'savingState' | 'exportingApk' | 'connectingWifi' | 'pairingWifi' | 'syncingDevice';
  subject: string | null;
  busy: boolean;
}

export interface IconEventDto {
  viewGen: number;
  packageId: string;
  status: 'ready' | 'tooLarge' | 'unavailable';
  cacheKey: string | null;
  sizeBytes: number | null;
  appLabel?: string | null;
}

export interface DevicesUpdatedDto {
  devices: DeviceDto[];
  unauthorizedSerials: string[];
}

export interface DeviceSelectedDto {
  viewGen: number;
  sessionGen: number;
  device: DeviceDto;
  users: UserDto[];
  preferredUserId: number | null;
  unresolvedJournalCount: number;
}

export interface PackagesLoadedDto {
  viewGen: number;
  userId: number;
  rows: PackageRowDto[];
  counts: CountsDto;
  dynamic: DynamicProtectionDto;
  coverage: CoverageDto;
  elapsedMs: number;
  roundTrips: number;
}

export interface PackageDeltaDto {
  viewGen: number;
  packageId: string;
  present: boolean;
  origin: PackageOrigin | null;
  state: PackageInstallState | null;
}

export interface HistoryLoadedDto {
  operations: HistoryOperationDto[];
  snapshots: SnapshotDto[];
}

export interface CatalogStatusDto {
  installedCatalogs: CatalogInfoDto[];
  updating: boolean;
}

export interface ApkInstallStatusDto {
  running: boolean;
  label: string | null;
  splitCount: number;
  outcome: 'succeeded' | 'failed' | 'uncertain' | 'cancelled' | null;
  detail: string | null;
}
