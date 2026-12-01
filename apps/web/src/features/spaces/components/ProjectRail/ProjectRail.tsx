import { useRef, type KeyboardEvent } from "react";
import type { ProjectRailItem } from "../../types";
import { BusyButton } from "../../../../ui/BusyButton";

interface ProjectRailProps {
  activeProjectId: string | null;
  canReorder?: boolean;
  instructionText: string;
  isReordering: boolean;
  items: ProjectRailItem[];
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
  isReordering,
  items,
  onMoveProject,
  onSelectProject,
  parentSpaceLabel,
  reorderStatus
}: ProjectRailProps) => {
  const itemRefs = useRef<Record<string, HTMLButtonElement | null>>({});
  const instructionId = "project-rail-instructions";
  const statusId = "project-rail-status";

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
      </div>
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
