export type AssociateFileWithProjectRequestDto = {
	spaceId: string,
	fileId: string,
	projectId: string,
	clientMutationId: string,
};

export type CreateFileFolderRequestDto = {
	spaceId: string,
	parentNodeId: string,
	displayName: string,
	siblingOrderKey: string,
	clientMutationId: string,
};

export type CreateFileShareLinkRequestDto = {
	spaceId: string,
	fileId: string,
	access: FileShareAccessDto,
	expiresInDays: number,
	password: string | null,
};

export type EmbedFileRequestDto = {
	scope: ProjectDocumentScopeDto,
	clientMutationId: string,
	documentTitle: string,
	source: EmbedFileSourceDto,
};

export type EmbedFileResponseDto = {
	embed: FileEmbedDto | null,
	unavailableReason: FilesUnavailableReasonDto | null,
};

export type EmbedFileSourceDto = { kind: "existingFile"; fileId: string } | { kind: "pastedFile"; fileName: string; bytes: string };

export type EmbedNativeFilesRequestDto = {
	scope: ProjectDocumentScopeDto,
	clientMutationId: string,
	documentTitle: string,
	source: EmbedNativeFilesSourceDto,
};

export type EmbedNativeFilesResponseDto = {
	results: EmbedFileResponseDto[],
};

export type EmbedNativeFilesSourceDto = { kind: "clipboard" } | { kind: "drop"; dropId: string };

export type FileEmbedAvailabilityDto = "live" | "beingAdded" | "deleted";

export type FileEmbedDisplayDto = { kind: "image"; pixelWidth: number; pixelHeight: number; local: FileEmbedLocalImageDto } | { kind: "pdf"; pageCount: number | null; preview: FileEmbedPreviewSizeDto | null } | { kind: "attachment" };

export type FileEmbedDto = {
	spaceId: string,
	fileId: string,
	displayName: string,
	sizeBytes: number,
	extensionHint: string | null,
	availability: FileEmbedAvailabilityDto,
	original: FileEmbedOriginalDto,
	openAction: FileEmbedOpenActionDto,
	display: FileEmbedDisplayDto,
	permittedActions: FilesFileActionDto[],
};

export type FileEmbedLocalImageDto = "original" | "preview";

export type FileEmbedOpenActionDto = { kind: "viewInApp" } | { kind: "openInDefaultApp" } | { kind: "saveCopyOnly" } | { kind: "unavailable"; reason: FilesUnavailableReasonDto };

export type FileEmbedOriginalDto = "available" | "uploading";

export type FileEmbedPreviewSizeDto = {
	pixelWidth: number,
	pixelHeight: number,
};

export type FileShareAccessDto = "view" | "download";

export type FileShareLinkDto = {
	shareId: string,
	access: FileShareAccessDto,
	hasPassword: boolean,
	expiresAtEpochSeconds: number,
	madeByYou: boolean,
	canCopy: boolean,
	canRevoke: boolean,
	revoking: boolean,
};

export type FileShareLinkRequestDto = {
	spaceId: string,
	shareId: string,
};

export type FileShareLinkRevokeResponseDto = {
	unavailableReason: FileShareLinkUnavailableReasonDto | null,
};

export type FileShareLinkUnavailableReasonDto = "offline" | "locked" | "subscription-required" | "still-uploading" | "preview-still-uploading" | "view-not-offered" | "file-in-trash" | "removed" | "not-allowed" | "not-on-this-device" | "unavailable";

export type FileShareLinkUrlResponseDto = {
	shareId: string | null,
	url: string | null,
	expiresAtEpochSeconds: number | null,
	unavailableReason: FileShareLinkUnavailableReasonDto | null,
};

export type FileShareLinksRequestDto = {
	spaceId: string,
	fileId: string,
};

export type FileShareLinksResponseDto = {
	links: FileShareLinkDto[] | null,
	unavailableReason: FileShareLinkUnavailableReasonDto | null,
};

export type FileTreeFolderLinkDto = { kind: "project"; projectId: string } | { kind: "document"; projectId: string; documentId: string };

export type FileTreeMutationResponseDto = {
	status: FilesActionStatusDto,
	clientMutationId: string | null,
	mutationKind: string | null,
	generation: HostMutationGenerationDto | null,
	tree: FileTreeProjectionDto | null,
	unavailableReason: FilesUnavailableReasonDto | null,
};

export type FileTreeNodeKindDto = "space-root" | "folder" | "file" | "trash";

export type FileTreeNodeSummaryDto = {
	spaceId: string,
	nodeId: string,
	parentNodeId: string | null,
	kind: FileTreeNodeKindDto,
	fileId: string | null,
	displayName: string,
	siblingOrderKey: string,
	trashed: boolean,
	link: FileTreeFolderLinkDto | null,
};

export type FileTreeProjectionDto = {
	spaceId: string,
	rootNodeId: string,
	trashNodeId: string,
	nodes: FileTreeNodeSummaryDto[],
};

export type FilesActionResultDto = {
	fileId: string,
	spaceId: string,
	sourceProjectId: string | null,
	status: FilesActionStatusDto,
	clientMutationId: string | null,
	mutationKind: string | null,
	generation: HostMutationGenerationDto | null,
	unavailableReason: FilesUnavailableReasonDto | null,
};

export type FilesActionStatusDto = "applied" | "quota-denied" | "upload-denied" | "delete-denied" | "provider-denied" | "cloud-denied" | "unavailable";

export type FilesDeleteConfirmationAssociatedProjectDto = {
	projectId: string,
	name: string,
};

