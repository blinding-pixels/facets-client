import { useEffect, useRef, useState, type SyntheticEvent } from "react";
import ReactCrop, { type PixelCrop } from "react-image-crop";
import "react-image-crop/dist/ReactCrop.css";
import type {
  CancelProfileAvatarEditRequestDto,
  CommitProfileAvatarRequestDto,
  ProfileAvatarEditResultDto,
  ProfileAvatarStatusDto
} from "@facets/contracts";
import type { BackendCommandDto } from "../../../../platform/runtime";
import { profileAvatarFailure, profileAvatarCommandFailure, profileAvatarCropRequiredFailure } from "../../../../platform/failures";
import { useFailureReport } from "../../../../ui/error-slip";
import { ProfileAvatarVisual } from "../../../../ui/ProfileAvatarVisual";
import { BusyButton } from "../../../../ui/BusyButton";

interface ProfileAvatarEditorProps {
  avatar: ProfileAvatarStatusDto;
  displayName: string;
  initials: string;
  onBeginEdit: () => Promise<ProfileAvatarEditResultDto>;
  onBeginRecrop: () => Promise<ProfileAvatarEditResultDto>;
  onCancelEdit: (
    request: CancelProfileAvatarEditRequestDto
  ) => Promise<BackendCommandDto>;
  onCommit: (
    request: CommitProfileAvatarRequestDto
  ) => Promise<BackendCommandDto>;
  onRemove: () => Promise<BackendCommandDto>;
}

