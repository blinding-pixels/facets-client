import {
  useEffect,
  useId,
  useMemo,
  useRef,
  useState,
  type FormEvent,
  type ReactNode,
} from "react";
import { capturePreviewFailure } from "../../../platform/failures";
import { useCaptureDraft, type CaptureKind } from "../../../ui/CaptureDraft";
import { FacetsIcon } from "../../../ui/primitives/FacetsIcon";
import { localDateInputValue, parseIso } from "../../../domains/home-read-model";
import type {
  CaptureEditableDraftDto,
  CapturePreviewResultDto,
  CaptureSubmitResponseDto,
  CaptureSurfaceScopeDto,
} from "@facets/contracts";
import { BusyButton } from "../../../ui/BusyButton";
import {
  CaptureAssigneeChoices,
  captureAssigneeAnswers,
  captureAssigneeKey,
  captureAssigneeMemberIds,
} from "./CaptureAssigneeChoices";

interface CaptureBarProps {
  className?: string;
  currentScope: CaptureSurfaceScopeDto;
  resultLabel: string | null;
  scopeOptions: CaptureSurfaceScopeDto[];
  onCapturePreview: (
    text: string,
    scope: CaptureSurfaceScopeDto,
  ) => Promise<CapturePreviewResultDto>;
  onCaptureSubmit: (
    sourceText: string,
    draft: CaptureEditableDraftDto,
    scope: CaptureSurfaceScopeDto,
    assigneeMemberIds?: string[],
  ) => Promise<CaptureSubmitResponseDto>;
}

