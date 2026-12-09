import { useId, useRef, useState, type KeyboardEvent } from "react";
import type { ProjectRailItem } from "../../types";
import { BusyButton } from "../../../../ui/BusyButton";
import { ModalDialog } from "../../../../ui/ModalDialog";

interface ProjectRailProps {
  activeProjectId: string | null;
  canReorder?: boolean;
  instructionText: string;
  isDeleting?: boolean;
  isReordering: boolean;
  items: ProjectRailItem[];
  onDeleteProject?: () => Promise<void>;
  onMoveProject: (direction: "left" | "right") => void;
  onSelectProject: (projectId: string) => void;
  parentSpaceLabel: string;
  reorderStatus: string | null;
}

const railItemBaseClassName =
  "min-h-[var(--control-height)] rounded-control border border-border-muted px-sm py-xs text-left text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring";
const railItemClassName = `${railItemBaseClassName} bg-surface hover:bg-(--color-row-hover)`;
const activeRailItemClassName = `${railItemBaseClassName} selected-ribbon`;

export const ProjectRail = ({
  activeProjectId,
  canReorder = true,
  instructionText,
  isDeleting = false,
  isReordering,
  items,
  onDeleteProject,
  onMoveProject,
  onSelectProject,
  parentSpaceLabel,
  reorderStatus
}: ProjectRailProps) => {
  const itemRefs = useRef<Record<string, HTMLButtonElement | null>>({});
  const instructionId = "project-rail-instructions";
  const statusId = "project-rail-status";
  const activeProject = items.find((item) => item.id === activeProjectId);
  const [confirmingDelete, setConfirmingDelete] = useState(false);

  const selectIndex = (index: number): void => {
    const nextItem = items[index];
    if (!nextItem) {
      return;
    }
    itemRefs.current[nextItem.id]?.focus();
    onSelectProject(nextItem.id);
  };

  const handleKeyDown = (event: KeyboardEvent<HTMLButtonElement>, index: number): void => {
    if (isReordering) {
      if (["ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)) {
        event.preventDefault();
      }
      return;
    }

    if (canReorder && event.ctrlKey && (event.key === "ArrowLeft" || event.key === "ArrowRight")) {
      event.preventDefault();
      onMoveProject(event.key === "ArrowLeft" ? "left" : "right");
      return;
    }

    if (event.key === "ArrowRight") {
      event.preventDefault();
      selectIndex((index + 1) % items.length);
      return;
    }
    if (event.key === "ArrowLeft") {
      event.preventDefault();
      selectIndex((index - 1 + items.length) % items.length);
      return;
    }
    if (event.key === "Home") {
      event.preventDefault();
      selectIndex(0);
      return;
    }
    if (event.key === "End") {
      event.preventDefault();
      selectIndex(items.length - 1);
    }
  };

  return (
    <section className="group rounded-panel border border-border-muted bg-surface p-md shadow-soft-subtle" aria-labelledby="project-rail-heading">
      <div className="flex flex-wrap items-end justify-between gap-md">
        <div>
          <h2 id="project-rail-heading" className="m-0 font-serif text-heading-3 tracking-heading">
            Projects in {parentSpaceLabel}
          </h2>
        </div>
        <p
          id={instructionId}
          className="sr-only group-has-[:focus-visible]:not-sr-only group-has-[:focus-visible]:m-0 group-has-[:focus-visible]:max-w-3xl group-has-[:focus-visible]:text-label-sm group-has-[:focus-visible]:text-text-secondary"
        >
          {instructionText}
        </p>
        {canReorder && onDeleteProject && activeProject ? (
          <button
            type="button"
            onClick={() => setConfirmingDelete(true)}
            className="rounded-control border border-danger/35 bg-surface px-sm py-xs text-label-sm font-bold text-danger hover:bg-(--color-row-hover) focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
          >
            Delete Project
          </button>
        ) : null}
      </div>
      {confirmingDelete && activeProject && onDeleteProject ? (
        <DeleteProjectDialog
          isDeleting={isDeleting}
          name={activeProject.name}
          onCancel={() => setConfirmingDelete(false)}
          onConfirm={() => void onDeleteProject().finally(() => setConfirmingDelete(false))}
        />
      ) : null}
      <nav
        aria-label={`Projects in ${parentSpaceLabel}`}
        aria-busy={isReordering}
        aria-describedby={`${instructionId} ${statusId}`}
      >
        <ul className="m-0 mt-md grid list-none gap-xs p-0 [grid-template-columns:repeat(auto-fit,minmax(12rem,1fr))]">
          {items.map((item, index) => {
            const selected = item.id === activeProjectId;
            return (
              <li key={item.id}>
                <BusyButton
                  ref={(element) => {
                    itemRefs.current[item.id] = element;
                  }}
                  type="button"
                  busy={isReordering}
                  aria-current={selected ? "page" : undefined}
                  className={`${selected ? activeRailItemClassName : railItemClassName} grid w-full grid-cols-[minmax(0,1fr)_auto] items-center gap-xs`}
                  onClick={() => onSelectProject(item.id)}
                  onKeyDown={(event) => handleKeyDown(event, index)}
                >
                  <span>{item.name}</span>
                  {item.isPinned ? <span className="text-label-sm">Pinned</span> : null}
                </BusyButton>
              </li>
            );
          })}
        </ul>
      </nav>
      <p id={statusId} className="mb-0 mt-sm text-label-sm text-text-secondary" aria-live="polite">
        {reorderStatus ?? ""}
      </p>
    </section>
  );
};

const DeleteProjectDialog = ({
  isDeleting,
  name,
  onCancel,
  onConfirm
}: {
  isDeleting: boolean;
  name: string;
  onCancel: () => void;
  onConfirm: () => void;
}) => {
  const headingId = useId();
  const descriptionId = useId();
  const cancelRef = useRef<HTMLButtonElement | null>(null);
  return (
    <ModalDialog
      labelledBy={headingId}
      describedBy={descriptionId}
      busy={isDeleting}
      canDismiss={!isDeleting}
      initialFocusRef={cancelRef}
      onDismiss={onCancel}
      size="compact"
      tone="danger"
    >
      <h2 id={headingId} className="m-0 font-serif text-heading-2 tracking-heading">Delete {name}?</h2>
      <p id={descriptionId} className="m-0 text-body-sm text-text-secondary">
        {name} and its documents are removed for every member of this Space. Its tasks, events and reminders stay in the Space, and its files stay in Space Files.
      </p>
      <div className="flex flex-wrap justify-end gap-xs">
        <button
          ref={cancelRef}
          type="button"
          disabled={isDeleting}
          onClick={onCancel}
          className="rounded-control border border-border-muted bg-surface px-sm py-xs font-bold text-text-secondary hover:bg-(--color-row-hover) disabled:cursor-not-allowed disabled:opacity-70 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
        >
          Cancel
        </button>
        <BusyButton
          type="button"
          busy={isDeleting}
          onClick={onConfirm}
          className="rounded-control border border-danger/35 bg-surface px-sm py-xs font-bold text-danger hover:bg-(--color-row-hover) aria-disabled:cursor-not-allowed aria-disabled:opacity-70 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
        >
          {isDeleting ? "Deleting" : "Delete Project"}
        </BusyButton>
      </div>
    </ModalDialog>
  );
};
