export interface ErrorSlipAction {
  readonly label: string;
  readonly run: () => void;
}

export interface ErrorSlip {
  readonly words: string;
  readonly action?: ErrorSlipAction;
}

export interface ShownErrorSlip {
  readonly id: number;
  readonly slip: ErrorSlip;
  readonly returnFocusTo: HTMLElement | null;
}