export const CaptureBar = ({
  className = "",
  currentScope,
  resultLabel,
  scopeOptions,
  onCapturePreview,
  onCaptureSubmit,
}: CaptureBarProps) => {
  const { text: sourceText, setText: setSourceText, kind: pickedKind, pickKind } = useCaptureDraft();
  const currentScopeKey = captureScopeKey(currentScope);
  const [selectedScopeKey, setSelectedScopeKey] = useState(currentScopeKey);
  const [preview, setPreview] = useState<CapturePreviewResultDto | null>(null);
  const [editableDraft, setEditableDraft] =
    useState<CaptureEditableDraftDto | null>(null);
  const [dirtyFields, setDirtyFields] = useState<Set<string>>(() => new Set());
  const [previewStatus, setPreviewStatus] = useState<
    "idle" | "loading" | "unavailable"
  >("idle");
  const inputId = useId();
  const hintId = useId();
  const previewId = useId();
  const latestPreviewRequestRef = useRef(0);
  const submitInFlightRef = useRef(false);
  const [isSubmitting, setIsSubmitting] = useState(false);
  const dirtyFieldsRef = useRef(dirtyFields);
  const [assigneeAnswers, setAssigneeAnswers] = useState<Record<string, string>>({});

  const selectedScope =
    scopeOptions.find((scope) => captureScopeKey(scope) === selectedScopeKey) ??
    currentScope;
  const assigneeChoices =
    editableDraft?.kind === "task" && preview?.kind === "task" && selectedScope.kind !== "home"
      ? preview.task.assigneeChoices
      : [];
  const assigneeScopeKey = captureScopeKey(selectedScope);
  const assignees = captureAssigneeAnswers(assigneeChoices, assigneeAnswers, assigneeScopeKey);
  const assigneesUnanswered = assignees.includes("");

  useEffect(() => {
    setSelectedScopeKey(currentScopeKey);
    pickKind(null);
  }, [currentScopeKey, pickKind]);

  useEffect(() => {
    dirtyFieldsRef.current = dirtyFields;
  }, [dirtyFields]);

  useEffect(() => {
    const text = sourceText.trim();
    if (!text) {
      latestPreviewRequestRef.current += 1;
      setPreview(null);
      setEditableDraft(null);
      setPreviewStatus("idle");
      return;
    }

    const requestId = latestPreviewRequestRef.current + 1;
    latestPreviewRequestRef.current = requestId;
    setPreviewStatus("loading");
    const timer = window.setTimeout(() => {
      void onCapturePreview(pickedKind && pickedKind !== "thought" ? `${KIND_WORDS[pickedKind]}: ${text}` : text, selectedScope)
        .then((result) => {
          if (latestPreviewRequestRef.current !== requestId) {
            return;
          }
          setPreview(result);
          const draft = "draft" in result ? result.draft : null;
          if (draft) {
            setEditableDraft((current) =>
              mergeDraft(current, draft, dirtyFieldsRef.current, pickedKind),
            );
            setPreviewStatus("idle");
          } else {
            setEditableDraft(null);
            setPreviewStatus("unavailable");
          }
        })
        .catch(() => {
          if (latestPreviewRequestRef.current === requestId) {
            setPreview(null);
            setEditableDraft(null);
            setPreviewStatus("unavailable");
          }
        });
    }, 180);

    return () => window.clearTimeout(timer);
  }, [onCapturePreview, pickedKind, selectedScope, sourceText]);

  const handleSourceChange = (value: string): void => {
    setSourceText(value);
    setDirtyFields(new Set());
  };

  const handleFieldChange = (field: string, value: unknown): void => {
    const current = editableDraft;
    const invalidated = current
      ? (SCHEDULE_TEXT_PIN_EDITS[field]?.(current as Record<string, unknown>) ?? {})
      : {};
    setDirtyFields(
      (dirty) => new Set([...dirty, field, ...Object.keys(invalidated)]),
    );
    setEditableDraft((draft) =>
      draft
        ? ({ ...draft, ...invalidated, [field]: value } as CaptureEditableDraftDto)
        : draft,
    );
  };

  const handleKindChange = (kind: CaptureKind): void => {
    pickKind(kind);
    setEditableDraft((current) => draftForKind(kind, current, sourceText));
  };

  const handleSubmit = async (
    event: FormEvent<HTMLFormElement>,
  ): Promise<void> => {
    event.preventDefault();
    const trimmed = sourceText.trim();
    if (!trimmed || submitInFlightRef.current || assigneesUnanswered) {
      return;
    }
    submitInFlightRef.current = true;
    setIsSubmitting(true);
    const draft = editableDraft ?? draftForKind(pickedKind ?? "thought", null, trimmed);
    let response: Awaited<ReturnType<typeof onCaptureSubmit>>;
    try {
      response = await onCaptureSubmit(
        trimmed,
        draft,
        selectedScope,
        assigneeChoices.length > 0 ? captureAssigneeMemberIds(assignees) : undefined,
      );
    } finally {
      submitInFlightRef.current = false;
      setIsSubmitting(false);
    }
    if (response.status !== "applied") {
      return;
    }
    setSourceText((current) => (current === sourceText ? "" : current));
    setPreview(null);
    setEditableDraft(null);
    setDirtyFields(new Set());
    setAssigneeAnswers({});
    setPreviewStatus("idle");
    pickKind(null);
  };

  const detailsOpen = Boolean(editableDraft || preview || previewStatus === "unavailable");
  const kind = editableDraft?.kind ?? pickedKind ?? "thought";
  const saveButton = (
    <BusyButton
      type="submit"
      aria-label="Save capture"
      busy={isSubmitting || assigneesUnanswered}
      className="h-[var(--control-height)] min-w-[var(--control-height)] rounded-control border border-border-muted bg-surface px-xs text-text hover:bg-(--color-row-hover) focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
    >
      Save
    </BusyButton>
  );

  const previewLabel = useMemo(
    () => previewCopy(preview, previewStatus),
    [preview, previewStatus],
  );

  return (
    <section
      className={`relative min-w-[min(100%,46rem)] ${className}`.trim()}
      aria-label="Quick capture"
    >
      <form aria-busy={isSubmitting} onSubmit={handleSubmit}>
        <div className="flex min-h-[calc(var(--space-xl)+var(--space-lg))] items-center gap-sm rounded-control border border-border-muted bg-surface-low px-sm py-xs focus-within:ring-2 focus-within:ring-focus-ring">
          <span
            aria-hidden="true"
            className="inline-flex h-[var(--control-height)] w-[var(--control-height)] items-center justify-center rounded-control bg-surface text-text-secondary"
          >
            <FacetsIcon name="plus" />
          </span>
          <label className="sr-only" htmlFor={inputId}>
            Capture
          </label>
          <input
            id={inputId}
            data-shell-capture-input="true"
            type="text"
            className="min-w-0 flex-1 border-0 bg-transparent text-text focus:outline-none"
            value={sourceText}
            aria-autocomplete="list"
            aria-controls={detailsOpen ? previewId : undefined}
            aria-describedby={hintId}
            placeholder={
              pickedKind && pickedKind !== "thought"
                ? `New ${KIND_WORDS[pickedKind]}${selectedScope.label ? ` in ${selectedScope.label}` : ""}`
                : "Capture a task, reminder, event, or thought."
            }
            onChange={(event) => handleSourceChange(event.target.value)}
            onBlur={() => {
              if (!sourceText.trim()) pickKind(null);
            }}
          />
          {detailsOpen ? null : saveButton}
        </div>
        {detailsOpen ? (
          <div
            id={previewId}
            className="absolute left-0 right-0 top-[calc(100%+var(--space-xs))] z-30 grid w-full max-w-[46rem] gap-sm rounded-panel border border-border-muted bg-surface p-sm shadow-soft"
          >
            <div className="grid grid-cols-[repeat(auto-fit,minmax(9rem,1fr))] items-end gap-sm">
              <label className="grid gap-2xs text-label-sm text-text-secondary">
                Type
                <select
                  className="h-xl rounded-control border border-border-muted bg-surface px-xs text-text"
                  value={kind}
                  onChange={(event) =>
                    handleKindChange(event.target.value as CaptureKind)
                  }
                >
                  <option value="task">Task</option>
                  <option value="calendar-event">Event</option>
                  <option value="reminder">Reminder</option>
                  <option value="thought">Thought</option>
                </select>
              </label>
              {kind === "thought" ? (
                <p className="m-0 text-label-sm text-text-secondary">Goes to your quick thoughts</p>
              ) : scopeOptions.length > 0 ? (
                <label className="grid gap-2xs text-label-sm text-text-secondary">
                  Put it in
                  <select
                    className="h-xl min-w-0 rounded-control border border-border-muted bg-surface px-xs text-text"
                    value={captureScopeKey(selectedScope)}
                    onChange={(event) => setSelectedScopeKey(event.target.value)}
                  >
                    {scopeOptions.map((scope) => (
                      <option key={captureScopeKey(scope)} value={captureScopeKey(scope)}>
                        {scope.label}
                      </option>
                    ))}
                  </select>
                </label>
              ) : (
                <p className="m-0 text-label-sm text-text-secondary">
                  {currentScope.kind === "home" ? "You don't have a Space you can add to yet." : `You can't add to ${currentScope.label}.`}
                </p>
              )}
              <p
                className="m-0 text-label-sm text-text-secondary"
                role="status"
                aria-live="polite"
              >
                {previewLabel}
              </p>
            </div>
            {editableDraft ? (
              <DraftEditor
                draft={editableDraft}
                onFieldChange={handleFieldChange}
              >
                {assigneeChoices.length > 0 && selectedScope.kind !== "home" ? (
                  <CaptureAssigneeChoices
                    spaceId={selectedScope.spaceId}
                    choices={assigneeChoices}
                    answers={assignees}
                    onAnswer={(index, answer) =>
                      setAssigneeAnswers((current) => ({
                        ...current,
                        [captureAssigneeKey(assigneeScopeKey, index, assigneeChoices[index])]: answer,
                      }))
                    }
                  />
                ) : null}
              </DraftEditor>
            ) : null}
            <div className="flex justify-end">{saveButton}</div>
          </div>
        ) : null}
      </form>
      <span id={hintId} className="sr-only">
        A task, reminder, event or thought. A preview opens as you type; press
        Return in any field to save.
      </span>
      <p
        className={`mt-2xs mb-0 text-label-sm text-text-secondary ${resultLabel ? "" : "sr-only"}`}
        role="status"
        aria-live="polite"
        aria-atomic="true"
      >
        {resultLabel ?? ""}
      </p>
    </section>
  );
};

