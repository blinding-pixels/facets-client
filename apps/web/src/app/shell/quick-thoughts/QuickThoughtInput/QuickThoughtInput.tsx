import {
  forwardRef,
  useCallback,
  useId,
  useRef,
  useState,
  type FormEvent,
  type KeyboardEvent,
  type Ref,
} from "react";
import { BusyButton } from "../../../../ui/BusyButton";
import { focusNextFrame } from "../../../../ui/deferredFocus";

interface QuickThoughtInputProps {
  busy?: boolean;
  onSubmitThought: (text: string) => Promise<boolean>;
}

export const QuickThoughtInput = forwardRef<HTMLTextAreaElement, QuickThoughtInputProps>(
  function QuickThoughtInput({ busy = false, onSubmitThought }, ref) {
    const [draft, setDraft] = useState("");
    const descriptionId = useId();
    const inputId = useId();
    const inputRef = useRef<HTMLTextAreaElement | null>(null);
    const trimmedDraft = draft.trim();

    const setInputRef = useCallback(
      (node: HTMLTextAreaElement | null) => {
        inputRef.current = node;
        assignRef(ref, node);
      },
      [ref],
    );

    const handleSubmit = (event: FormEvent<HTMLFormElement>): void => {
      event.preventDefault();
      if (!trimmedDraft) {
        return;
      }
      const origin = document.activeElement;
      void Promise.resolve(onSubmitThought(trimmedDraft))
        .then((saved) => {
          if (!saved) return;
          setDraft("");
          focusNextFrame(() => inputRef.current, origin, { preventScroll: true });
        })
        .catch(() => undefined);
    };

    const submitOnEnter = (event: KeyboardEvent<HTMLTextAreaElement>): void => {
      if (event.nativeEvent.isComposing) {
        return;
      }
      if (event.key !== "Enter" || event.shiftKey || event.altKey || event.ctrlKey || event.metaKey) {
        return;
      }

      event.preventDefault();
      event.currentTarget.form?.requestSubmit();
    };

    return (
      <form aria-label="Capture quick thought" className="grid gap-xs" onSubmit={handleSubmit}>
        <label className="font-bold" htmlFor={inputId}>
          Thought
        </label>
        <textarea
          ref={setInputRef}
          id={inputId}
          aria-describedby={descriptionId}
          aria-label="Quick thought"
          rows={3}
          value={draft}
          readOnly={busy}
          onChange={(event) => setDraft(event.target.value)}
          onKeyDown={submitOnEnter}
          placeholder="A penny for your thoughts?"
          className="min-w-0 resize-y rounded-control border border-border-muted bg-surface-low p-sm text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
        />
        <p id={descriptionId} className="sr-only">
          A penny for your thoughts? Press Enter to save. Press Shift Enter for a new line.
        </p>
        <BusyButton
          type="submit"
          aria-label="Save quick thought"
          disabled={!trimmedDraft}
          busy={busy}
          className="button-primary justify-self-start"
        >
          Save quick thought
        </BusyButton>
      </form>
    );
  },
);

const assignRef = (
  ref: Ref<HTMLTextAreaElement> | undefined,
  node: HTMLTextAreaElement | null,
): void => {
  if (typeof ref === "function") {
    ref(node);
    return;
  }

  if (ref) {
    ref.current = node;
  }
};
