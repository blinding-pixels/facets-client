interface FacetsMarkProps {
  className?: string;
}

export const FacetsMark = ({ className = "h-8 w-auto" }: FacetsMarkProps) => (
  <svg className={className} viewBox="264 232 528 560" aria-hidden="true" focusable="false">
    <path className="fill-primary" d="M332 240h156l-64 544H272l60-544Z" />
    <path className="fill-primary-container" d="M424 240h360l-74 146H408l16-146Z" />
    <path className="fill-(--facet-plum)" d="M386 472h292l-70 142H370l16-142Z" />
    <path className="fill-(--facet-indigo)" opacity="0.92" d="M488 240h126l-66 146H424l64-146Z" />
    <path className="fill-(--facet-teal)" opacity="0.94" d="M440 472h122l-70 142H370l70-142Z" />
    <path className="fill-primary-container" d="M332 240h156l-18 154H315l17-154Z" />
  </svg>
);
