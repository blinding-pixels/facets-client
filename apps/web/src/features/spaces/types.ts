import type {
  ProjectDocumentsSurfaceTargetDto,
  RecipientClaimedInviteProcessingDto,
  RecipientClaimedInviteProcessingStateDto,
  ShellSpaceItem,
  SpaceAdmissionBlockedReasonDto,
  SpaceAdmissionStateDto,
  SpaceBillingFreezeReasonDto,
  SpaceBillingStateDto,
  SpaceInviteDeliveryDto,
  SpaceInviteRoleDto,
  SpaceMembershipMutationResultDto,
  SpaceMembershipRoleDto,
  SpaceMembershipStatusDto,
  SpacesReadModelProjectDto,
} from "@facets/contracts";
import type { SpaceRollupProjection } from "../../domains/space-rollup";
import type { ProjectFilesSurfaceTarget as FilesSurfaceTarget } from "../files";
import type { OperationalTodayItems, SharedSurfaceRuntime, SharedSurfaceUnreadNotice } from "../shared-surfaces";

export type SpaceOverviewSurfaceId =
  "hub" | "timeline" | "calendar" | "tasks" | "reminders" | "files";
export type ProjectSectionId =
  "project-hub" | "documents" | "calendar" | "tasks" | "reminders" | "files";
export type ProjectRouteSectionTargetId = ProjectSectionId;

export interface SurfaceTab<T extends string> {
  id: T;
  label: string;
}

export interface SharedSurfaceState {
  title: string;
  copy: string;
}

export type SpaceTimelineItemType = "task" | "event" | "reminder";
export type ProjectHubActivityType = SpaceTimelineItemType | "document" | "file";

export interface ProjectTimelineSourceItem {
  id: string;
  label: string;
  updatedOn: string | null;
}

export interface ProjectTimelineSources {
  documents: ProjectTimelineSourceItem[];
  files: ProjectTimelineSourceItem[];
  filesUnread: string | null;
}

export interface SpaceTimelineItemViewModel {
  id: string;
  itemType: SpaceTimelineItemType;
  label: string;
  timestamp: string;
  timestampText: string;
  itemId: string | null;
  reminderId: string | null;
  sourceProjectId: string | null;
}

export interface ProjectHubNotificationInput {
  id: string;
  read: boolean;
  routePath?: string;
  sourceProjectId?: string | null;
  spaceId?: string | null;
  summary?: string;
  timestampText?: string;
  title: string;
}

export interface ProjectHubActivityItemViewModel {
  id: string;
  itemType: ProjectHubActivityType;
  label: string;
  routePath: string | null;
  timestamp: string;
  timestampText: string;
}

export interface ProjectHubActivityClusterViewModel {
  id: string;
  label: string;
  items: ProjectHubActivityItemViewModel[];
}

export interface ProjectHubMemberSummaryViewModel {
  id: string;
  accessLabel: string;
  email: string | null;
  name: string;
  pictureDataUrl: string | null;
  role: SpaceMembershipRoleDto;
}

export interface ProjectHubUnreadNotificationViewModel {
  id: string;
  routePath: string | null;
  summary: string | null;
  timestampText: string;
  title: string;
}

export interface ProjectHubState {
  activity: {
    activeFilter: "all" | ProjectHubActivityType;
    clusters: ProjectHubActivityClusterViewModel[];
    unread: SharedSurfaceUnreadNotice | null;
    filesUnread: string | null;
  };
  members: {
    heading: string;
    items: ProjectHubMemberSummaryViewModel[];
    unavailableReason: string | null;
  };
  unreadNotifications: {
    items: ProjectHubUnreadNotificationViewModel[];
    unavailableReason: string | null;
  };
}

export interface SpaceOpenInviteViewModel {
  id: string;
  email: string | null;
  role: SpaceMembershipRoleDto;
  delivery: SpaceInviteDeliveryDto;
  onShowSpaceFull: (() => void) | null;
}

export interface SpaceMemberViewModel {
  id: string;
  name: string;
  email: string | null;
  pictureDataUrl: string | null;
  role: SpaceMembershipRoleDto;
  canRemove: boolean;
  canVerify: boolean;
  isRemoving: boolean;
  isVerificationStarting: boolean;
  roleChange: {
    availableRoles: SpaceInviteRoleDto[];
    isUpdating: boolean;
  } | null;
}

export type SpaceInviteBlockingReason =
  | "member-limit-exceeded"
  | "subscription-lapsed";

