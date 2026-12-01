import { createContext, useContext } from "react";
import type { BackgroundStatusDto } from "./types";

export const LocalReminderStatesContext = createContext<BackgroundStatusDto["reminderStates"] | null>(null);

export const useLocalReminderStates = (): BackgroundStatusDto["reminderStates"] | null =>
  useContext(LocalReminderStatesContext);