interface DraftEditorProps {
  draft: CaptureEditableDraftDto;
  onFieldChange: (field: string, value: unknown) => void;
  children?: ReactNode;
}

type DraftFields = Record<string, unknown>;

const pinnedLocalDate = (pin: unknown): string | null => {
  if (typeof pin !== "object" || pin === null) {
    return null;
  }
  const value = pin as Record<string, unknown>;
  const date = value.kind === "date" ? (value.date ?? value.startDate) : null;
  if (typeof date === "string") {
    return date;
  }
  const instant = value.kind === "at" ? parseIso(String(value.at ?? value.startAt ?? "")) : null;
  return instant ? localDateInputValue(instant) : null;
};

const keepPinnedDate = (fields: DraftFields, pin: string, dateText: string): DraftFields => {
  const date = String(fields[dateText] ?? "").trim() ? null : pinnedLocalDate(fields[pin]);
  return { [pin]: null, ...(date ? { [dateText]: date } : {}) };
};

const SCHEDULE_TEXT_PIN_EDITS: Partial<Record<string, (fields: DraftFields) => DraftFields>> = {
  dueDateText: () => ({ due: null }),
  dueTimeText: (fields) => keepPinnedDate(fields, "due", "dueDateText"),
  dateText: () => ({ schedule: null }),
  timeText: (fields) => keepPinnedDate(fields, "schedule", "dateText"),
  endTimeText: (fields) => {
    const schedule = fields.schedule as { kind?: unknown } | null | undefined;
    return schedule?.kind === "at"
      ? { schedule: { ...schedule, endAt: null } }
      : keepPinnedDate(fields, "schedule", "dateText");
  },
  remindAtText: () => ({ remindAt: null }),
};

