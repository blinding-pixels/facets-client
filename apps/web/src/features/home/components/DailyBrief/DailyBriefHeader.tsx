import type { HomeDailyBriefViewModel } from "../../types";

interface DailyBriefHeaderProps {
  viewModel: HomeDailyBriefViewModel;
}

export const DailyBriefHeader = ({ viewModel }: DailyBriefHeaderProps) => (
  <div>
    <h2 id="daily-brief-heading" className="m-0 font-serif text-heading-3 tracking-heading">
      What&apos;s Up Today
    </h2>
    <p className="font-bold">{viewModel.greeting}</p>
    <p className="text-label-sm text-text-secondary">{viewModel.dateLabel}</p>
  </div>
);
