import { useReadMeasurementCommit } from "../../../../platform/observability/performanceMeasurements";
import { useEffect, useRef } from "react";
import type { ProjectFilesRuntime } from "../../types";
import { FilesDetailPane } from "../FilesDetailPane";
import { FilesEmptyState } from "../FilesEmptyState";
import { FilesManifestList } from "../FilesManifestList";
import { FilesToolbar } from "../FilesToolbar";

interface ProjectFilesSurfaceProps {
  closed?: boolean;
  readOnly?: boolean;
  runtime: ProjectFilesRuntime;
}

export const ProjectFilesSurface = ({ closed = false, readOnly = false, runtime }: ProjectFilesSurfaceProps) => {
  const measurementRef = useReadMeasurementCommit([runtime.scope === "space" ? "space_files" : "project_files", "files_tree"], runtime.status === "ready");
  const uploadButtonRef = useRef<HTMLButtonElement | null>(null);
  const buttonRefs = useRef(new Map<string, HTMLButtonElement>());
  const previousIsUploadingRef = useRef(runtime.isUploading);
  const previousCountRef = useRef(runtime.files.length);
  const previousFileIdsRef = useRef<string[]>(runtime.files.map((file) => file.fileId));
  const previousSelectedFileIdRef = useRef<string | null>(runtime.selectedFileId);

  useEffect(() => {
    const shouldFocusNewFile =
      previousIsUploadingRef.current &&
      !runtime.isUploading &&
      runtime.files.length > previousCountRef.current &&
      runtime.selectedFileId !== null;

    if (shouldFocusNewFile && runtime.selectedFileId) {
      buttonRefs.current.get(runtime.selectedFileId)?.focus();
    }

    const currentFileIds = runtime.files.map((file) => file.fileId);
    const previousSelectedFileId = previousSelectedFileIdRef.current;
    const removedSelectedFile =
      previousSelectedFileId !== null &&
      previousFileIdsRef.current.includes(previousSelectedFileId) &&
      !currentFileIds.includes(previousSelectedFileId);

    if (removedSelectedFile) {
      if (runtime.selectedFileId) {
        buttonRefs.current.get(runtime.selectedFileId)?.focus();
      } else {
        uploadButtonRef.current?.focus();
      }
    }

    previousIsUploadingRef.current = runtime.isUploading;
    previousCountRef.current = runtime.files.length;
    previousFileIdsRef.current = currentFileIds;
    previousSelectedFileIdRef.current = runtime.selectedFileId;
  }, [runtime.files, runtime.isUploading, runtime.selectedFileId]);

  return (
    <section ref={measurementRef} className="grid gap-lg" aria-labelledby="project-files-heading">
      {readOnly ? (
        <h2 id="project-files-heading" className="m-0 font-serif text-heading-2 tracking-heading">
          {runtime.heading}
        </h2>
      ) : (
        <FilesToolbar
          buttonRef={uploadButtonRef}
          disabled={runtime.status !== "ready"}
          heading={runtime.heading}
          isUploading={runtime.isUploading}
          onRequestUpload={() => {
            void runtime.requestUpload();
          }}
        />
      )}

      {runtime.files.some((file) => file.uploadWaitsForStorage) ? (
        <div className="grid gap-xs rounded-panel border border-border-muted bg-surface p-md shadow-soft-subtle">
          <p role="status" aria-live="polite" className="m-0 text-body-sm text-text">
            {runtime.getMoreStorage
              ? "Your storage is full, so some files are waiting to upload. They upload by themselves once there's room."
              : "This Space's storage is full, so some files are waiting to upload. They upload by themselves once there's room."}
          </p>
          {runtime.getMoreStorage && !readOnly ? (
            <button
              type="button"
              onClick={runtime.getMoreStorage}
              className="w-fit min-h-[var(--control-height)] rounded-control border border-border-muted bg-surface-highest px-sm py-xs text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
            >
              Get more storage
            </button>
          ) : null}
        </div>
      ) : null}

      {runtime.status === "unavailable" ? (
        <section
          className="grid gap-sm rounded-panel border border-border-muted bg-surface p-md shadow-soft-subtle"
          aria-labelledby="project-files-unavailable-heading"
        >
          <h3 id="project-files-unavailable-heading" className="m-0 font-serif text-heading-3 tracking-heading">
            Files status
          </h3>
          <p role="status" aria-live="polite" className="m-0 text-body-sm text-text-secondary">
            {runtime.unavailableReason ?? "The Project Files surface is unavailable."}
          </p>
          {!closed ? <button
            type="button"
            onClick={runtime.retry}
            className="w-fit min-h-[var(--control-height)] rounded-control border border-border-muted bg-surface-highest px-sm py-xs text-text"
          >
            Retry
          </button> : null}
        </section>
      ) : runtime.status === "loading" ? null : runtime.files.length === 0 ? (
        <FilesEmptyState actionStatus={runtime.actionStatus} isUploading={runtime.isUploading} readOnly={readOnly} scope={runtime.scope} />
      ) : (
        <div className="grid gap-lg xl:grid-cols-[20rem_minmax(0,1fr)]">
          <FilesManifestList
            files={runtime.files}
            onSelect={runtime.selectFile}
            registerButton={(fileId, node) => {
              if (node) {
                buttonRefs.current.set(fileId, node);
                return;
              }
              buttonRefs.current.delete(fileId);
            }}
          />
          <FilesDetailPane closed={closed} readOnly={readOnly} runtime={runtime} />
        </div>
      )}
    </section>
  );
};