export type FilesDeleteConfirmationDocumentDto = {
	projectId: string,
	documentId: string,
	title: string | null,
};

export type FilesDeleteConfirmationSummaryDto = {
	fileId: string,
	spaceId: string,
	sourceProjectId: string | null,
	displayName: string,
	otherAssociatedProjects: FilesDeleteConfirmationAssociatedProjectDto[],
	usedInDocuments: FilesDeleteConfirmationDocumentDto[],
	deleteAllowed: boolean,
	unavailableReason: FilesUnavailableReasonDto | null,
};

export type FilesDeleteRequestDto = {
	fileId: string,
	spaceId: string,
	sourceProjectId: string | null,
	clientMutationId: string,
};

export type FilesFileActionDto = "rename" | "move" | "trash" | "restore" | "add-to-project" | "remove-from-project" | "delete-permanently" | "withdraw-upload" | "share-link" | "share-view";

export type FilesFileIdentityDto = {
	fileId: string,
	spaceId: string,
	sourceProjectId: string | null,
};

export type FilesManifestAssociatedProjectDto = {
	projectId: string,
	name: string,
};

export type FilesManifestMaterializationStateDto = "not-materialized" | "materialized" | "eviction-pending" | "revoked";

export type FilesManifestSummaryDto = {
	fileId: string,
	revisionId: string,
	spaceId: string,
	sourceProjectId: string | null,
	originProjectId: string | null,
	associatedProjectIds: string[],
	associatedProjects: FilesManifestAssociatedProjectDto[],
	parentFolderId: string,
	permittedActions: FilesFileActionDto[],
	displayName: string,
	declaredMediaType: string | null,
	extensionHint: string | null,
	plaintextSizeBytes: number,
	materializationState: FilesManifestMaterializationStateDto,
	uploadState: FilesUploadStateDto,
	uploadProgressPercent: number | null,
	uploadWaitsForStorage: boolean,
	uploadStateGeneration: number | null,
	updatedAt: string,
};

export type FilesMaterializeResponseDto = {
	file: FilesManifestSummaryDto | null,
	unavailableReason: FilesUnavailableReasonDto | null,
};

export type FilesPreviewDecisionResponseDto = {
	fileId: string,
	spaceId: string,
	sourceProjectId: string | null,
	previewDisposition: FilesPreviewDispositionDto,
	openExternallyAllowed: boolean,
	exportAllowed: boolean,
	quarantineRequired: boolean,
	unavailableReason: FilesUnavailableReasonDto | null,
};

export type FilesPreviewDispositionDto = "in-app" | "external-only" | "blocked";

export type FilesUnavailableReasonDto = "locked" | "deferred" | "picker-dismissed" | "materialization-required" | "too-large" | "quota-denied" | "upload-denied" | "delete-denied" | "provider-denied" | "cloud-denied" | "cloud-unavailable" | "original-uploading" | "space-closed" | "unavailable";

export type FilesUploadStateDto = "pending" | "uploading" | "finalizing" | "durable" | "retryable" | "failed-closed";

export type HostMutationGenerationDto = {
	generation: number,
};

export type MoveFileNodeRequestDto = {
	spaceId: string,
	nodeId: string,
	newParentNodeId: string,
	siblingOrderKey: string,
	clientMutationId: string,
};

export type MoveFileNodeToTrashRequestDto = {
	spaceId: string,
	nodeId: string,
	clientMutationId: string,
};

export type PrepareDeleteRequestDto = {
	fileId: string,
	spaceId: string,
	sourceProjectId: string | null,
};

export type PrepareDeleteResponseDto = {
	summary: FilesDeleteConfirmationSummaryDto | null,
	unavailableReason: FilesUnavailableReasonDto | null,
};

export type ProjectDocumentScopeDto = {
	spaceId: string,
	sourceProjectId: string,
	documentId: string,
};

export type QueryFileEmbedsRequestDto = {
	spaceId: string,
	fileIds: string[],
};

export type QueryFileEmbedsResponseDto = {
	embeds: FileEmbedDto[],
	unavailableReason: FilesUnavailableReasonDto | null,
};

export type QueryFileTreeRequestDto = {
	spaceId: string,
};

export type QueryFileTreeResponseDto = {
	tree: FileTreeProjectionDto | null,
	unavailableReason: FilesUnavailableReasonDto | null,
};

export type QueryProjectFilesRequestDto = {
	spaceId: string,
	sourceProjectId: string,
};

export type QueryProjectFilesResponseDto = {
	files: FilesManifestSummaryDto[],
	unavailableReason: FilesUnavailableReasonDto | null,
};

export type QuerySpaceFilesRequestDto = {
	spaceId: string,
};

export type RenameFileNodeRequestDto = {
	spaceId: string,
	nodeId: string,
	displayName: string,
	siblingOrderKey: string,
	clientMutationId: string,
};

export type RequestProjectFileUploadRequestDto = {
	spaceId: string,
	sourceProjectId: string,
	clientMutationId: string,
};

export type RequestProjectFileUploadResponseDto = {
	status: FilesActionStatusDto,
	clientMutationId: string | null,
	mutationKind: string | null,
	generation: HostMutationGenerationDto | null,
	file: FilesManifestSummaryDto | null,
	unavailableReason: FilesUnavailableReasonDto | null,
};

export type RequestSpaceFileUploadRequestDto = {
	spaceId: string,
	clientMutationId: string,
};

export type RestoreFileNodeFromTrashRequestDto = {
	spaceId: string,
	nodeId: string,
	restoredParentNodeId: string,
	siblingOrderKey: string,
	clientMutationId: string,
};
