import type { HomeDailyBriefProjection } from "../../domains/home-dashboard";
import type { StreamRecord } from "../../domains/stream";
import type { QuerySpacesReadModelResponseDto, ShellSpaceItem, SpaceOperationalDaysDto } from "@facets/contracts";
import type { OperationalTodayItems } from "../shared-surfaces";

export interface HomeHubRow {
  id: string;
  label: string;
  colorTone: "primary" | "blue" | "green" | "muted";
}

export interface HomeSpaceOverviewItem extends Pick<ShellSpaceItem, "id" | "name" | "colorTone" | "membershipStatus"> {
  today: OperationalTodayItems;
}

export interface HomeRuntime {
  hubRows: HomeHubRow[];
  dailyBrief: HomeDailyBriefViewModel;
  streamRecords: StreamRecord[];
}

export interface HomeReadModelRuntimeOptions {
  referenceDate: Date;
  spacesSnapshot?: Pick<QuerySpacesReadModelResponseDto, "spaces"> | null;
  today?: SpaceOperationalDaysDto | null;
}

export interface HomeDailyBriefDay {
  startsAt: string;
  endsAt: string;
}

export interface HomeDailyBriefViewModel {
  projection: HomeDailyBriefProjection;
  referenceDate: Date;
  day: HomeDailyBriefDay | null;
  greeting: string;
  dateLabel: string;
}

export type HomeOperationalSurfaceStatus =
  | { state: "loading" }
  | { state: "failed"; retry: () => void }
  | {
      state: "ready";
      readingSpaceNames: string[];
      unreadableSpaceNames: string[];
      retry: (() => void) | null;
    };
