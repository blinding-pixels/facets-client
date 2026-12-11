import { useEffect, useMemo, useRef, useState, type KeyboardEvent } from "react";
import type {
  AccountClockDto,
  AccountHolidayRegionDto,
  AccountSettingDto,
  AccountSettingValueDto,
  AccountSettingsDto,
  AccountWeekdayDto,
} from "@facets/contracts";
import { WEEKDAYS, weekdayCopy } from "../../runtime/accountSettingsCopy";
import { devicePlatform } from "../../../../platform/shell";
import { AccountDeletionControl, type AccountDeletionSpaceActions } from "../AccountDeletionControl";

interface AccountSettingControlProps {
  setting: AccountSettingDto;
  snapshot: AccountSettingsDto;
  labelId: string;
  controlId: string;
  descriptionId: string | undefined;
  failedAttempt: number | null;
  onChange: (value: AccountSettingValueDto) => void;
  spaceActions: AccountDeletionSpaceActions;
}

const fieldClassName =
  "min-h-[var(--control-height)] rounded-control border border-border-muted bg-surface px-sm py-xs text-body-sm text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring";

export const AccountSettingControl = (props: AccountSettingControlProps) => {
  const { setting } = props;
  switch (setting.value.kind) {
    case "timeZone":
      return <TimeZoneControl {...props} value={setting.value.value} />;
    case "clock":
      return <ClockControl {...props} value={setting.value.value} />;
    case "weekday":
      return <WeekdayControl {...props} value={setting.value.value} />;
    case "weekdays":
      return <WeekdaysControl {...props} value={setting.value.value} />;
    case "timeOfDay":
      return <TimeOfDayControl {...props} value={setting.value.value} />;
    case "minutes":
      return <MinutesControl {...props} value={setting.value.value} />;
    case "holidays":
      return <HolidaysControl {...props} value={setting.value.value} />;
    case "onOff":
      return (
        <input
          type="checkbox"
          role="switch"
          id={props.controlId}
          aria-describedby={props.descriptionId}
          checked={setting.value.value}
          onChange={(event) => props.onChange({ kind: "onOff", value: event.target.checked })}
        />
      );
    case "accountDeletion":
      return (
        <AccountDeletionControl
          labelId={props.labelId}
          value={setting.value.value}
          spaceActions={props.spaceActions}
        />
      );
  }
};

const AUTOMATIC_TIME_ZONE = "";

const TimeZoneControl = ({
  snapshot,
  controlId,
  descriptionId,
  failedAttempt,
  onChange,
  value,
}: AccountSettingControlProps & { value: string | null }) => {
  const groups = useMemo(() => {
    const byRegion = new Map<string, string[]>();
    for (const zone of snapshot.timeZones) {
      const region = zone.includes("/") ? zone.slice(0, zone.indexOf("/")) : "Other";
      byRegion.set(region, [...(byRegion.get(region) ?? []), zone]);
    }
    return [...byRegion.entries()].sort(([left], [right]) => left.localeCompare(right));
  }, [snapshot.timeZones]);

  return (
    <select
      className={fieldClassName}
      id={controlId}
      aria-describedby={descriptionId}
      aria-invalid={failedAttempt !== null || undefined}
      value={value ?? AUTOMATIC_TIME_ZONE}
      onChange={(event) =>
        onChange({
          kind: "timeZone",
          value: event.target.value === AUTOMATIC_TIME_ZONE ? null : event.target.value,
        })
      }
    >
      <option value={AUTOMATIC_TIME_ZONE}>
        {value === null
          ? `Automatic (${zoneLabel(snapshot.effectiveTimeZone)})`
          : `Automatic, from ${devicePlatform.thisDevice}`}
      </option>
      {groups.map(([region, zones]) => (
        <optgroup key={region} label={region}>
          {zones.map((zone) => (
            <option key={zone} value={zone}>
              {zoneLabel(zone)}
            </option>
          ))}
        </optgroup>
      ))}
    </select>
  );
};

const zoneLabel = (zone: string): string => zone.replaceAll("_", " ").replaceAll("/", " / ");

