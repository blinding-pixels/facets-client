import type { ProjectHubActivityType, ProjectHubState } from "../../types";
import { ProjectActivityFeed } from "./ProjectActivityFeed";
import { ProjectMembersSummary } from "./ProjectMembersSummary";
import { ProjectUnreadNotifications } from "./ProjectUnreadNotifications";

interface ProjectHubPanelProps {
  onMarkNotificationRead: (notificationId: string) => Promise<void>;
  onNavigate: (href: string) => void;
  onSelectActivityFilter: (filter: "all" | ProjectHubActivityType) => void;
  projectName: string;
  state: ProjectHubState;
}

export const ProjectHubPanel = ({
  onMarkNotificationRead,
  onNavigate,
  onSelectActivityFilter,
  projectName,
  state
}: ProjectHubPanelProps) => (
  <div className="grid gap-md">
    <div>
      <h2 id="project-hub-heading" className="m-0 font-serif text-heading-3 tracking-heading">
        {projectName} Hub
      </h2>
    </div>
    <div className="grid items-start gap-md xl:grid-cols-[minmax(0,1fr)_minmax(18rem,22rem)]">
      <ProjectActivityFeed
        activity={state.activity}
        onNavigate={onNavigate}
        onSelectFilter={onSelectActivityFilter}
      />
      <div className="grid gap-md">
        <h3 id="project-context-heading" className="sr-only">
          Project context
        </h3>
        <ProjectMembersSummary members={state.members} />
        <ProjectUnreadNotifications
          notifications={state.unreadNotifications}
          onMarkNotificationRead={onMarkNotificationRead}
          onNavigate={onNavigate}
        />
      </div>
    </div>
  </div>
);