export const ProfileAvatarEditor = ({
  avatar,
  displayName,
  initials,
  onBeginEdit,
  onBeginRecrop,
  onCancelEdit,
  onCommit,
  onRemove
}: ProfileAvatarEditorProps) => {
  const report = useFailureReport();
  const [edit, setEdit] = useState<ProfileAvatarEditResultDto | null>(null);
  const [crop, setCrop] = useState<PixelCrop>();
  const [pending, setPending] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const imageRef = useRef<HTMLImageElement | null>(null);
  const editHeadingRef = useRef<HTMLHeadingElement | null>(null);
  const choosePictureButtonRef = useRef<HTMLButtonElement | null>(null);
  const restoreChoosePictureFocusRef = useRef(false);
  const sectionRef = useRef<HTMLElement | null>(null);
  const openSessionIdRef = useRef<string | null>(null);
  const onCancelEditRef = useRef(onCancelEdit);
  onCancelEditRef.current = onCancelEdit;

  useEffect(() => {
    openSessionIdRef.current = edit?.status === "selected" ? edit.sessionId : null;
  }, [edit]);

  const mountedRef = useRef(true);
  const releaseSession = (sessionId: string | null | undefined) => {
    if (sessionId) {
      void onCancelEditRef.current({ sessionId }).catch(() => undefined);
    }
  };

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
      releaseSession(openSessionIdRef.current);
    };
  }, []);

  useEffect(() => {
    if (edit?.status === "selected") {
      editHeadingRef.current?.focus();
    }
  }, [edit]);

  useEffect(() => {
    if (!pending && !edit && restoreChoosePictureFocusRef.current) {
      restoreChoosePictureFocusRef.current = false;
      choosePictureButtonRef.current?.focus();
    }
  }, [edit, pending]);

  const begin = async (recrop: boolean) => {
    if (pending) return;
    setPending(true);
    setMessage(recrop ? "Opening saved original." : "Opening image picker.");
    try {
      const result = await (recrop ? onBeginRecrop() : onBeginEdit());
      if (!mountedRef.current) {
        if (result.status === "selected") releaseSession(result.sessionId);
        return;
      }
      if (result.status === "selected") {
        setEdit(result);
        setCrop(undefined);
        setMessage("Picture selected. Adjust the square crop, then save.");
      } else if (result.status === "dismissed") {
        setMessage("Picture selection cancelled.");
      } else {
        setMessage(report(profileAvatarFailure(result.unavailableReason), {
          retry: { label: "Choose picture", run: () => { void begin(false); } },
        }));
      }
    } catch {
      setMessage(report(profileAvatarFailure(), {
        retry: { label: "Choose picture", run: () => { void begin(false); } },
      }));
    } finally {
      setPending(false);
    }
  };

  const cancel = async () => {
    if (pending) return;
    const sessionId = edit?.sessionId;
    setPending(true);
    setMessage("Cancelling picture changes.");
    try {
      if (sessionId) {
        const response = await onCancelEdit({ sessionId });
        if (response.status !== "applied") {
          setMessage(report(profileAvatarCommandFailure(response.unavailableReason), {
            retry: { label: "Try again", run: () => { void cancel(); } },
          }));
          return;
        }
      }
      restoreChoosePictureFocusRef.current = true;
      setEdit(null);
      setCrop(undefined);
      setMessage("Picture changes cancelled.");
    } catch {
      setMessage(report(profileAvatarFailure(), {
        retry: { label: "Try again", run: () => { void cancel(); } },
      }));
    } finally {
      setPending(false);
    }
  };

  const cancelRef = useRef(cancel);
  cancelRef.current = cancel;
  const cropOpen = edit !== null && !pending;
  useEffect(() => {
    const section = sectionRef.current;
    if (!section || !cropOpen) {
      return undefined;
    }
    const backOutOfCrop = (event: KeyboardEvent) => {
      if (event.key !== "Escape") {
        return;
      }
      event.stopPropagation();
      void cancelRef.current();
    };
    section.addEventListener("keydown", backOutOfCrop);
    return () => section.removeEventListener("keydown", backOutOfCrop);
  }, [cropOpen]);

  const save = async () => {
    if (pending) return;
    if (!edit?.sessionId || !crop || !imageRef.current) {
      setMessage(report(profileAvatarCropRequiredFailure()));
      return;
    }
    const renderedWidth = imageRef.current.width;
    const renderedHeight = imageRef.current.height;
    if (renderedWidth <= 0 || renderedHeight <= 0) {
      setMessage(report(profileAvatarFailure()));
      return;
    }
    const sizeScale = Math.min(renderedWidth, renderedHeight);
    const request: CommitProfileAvatarRequestDto = {
      sessionId: edit.sessionId,
      crop: {
        xBps: toBasisPoints(crop.x, renderedWidth),
        yBps: toBasisPoints(crop.y, renderedHeight),
        sizeBps: toBasisPoints(crop.width, sizeScale)
      }
    };
    setPending(true);
    setMessage("Saving profile picture.");
    openSessionIdRef.current = null;
    try {
      const response = await onCommit(request);
      if (response.status !== "applied") {
        openSessionIdRef.current = edit.sessionId;
        setMessage(report(profileAvatarCommandFailure(response.unavailableReason), {
          retry: { label: "Choose picture", run: () => { void begin(false); } },
        }));
        return;
      }
      restoreChoosePictureFocusRef.current = true;
      setEdit(null);
      setCrop(undefined);
      setMessage("Profile picture saved.");
    } catch {
      if (!mountedRef.current) {
        releaseSession(edit.sessionId);
        return;
      }
      openSessionIdRef.current = edit.sessionId;
      setMessage(report(profileAvatarFailure(), {
        retry: { label: "Choose picture", run: () => { void begin(false); } },
      }));
    } finally {
      setPending(false);
    }
  };

  const remove = async () => {
    if (pending) return;
    setPending(true);
    setMessage("Removing profile picture.");
    try {
      const response = await onRemove();
      if (response.status !== "applied") {
        setMessage(report(profileAvatarCommandFailure(response.unavailableReason), {
          retry: { label: "Try again", run: () => { void remove(); } },
        }));
        return;
      }
      restoreChoosePictureFocusRef.current = true;
      setMessage("Profile picture removed. Your initials are now shown.");
    } catch {
      setMessage(report(profileAvatarFailure(), {
        retry: { label: "Try again", run: () => { void remove(); } },
      }));
    } finally {
      setPending(false);
    }
  };

  return (
    <section
      className="grid gap-sm border-t border-border-muted pt-sm"
      aria-labelledby="profile-picture-heading"
      ref={sectionRef}
    >
      <h3 id="profile-picture-heading" className="m-0 text-body-sm text-text">
        Profile picture
      </h3>

      <div className="cluster items-center gap-sm">
        <ProfileAvatarVisual
          dataUrl={avatar.previewDataUrl}
          displayName={displayName}
          initials={initials}
          sizeClassName="h-[4rem] w-[4rem] text-title-sm"
        />
        <div className="grid gap-xs">
          <BusyButton
            ref={choosePictureButtonRef}
            type="button"
            className="rounded-control border border-border-muted bg-surface-low px-sm py-xs text-left text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring aria-disabled:opacity-60"
            busy={pending}
            onClick={() => void begin(false)}
          >
            {avatar.state === "initials" || avatar.state === "unavailable" ? "Choose picture" : "Choose another picture"}
          </BusyButton>
          {avatar.state === "custom" ? (
            <BusyButton
              type="button"
              className="rounded-control border border-border-muted bg-surface-low px-sm py-xs text-left text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring aria-disabled:opacity-60"
              busy={pending}
              onClick={() => void begin(true)}
            >
              Re-crop original
            </BusyButton>
          ) : null}
        </div>
      </div>

      {edit?.status === "selected" && edit.previewDataUrl ? (
        <div className="grid gap-sm rounded-control bg-surface-low p-sm">
          <h4
            ref={editHeadingRef}
            tabIndex={-1}
            className="m-0 text-body-sm text-text focus:outline-none"
          >
            Crop profile picture
          </h4>
          <p className="m-0 text-label-sm text-text-secondary">
            Drag the square crop. Arrow keys move it; focus a resize handle and
            use arrow keys to resize. Hold Shift for larger steps.
          </p>
          <ReactCrop
            crop={crop}
            aspect={1}
            minWidth={32}
            minHeight={32}
            keepSelection
            onChange={(nextCrop) => setCrop(squarePixelCrop(nextCrop))}
          >
            <img
              ref={imageRef}
              src={edit.previewDataUrl}
              alt="Selected profile crop"
              className="max-h-[22rem] max-w-full"
              onLoad={(event) => {
                setCrop(initialCrop(event, edit));
              }}
            />
          </ReactCrop>
          <div className="cluster gap-xs">
            <BusyButton
              type="button"
              className="button-primary aria-disabled:opacity-60"
              disabled={!crop}
              busy={pending}
              onClick={() => void save()}
            >
              Save picture
            </BusyButton>
            <BusyButton
              type="button"
              className="rounded-control border border-border-muted bg-surface px-sm py-xs text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring aria-disabled:opacity-60"
              busy={pending}
              onClick={() => void cancel()}
            >
              Cancel
            </BusyButton>
          </div>
        </div>
      ) : null}

      {(avatar.state === "custom" || avatar.state === "custom-set-elsewhere") && !edit ? (
        <BusyButton
          type="button"
          className="w-fit rounded-control border border-danger-subtle bg-danger-subtle px-sm py-xs text-danger focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring aria-disabled:opacity-60"
          busy={pending}
          onClick={() => void remove()}
        >
          Remove picture
        </BusyButton>
      ) : null}

      <p
        className={`m-0 text-label-sm text-text-secondary ${message ? "" : "sr-only"}`}
        role="status"
        aria-live="polite"
        aria-atomic="true"
      >
        {message}
      </p>
    </section>
  );
};

const initialCrop = (
  event: SyntheticEvent<HTMLImageElement>,
  edit: ProfileAvatarEditResultDto
): PixelCrop => {
  const width = event.currentTarget.width;
  const height = event.currentTarget.height;
  const sizeScale = Math.min(width, height);
  return {
    unit: "px",
    x: fromBasisPoints(edit.crop.xBps, width),
    y: fromBasisPoints(edit.crop.yBps, height),
    width: fromBasisPoints(edit.crop.sizeBps, sizeScale),
    height: fromBasisPoints(edit.crop.sizeBps, sizeScale)
  };
};

const squarePixelCrop = (crop: PixelCrop): PixelCrop => {
  const size = Math.min(crop.width, crop.height);
  return { ...crop, width: size, height: size };
};

const toBasisPoints = (value: number, scale: number): number =>
  Math.max(0, Math.min(10_000, Math.round((value / scale) * 10_000)));

const fromBasisPoints = (value: number, scale: number): number =>
  (value / 10_000) * scale;