const ClockControl = ({
  setting,
  labelId,
  descriptionId,
  failedAttempt,
  onChange,
  value,
}: AccountSettingControlProps & { value: AccountClockDto }) => (
  <div
    role="radiogroup"
    aria-labelledby={labelId}
    aria-describedby={descriptionId}
    aria-invalid={failedAttempt !== null || undefined}
    className="inline-flex w-fit gap-3xs rounded-control border border-border-muted bg-surface-highest p-3xs"
  >
    {(
      [
        ["automatic", "Automatic", `from ${devicePlatform.thisDevice}`],
        ["twelve-hour", "12-hour", "1:30 PM"],
        ["twenty-four-hour", "24-hour", "13:30"],
      ] as const
    ).map(([option, label, example]) => (
      <label
        key={option}
        className={`interactive cursor-pointer rounded-control px-sm py-2xs text-body-sm has-[:focus-visible]:ring-2 has-[:focus-visible]:ring-focus-ring ${
          value === option
            ? "border border-border-muted bg-surface font-semibold text-text shadow-soft-subtle"
            : "border border-transparent text-text-secondary"
        }`}
      >
        <input
          type="radio"
          className="sr-only"
          name={setting.setting}
          value={option}
          checked={value === option}
              onChange={() => onChange({ kind: "clock", value: option })}
        />
        {label} <span className="text-label-sm text-text-secondary">{example}</span>
      </label>
    ))}
  </div>
);

const WeekdayControl = ({
  controlId,
  descriptionId,
  failedAttempt,
  onChange,
  value,
}: AccountSettingControlProps & { value: AccountWeekdayDto }) => (
  <select
    className={fieldClassName}
    id={controlId}
    aria-describedby={descriptionId}
    aria-invalid={failedAttempt !== null || undefined}
    value={value}
    onChange={(event) => onChange({ kind: "weekday", value: event.target.value as AccountWeekdayDto })}
  >
    {WEEKDAYS.map((day) => (
      <option key={day} value={day}>
        {weekdayCopy[day].label}
      </option>
    ))}
  </select>
);

const WeekdaysControl = ({
  labelId,
  descriptionId,
  failedAttempt,
  onChange,
  value,
}: AccountSettingControlProps & { value: AccountWeekdayDto[] }) => (
  <div
    role="group"
    aria-labelledby={labelId}
    aria-describedby={descriptionId}
    className="flex flex-wrap gap-2xs"
  >
    {WEEKDAYS.map((day) => {
      const checked = value.includes(day);
      return (
        <label
          key={day}
          className={`interactive cursor-pointer rounded-control border px-xs py-2xs text-label-sm has-[:focus-visible]:ring-2 has-[:focus-visible]:ring-focus-ring ${
            checked
              ? "border-primary bg-primary text-surface"
              : "border-border-muted bg-surface text-text"
          }`}
        >
          <input
            type="checkbox"
            className="sr-only"
            aria-invalid={failedAttempt !== null || undefined}
            checked={checked}
            disabled={!checked && value.length >= 6}
            onChange={() =>
              onChange({
                kind: "weekdays",
                value: WEEKDAYS.filter((candidate) =>
                  candidate === day ? !checked : value.includes(candidate)
                ),
              })
            }
          />
          <span aria-hidden="true">{weekdayCopy[day].short}</span>
          <span className="sr-only">{weekdayCopy[day].label}</span>
        </label>
      );
    })}
  </div>
);

const useFieldDraft = (confirmed: string, failedAttempt: number | null) => {
  const [draft, setDraftState] = useState(confirmed);
  const editedRef = useRef(false);
  useEffect(() => {
    if (!editedRef.current) {
      setDraftState(confirmed);
    }
  }, [confirmed, failedAttempt]);
  const setDraft = (text: string) => {
    editedRef.current = true;
    setDraftState(text);
  };
  const isEdited = () => editedRef.current;
  const submitted = () => {
    editedRef.current = false;
  };
  const resetToConfirmed = () => {
    editedRef.current = false;
    setDraftState(confirmed);
  };
  return { draft, setDraft, isEdited, submitted, resetToConfirmed };
};

const commitOnEnter = (commit: () => void) => (event: KeyboardEvent<HTMLInputElement>) => {
  if (event.key === "Enter") {
    commit();
  }
};

const TimeOfDayControl = ({
  controlId,
  descriptionId,
  failedAttempt,
  onChange,
  value,
}: AccountSettingControlProps & { value: string }) => {
  const { draft, setDraft, isEdited, submitted, resetToConfirmed } = useFieldDraft(value, failedAttempt);
  const commit = () => {
    if (!isEdited()) {
      return;
    }
    if (/^\d{2}:\d{2}$/.test(draft)) {
      submitted();
      onChange({ kind: "timeOfDay", value: draft });
    } else {
      resetToConfirmed();
    }
  };

  return (
    <input
      type="time"
      className={`${fieldClassName} w-[8rem] tabular-nums`}
      id={controlId}
      aria-describedby={descriptionId}
      aria-invalid={failedAttempt !== null || undefined}
      value={draft}
      onChange={(event) => setDraft(event.target.value)}
      onKeyDown={commitOnEnter(commit)}
      onBlur={commit}
    />
  );
};

