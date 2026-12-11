import { useId, useState } from "react";
import type {
  FileShareAccessDto,
  FileShareLinkDto,
  FileShareLinkUnavailableReasonDto
} from "@facets/contracts";
import { usePlatform } from "../../../../platform/context";
import { formatDisplayDateTime } from "../../../../domains/date-time";
import { BusyButton } from "../../../../ui/BusyButton";
import type { FileShareContext } from "../../types";

interface FileShareLinksProps {
  context: FileShareContext;
  fileId: string;
  canShare: boolean;
  viewOffered: boolean;
}

const EXPIRY_DAYS = [1, 7, 30] as const;
const buttonClass =
  "min-h-[var(--control-height)] rounded-control border border-border-muted bg-surface-highest px-sm py-xs text-text disabled:cursor-not-allowed disabled:opacity-70";
const dangerButtonClass =
  "min-h-[var(--control-height)] rounded-control border border-danger/35 bg-surface-highest px-sm py-xs text-danger disabled:cursor-not-allowed disabled:opacity-70";

const refusalText = (
  reason: FileShareLinkUnavailableReasonDto | null,
  context: FileShareContext
): string => {
  switch (reason) {
    case "offline":
      return "You're offline.";
    case "subscription-required":
      if (context.billingFrozen) {
        return "Ask the Space owner to update billing.";
      }
      return context.ownsSpace ? "Links come with a paid Space." : "Ask the Space owner to upgrade to share links.";
    case "still-uploading":
      return "This file is still uploading.";
    case "preview-still-uploading":
      return "Preview still uploading.";
    case "view-not-offered":
      return "This file can only be shared as a download.";
    case "file-in-trash":
      return "Restore this file from Trash to share it.";
    case "removed":
      return "You were removed from this Space.";
    case "not-allowed":
      return "You can't share files in this Space.";
    case "locked":
      return "Unlock Facets to share files.";
    case "not-on-this-device":
      return "This link was made on another device. Copy it there.";
    case "unavailable":
    case null:
      return "That didn't work. Try again.";
  }
};

interface SegmentedProps<Value extends string | number> {
  label: string;
  name: string;
  options: ReadonlyArray<{ value: Value; label: string }>;
  value: Value;
  onChange: (value: Value) => void;
}

const Segmented = <Value extends string | number>({ label, name, options, value, onChange }: SegmentedProps<Value>) => {
  const labelId = useId();
  return (
    <div className="grid gap-2xs">
      <span id={labelId} className="text-body-sm font-semibold text-text">
        {label}
      </span>
      <div
        role="radiogroup"
        aria-labelledby={labelId}
        className="inline-flex w-fit gap-3xs rounded-control border border-border-muted bg-surface-highest p-3xs"
      >
        {options.map((option) => (
          <label
            key={option.value}
            className={`interactive cursor-pointer rounded-control px-sm py-2xs text-body-sm has-[:focus-visible]:ring-2 has-[:focus-visible]:ring-focus-ring ${
              value === option.value
                ? "border border-border-muted bg-surface font-semibold text-text shadow-soft-subtle"
                : "border border-transparent text-text-secondary"
            }`}
          >
            <input
              type="radio"
              className="sr-only"
              name={name}
              value={option.value}
              checked={value === option.value}
              onChange={() => onChange(option.value)}
            />
            {option.label}
          </label>
        ))}
      </div>
    </div>
  );
};

type ListState =
  | { kind: "closed" }
  | { kind: "listing" }
  | { kind: "listed" }
  | { kind: "offline" }
  | { kind: "refused"; reason: FileShareLinkUnavailableReasonDto | null };

