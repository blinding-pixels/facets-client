/* eslint-disable jsx-a11y/no-noninteractive-tabindex -- The activity log must be keyboard scrollable. */
import { useEffect, useId, useRef, useState } from "react";
import type { FeedbackKindDto, FeedbackSendRequestDto, FeedbackSendResultDto, ProblemReportBundleDto } from "@facets/contracts/generated/command-registry";
import { LegalLink } from "../../ui/LegalLink";
import { ModalDialog } from "../../ui/ModalDialog";

export interface FeedbackDialogProps {
  kind: FeedbackKindDto;
  onClose: () => void;
  prepareProblemReport: (title: string) => Promise<ProblemReportBundleDto>;
  sendReport: (request: FeedbackSendRequestDto) => Promise<FeedbackSendResultDto>;
}

type FeedbackFailure = Exclude<FeedbackSendResultDto["status"], "sent">;
const failureWords: Record<FeedbackFailure, string> = {
  offline: "Sending feedback needs the internet. Your words are still here, so you can send them once you're online.",
  "too-large": "This report is too large to send. Your words are still here.",
  rejected: "Facets couldn't accept this report. Your words are still here. Try again in a minute.",
  unavailable: "We couldn't send this yet. Your words are still here. Try again."
};
const buttonClass = "rounded-control border border-border-muted bg-surface px-sm py-xs text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring disabled:opacity-50";

export const FeedbackDialog = ({ kind, onClose, prepareProblemReport, sendReport }: FeedbackDialogProps) => {
  const headingId = useId();
  const textId = useId();
  const consentId = useId();
  const closeRef = useRef<HTMLButtonElement | null>(null);
  const inputRef = useRef<HTMLTextAreaElement | null>(null);
  const [text, setText] = useState("");
  const [prepared, setPrepared] = useState<ProblemReportBundleDto | null>(null);
  const preparedRef = useRef<{ title: string; bundle: ProblemReportBundleDto } | null>(null);
  const pendingPrepare = useRef<{ title: string; result: Promise<ProblemReportBundleDto> } | null>(null);
  const currentText = useRef("");
  const mutationId = useRef(crypto.randomUUID());
  const [status, setStatus] = useState<"editing" | "sending" | "sent" | FeedbackFailure>("editing");
  const [previewFailed, setPreviewFailed] = useState(false);
  const [disclosed, setDisclosed] = useState(false);
  const sending = status === "sending";
  const sent = status === "sent";
  useEffect(() => { if (sent) closeRef.current?.focus(); }, [sent]);
  const title = kind === "problem" ? "Report a problem" : "Product feedback";

  const prepare = async (): Promise<ProblemReportBundleDto> => {
    const value = currentText.current.trim();
    if (preparedRef.current?.title === value) return preparedRef.current.bundle;
    const promise = pendingPrepare.current?.title === value
      ? pendingPrepare.current.result : prepareProblemReport(value);
    pendingPrepare.current = { title: value, result: promise };
    try {
      const bundle = await promise;
      if (currentText.current.trim() === value) {
        preparedRef.current = { title: value, bundle };
        setPrepared(bundle);
        setPreviewFailed(false);
      }
      return bundle;
    } finally {
      if (pendingPrepare.current?.result === promise) pendingPrepare.current = null;
    }
  };

  const showPreview = () => {
    const value = currentText.current.trim();
    if (!value) return;
    void prepare().catch(() => { if (currentText.current.trim() === value) setPreviewFailed(true); });
  };

  const send = async () => {
    if (!text.trim() || sending || sent) return;
    setStatus("sending");
    try {
      const bundle = kind === "problem" ? await prepare() : null;
      const result = await sendReport({ kind, text: text.trim(), clientMutationId: mutationId.current, problemBundle: bundle?.bundleBytes ?? null });
      setStatus(result.status);
    } catch {
      setStatus("unavailable");
    }
  };

  return (
    <ModalDialog labelledBy={headingId} describedBy={kind === "problem" ? consentId : undefined}
      initialFocusRef={inputRef} onDismiss={onClose} canDismiss={!sending} busy={sending} restoreFocusOnClose>
      <header className="grid gap-2xs">
        <p className="m-0 text-label-sm text-text-secondary">Facets</p>
        <h2 id={headingId} className="m-0 font-serif text-heading-2 tracking-heading">{title}</h2>
      </header>
      {sent ? <p role="status" className="m-0 text-body text-text">{kind === "problem" ? "Your report was sent. Thank you for helping us fix it." : "Your feedback was sent. Thank you for helping shape Facets."}</p> : <>
        <label htmlFor={textId} className="text-body-sm text-text">{kind === "problem" ? "Name the problem in your own words" : "Feedback in your own words"}</label>
        <textarea ref={inputRef} id={textId} required rows={4} maxLength={kind === "feedback" ? 5000 : 4096}
          value={text} disabled={sending}
          className="w-full resize-y rounded-control border border-border-muted bg-surface-low p-sm text-body text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
          onBlur={() => { if (kind === "problem" && disclosed) showPreview(); }}
          onChange={(event) => {
            const value = event.target.value;
            currentText.current = value;
            setText(value);
            preparedRef.current = null;
            setPrepared(null);
            mutationId.current = crypto.randomUUID();
            setStatus("editing");
            setPreviewFailed(false);
          }} />
        {kind === "problem" ? <>
          <p id={consentId} className="m-0 text-body-sm text-text-secondary">By sending this report you're sending Facets a log of activity in the app. It doesn't include your content or any private or sensitive information, only how the app is working, and we use it only to fix your problem. Reports are sent to the Facets team using our service providers. See our <LegalLink page="privacy">Privacy Policy</LegalLink>.</p>
          <details open={disclosed} onToggle={(event) => {
            setDisclosed(event.currentTarget.open);
            if (event.currentTarget.open) showPreview();
          }} className="rounded-control border border-border-muted p-sm text-body-sm text-text">
            <summary className="cursor-pointer focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring">Show what will be sent</summary>
            {!text.trim() ? <p>Name the problem to see its activity log.</p> : previewFailed ? <div role="alert"><p>We couldn't prepare the activity log. Your words are still here.</p><button type="button" className={buttonClass} onClick={showPreview}>Try preview again</button></div> : prepared ?
              <pre tabIndex={0} aria-label="Activity log to be sent" className="m-0 max-h-[calc(var(--space-2xl)*4)] overflow-auto whitespace-pre-wrap break-all font-mono text-label-sm">{prepared.previewLines.length ? prepared.previewLines.join("\n") : "No activity has been recorded yet."}</pre> : null}
          </details>
        </> : null}
        {status !== "editing" && status !== "sending" ? <p role="alert" className="m-0 text-body-sm text-text">{failureWords[status]}</p> : null}
        {sending ? <p role="status" className="m-0 text-body-sm text-text-secondary">Sending…</p> : null}
      </>}
      <footer className="flex justify-end gap-sm">
        <button ref={closeRef} type="button" className={buttonClass} disabled={sending} onClick={onClose}>{sent ? "Close" : "Cancel"}</button>
        {!sent ? <button type="button" className={buttonClass} disabled={!text.trim() || sending} onClick={() => { void send(); }}>
          {sending ? "Sending…" : status === "editing" ? "Send" : "Try again"}
        </button> : null}
      </footer>
    </ModalDialog>
  );
};
