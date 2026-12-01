import { useRef } from "react";
import type { FileEmbedDto } from "@facets/contracts";
import { ModalDialog } from "../../../../ui/ModalDialog";
import { fileEmbedUrl } from "../../runtime/fileEmbeds";

interface FileEmbedViewerProps {
  embed: FileEmbedDto;
  onClose: () => void;
  onOpenInDefaultApp: () => void;
}

export const FileEmbedViewer = ({ embed, onClose, onOpenInDefaultApp }: FileEmbedViewerProps) => {
  const closeRef = useRef<HTMLButtonElement | null>(null);
  const local = embed.display.kind === "image" ? embed.display.local : "preview";
  return (
    <ModalDialog
      initialFocusRef={closeRef}
      labelledBy="file-embed-viewer-title"
      onDismiss={onClose}
      size="wide"
    >
      <div className="grid gap-md">
        <h2 id="file-embed-viewer-title" className="m-0 font-serif text-heading-3">
          {embed.displayName}
        </h2>
        <img
          className="max-h-[70vh] max-w-full object-contain"
          src={fileEmbedUrl(embed.spaceId, embed.fileId, local === "original" ? "original" : "preview")}
          alt={embed.displayName}
        />
        <div className="flex gap-sm justify-end">
          <button type="button" className="rounded-md border border-border-muted px-sm py-xs" onClick={onOpenInDefaultApp}>
            Open in default app
          </button>
          <button ref={closeRef} type="button" className="rounded-md border border-border-muted px-sm py-xs" onClick={onClose}>
            Close
          </button>
        </div>
      </div>
    </ModalDialog>
  );
};
