import { ProfileAvatarVisual } from "../../../../ui/ProfileAvatarVisual";
import type { ProjectHubState } from "../../types";
import { StatePanel } from "../states";

interface ProjectMembersSummaryProps {
  members: ProjectHubState["members"];
}

const roleToneClassNames: Record<ProjectHubState["members"]["items"][number]["role"], string> = {
  owner: "bg-(--facet-persimmon-bg) text-text",
  admin: "bg-(--facet-teal-bg) text-text",
  member: "bg-(--facet-indigo-bg) text-text",
  viewer: "bg-surface-highest text-text"
};

export const ProjectMembersSummary = ({ members }: ProjectMembersSummaryProps) => {
  if (members.unavailableReason) {
    return <StatePanel copy={members.unavailableReason} title="Members unavailable" />;
  }

  return (
    <section
      className="rounded-panel border border-border-muted bg-surface p-md shadow-soft-subtle"
      aria-labelledby="project-hub-members-heading"
    >
      <h3 id="project-hub-members-heading" className="m-0 text-heading-4">
        {members.heading}
      </h3>
      {members.items.length === 0 ? (
        <p className="mb-0 mt-sm text-text-secondary">
          No members yet.
        </p>
      ) : (
        <ul className="m-0 mt-md grid list-none gap-sm p-0" aria-label={members.heading}>
          {members.items.map((member) => (
            <li key={member.id} className="rounded-control border border-border-muted bg-surface-container p-sm">
              <div className="flex flex-wrap items-start justify-between gap-sm">
                <div className="flex min-w-0 items-start gap-sm">
                  {member.pictureDataUrl ? (
                    <ProfileAvatarVisual
                      dataUrl={member.pictureDataUrl}
                      displayName={member.name}
                      initials=""
                      sizeClassName="h-[calc(var(--space-xl)+var(--space-sm))] w-[calc(var(--space-xl)+var(--space-sm))] text-body-sm"
                    />
                  ) : null}
                  <div className="min-w-0">
                    <p className="m-0 truncate font-bold text-text">{member.name}</p>
                    {member.email ? (
                      <p className="mb-0 mt-2xs truncate text-label-sm text-text-secondary">{member.email}</p>
                    ) : null}
                    <p className="mb-0 mt-2xs text-label-sm text-text-secondary">{member.accessLabel}</p>
                  </div>
                </div>
                <span className={`rounded-full px-sm py-2xs text-label-sm font-bold ${roleToneClassNames[member.role]}`}>
                  {member.role}
                </span>
              </div>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
};