const draftFieldsClassName = "mt-sm grid grid-cols-[repeat(auto-fit,minmax(8rem,1fr))] gap-sm";

const DraftEditor = ({ draft, onFieldChange, children }: DraftEditorProps) => {
  switch (draft.kind) {
    case "task":
      return (
        <div className={draftFieldsClassName}>
          <TextField
            wide
            label="Title"
            value={draft.title}
            onChange={(value) => onFieldChange("title", value)}
          />
          <TextField
            label="Date"
            value={draft.dueDateText ?? ""}
            onChange={(value) => onFieldChange("dueDateText", value)}
          />
          <TextField
            label="Time"
            value={draft.dueTimeText ?? ""}
            onChange={(value) => onFieldChange("dueTimeText", value)}
          />
          <label className="grid gap-2xs text-label-sm text-text-secondary">
            Priority
            <select
              className="h-xl rounded-control border border-border-muted bg-surface px-xs text-text"
              value={draft.priority ?? ""}
              onChange={(event) =>
                onFieldChange("priority", event.target.value || null)
              }
            >
              <option value="">None</option>
              <option value="high">High</option>
              <option value="medium">Medium</option>
              <option value="low">Low</option>
            </select>
          </label>
          {children}
        </div>
      );
    case "calendar-event":
      return (
        <div className={draftFieldsClassName}>
          <TextField
            wide
            label="Title"
            value={draft.title}
            onChange={(value) => onFieldChange("title", value)}
          />
          <TextField
            label="Date"
            value={draft.dateText ?? ""}
            onChange={(value) => onFieldChange("dateText", value)}
          />
          <TextField
            label="Starts"
            value={draft.timeText ?? ""}
            onChange={(value) => onFieldChange("timeText", value)}
          />
          <TextField
            label="Ends"
            value={draft.endTimeText ?? ""}
            onChange={(value) => onFieldChange("endTimeText", value)}
          />
          <TextField
            label="Location"
            value={draft.location ?? ""}
            onChange={(value) => onFieldChange("location", value)}
          />
        </div>
      );
    case "reminder":
      return (
        <div className={draftFieldsClassName}>
          <TextField
            wide
            label="Title"
            value={draft.title}
            onChange={(value) => onFieldChange("title", value)}
          />
          <TextField
            label="When"
            value={draft.remindAtText ?? ""}
            onChange={(value) => onFieldChange("remindAtText", value)}
          />
          <TextField
            label="Location"
            value={draft.location ?? ""}
            onChange={(value) => onFieldChange("location", value)}
          />
        </div>
      );
    case "thought":
      return (
        <div className="mt-sm">
          <TextField
            label="Thought"
            value={draft.text}
            onChange={(value) => onFieldChange("text", value)}
          />
        </div>
      );
  }
};

