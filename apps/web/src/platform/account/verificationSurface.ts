export const ACCOUNT_VERIFICATION_EVENT = "facets:open-account-status";

export const requestAccountVerificationSurface = (): void => {
  window.dispatchEvent(new CustomEvent(ACCOUNT_VERIFICATION_EVENT));
};
