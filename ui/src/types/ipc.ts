export type Language = 'en' | 'vi';
export type ThemeMode = 'system' | 'light' | 'dark';
export type FontScale = 'normal' | 'comfortable' | 'large';
export type NavTab = 'apps' | 'system' | 'settings';
export type UtilitySheet = 'recovery' | null;
export type SafetyMode = 'safe' | 'expert';
export type CategoryFilter = 'all' | 'launcher' | 'safeToClean';
export type OriginFilter = 'all' | 'user' | 'system';
export type StatusFilter = 'all' | 'enabled' | 'disabled' | 'uninstalledForUser';
export type SortColumn = 'packageId' | 'apkSize' | 'state' | 'tier';
export type ClassificationTier =
  | 'recommended'
  | 'optional'
  | 'advanced'
  | 'expert'
  | 'unsafe'
  | 'unknown';
export type ClassificationConfidence =
  | 'enforcedSafety'
  | 'verified'
  | 'high'
  | 'medium'
  | 'community'
  | 'unverified';
export type ClassificationSourceKind =
  | 'dynamicProtection'
  | 'hardBlocklist'
  | 'appDockCatalog'
  | 'externalUadNg'
  | 'uncataloged';
export type PackageOrigin = 'user' | 'system' | 'updatedSystem';
export type PackageInstallState = 'enabled' | 'disabled' | 'uninstalledForUser';

export interface ServerInfoDto {
  addr: string;
  protocolVersion: number;
  ownership: string;
}

export type DeviceFormFactor =
  | 'phone'
  | 'tablet'
  | 'androidTv'
  | 'googleTv'
  | 'tvBox'
  | 'unknown';

