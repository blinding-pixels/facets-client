import {
  Alarm,
  Bell,
  BellRinging,
  CalendarBlank,
  CalendarPlus,
  CaretDown,
  ChatTeardropText,
  CheckSquare,
  ClockCounterClockwise,
  File,
  Files,
  FileText,
  House,
  HouseLine,
  Kanban,
  MagnifyingGlass,
  Plus,
  Pulse,
  SidebarSimple,
  SquaresFour,
  Trash,
  type Icon,
  type IconProps,
} from "@phosphor-icons/react";

export type FacetsIconName =
  | "activity"
  | "alarm"
  | "bell"
  | "bell-ringing"
  | "calendar"
  | "calendar-plus"
  | "caret-down"
  | "documents"
  | "file"
  | "files"
  | "home"
  | "home-line"
  | "plus"
  | "projects"
  | "search"
  | "sidebar"
  | "spaces"
  | "tasks"
  | "thought"
  | "timeline"
  | "trash";

interface FacetsIconProps extends Omit<IconProps, "alt" | "children" | "mirrored" | "weight"> {
  name: FacetsIconName;
}

const icons: Record<FacetsIconName, Icon> = {
  activity: Pulse,
  alarm: Alarm,
  bell: Bell,
  "bell-ringing": BellRinging,
  calendar: CalendarBlank,
  "calendar-plus": CalendarPlus,
  "caret-down": CaretDown,
  documents: FileText,
  file: File,
  files: Files,
  home: House,
  "home-line": HouseLine,
  plus: Plus,
  projects: Kanban,
  search: MagnifyingGlass,
  sidebar: SidebarSimple,
  spaces: SquaresFour,
  tasks: CheckSquare,
  thought: ChatTeardropText,
  timeline: ClockCounterClockwise,
  trash: Trash,
};

export const FacetsIcon = ({ className = "", name, size = "1.05em", ...props }: FacetsIconProps) => {
  const IconComponent = icons[name];

  return (
    <IconComponent
      {...props}
      aria-hidden="true"
      className={`inline-block shrink-0 align-[-0.125em] ${className}`.trim()}
      focusable="false"
      size={size}
      weight="regular"
    />
  );
};
