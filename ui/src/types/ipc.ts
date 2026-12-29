export type Language = 'en' | 'vi';
export type ThemeMode = 'system' | 'light' | 'dark';
export type NavTab = 'apps' | 'recovery' | 'profiles' | 'settings';
export type SafetyMode = 'safe' | 'expert';
export type CategoryFilter =
  | 'all'
  | 'launcher'
  | 'safeToClean'
  | 'user'
  | 'system'
  | 'disabled'
  | 'uninstalledForUser';
export type SortColumn = 'packageId' | 'state' | 'tier';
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

export interface PackageDetailsDto {
  packageId: string;
  versionName: string | null;
  versionCode: number | null;
  totalApkSizeBytes: number | null;
  installerPackage: string | null;
  lastUpdateTime: string | null;
  grantedPermissions: string[];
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
