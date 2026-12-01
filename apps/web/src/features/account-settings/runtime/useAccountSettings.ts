import { useMutation, useQuery } from "@tanstack/react-query";
import type {
  AccountDeletionConfirmationDto,
  AccountSettingKeyDto,
  AccountSettingValueDto,
  AccountSettingsDto,
  DeleteAccountResponseDto,
  SetAccountSettingResponseDto,
} from "@facets/contracts";
import { usePlatform } from "../../../platform/context";
import { createClientMutationId } from "../../../platform/runtime/clientMutationIds";
import { accountSettingsQueryKeys } from "./accountSettingsQueryKeys";
import { accountDeletionRefusalCopy } from "./accountSettingsCopy";
import { deviceTimeZone } from "../../../domains/date-time";

export interface AccountSettingChange {
  setting: AccountSettingKeyDto;
  value: AccountSettingValueDto | null;
}

export const useAccountSettings = () => {
  const { accountAdapter: account } = usePlatform();
  const timeZone = deviceTimeZone();
  return useQuery<AccountSettingsDto>({
    queryKey: accountSettingsQueryKeys.snapshot(timeZone),
    queryFn: () => account.querySettings({ deviceTimeZone: timeZone }),
  });
};

export const useSetAccountSetting = () => {
  const { accountAdapter: account } = usePlatform();
  return useMutation<SetAccountSettingResponseDto, Error, AccountSettingChange>({
    mutationFn: ({ setting, value }) => account.setSetting({
      setting,
      value,
      clientMutationId: createClientMutationId("account-setting"),
    }),
  });
};

export const useOpenAccountBilling = () => {
  const { accountAdapter: account } = usePlatform();
  return useMutation({
    mutationFn: () => account.openBilling({ page: "manage-all" }),
  });
};

export const useDeleteAccount = () => {
  const { accountAdapter: account } = usePlatform();
  return useMutation<DeleteAccountResponseDto, Error, AccountDeletionConfirmationDto>({
    mutationFn: async (confirmWith) => {
      const response = await account.deleteAccount({
        clientMutationId: createClientMutationId("account-delete"),
        confirmWith,
      });
      if (response.status === "applied" || response.status === "replayed") {
        return response;
      }
      throw new Error(accountDeletionRefusalCopy(response));
    },
  });
};
