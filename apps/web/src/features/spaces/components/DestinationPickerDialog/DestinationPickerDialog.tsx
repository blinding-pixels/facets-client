import { useId, useRef, useState } from "react";
import type { CaptureSurfaceScopeDto, SpacesReadModelProjectDto } from "@facets/contracts";
import { ModalDialog } from "../../../../ui/ModalDialog";
import { BusyButton } from "../../../../ui/BusyButton";

export type SpaceDestination = Exclude<CaptureSurfaceScopeDto, { kind: "home" }>;

interface DestinationPickerDialogProps {
  title: string;
  confirmLabel: string;
  spaces: ReadonlyArray<{ id: string; name: string }>;
  projects: ReadonlyArray<SpacesReadModelProjectDto>;
  allowSpace: boolean;
  initial: { spaceId: string; projectId: string | null };
  busy: boolean;
  onConfirm: (destination: SpaceDestination) => void;
  onDismiss: () => void;
}

const fieldClassName = "h-xl rounded-control border border-border-muted bg-surface px-xs text-text";
const buttonClassName =
  "rounded-control border border-border-muted bg-surface px-sm py-xs font-bold text-text hover:bg-(--color-row-hover) disabled:cursor-not-allowed disabled:opacity-70 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring";

export const DestinationPickerDialog = ({
  title,
  confirmLabel,
  spaces,
  projects,
  allowSpace,
  initial,
  busy,
  onConfirm,
  onDismiss
}: DestinationPickerDialogProps) => {
  const headingId = useId();
  const firstFieldRef = useRef<HTMLSelectElement>(null);
  const [spaceId, setSpaceId] = useState(initial.spaceId);
  const [projectId, setProjectId] = useState(initial.projectId ?? "");
  const space = spaces.find((entry) => entry.id === spaceId) ?? spaces[0];
  const spaceProjects = projects
    .filter((project) => project.spaceId === space.id && project.isAccessible)
    .sort((left, right) => left.visibleOrder - right.visibleOrder);
  const project =
    spaceProjects.find((entry) => entry.sourceProjectId === projectId) ?? (allowSpace ? undefined : spaceProjects[0]);
  const destination: SpaceDestination | null = project
    ? { kind: "project", label: project.name, spaceId: space.id, projectId: project.sourceProjectId }
    : allowSpace
      ? { kind: "space", label: space.name, spaceId: space.id }
      : null;

  return (
    <ModalDialog
      busy={busy}
      initialFocusRef={firstFieldRef}
      labelledBy={headingId}
      onDismiss={onDismiss}
      restoreFocusOnClose
      size="compact"
    >
      <form
        className="grid gap-md"
        onSubmit={(event) => {
          event.preventDefault();
          if (destination) onConfirm(destination);
        }}
      >
        <h2 id={headingId} className="m-0 font-serif text-heading-2 tracking-heading">
          {title}
        </h2>
        {spaces.length > 1 ? (
          <label className="grid gap-2xs text-label-sm text-text-secondary">
            Space
            <select
              ref={firstFieldRef}
              className={fieldClassName}
              value={space.id}
              onChange={(event) => {
                setSpaceId(event.target.value);
                setProjectId("");
              }}
            >
              {spaces.map((entry) => (
                <option key={entry.id} value={entry.id}>
                  {entry.name}
                </option>
              ))}
            </select>
          </label>
        ) : (
          <p className="m-0 text-body-sm text-text-secondary">In {space.name}</p>
        )}
        <label className="grid gap-2xs text-label-sm text-text-secondary">
          {allowSpace ? "Put it in" : "Project"}
          <select
            ref={spaces.length > 1 ? undefined : firstFieldRef}
            className={fieldClassName}
            value={project?.sourceProjectId ?? ""}
            onChange={(event) => setProjectId(event.target.value)}
          >
            {allowSpace ? <option value="">{space.name} (the Space itself)</option> : null}
            {spaceProjects.map((entry) => (
              <option key={entry.sourceProjectId} value={entry.sourceProjectId}>
                {entry.name}
              </option>
            ))}
          </select>
        </label>
        <div className="flex flex-wrap justify-end gap-xs">
          <button type="button" className={buttonClassName} onClick={onDismiss}>
            Cancel
          </button>
          <BusyButton type="submit" busy={busy} disabled={!destination} className={buttonClassName}>
            {confirmLabel}
          </BusyButton>
        </div>
      </form>
    </ModalDialog>
  );
};
