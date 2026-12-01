import { useEffect, useState } from "react";

interface ProfileAvatarVisualProps {
  dataUrl: string | null;
  displayName: string;
  initials: string;
  sizeClassName: string;
}

export const ProfileAvatarVisual = ({
  dataUrl,
  displayName,
  initials,
  sizeClassName
}: ProfileAvatarVisualProps) => {
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    setFailed(false);
  }, [dataUrl]);

  if (dataUrl && !failed) {
    return (
      <img
        src={dataUrl}
        alt={displayName}
        className={`${sizeClassName} shrink-0 rounded-full object-cover shadow-button-rest`}
        onError={() => setFailed(true)}
      />
    );
  }

  return (
    <span
      className={`${sizeClassName} inline-flex shrink-0 items-center justify-center rounded-full bg-primary font-serif font-bold text-on-primary shadow-button-rest`}
      aria-label={initials ? `${displayName} profile picture, initials ${initials}` : `${displayName} profile picture`}
      role="img"
    >
      {initials}
    </span>
  );
};
