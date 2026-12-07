import type { CaptureAssigneeChoiceDto } from "@facets/contracts";
import { useSpaceMembers } from "../../../features/spaces/runtime/queries";

const NOBODY = "nobody";

export const captureAssigneeKey = (scopeKey: string, index: number, choice: CaptureAssigneeChoiceDto): string =>
  JSON.stringify([scopeKey, index, choice.typed]);

export const captureAssigneeAnswers = (
  choices: readonly CaptureAssigneeChoiceDto[],
  answers: Readonly<Record<string, string>>,
  scopeKey: string,
): string[] =>
  choices.map(
    (choice, index) =>
      answers[captureAssigneeKey(scopeKey, index, choice)] ?? (choice.matched ? (choice.members[0]?.memberId ?? "") : ""),
  );

export const captureAssigneeMemberIds = (answers: readonly string[]): string[] => [
  ...new Set(answers.filter((answer) => answer !== "" && answer !== NOBODY)),
];

interface CaptureAssigneeChoicesProps {
  spaceId: string;
  choices: readonly CaptureAssigneeChoiceDto[];
  answers: readonly string[];
  onAnswer: (index: number, answer: string) => void;
}

const selectClassName = "h-xl min-w-0 rounded-control border border-border-muted bg-surface px-xs text-text";

export const CaptureAssigneeChoices = ({ spaceId, choices, answers, onAnswer }: CaptureAssigneeChoicesProps) => {
  const spaceMembers = useSpaceMembers(spaceId);
  return (
    <>
      {choices.map((choice, index) => {
        const offered = choice.matched
          ? [
              ...choice.members,
              ...spaceMembers.filter((member) => !choice.members.some((matched) => matched.memberId === member.memberId)),
            ]
          : choice.members;
        return (
          <label key={`${index}:${choice.typed}`} className="grid gap-2xs text-label-sm text-text-secondary">
            {choice.matched ? (
              <span>
                For<span className="sr-only"> {choice.typed}</span>
              </span>
            ) : (
              `Who is ${choice.typed}?`
            )}
            <select
              className={selectClassName}
              value={answers[index] ?? ""}
              aria-invalid={answers[index] === "" || undefined}
              onChange={(event) => onAnswer(index, event.target.value)}
            >
              {choice.matched ? null : (
                <option value="" disabled>
                  Choose someone
                </option>
              )}
              {offered.map((member) => (
                <option key={member.memberId} value={member.memberId}>
                  {member.name}
                </option>
              ))}
              <option value={NOBODY}>{choice.matched ? "Nobody" : "Nobody (leave the name out)"}</option>
            </select>
          </label>
        );
      })}
      {answers.includes("") ? (
        <p className="col-span-full m-0 text-label-sm text-text-secondary">
          Choose who each name is to save.
        </p>
      ) : null}
    </>
  );
};
