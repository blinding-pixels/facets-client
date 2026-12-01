import type {
  SpaceBillingFreezeReasonDto,
  SpaceBillingStateDto,
  SpacesReadModelSpaceDto
} from "@facets/contracts";

export interface SpaceBillingFields {
  billingFreezeReason: SpaceBillingFreezeReasonDto | null;
  billingState: SpaceBillingStateDto;
  canManageBilling: boolean;
}

export const spaceBillingFieldsFromReadModel = (
  space: Pick<SpacesReadModelSpaceDto, "billingStatus"> | null | undefined
): SpaceBillingFields => ({
  billingFreezeReason: space?.billingStatus.freezeReason ?? null,
  billingState: space?.billingStatus.state ?? "active",
  canManageBilling: space?.billingStatus.canManageBilling ?? false
});
