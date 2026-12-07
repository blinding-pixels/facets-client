import type { ReactNode } from "react";
import type {
  BackendCommandDto,
  CaptureEditableDraftDto,
  CapturePreviewResultDto,
  CaptureSubmitResponseDto,
  CaptureSurfaceScopeDto,
  DeviceRetirementReasonDto,
  QuerySpacesReadModelResponseDto,
  ShellContextKind,
  ShellProfile,
  ShellSpaceItem,
} from "@facets/contracts";
import type { ShellNotification } from "./notifications";
import type { QuickThought } from "./quick-thoughts";

export type {
  ShellContextKind,
  ShellProfile,
  ShellSpaceItem,
} from "@facets/contracts";

export interface AppShellProps {
  activeContext: ShellContextKind;
  captureResultLabel: string | null;
  children: ReactNode;
  contextLabel: string;
  contextDescription?: string;
  captureScope: CaptureSurfaceScopeDto;
  captureScopeOptions: CaptureSurfaceScopeDto[];
  onCapturePreview: (
    text: string,
    scope: CaptureSurfaceScopeDto,
  ) => Promise<CapturePreviewResultDto>;
  onCaptureSubmit: (
    sourceText: string,
    draft: CaptureEditableDraftDto,
    scope: CaptureSurfaceScopeDto,
    assigneeMemberIds?: string[],
  ) => Promise<CaptureSubmitResponseDto>;
  activeSpaceId?: string | null;
  onCreateProject?: () => void;
  onCreateSpace: () => void;
  onDeleteSpace?: (space: ShellSpaceItem, invoker?: HTMLElement | null) => void;
  onOpenSearch: () => void;
  onDismissQuickThought: (thoughtId: string) => void;
  onMarkNotificationRead: (notificationId: string) => Promise<void>;
  onNavigateNotification: (routePath: string) => void;
  onRetryMembershipAction: (actionId: string, spaceId: string) => void;
  onSubmitQuickThought: (text: string) => Promise<CaptureSubmitResponseDto>;
  onSelectContext: (context: ShellContextKind) => void;
  onSelectSpace: (spaceId: string) => void;
  profile: ShellProfile;
  profileMenuLabel: string;
  retirementReason?: DeviceRetirementReasonDto | null;
  onStartOver?: () => Promise<BackendCommandDto>;
  quickThoughts: QuickThought[];
  quickThoughtsOpen?: boolean;
  onQuickThoughtsOpenChange?: (
    open: boolean,
    options?: { restoreFocus?: boolean },
  ) => void;
  searchOverlay?: ReactNode;
  searchOverlayOpen?: boolean;
  notifications?: ShellNotification[];
  notificationsBlocked?: boolean;
  spaces: ShellSpaceItem[];
  spacesSnapshot?: QuerySpacesReadModelResponseDto | null;
}
