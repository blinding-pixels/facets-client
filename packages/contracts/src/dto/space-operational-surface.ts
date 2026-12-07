export type {
  ApplySpaceOperationalMutationRequestDto,
  QuerySpaceOperationalSurfacesRequestDto,
  QuerySpaceOperationalSurfacesResponseDto,
  ReminderAlertActionDto,
  ReminderAlertActionRequestDto,
  ReminderSnoozeDto,
  SpaceOperationalAssigneeDto,
  SpaceOperationalEventDto,
  SpaceOperationalEventScheduleDto,
  SpaceOperationalMutationDto,
  SpaceOperationalMutationRefusalDto,
  SpaceOperationalRecordsDto,
  SpaceOperationalReminderDto,
  SpaceOperationalReminderLifecycleDto,
  SpaceOperationalReminderScheduleDto,
  SpaceOperationalSurfaceCommandStatusDto,
  SpaceOperationalSurfaceDto,
  SpaceOperationalSurfaceMutationResultDto,
  SpaceOperationalTaskDto,
  SpaceOperationalTaskStateDto,
  SpaceOperationalTaskStatusDto,
} from "../generated/space-operational-surface";
export type {
  SpaceOperationalDayItemDto,
  SpaceOperationalDayRequestDto,
  SpaceOperationalDaysDto,
} from "../generated/command-registry";

export const FACETS_SPACE_OPERATIONAL_SURFACE_COMMANDS = {
  loadSurfaces: "facets_space_operational_surfaces_load",
  applyMutation: "facets_space_operational_surface_apply_mutation",
  loadDay: "facets_space_operational_day_load",
} as const;
