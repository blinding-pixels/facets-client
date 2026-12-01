import type { ShellSpaceItem } from "@facets/contracts";
import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { requestAccountVerificationSurface } from "../../../platform/account";
import { usePlatformAdapter } from "../../../platform/context";
import { canDeleteOrForgetSpace, isSpaceForgetTarget, isSpaceCleanupInProgress } from "./useSpaceDeleteMenu";
import { createClientMutationId } from "../../../platform/runtime/clientMutationIds";
import { spaceBillingOpenFailure, spaceRefusalFailure, unreasonedFailure } from "../../../platform/failures";
import type { SpacesAdapter } from "../../../platform/spaces";
import { useFailureReport } from "../../../ui/error-slip";
import {
  DeleteSpaceConfirmationDialog,
  type DeleteSpaceConfirmationTarget
} from "../components/DeleteSpaceConfirmationDialog";
import { focusNextFrame } from "../../../ui/deferredFocus";

export interface DeleteSpaceRequestTarget extends DeleteSpaceConfirmationTarget {
  canDelete?: boolean;
}

interface UseDeleteSpaceDialogOptions {
  navigate: (href: string, options?: { replace?: boolean }) => void;
  reportStatus: (message: string) => void;
  spacesAdapter?: SpacesAdapter;
  spaces?: ShellSpaceItem[];
}

interface DeleteSpaceDialogController {
  dialog: ReactNode;
  requestDeleteSpace: (target: DeleteSpaceRequestTarget, invoker?: HTMLElement | null) => void;
}

