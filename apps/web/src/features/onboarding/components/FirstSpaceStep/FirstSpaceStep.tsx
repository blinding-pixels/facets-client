import { useEffect, useRef, useState, type FormEvent } from "react";
import { createClientMutationId } from "../../../../platform/runtime/clientMutationIds";
import { BusyButton } from "../../../../ui/BusyButton";

interface FirstSpaceStepProps {
  onCreateSpace: (name: string, clientMutationId: string) => Promise<{ message: string; spaceId?: string }>;
  onFinish: () => Promise<unknown>;
}

export const FirstSpaceStep = ({ onCreateSpace, onFinish }: FirstSpaceStepProps) => {
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const clientMutationId = useRef(createClientMutationId("spaces-create-space"));
  const headingRef = useRef<HTMLHeadingElement | null>(null);
  const inputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    headingRef.current?.focus({ preventScroll: true });
  }, []);

  const finishAfter = async (step: () => Promise<string | null>) => {
    setBusy(true);
    try {
      const refusal = await step();
      setMessage(refusal);
      if (refusal === null) {
        await onFinish();
      }
    } catch (error) {
      setMessage(error instanceof Error ? error.message : "Facets couldn't save this. Try again.");
    } finally {
      setBusy(false);
    }
  };

  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const trimmed = name.trim();
    if (!trimmed) {
      setMessage("Space name is required.");
      inputRef.current?.focus();
      return;
    }
    void finishAfter(async () => {
      const created = await onCreateSpace(trimmed, clientMutationId.current);
      return created.spaceId ? null : created.message;
    });
  };

  return (
    <form className="grid w-full max-w-xl gap-md" aria-labelledby="first-space-heading" aria-busy={busy} onSubmit={submit}>
      <h1
        ref={headingRef}
        id="first-space-heading"
        className="m-0 font-serif text-heading-1 focus:outline-none"
        tabIndex={-1}
      >
        Name your first Space
      </h1>
      <label htmlFor="first-space-name" className="sr-only">
        Space name
      </label>
      <input
        ref={inputRef}
        id="first-space-name"
        className="min-h-[var(--control-height)] rounded-control border border-border-muted bg-surface px-sm text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
        readOnly={busy}
        value={name}
        onChange={(event) => setName(event.target.value)}
      />
      <p className="m-0 text-text-secondary">
        You can keep this Space personal or choose to add more people to this Space.
      </p>
      <div className="flex flex-wrap gap-xs">
        <BusyButton type="submit" className="button-primary" busy={busy}>
          Create Space
        </BusyButton>
        <BusyButton
          type="button"
          className="min-h-[var(--control-height)] rounded-control border border-border-muted bg-surface px-sm py-xs text-text hover:bg-(--color-row-hover) focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring disabled:opacity-60"
          busy={busy}
          onClick={() => void finishAfter(async () => null)}
        >
          Skip
        </BusyButton>
      </div>
      <p className="m-0 text-label-sm text-text-secondary" role="status" aria-live="polite">
        {message ?? ""}
      </p>
    </form>
  );
};
