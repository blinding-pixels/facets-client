import { useQuery } from "@tanstack/react-query";
import type { QueryProjectDocumentsResponseDto, QueryProjectFilesResponseDto } from "@facets/contracts";
import { zonedDayStart } from "../../domains/date-time";
import { documentsQueryKeys } from "../../features/documents";
import { filesQueryKeys } from "../../features/files";
import type { ProjectTimelineSources } from "../../features/spaces";
import { usePlatform } from "../../platform/context";

const updatedOn = (at: string | null): string | null => {
  const parsed = at ? new Date(at) : null;
  return parsed && Number.isFinite(parsed.getTime()) ? zonedDayStart(parsed).toISOString() : null;
};

export const useProjectTimelineSources = (
  spaceId: string,
  projectId: string | null,
  projectName: string,
  shown: boolean
): ProjectTimelineSources => {
  const { documentsAdapter, filesAdapter } = usePlatform();
  const request = { spaceId, sourceProjectId: projectId ?? "" };
  const enabled = shown && projectId !== null;
  const documents = useQuery({
    enabled,
    queryKey: documentsQueryKeys.list(spaceId, request.sourceProjectId),
    queryFn: () => documentsAdapter.listProjectDocuments(request),
    select: (response: QueryProjectDocumentsResponseDto) => ({
      unavailable: response.unavailableReason !== null,
      items: response.documents.map((document, index) => ({
        id: document.documentId,
        label: `${projectName} document ${index + 1}`,
        updatedOn: updatedOn(document.updatedAt)
      }))
    })
  });
  const files = useQuery({
    enabled,
    queryKey: filesQueryKeys.list("project", spaceId, projectId),
    queryFn: () => filesAdapter.queryProjectFiles(request),
    select: (response: QueryProjectFilesResponseDto) => ({
      unavailable: response.unavailableReason !== null,
      items: response.files.map((file) => ({ id: file.fileId, label: file.displayName, updatedOn: updatedOn(file.updatedAt) }))
    })
  });
  return {
    documents: documents.data?.items ?? [],
    files: files.data?.items ?? [],
    filesUnread: documents.isError || files.isError || documents.data?.unavailable || files.data?.unavailable
      ? "This Project's documents or files can't be read right now."
      : null
  };
};