export const useDeleteSpaceDialog = ({
  navigate,
  reportStatus,
  spaces,
  spacesAdapter: providedSpacesAdapter
}: UseDeleteSpaceDialogOptions): DeleteSpaceDialogController => {
  const spacesAdapter = usePlatformAdapter("spacesAdapter", providedSpacesAdapter);
  const mutationRef = useRef<{ spaceId: string; forget: boolean; id: string } | null>(null);
  const invokerRef = useRef<HTMLElement | null>(null);
  const [requestedTarget, setTarget] = useState<DeleteSpaceRequestTarget | null>(null);
  const currentSpace = spaces?.find((space) => space.id === requestedTarget?.id);
  const target = requestedTarget && currentSpace?.membershipStatus === "closed"
    ? { ...requestedTarget, membershipStatus: currentSpace.membershipStatus, cloudCleanupStatus: currentSpace.cloudCleanupStatus }
    : requestedTarget;
  const [isDeleting, setIsDeleting] = useState(false);
  const [isOpeningBilling, setIsOpeningBilling] = useState(false);
  const report = useFailureReport();
  const openTargetBillingRef = useRef<() => Promise<void>>(async () => undefined);
  const confirmDeleteRef = useRef<() => Promise<void>>(async () => undefined);
  const [billingStatusMessage, setBillingStatusMessage] = useState<string | null>(null);

  const closeDialog = useCallback(() => {
    setTarget(null);
    setBillingStatusMessage(null);
    const invoker = invokerRef.current;
    invokerRef.current = null;
    focusNextFrame(() => invoker);
  }, []);

  const requestDeleteSpace = useCallback(
    (nextTarget: DeleteSpaceRequestTarget, invoker?: HTMLElement | null) => {
      if (!canDeleteOrForgetSpace(nextTarget)) {
        const message = report(spaceRefusalFailure(isSpaceCleanupInProgress(nextTarget) ? "space-cleanup-in-progress" : "owner-authority-required"));
        if (message) reportStatus(message);
        return;
      }
      invokerRef.current =
        invoker ?? (document.activeElement instanceof HTMLElement ? document.activeElement : null);
      setBillingStatusMessage(null);
      setTarget({
        id: nextTarget.id,
        membershipStatus: nextTarget.membershipStatus,
        cloudCleanupStatus: nextTarget.cloudCleanupStatus,
        name: nextTarget.name,
        billingFreezeReason: nextTarget.billingFreezeReason ?? null,
        billingState: nextTarget.billingState,
        canDelete: nextTarget.canDelete,
        canManageBilling: nextTarget.canManageBilling
      });
    },
    [report, reportStatus]
  );

  const openTargetBilling = useCallback(async () => {
    if (!target || isOpeningBilling) {
      return;
    }
    setIsOpeningBilling(true);
    setBillingStatusMessage(null);
    try {
      const response = await spacesAdapter.openPaidBilling({ spaceId: target.id });
      if (response.status === "opened") {
        const message = "Billing opened in your browser. Deleting a Space does not cancel billing.";
        setBillingStatusMessage(message);
        reportStatus(message);
      } else {
        setBillingStatusMessage(
          report(
            response.unavailableReason
              ? spaceBillingOpenFailure(response.unavailableReason)
              : unreasonedFailure("Space billing is unavailable."),
            { retry: { label: "Try again", run: () => void openTargetBillingRef.current() } }
          )
        );
      }
    } catch {
      setBillingStatusMessage(
        report(unreasonedFailure("Space billing is unavailable."), {
          retry: { label: "Try again", run: () => void openTargetBillingRef.current() }
        })
      );
    } finally {
      setIsOpeningBilling(false);
    }
  }, [isOpeningBilling, report, reportStatus, spacesAdapter, target]);

  const confirmDelete = useCallback(async () => {
    if (!target || isDeleting || isSpaceCleanupInProgress(target)) {
      return;
    }
    setIsDeleting(true);
    setBillingStatusMessage(null);
    try {
      const forget = isSpaceForgetTarget(target);
      if (mutationRef.current?.spaceId !== target.id || mutationRef.current.forget !== forget) {
        mutationRef.current = {
          spaceId: target.id,
          forget,
          id: createClientMutationId(forget ? "spaces-forget-space" : "spaces-delete-space")
        };
      }
      const response = await (forget ? spacesAdapter.forgetSpace : spacesAdapter.deleteSpace)({
        spaceId: target.id,
        clientMutationId: mutationRef.current.id
      });
      if (response.status !== "applied" && response.status !== "replayed" && response.status !== "pending") {
        const reason = response.denialReason ?? response.unavailableReason;
        setBillingStatusMessage(report(
          reason ? spaceRefusalFailure(reason) : unreasonedFailure("Facets couldn't remove this Space."),
          {
            retry: { label: "Try again", run: () => void confirmDeleteRef.current() },
            "link-account": { label: "Link account", run: requestAccountVerificationSurface },
            "verify-email": { label: "Verify email", run: requestAccountVerificationSurface },
          }
        ));
        return;
      }
      const message = `${target.name} ${target.membershipStatus === "closed" ? "removed from this device" : forget ? "forgotten" : response.status === "pending" ? "closure pending" : "closed"}`;
      mutationRef.current = null;
      if (forget) invokerRef.current = null;
      closeDialog();
      reportStatus(message);
      if (forget) navigate("/spaces");
    } catch {
      setBillingStatusMessage(report(unreasonedFailure("Facets couldn't remove this Space."), {
        retry: { label: "Try again", run: () => void confirmDeleteRef.current() }
      }));
    } finally {
      setIsDeleting(false);
    }
  }, [closeDialog, isDeleting, navigate, report, reportStatus, spacesAdapter, target]);
  useEffect(() => {
    openTargetBillingRef.current = openTargetBilling;
    confirmDeleteRef.current = confirmDelete;
  }, [confirmDelete, openTargetBilling]);

  return {
    dialog: target ? (
      <DeleteSpaceConfirmationDialog
        billingStatusMessage={billingStatusMessage}
        isDeleting={isDeleting}
        isOpeningBilling={isOpeningBilling}
        onCancel={closeDialog}
        onConfirm={confirmDelete}
        onManageBilling={!isSpaceForgetTarget(target) && target.canManageBilling ? openTargetBilling : undefined}
        target={target}
      />
    ) : null,
    requestDeleteSpace
  };
};