const MinutesControl = ({
  setting,
  controlId,
  descriptionId,
  failedAttempt,
  onChange,
  value,
}: AccountSettingControlProps & { value: number }) => {
  const { draft, setDraft, isEdited, submitted, resetToConfirmed } = useFieldDraft(String(value), failedAttempt);
  const bounds = setting.kind.kind === "minutes" ? setting.kind : { min: 1, max: 1440, step: 1 };
  const commit = () => {
    if (!isEdited()) {
      return;
    }
    const minutes = Number(draft);
    if (Number.isInteger(minutes)) {
      submitted();
      onChange({ kind: "minutes", value: minutes });
    } else {
      resetToConfirmed();
    }
  };

  return (
    <span className="inline-flex items-center gap-xs">
      <input
        type="number"
        inputMode="numeric"
        className={`${fieldClassName} w-[6rem] tabular-nums`}
        id={controlId}
        aria-describedby={descriptionId}
        aria-invalid={failedAttempt !== null || undefined}
        min={bounds.min}
        max={bounds.max}
        step={bounds.step}
        value={draft}
        onChange={(event) => setDraft(event.target.value)}
        onKeyDown={commitOnEnter(commit)}
        onBlur={commit}
      />
      <span className="text-body-sm text-text-secondary">minutes</span>
    </span>
  );
};

const OFF = "off";
const AUTOMATIC = "automatic";
const WHOLE_COUNTRY = "";

const HolidaysControl = ({
  snapshot,
  controlId,
  descriptionId,
  failedAttempt,
  onChange,
  value,
}: AccountSettingControlProps & {
  value: Extract<AccountSettingValueDto, { kind: "holidays" }>["value"];
}) => {
  const regions = useMemo(() => regionIndex(snapshot.holidayRegions), [snapshot.holidayRegions]);
  const selected = value.mode === "region" ? regions.byCode.get(value.region) ?? null : null;
  const country = selected?.parentCode ?? selected?.code ?? null;
  const subregions = country ? regions.children.get(country) ?? [] : [];
  const automaticCountry = snapshot.automaticHolidayRegion
    ? regions.byCode.get(snapshot.automaticHolidayRegion)
    : undefined;
  const automaticLabel = automaticCountry
    ? `Automatic (${regions.byCode.get(automaticCountry.parentCode ?? "")?.name ?? automaticCountry.name})`
    : "Automatic";

  return (
    <span className="flex flex-wrap items-center gap-xs">
      <select
        className={fieldClassName}
        id={controlId}
        aria-describedby={descriptionId}
        aria-invalid={failedAttempt !== null || undefined}
          value={value.mode === "region" ? country ?? OFF : value.mode}
        onChange={(event) => {
          const next = event.target.value;
          onChange({
            kind: "holidays",
            value:
              next === OFF
                ? { mode: "off" }
                : next === AUTOMATIC
                  ? { mode: "automatic" }
                  : { mode: "region", region: next },
          });
        }}
      >
        <option value={AUTOMATIC}>{automaticLabel}</option>
        <option value={OFF}>Off</option>
        <optgroup label="Countries">
          {regions.countries.map((region) => (
            <option key={region.code} value={region.code}>
              {region.name}
            </option>
          ))}
        </optgroup>
      </select>
      {country && subregions.length > 0 ? (
        <select
          className={fieldClassName}
          aria-label="Region"
              value={selected?.parentCode ? selected.code : WHOLE_COUNTRY}
          onChange={(event) =>
            onChange({
              kind: "holidays",
              value: { mode: "region", region: event.target.value || country },
            })
          }
        >
          <option value={WHOLE_COUNTRY}>Whole country</option>
          {subregions.map((region) => (
            <option key={region.code} value={region.code}>
              {region.name}
            </option>
          ))}
        </select>
      ) : null}
    </span>
  );
};

const regionIndex = (regions: AccountHolidayRegionDto[]) => {
  const byCode = new Map(regions.map((region) => [region.code, region]));
  const children = new Map<string, AccountHolidayRegionDto[]>();
  for (const region of regions) {
    if (region.parentCode) {
      children.set(region.parentCode, [...(children.get(region.parentCode) ?? []), region]);
    }
  }
  for (const list of children.values()) {
    list.sort((left, right) => left.name.localeCompare(right.name));
  }
  const countries = regions
    .filter((region) => !region.parentCode)
    .sort((left, right) => left.name.localeCompare(right.name));
  return { byCode, children, countries };
};
