import type { SpacesReadModelSpaceDto } from "@facets/contracts";
import { spaceBillingFieldsFromReadModel } from "./spaceBillingFields";
import type { DeleteSpaceRequestTarget } from "./useDeleteSpaceDialog";

interface DeriveDeleteSpaceRequestTargetOptions {
  canDelete: boolean;
  space: SpacesReadModelSpaceDto | null | undefined;
  spaceId: string;
}

export const deriveDeleteSpaceRequestTarget = ({
  canDelete,
  space,
  spaceId
}: DeriveDeleteSpaceRequestTargetOptions): DeleteSpaceRequestTarget => ({
  id: spaceId,
  name: space?.name ?? "Space",
  canDelete,
  membershipStatus: space?.membershipStatus,
  cloudCleanupStatus: space?.cloudCleanupStatus ?? undefined,
  ...spaceBillingFieldsFromReadModel(space)
});