export interface SpaceInviteRecoveryViewModel {
  canManageBilling: boolean;
  isOpeningBilling: boolean;
  onOpenBilling: () => Promise<"opened" | "unavailable">;
  openInvites: Array<SpaceOpenInviteViewModel & { isCancelling: boolean }>;
  removableMembers: Array<{ id: string; name: string; isRemoving: boolean }>;
  onCancelInvite: (inviteId: string) => Promise<void>;
  onRemoveMember: (memberId: string) => Promise<void>;
  refusedInviteEmail: string | null;
  seatFreed: boolean;
  onSendAgain: () => Promise<SpaceMembershipMutationResultDto["status"]>;
  statusMessage: string | null;
}

export interface SpaceInviteViewModel {
  availableRoles: SpaceInviteRoleDto[];
  canInvite: boolean;
  blockingReason: SpaceInviteBlockingReason | null;
  recovery: SpaceInviteRecoveryViewModel;
  defaultRole: SpaceInviteRoleDto;
  helperText: string;
  isSubmitting: boolean;
  dismissBlockingReason: () => void;
  statusMessage: string | null;
  submit: (
    email: string,
    role: SpaceInviteRoleDto,
  ) => Promise<SpaceMembershipMutationResultDto["status"]>;
  unavailableReason: string | null;
}

export interface SpaceBillingStatusViewModel {
  canManageBilling: boolean;
  freezeReason: SpaceBillingFreezeReasonDto | null;
  isOpeningBilling: boolean;
  managementStatusMessage: string | null;
  onOpenBilling: () => Promise<"opened" | "unavailable">;
  state: SpaceBillingStateDto;
}

export interface SpaceLifecycleStatusViewModel {
  admission: {
    state: SpaceAdmissionStateDto;
    reason: SpaceAdmissionBlockedReasonDto;
    updatedAtUnixMs: number;
  } | null;
}

export interface PendingInviteRowViewModel {
  id: string;
  displaySpaceName: string;
  rejoining: boolean;
  role: SpaceInviteRoleDto;
  inviterDisplayName: string | null;
  expiresAtLabel: string;
  isAccepting: boolean;
}

export interface ProcessingInviteRowViewModel {
  id: string;
  displaySpaceName: string;
  role: SpaceInviteRoleDto;
  statusLabel: string;
  processingState: RecipientClaimedInviteProcessingStateDto;
  inviteState: RecipientClaimedInviteProcessingDto["inviteState"];
}

export interface PendingInviteInboxViewModel {
  accept: (inviteId: string) => Promise<"applied" | "unavailable">;
  discoveryMessage: string | null;
  items: PendingInviteRowViewModel[];
  processing: ProcessingInviteRowViewModel[];
  statusMessage: string | null;
  isUnavailable: boolean;
}

export interface OwnMemberReturnNoticeViewModel {
  requestId: string;
  message: string;
}

export interface OwnMemberReturnNoticesViewModel {
  unavailable: OwnMemberReturnNoticeViewModel[];
}

export interface SpaceManualVerificationViewModel {
  memberId: string;
  memberName: string;
  expiresAtLabel: string;
  isConfirming: boolean;
  statusMessage: string | null;
  onCancel: () => void;
  onConfirm: () => Promise<void>;
  onRestart: () => Promise<void>;
}

export interface SpaceProjectViewModel {
  id: string;
  name: string;
  href: string;
  today: OperationalTodayItems | null;
}

export interface SpacesRouteSpaceViewModel {
  membershipStatus?: ShellSpaceItem["membershipStatus"];
  cloudCleanupStatus?: ShellSpaceItem["cloudCleanupStatus"];
  id: string;
  name: string;
  href: string;
  today: OperationalTodayItems;
  canDelete: boolean;
  billingFreezeReason?: SpaceBillingFreezeReasonDto | null;
  billingState?: SpaceBillingStateDto;
  canManageBilling?: boolean;
}

export type SpaceProjectMutationViewResult = {
  status: "applied" | "replayed" | "denied" | "unavailable";
  message: string;
};

export interface SpacesRuntimeState {
  createSpace: (name: string) => Promise<SpaceProjectMutationViewResult>;
  listUnavailableDescription?: string;
  navigateToHref: (href: string) => void;
  requestDeleteSpace: (
    space: SpacesRouteSpaceViewModel,
    invoker?: HTMLElement | null,
  ) => void;
  pendingInvites: PendingInviteInboxViewModel;
  ownMemberReturns: OwnMemberReturnNoticesViewModel;
  shellSpaces: ShellSpaceItem[];
  spaces: SpacesRouteSpaceViewModel[];
}

export interface SpaceProjectsRuntimeState {
  canPublish?: boolean;
  cloudCleanupStatus?: ShellSpaceItem["cloudCleanupStatus"];
  contextLabel: string;
  createProject: (name: string, pinned: boolean) => Promise<SpaceProjectMutationViewResult>;
  isReadOnly?: boolean;
  readOnlyReason?: Exclude<SpaceMembershipStatusDto, "active">;
  navigateToHref: (href: string) => void;
  projects: SpaceProjectViewModel[];
  shellSpaces: ShellSpaceItem[];
  spaceName: string;
  unavailableState: {
    heading: string;
    copy: string;
    returnHref: string;
  } | null;
}