export interface DeviceCapabilitiesDto {
  featuresProbed: boolean;
  hasLeanback: boolean;
  hasLiveTv: boolean;
  hasTvTuner: boolean;
  hasHdmiCec: boolean;
  hasTouchscreen: boolean;
  hasTelephony: boolean;
  hasCamera: boolean;
  hasEthernet: boolean;
  hasBattery: boolean | null;
  supportsWirelessAdbTls: boolean | null;
  supportsQrPairing: boolean | null;
  supportsPrivateDns: boolean | null;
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
  formFactor?: DeviceFormFactor;
  isTvEnvironment?: boolean;
  capabilities?: DeviceCapabilitiesDto;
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
  hasLeanbackLauncher?: boolean;
  apkSizeBytes?: number | null;
  baseApkPath: string;
  tier: ClassificationTier;
  confidence?: ClassificationConfidence;
  sourceKind?: ClassificationSourceKind;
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

export interface RuntimePermissionStateDto {
  name: string;
  granted: boolean;
  flags: string[];
  isFixed: boolean;
}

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

export type ControlAction =
  | { kind: 'grantRuntimePermission'; permission: string }
  | { kind: 'revokeRuntimePermission'; permission: string }
  | { kind: 'clearCache' }
  | { kind: 'clearData' }
  | { kind: 'allowRestrictedSettings' };

export type TameLevel = 'Gentle' | 'Balanced' | 'Aggressive';

export type DependencyConfidence = 'confirmedDependency' | 'potentialDependency' | 'unknown';
export type DependencyDirection = 'dependsOn' | 'neededBy';

export interface DependencyEdgeDto {
  targetPackage: string;
  direction: DependencyDirection;
  confidence: DependencyConfidence;
  evidenceKind: string;
  reasonEn: string;
  reasonVi: string;
}

export interface PackageDependencyReportDto {
  packageId: string;
  edges: DependencyEdgeDto[];
}

export interface TamePreviewDto {
  level: string;
  eligiblePackages: string[];
  blocked: Array<{ packageId: string; reason: string }>;
  requiresAggressiveAck: boolean;
  capabilitiesNotes: string[];
  warningsEn: string[];
  warningsVi: string[];
  plannedActions: string[];
}

export interface TameExecutionReportDto {
  packageId: string;
  level: string;
  appliedActions: string[];
  failedActions: Array<{ action: string; reason: string }>;
  baselineSaved: boolean;
  warningsEn: string[];
  warningsVi: string[];
}

export interface TameBatchReportDto {
  level: string;
  succeeded: TameExecutionReportDto[];
  blocked: Array<{ packageId: string; reason: string }>;
  failed: Array<{ packageId: string; reason: string }>;
}

export interface UntameReportDto {
  packageId: string;
  restoredItems: string[];
  externalDriftItems: Array<{
    target: string;
    expectedTamed: string;
    observedLive: string;
    baselineValue: string;
  }>;
  failedItems: Array<{ action: string; reason: string }>;
  baselineCleared: boolean;
}

export interface UntameBatchReportDto {
  reports: UntameReportDto[];
  failed: Array<{ packageId: string; reason: string }>;
}

export interface OemAdvisoryDto {
  id: string;
  severity: 'info' | 'warning' | 'action';
  titleEn: string;
  titleVi: string;
  detailEn: string;
  detailVi: string;
  candidatePackages: string[];
  suggestedAction: string | null;
}

export interface OemAssistantReportDto {
  romLabel: string;
  formFactorLabel: string;
  advisories: OemAdvisoryDto[];
}

export type HealthCheckStatus = 'healthy' | 'warning' | 'critical' | 'unknown' | 'unsupported';

export interface HealthCheckItemDto {
  id: string;
  status: HealthCheckStatus;
  titleEn: string;
  titleVi: string;
  packageStateEn: string;
  packageStateVi: string;
  runtimeCapabilityEn: string;
  runtimeCapabilityVi: string;
  suggestedRestorePackage: string | null;
}

export interface PostDebloatHealthReportDto {
  overallStatus: HealthCheckStatus;
  userId: number;
  items: HealthCheckItemDto[];
  restorablePackages: string[];
}

export type BisectVerdict = 'fixed' | 'stillBroken' | 'inconclusive';
export type BisectSessionStatus = 'active' | 'completed' | 'cancelled';

export interface BisectSessionStateDto {
  sessionId: string;
  physicalSerial: string;
  userId: number;
  sourceOpId: string;
  status: BisectSessionStatus;
  activeGroup: string[];
  currentProbe: string[];
  pendingGroups: string[][];
  clearedInnocent: string[];
  confirmedCulprits: string[];
  inconclusiveSuspects: string[];
  history: Array<{
    stepNo: number;
    probedPackages: string[];
    verdict: BisectVerdict;
    note?: string | null;
  }>;
  noteEn: string;
  noteVi: string;
}

export interface BisectViewDto {
  session: BisectSessionStateDto;
  probeRestoreItems: ActionItemInput[];
  reapplyInnocentItems: ActionItemInput[];
}

export interface SnapshotDto {
  snapshotId: string;
  labelEn: string;
  labelVi: string;
  createdAt: string;
  userId: number;
  packageCount: number;
}

export interface PreOtaBackupDryRunDto {
  snapshotId: string;
  dryRun: DryRunReportDto;
}

export interface PostOtaReapplyDryRunDto {
  snapshotId: string;
  previousBuildFingerprint: string;
  currentBuildFingerprint: string;
  otaFingerprintChanged: boolean;
  skippedAlreadyAppliedOrMissing: number;
  dryRun: DryRunReportDto;
}

export interface ProfileAuditSummaryDto {
  userId: number;
  name: string;
  profileKind: string;
  accessible: boolean;
  inaccessibleReason: string | null;
  totalPackages: number;
  enabledCount: number;
  disabledCount: number;
  uninstalledCount: number;
}

export interface MultiProfileGhostFindingDto {
  targetUserId: number;
  targetUserName: string;
  packageId: string;
  ownerState: string;
  targetState: string;
  noteEn: string;
  noteVi: string;
}

export interface DualAppSharedWarningDto {
  cloneUserId: number;
  cloneUserName: string;
  packageId: string;
  noteEn: string;
  noteVi: string;
}

export interface MultiProfileAuditReportDto {
  physicalSerial: string;
  ownerUserId: number;
  profiles: ProfileAuditSummaryDto[];
  ghostBloatFindings: MultiProfileGhostFindingDto[];
  dualAppSharedWarnings: DualAppSharedWarningDto[];
}

export interface TvLauncherCandidateDto {
  packageId: string;
  isStock: boolean;
  isActiveHome: boolean;
  enabled: boolean;
  hasLeanbackLauncher: boolean;
  safetyLocked: boolean;
  lockReason: string | null;
}

export interface TvLauncherWizardReportDto {
  isTvEnvironment: boolean;
  protectionVerified: boolean;
  unverifiedDomains: string[];
  activeLauncher: string | null;
  stockLaunchers: TvLauncherCandidateDto[];
  alternativeLaunchers: TvLauncherCandidateDto[];
  readyToDisableStock: boolean;
  disableStockCandidates: string[];
  blockerReasonEn: string | null;
  blockerReasonVi: string | null;
  recoveryNoteEn: string;
  recoveryNoteVi: string;
}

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
  batteryPlugType?: string | null;
  batteryTechnology?: string | null;
  batteryCurrentMa?: number | null;
  batteryChargeCounterUah?: number | null;
  batteryCycleCount?: number | null;
  batteryCapacityPct?: number | null;
  batteryFirstUseDate?: string | null;
  memTotalKb: number | null;
  memAvailableKb: number | null;
  dataTotalKb: number | null;
  dataFreeKb: number | null;
  securityPatch: string | null;
  abi: string | null;
  hardware: string | null;
  socManufacturer?: string | null;
  socModel?: string | null;
  cpuCores?: number | null;
  wmPhysicalSize: string | null;
  wmOverrideSize: string | null;
  wmPhysicalDensity: number | null;
  wmOverrideDensity: number | null;
  displayRefreshHz?: number | null;
  displayMaxRefreshHz?: number | null;
  oemUiVersion?: string | null;
  buildId?: string | null;
  deviceCodename?: string | null;
  kernelVersion?: string | null;
  uptimeSecs?: number | null;
  verifiedBootState?: string | null;
  cryptoState?: string | null;
  trebleEnabled?: boolean | null;
  abUpdate?: boolean | null;
  wifiIp?: string | null;
  timezone?: string | null;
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
export type RebootTarget = 'normal';

export type SystemTweakAction =
  | { kind: 'setPrivateDns'; mode: PrivateDnsMode; hostname: string | null }
  | { kind: 'setAnimationScales'; window: number; transition: number; animator: number }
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

export interface AppOpEntryDto {
  op: string;
  uidMode: string | null;
  pkgMode: string | null;
  effectiveMode: string;
  lastAccess: string | null;
  lastReject: string | null;
}

export type StandbyBucketDto =
  | 'exempted'
  | 'active'
  | 'workingSet'
  | 'frequent'
  | 'rare'
  | 'restricted'
  | 'never';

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
  standbyBucket?: StandbyBucketDto | null;
  storageBytes?: PackageStorageBytesDto | null;
  clearCacheSupported?: boolean;
  deepSleeping?: boolean;
  disabledCaller?: string | null;
  risk?: AppRiskReportDto | null;
  tameLevel?: string | null;
  dependencies?: PackageDependencyReportDto | null;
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
  explanationEn?: string;
  explanationVi?: string;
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

export interface BatchStepCompletedDto {
  packageId: string;
  friendlyName: string;
  action: string;
}

export type FailureCategory =
  | 'oemBlocked'
  | 'deepSleeping'
  | 'stateChanged'
  | 'connectionLost'
  | 'failed';

export interface BatchStepFailureDto {
  packageId: string;
  friendlyName: string;
  action?: string;
  outcome: 'failed' | 'uncertain' | 'interrupted';
  category?: FailureCategory;
  reasonEn: string;
  reasonVi: string;
  technicalDetail?: string | null;
}

export interface BatchFinishedDto {
  opId: string;
  status: 'completed' | 'cancelled' | 'partialFailure' | 'interrupted' | 'running';
  total: number;
  succeeded: number;
  failed: number;
  unresolvedJournalCount?: number;
  completedItems?: BatchStepCompletedDto[];
  failures?: BatchStepFailureDto[];
}

export interface PackageStoppedDto {
  viewGen: number;
  packageId: string;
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

export type ApkVersionComparison =
  | 'new_install'
  | 'upgrade'
  | 'reinstall'
  | 'downgrade'
  | 'already_installed_unknown_version';

export interface ApkPreInstallCheckDto {
  paths: string[];
  sourceLabel: string;
  splitCount: number;
  totalBytes: number;
  packageId: string | null;
  appLabel: string | null;
  apkVersionCode: number | null;
  apkVersionName: string | null;
  alreadyInstalled: boolean;
  installedLabel: string | null;
  installedState: 'enabled' | 'disabled' | 'uninstalled' | null;
  installedVersionCode: number | null;
  installedVersionName: string | null;
  comparison: ApkVersionComparison;
}

export interface ActionItemInput {
  packageId: string;
  action: string;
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
    failed?: boolean;
    errorEn?: string | null;
    errorVi?: string | null;
  }>;
}

export interface UndoProposalDto {
  opId: string;
  reversibleItems: ActionItemInput[];
  nonReversibleNotes: string[];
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

export interface LagAuditItemDto {
  packageId: string;
  friendlyName: string;
  tier: ClassificationTier;
  pssKb: number;
  hasBackgroundService: boolean;
  recommendedAction: 'disable' | 'restrict' | 'remove';
  reasonEn: string;
  reasonVi: string;
}

export interface DeviceLagAuditDto {
  memTotalKb: number | null;
  memAvailableKb: number | null;
  activeServicesCount: number;
  totalReclaimableKb: number;
  bloatRamHogs: LagAuditItemDto[];
  adwareSuspects: LagAuditItemDto[];
  backgroundDrainers: LagAuditItemDto[];
  runningProcesses?: RunningProcessRamDto[];
}

export interface AdTrapHitDto {
  timestamp: string;
  packageId: string;
  friendlyName: string;
  kind: 'overlay' | 'foreground';
  detail: string;
  safetyLocked: boolean;
}

export interface AdTrapEventDto {
  running: boolean;
  remainingSecs: number;
  hit: AdTrapHitDto | null;
}

export interface OtaDriftItemDto {
  packageId: string;
  friendlyName: string;
  previousAction: string;
  actedAt: string;
}

export interface OtaDriftDto {
  viewGen: number;
  items: OtaDriftItemDto[];
}

export interface QrPairingSessionDto {
  qrText: string;
  serviceName: string;
  timeoutSecs: number;
}

export interface QrPairingStatusDto {
  stage: 'waiting' | 'pairing' | 'connecting' | 'connected' | 'pairedOnly' | 'cancelled' | 'failed';
  endpoint: string | null;
  messageEn: string;
  messageVi: string;
}
