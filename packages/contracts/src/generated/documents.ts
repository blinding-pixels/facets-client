export type ActiveProjectDocumentDto = {
	snapshotEncoding: DocumentSnapshotEncodingDto,
	state: Uint8Array | null,
	writerClientId: number,
	version: string | null,
	characterLimit: number,
} & ProjectDocumentSummaryDto;

export type CreateProjectDocumentResponseDto = {
	document: ProjectDocumentSummaryDto | null,
	unavailableReason: SpaceRefusalReasonDto | null,
};

export type DeleteProjectDocumentRequestDto = {
	clientMutationId: string,
} & ProjectDocumentScopeDto;

export type DocumentCommandStatusDto = "applied" | "replayed" | "denied" | "unavailable";

export type DocumentMutationResultDto = {
	spaceId: string,
	sourceProjectId: string,
	documentId: string,
	streamId: string | null,
	acceptedEpoch: number | null,
	grantEpoch: number | null,
	status: DocumentCommandStatusDto,
	version: string | null,
	updatedAt: string | null,
	unavailableReason: SpaceRefusalReasonDto | null,
};

export type DocumentSnapshotEncodingDto = "y-update-v1";

export type ProjectDocumentScopeDto = {
	spaceId: string,
	sourceProjectId: string,
	documentId: string,
};

export type ProjectDocumentSummaryDto = {
	spaceId: string,
	sourceProjectId: string,
	documentId: string,
	streamId: string,
	acceptedEpoch: number,
	grantEpoch: number,
	updatedAt: string | null,
	arriving: boolean,
};

export type QueryProjectDocumentRequestDto = {
	knownVersion: string | null,
} & ProjectDocumentScopeDto;

export type QueryProjectDocumentResponseDto = {
	document: ActiveProjectDocumentDto | null,
	unavailableReason: SpaceRefusalReasonDto | null,
};

export type QueryProjectDocumentsRequestDto = {
	spaceId: string,
	sourceProjectId: string,
};

export type QueryProjectDocumentsResponseDto = {
	documents: ProjectDocumentSummaryDto[],
	activeDocumentId: string | null,
	unavailableReason: SpaceRefusalReasonDto | null,
};

export type SaveDocumentUpdateRequestDto = {
	clientMutationId: string,
	snapshotEncoding: DocumentSnapshotEncodingDto,
	update: string,
} & ProjectDocumentScopeDto;

export type SpaceRefusalReasonDto = "local-store-locked" | "local-store-not-open" | "grant-missing" | "grant-revoked" | "device-revoked" | "member-revoked" | "space-publish-denied" | "account-deleted" | "device-signed-out-of-account" | "account-deletion-pending" | "space-joining" | "document-arriving" | "documents-not-yet-available" | "document-full" | "document-too-large" | "document-not-found" | "deleted-surface-stream" | "space-closing" | "space-closed" | "stale-authority" | "operational-stream-not-enrolled" | "authority-transition-in-progress" | "membership-transition-stale" | "connection-required" | "sync-service-unavailable" | "account-link-required" | "account-verification-required" | "owner-authority-required" | "fresh-proof-required" | "native-unlock-key-required" | "invalid-role" | "owner-transfer-unavailable" | "member-limit-exceeded" | "subscription-lapsed" | "invite-role-conflict" | "invite-not-open" | "space-member-not-found" | "member-return-words-mismatch" | "member-return-request-unavailable" | "display-name-required" | "project-order-stale" | "active-membership-forget-denied" | "space-cleanup-in-progress" | "cli-grant-stale" | "provider-unavailable" | "store-unavailable" | "local-storage-full" | "capture-space-required" | "capture-date-not-understood" | "capture-priority-unknown" | "shell-surface-unavailable" | "capture-apply-outcome-unknown" | "capture-apply-response-invalid" | "unavailable";
