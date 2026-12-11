import {
  FACETS_ACCOUNT_COMMANDS,
  type AccountBootstrapStatusDto,
  type AccountStatusDto,
  type LockedAccountBootstrapStatusDto
} from "@facets/contracts";
import type { FacetsIpcTransport } from "../ipc";
import type { BackendCommandDto } from "../runtime";
import type { FacetsAccountAdapter } from "./types";

export const createFacetsAccountAdapter = (
  ipc: FacetsIpcTransport
): FacetsAccountAdapter => ({
  queryDevices: () => ipc.send(FACETS_ACCOUNT_COMMANDS.queryDevices, { request: {} }),
  queryStorage: () => ipc.send(FACETS_ACCOUNT_COMMANDS.queryStorage, { request: {} }),
  addDevice: () => ipc.send(FACETS_ACCOUNT_COMMANDS.addDevice, undefined),
  openBilling: (request) => ipc.send(FACETS_ACCOUNT_COMMANDS.openBilling, { request }),
  removeDevice: (request) =>
    ipc.send(FACETS_ACCOUNT_COMMANDS.removeDevice, { request }),
  queryStatus: async () =>
    requireFullStatus(
      await ipc.send(FACETS_ACCOUNT_COMMANDS.queryStatus, undefined)
    ),
  queryLockedStatus: async () =>
    requireLockedStatus(
      await ipc.send(FACETS_ACCOUNT_COMMANDS.queryStatus, undefined)
    ),
  querySettings: (request) =>
    ipc.send(FACETS_ACCOUNT_COMMANDS.querySettings, { request }),
  setSetting: (request) =>
    ipc.send(FACETS_ACCOUNT_COMMANDS.setSetting, { request }),
  deleteAccount: (request) =>
    ipc.send(FACETS_ACCOUNT_COMMANDS.deleteAccount, { request }),
  beginBootstrap: (request) =>
    ipc.send(FACETS_ACCOUNT_COMMANDS.beginBootstrap, { request }),
  createUnlockKey: () =>
    invokeCommand(ipc, FACETS_ACCOUNT_COMMANDS.createUnlockKey),
  revealRecoveryPhrase: () =>
    ipc.send(FACETS_ACCOUNT_COMMANDS.revealRecoveryPhrase, undefined),
  beginManualVerificationForMember: (request) =>
    ipc.send(FACETS_ACCOUNT_COMMANDS.beginManualVerificationForMember, {
      request
    }),
  confirmManualVerification: (request) =>
    ipc.send(FACETS_ACCOUNT_COMMANDS.confirmManualVerification, { request }),
  finishFirstRunStep: (request) =>
    ipc.send(FACETS_ACCOUNT_COMMANDS.finishFirstRunStep, { request }),
  saveProfileIntent: (request) =>
    ipc.send(FACETS_ACCOUNT_COMMANDS.saveProfileIntent, {
      request
    }),
  beginProfileAvatarEdit: () =>
    ipc.send(FACETS_ACCOUNT_COMMANDS.beginProfileAvatarEdit, undefined),
  beginProfileAvatarRecrop: () =>
    ipc.send(FACETS_ACCOUNT_COMMANDS.beginProfileAvatarRecrop, undefined),
  commitProfileAvatar: (request) =>
    ipc.send(FACETS_ACCOUNT_COMMANDS.commitProfileAvatar, { request }),
  cancelProfileAvatarEdit: (request) =>
    ipc.send(FACETS_ACCOUNT_COMMANDS.cancelProfileAvatarEdit, { request }),
  removeProfileAvatar: () =>
    ipc.send(FACETS_ACCOUNT_COMMANDS.removeProfileAvatar, undefined),
  updateProfileName: (request) =>
    ipc.send(FACETS_ACCOUNT_COMMANDS.updateProfileName, { request }),
  openSyncLink: (request) =>
    ipc.send(FACETS_ACCOUNT_COMMANDS.openSyncLink, {
      request
    }),
  pollSyncLinkOutcome: (request) =>
    ipc.send(FACETS_ACCOUNT_COMMANDS.pollSyncLinkOutcome, {
      request
    })
});

const requireFullStatus = (
  status: AccountStatusDto
): AccountBootstrapStatusDto => {
  if (status.scope !== "full") {
    throw new Error("Full account status is unavailable while Facets is locked.");
  }
  return status;
};

const requireLockedStatus = (
  status: AccountStatusDto
): LockedAccountBootstrapStatusDto => {
  if (status.scope !== "locked-bootstrap") {
    throw new Error("Locked account bootstrap status is unavailable.");
  }
  return status;
};

const invokeCommand = (
  ipc: FacetsIpcTransport,
  command:
    | typeof FACETS_ACCOUNT_COMMANDS.beginBootstrap
    | typeof FACETS_ACCOUNT_COMMANDS.createUnlockKey
): Promise<BackendCommandDto> =>
  ipc.send(command, undefined);