interface TextFieldProps {
  wide?: boolean;
  label: string;
  value: string;
  onChange: (value: string) => void;
}

const TextField = ({ wide, label, value, onChange }: TextFieldProps) => (
  <label className={`grid gap-2xs text-label-sm text-text-secondary ${wide ? "col-span-full" : ""}`}>
    {label}
    <input
      className="h-xl min-w-0 rounded-control border border-border-muted bg-surface px-xs text-text"
      type="text"
      value={value}
      onChange={(event) => onChange(event.target.value)}
    />
  </label>
);

const KIND_WORDS: Record<Exclude<CaptureKind, "thought">, string> = {
  task: "task",
  "calendar-event": "event",
  reminder: "reminder",
};

const mergeDraft = (
  current: CaptureEditableDraftDto | null,
  incoming: CaptureEditableDraftDto,
  dirtyFields: ReadonlySet<string>,
  pickedKind: CaptureKind | null,
): CaptureEditableDraftDto | null => {
  if (pickedKind && incoming.kind !== pickedKind) {
    return current;
  }
  if (!current || current.kind !== incoming.kind) {
    return incoming;
  }
  return Object.fromEntries(
    Object.entries(incoming).map(([field, value]) => [
      field,
      dirtyFields.has(field)
        ? (current as Record<string, unknown>)[field]
        : value,
    ]),
  ) as CaptureEditableDraftDto;
};

const draftForKind = (
  kind: CaptureKind,
  current: CaptureEditableDraftDto | null,
  sourceText: string,
): CaptureEditableDraftDto => {
  const title = draftTitle(current, sourceText);
  const recurrence = current && current.kind !== "thought" ? current.recurrence ?? null : null;
  switch (kind) {
    case "task":
      return {
        kind,
        title,
        recurrence,
        due: null,
        dueDateText: null,
        dueTimeText: null,
        priority: null,
      };
    case "calendar-event":
      return {
        kind,
        title,
        recurrence,
        schedule: null,
        dateText: null,
        timeText: null,
        endTimeText: null,
        durationMinutes: null,
        location: null,
      };
    case "reminder":
      return {
        kind,
        title,
        recurrence,
        remindAt: null,
        remindAtText: null,
        location: null,
      };
    case "thought":
      return {
        kind,
        text: current?.kind === "thought" ? current.text : sourceText,
      };
  }
};

const draftTitle = (
  draft: CaptureEditableDraftDto | null,
  fallback: string,
): string => {
  if (!draft) {
    return fallback.trim();
  }
  if (draft.kind === "thought") {
    return draft.text;
  }
  return draft.title;
};

const previewCopy = (
  preview: CapturePreviewResultDto | null,
  status: "idle" | "loading" | "unavailable",
): string => {
  if (status === "loading") {
    return "Previewing";
  }
  if (preview?.kind === "unsupported") {
    return capturePreviewFailure(preview.unavailableReason).words;
  }
  if (status === "unavailable") {
    return capturePreviewFailure("capture-preview-unavailable").words;
  }
  if (preview?.kind === "ambiguous") {
    return "Needs review";
  }
  return preview ? `Parsed as ${preview.kind.replace("-", " ")}` : "";
};

export const captureScopeKey = (scope: CaptureSurfaceScopeDto): string => {
  switch (scope.kind) {
    case "home":
      return "home";
    case "space":
      return `space:${scope.spaceId}`;
    case "project":
      return `project:${scope.spaceId}:${scope.projectId}`;
  }
};