export const FileShareLinks = ({ context, fileId, canShare, viewOffered }: FileShareLinksProps) => {
  const { filesAdapter, spacesAdapter } = usePlatform();
  const headingId = useId();
  const [access, setAccess] = useState<FileShareAccessDto>(viewOffered ? "view" : "download");
  const [expiresInDays, setExpiresInDays] = useState<number>(7);
  const [withPassword, setWithPassword] = useState(false);
  const [password, setPassword] = useState("");
  const [making, setMaking] = useState(false);
  const [made, setMade] = useState<string | null>(null);
  const [status, setStatus] = useState<string | null>(null);
  const [offerUpgrade, setOfferUpgrade] = useState(false);
  const [links, setLinks] = useState<FileShareLinkDto[] | null>(context.rememberedLinks.get(fileId) ?? null);
  const [listState, setListState] = useState<ListState>({ kind: "closed" });

  const remember = (next: FileShareLinkDto[]) => {
    context.rememberedLinks.set(fileId, next);
    setLinks(next);
  };

  const refresh = async () => {
    const listed = await filesAdapter
      .shareLinks({ spaceId: context.spaceId, fileId })
      .catch(() => ({ links: null, unavailableReason: "unavailable" as const }));
    if (listed.links) {
      remember(listed.links);
      setListState({ kind: "listed" });
    } else if (listed.unavailableReason === "offline") {
      setListState({ kind: "offline" });
    } else {
      context.rememberedLinks.delete(fileId);
      setLinks(null);
      setListState({ kind: "refused", reason: listed.unavailableReason });
    }
  };

  const open = () => {
    setListState({ kind: "listing" });
    void refresh();
  };

  const makeLink = async () => {
    setMaking(true);
    setStatus(null);
    setOfferUpgrade(false);
    const typed = withPassword ? password : null;
    setPassword("");
    const response = await filesAdapter
      .createShareLink({ spaceId: context.spaceId, fileId, access, expiresInDays, password: typed })
      .catch(() => ({ shareId: null, unavailableReason: "unavailable" as const }));
    setMaking(false);
    if (response.shareId) {
      setMade(response.shareId);
      setStatus("Link ready.");
      void refresh();
      return;
    }
    setStatus(refusalText(response.unavailableReason, context));
    setOfferUpgrade(response.unavailableReason === "subscription-required" && context.ownsSpace);
  };

  const copyLink = async (shareId: string) => {
    const copied = await filesAdapter
      .copyShareLink({ spaceId: context.spaceId, shareId })
      .catch(() => ({ unavailableReason: "unavailable" as const }));
    setStatus(copied.unavailableReason ? refusalText(copied.unavailableReason, context) : "Link copied.");
  };

  const revokeLink = async (shareId: string) => {
    const revoked = await filesAdapter
      .revokeShareLink({ spaceId: context.spaceId, shareId })
      .catch(() => ({ unavailableReason: "unavailable" as const }));
    if (revoked.unavailableReason) {
      setStatus(refusalText(revoked.unavailableReason, context));
      return;
    }
    setStatus("Revoking the link.");
    if (links) {
      remember(links.map((link) => (link.shareId === shareId ? { ...link, revoking: true } : link)));
    }
    void refresh();
  };

  if (listState.kind === "closed") {
    return (
      <section className="grid gap-sm" aria-labelledby={headingId}>
        <h4 id={headingId} className="m-0 text-label-sm font-bold text-text-secondary">
          Share link
        </h4>
        <div>
          <button type="button" className={buttonClass} onClick={open}>
            Share link…
          </button>
        </div>
      </section>
    );
  }

  return (
    <section className="grid gap-sm" aria-labelledby={headingId}>
      <h4 id={headingId} className="m-0 text-label-sm font-bold text-text-secondary">
        Share link
      </h4>
      {canShare ? (
        <form
          className="grid gap-xs"
          onSubmit={(event) => {
            event.preventDefault();
            void makeLink();
          }}
        >
          <Segmented
            label="People with the link can"
            name={`${headingId}-access`}
            options={(viewOffered ? (["view", "download"] as const) : (["download"] as const)).map((choice) => ({
              value: choice,
              label: choice === "view" ? "View" : "Download"
            }))}
            value={access}
            onChange={setAccess}
          />
          {access === "view" ? (
            <p className="m-0 text-body-sm text-text-secondary">
              No download button. People can still take screenshots.
            </p>
          ) : null}
          <Segmented
            label="Expires in"
            name={`${headingId}-expiry`}
            options={EXPIRY_DAYS.map((days) => ({ value: days, label: days === 1 ? "1 day" : `${days} days` }))}
            value={expiresInDays}
            onChange={setExpiresInDays}
          />
          <label className="flex items-center gap-2xs text-body-sm text-text">
            <input
              type="checkbox"
              className="accent-[var(--color-accent)]"
              checked={withPassword}
              onChange={(event) => setWithPassword(event.currentTarget.checked)}
            />
            Add a password
          </label>
          {withPassword ? (
            <>
              <label className="grid gap-2xs text-body-sm text-text">
                <span className="font-semibold">Password</span>
                <input
                  type="password"
                  autoComplete="new-password"
                  value={password}
                  onChange={(event) => setPassword(event.currentTarget.value)}
                  className={buttonClass}
                />
              </label>
              <p className="m-0 text-body-sm text-text-secondary">
                Send the password a different way than the link.
              </p>
            </>
          ) : null}
          <div className="flex flex-wrap gap-sm">
            <BusyButton
              type="submit"
              busy={making}
              disabled={context.billingFrozen || (withPassword && password.length === 0)}
              className={buttonClass}
            >
              {making ? "Making link…" : "Make link"}
            </BusyButton>
            {made ? (
              <button type="button" className={buttonClass} onClick={() => void copyLink(made)}>
                Copy link
              </button>
            ) : null}
            {offerUpgrade ? (
              <button
                type="button"
                className={buttonClass}
                onClick={() => void spacesAdapter.openPaidBilling({ spaceId: context.spaceId })}
              >
                Upgrade
              </button>
            ) : null}
          </div>
          {context.billingFrozen ? (
            <p className="m-0 text-body-sm text-text-secondary">Ask the Space owner to update billing.</p>
          ) : null}
        </form>
      ) : (
        <p className="m-0 text-body-sm text-text-secondary">You can't make links to files in this Space.</p>
      )}
      <p role="status" aria-live="polite" className="m-0 text-body-sm text-text-secondary">
        {status ?? ""}
      </p>
      {links && links.length > 0 ? (
        <ul className="m-0 grid list-none gap-xs p-0" aria-label="Links to this file">
          {links.map((link) => (
            <li
              key={link.shareId}
              className="flex flex-wrap items-center justify-between gap-xs rounded-control border border-border-muted px-sm py-xs text-body-sm"
            >
              <span>
                {link.access === "view" ? "View" : "Download"}
                {link.hasPassword ? " · Password" : ""}
                {" · "}
                {link.madeByYou ? "You" : "Another member"}
                {" · Expires "}
                {formatDisplayDateTime(new Date(link.expiresAtEpochSeconds * 1000), { dateStyle: "medium" })}
              </span>
              <span className="flex items-center gap-xs">
                {link.canCopy ? (
                  <button type="button" className={buttonClass} onClick={() => void copyLink(link.shareId)}>
                    Copy link
                  </button>
                ) : null}
                {link.revoking ? (
                  <span className="text-text-secondary">Revoking…</span>
                ) : link.canRevoke ? (
                  <button type="button" className={dangerButtonClass} onClick={() => void revokeLink(link.shareId)}>
                    Revoke
                  </button>
                ) : null}
              </span>
            </li>
          ))}
        </ul>
      ) : null}
      {listState.kind === "listed" && links?.length === 0 ? (
        <p className="m-0 text-body-sm text-text-secondary">No links to this file.</p>
      ) : null}
      {listState.kind === "offline" ? (
        <p className="m-0 text-body-sm text-text-secondary">
          {links ? "You're offline. These links may be out of date." : "You're offline, so the links to this file can't be listed."}
        </p>
      ) : null}
      {listState.kind === "refused" ? (
        <p className="m-0 text-body-sm text-text-secondary">{refusalText(listState.reason, context)}</p>
      ) : null}
    </section>
  );
};
