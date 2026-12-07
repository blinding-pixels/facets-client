import { createContext, useContext } from "react";
import type { CaptureAssigneeMemberDto } from "@facets/contracts";

type UseSpaceMembers = (spaceId: string) => readonly CaptureAssigneeMemberDto[];

const NO_MEMBERS: readonly CaptureAssigneeMemberDto[] = [];

const useNoMembers: UseSpaceMembers = () => NO_MEMBERS;

export const SpaceMembersSource = createContext<UseSpaceMembers>(useNoMembers);

export const useMembersOfSpace = (spaceId: string): readonly CaptureAssigneeMemberDto[] =>
  useContext(SpaceMembersSource)(spaceId);
