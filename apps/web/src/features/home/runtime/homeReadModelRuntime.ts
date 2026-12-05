import type { QueryHomeReadModelResponseDto } from "@facets/contracts";
import { buildHomeDailyBrief } from "../../../domains/home-dashboard";
import { buildHomeStreamRecords, type HomeOperationalFeedSource } from "../../../domains/home-feeds";
import type { HomeReadModelRuntimeOptions, HomeRuntime } from "../types";
import { createDailyBriefViewModel } from "./dailyBriefViewModel";
import { buildHomeHubRows } from "./homeHubRows";

export const createHomeRuntime = (
  snapshot: QueryHomeReadModelResponseDto,
  operationalSource: HomeOperationalFeedSource,
  options: HomeReadModelRuntimeOptions
): HomeRuntime => {
  const { referenceDate } = options;

  return {
    hubRows: buildHomeHubRows(snapshot, options.spacesSnapshot),
    dailyBrief: createDailyBriefViewModel(
      buildHomeDailyBrief(
        options.today ?? null,
        referenceDate,
        new Map((options.spacesSnapshot?.spaces ?? []).map((space) => [space.spaceId, space.name]))
      ),
      referenceDate,
      options.today?.days[0] ?? null
    ),
    streamRecords: buildHomeStreamRecords({
      operationalSource,
      notifications: snapshot.notifications,
      referenceDate
    })
  };
};