export interface SpaceOverviewRuntimeState {
  activeOverviewSurface: SpaceOverviewSurfaceId;
  activeFileId: string | null;
  contextLabel: string;
  invite: SpaceInviteViewModel | null;
  canPublish?: boolean;
  isReadOnly?: boolean;
  readOnlyReason?: Exclude<SpaceMembershipStatusDto, "active">;
  billingStatus: SpaceBillingStatusViewModel;
  lifecycleStatus: SpaceLifecycleStatusViewModel;
  memberStatusMessage: string | null;
  members: SpaceMemberViewModel[];
  openInvites: SpaceOpenInviteViewModel[];
  navigateToHref: (href: string) => void;
  requestDeleteSpace: (invoker?: HTMLElement | null) => void;
  canDelete: boolean;
  overviewTabs: SurfaceTab<SpaceOverviewSurfaceId>[];
  projects: SpaceProjectViewModel[];
  pendingInvites: PendingInviteInboxViewModel;
  manualVerification: SpaceManualVerificationViewModel | null;
  filesTarget: ProjectFilesSurfaceTarget;
  rollup: SpaceRollupProjection;
  setActiveFileId?: (fileId: string | null) => void;
  setActiveOverviewSurface: (surface: SpaceOverviewSurfaceId) => void;
  sharedSurfaceRuntime: SharedSurfaceRuntime;
  shellSpaces: ShellSpaceItem[];
  spaceId: string;
  spaceName: string;
  timelineState: {
    items: SpaceTimelineItemViewModel[];
    unread: SharedSurfaceUnreadNotice | null;
  };
  beginManualVerification: (memberId: string) => Promise<void>;
  removeMember: (memberId: string) => Promise<void>;
  updateMemberRole: (
    memberId: string,
    role: SpaceInviteRoleDto,
  ) => Promise<void>;
  unavailableState: {
    heading: string;
    copy: string;
    returnHref: string;
  } | null;
}

export interface ProjectRailItem {
  id: string;
  name: string;
  href: string;
  isPinned: boolean;
}

export type ProjectFilesSurfaceTarget = FilesSurfaceTarget & { scope: "space" | "project" };

export interface ProjectRuntimeState {
  activeProjectId: string | null;
  activeProjectName: string | null;
  activeSurface: ProjectSectionId;
  documentsTarget: ProjectDocumentsSurfaceTargetDto;
  filesTarget: ProjectFilesSurfaceTarget;
  hubState: ProjectHubState;
  canPublish?: boolean;
  isReadOnly?: boolean;
  readOnlyReason?: Exclude<SpaceMembershipStatusDto, "active">;
  markProjectHubNotificationRead: (notificationId: string) => Promise<void>;
  navigateToHref: (href: string) => void;
  parentSpaceLabel: string;
  projectRail: {
    activeProjectId: string | null;
    items: ProjectRailItem[];
    instructionText: string;
    isDeleting: boolean;
    isReordering: boolean;
    onDeleteProject: () => Promise<void>;
    onMoveProject: (direction: "left" | "right") => void;
    onSelectProject: (projectId: string) => void;
    reorderStatus: string | null;
  };
  setActiveSurface: (surface: ProjectSectionId) => void;
  setProjectHubActivityFilter: (filter: "all" | ProjectHubActivityType) => void;
  sharedSurfaceRuntime: SharedSurfaceRuntime;
  shellSpaces: ShellSpaceItem[];
  scratchPadCapture: ProjectScratchPadCaptureRuntime;
  spaceId: string;
  spaceName: string;
  surfaceTargets: SurfaceTab<ProjectRouteSectionTargetId>[];
  surfaceTabs: SurfaceTab<ProjectSectionId>[];
  unavailableState: {
    heading: string;
    copy: string;
    returnHref: string;
  } | null;
}

export interface ProjectRouteRuntimeInput {
  requestedProjectId: string | null;
  spaceId: string;
}

export interface ProjectRailRuntimeProject extends SpacesReadModelProjectDto {
  href: string;
}

export interface ProjectScratchPadCaptureScope {
  kind: "project";
  label: string;
  spaceId: string;
  projectId: string;
}

export interface ProjectScratchPadCaptureRuntime {
  draft: string;
  failureMessage: string | null;
  isSaving: boolean;
  isTriggerDisabled: boolean;
  projectName: string;
  scope: ProjectScratchPadCaptureScope | null;
  statusMessage: string | null;
  submit: () => Promise<"saved" | "unavailable">;
  textareaLabel: string;
  triggerUnavailableReason: string | null;
  updateDraft: (value: string) => void;
}
