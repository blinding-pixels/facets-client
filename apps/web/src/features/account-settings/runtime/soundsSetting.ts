import { useEffect } from "react";
import { usePlatform } from "../../../platform/context";
import { facetsSounds } from "../../../ui/sounds/facetsSounds";
import { renderSound, soundSampleRate } from "../../../ui/sounds/soundVoice";
import { useAccountSettings } from "./useAccountSettings";

export const SoundsSettingSync = () => {
  const { data } = useAccountSettings();
  const { shellAdapter } = usePlatform();
  const value = data?.status === "available" ? data.settings.find(({ setting }) => setting === "sounds")?.value : undefined;
  const on = value?.kind === "onOff" ? value.value : null;
  useEffect(() => {
    if (on === null || !facetsSounds.turn(on)) return;
    const samples = on ? Array.from(facetsSounds.notification() ?? renderSound("notification")) : null;
    void shellAdapter.saveNotificationSound?.({ samples, sampleRate: soundSampleRate });
  }, [on, shellAdapter]);
  return null;
};
