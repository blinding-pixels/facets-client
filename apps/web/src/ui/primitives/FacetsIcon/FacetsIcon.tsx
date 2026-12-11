import {
  Alarm,
  ArrowCircleDown,
  ArrowsClockwise,
  Bell,
  BellRinging,
  CalendarBlank,
  CalendarPlus,
  CaretDown,
  CaretLeft,
  CaretRight,
  Check,
  ChatTeardropText,
  CheckCircle,
  CheckSquare,
  DotsThreeCircle,
  ClockCounterClockwise,
  File,
  Files,
  FileText,
  FunnelSimple,
  GearSix,
  House,
  HouseLine,
  Kanban,
  MagnifyingGlass,
  Plus,
  Pulse,
  SidebarSimple,
  SquaresFour,
  Stack,
  Trash,
  UserCircle,
  Warning,
  type Icon,
  type IconProps,
} from "@phosphor-icons/react";

export type FacetsIconName =
  | "account"
  | "download"
  | "activity"
  | "alarm"
  | "bell"
  | "bell-ringing"
  | "calendar"
  | "calendar-plus"
  | "check"
  | "check-circle"
  | "back"
  | "caret-down"
  | "chevron"
  | "documents"
  | "file"
  | "files"
  | "filter"
  | "home"
  | "home-line"
  | "more"
  | "plus"
  | "projects"
  | "recent"
  | "search"
  | "sidebar"
  | "spaces"
  | "stack"
  | "sync"
  | "tasks"
  | "thought"
  | "timeline"
  | "trash"
  | "settings"
  | "warning";

interface FacetsIconProps extends Omit<IconProps, "alt" | "children" | "mirrored" | "weight"> {
  name: FacetsIconName;
}

const icons: Record<FacetsIconName, Icon> = {
  account: UserCircle,
  activity: Pulse,
  back: CaretLeft,
  alarm: Alarm,
  bell: Bell,
  "bell-ringing": BellRinging,
  calendar: CalendarBlank,
  "calendar-plus": CalendarPlus,
  "caret-down": CaretDown,
  check: Check,
  "check-circle": CheckCircle,
  chevron: CaretRight,
  documents: FileText,
  download: ArrowCircleDown,
  file: File,
  files: Files,
  home: House,
  "home-line": HouseLine,
  more: DotsThreeCircle,
  plus: Plus,
  projects: Kanban,
  recent: ClockCounterClockwise,
  search: MagnifyingGlass,
  sidebar: SidebarSimple,
  spaces: SquaresFour,
  stack: Stack,
  sync: ArrowsClockwise,
  tasks: CheckSquare,
  thought: ChatTeardropText,
  timeline: ClockCounterClockwise,
  trash: Trash,
  filter: FunnelSimple,
  settings: GearSix,
  warning: Warning,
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
