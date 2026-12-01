use facets_runtime::FacetsRuntime;
use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct QueryAccountDevicesRequestDto {}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct AccountDeviceDto {
    pub device_id: String,
    pub name: String,
    pub this_device: bool,
    pub handing_over: bool,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct AccountDevicesDto {
    pub available: bool,
    pub devices: Vec<AccountDeviceDto>,
    pub devices_allowed: u32,
    pub over_device_limit: bool,
}

pub fn ipc_query_account_devices(
    runtime: &FacetsRuntime,
    _request: QueryAccountDevicesRequestDto,
) -> AccountDevicesDto {
    let unavailable = || AccountDevicesDto {
        available: false,
        devices: Vec::new(),
        devices_allowed: u32::try_from(facets_runtime::FREE_ACCOUNT_DEVICES).unwrap_or(u32::MAX),
        over_device_limit: false,
    };
    if !matches!(runtime.account().query_device_retirement(), Ok(None)) {
        return unavailable();
    }
    let Ok(allowance) = runtime.account().account_billing_allowance() else {
        return unavailable();
    };
    let devices_allowed = u32::try_from(allowance.devices_allowed).unwrap_or(u32::MAX);
    let Ok((binding, list)) = runtime.account().account_device_list() else {
        return unavailable();
    };
    let mut devices: Vec<AccountDeviceDto> = list
        .active_devices()
        .map(|entry| AccountDeviceDto {
            this_device: entry.device_id == binding.device_id,
            device_id: entry.device_id.clone(),
            name: entry.name.clone(),
            handing_over: entry.state == facets_runtime::AccountDeviceState::HandingOver,
        })
        .collect();
    devices.sort_by(|left, right| {
        right
            .this_device
            .cmp(&left.this_device)
            .then_with(|| left.name.cmp(&right.name))
            .then_with(|| left.device_id.cmp(&right.device_id))
    });
    AccountDevicesDto {
        available: true,
        devices,
        devices_allowed,
        over_device_limit: list.past_allowance(allowance.devices_allowed),
    }
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum AccountDeviceRefusalDto {
    DeviceLimitReached,
    CodeInvalid,
    CodeExpired,
    CodeUsed,
    Cancelled,
    OtherAccount,
    MessageRefused,
    Locked,
    ConnectionRequired,
    NotOneOfYourDevices,
    ThisDevice,
    RemovalPending,
    Unavailable,
}

impl From<facets_runtime::RuntimeDeviceLinkFailure> for AccountDeviceRefusalDto {
    fn from(failure: facets_runtime::RuntimeDeviceLinkFailure) -> Self {
        use facets_runtime::RuntimeDeviceLinkFailure as Failure;
        match failure {
            Failure::DeviceLimitReached => Self::DeviceLimitReached,
            Failure::CodeInvalid => Self::CodeInvalid,
            Failure::CodeExpired => Self::CodeExpired,
            Failure::CodeUsed => Self::CodeUsed,
            Failure::Cancelled => Self::Cancelled,
            Failure::OtherAccount => Self::OtherAccount,
            Failure::MessageRefused => Self::MessageRefused,
            Failure::LocalUnlockRequired => Self::Locked,
            Failure::Offline => Self::ConnectionRequired,
            Failure::RemovalPending => Self::RemovalPending,
            Failure::NotOneOfYourDevices => Self::NotOneOfYourDevices,
            Failure::ThisDevice => Self::ThisDevice,
            Failure::Unavailable(_) => Self::Unavailable,
        }
    }
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct RemoveAccountDeviceRequestDto {
    pub device_id: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct AccountDeviceMutationResultDto {
    pub status: crate::BackendCommandStatusDto,
    pub refusal: Option<AccountDeviceRefusalDto>,
}

impl AccountDeviceMutationResultDto {
    pub fn from_command(command: &crate::BackendCommandDto) -> Self {
        if command.status == crate::BackendCommandStatusDto::Applied {
            return Self::of(Ok(()));
        }
        Self {
            status: command.status.clone(),
            refusal: Some(
                command
                    .unavailable_reason
                    .as_deref()
                    .and_then(facets_runtime::RuntimeDeviceLinkFailure::from_reason)
                    .map_or(AccountDeviceRefusalDto::Unavailable, Into::into),
            ),
        }
    }

    pub fn of(result: Result<(), facets_runtime::RuntimeDeviceLinkFailure>) -> Self {
        match result {
            Ok(()) => Self {
                status: crate::BackendCommandStatusDto::Applied,
                refusal: None,
            },
            Err(failure) => Self {
                status: crate::BackendCommandStatusDto::Unavailable,
                refusal: Some(failure.into()),
            },
        }
    }
}

pub async fn ipc_remove_account_device(
    runtime: &FacetsRuntime,
    request: RemoveAccountDeviceRequestDto,
) -> AccountDeviceMutationResultDto {
    if runtime.refuse_membership_change_while_offline().is_err() {
        return AccountDeviceMutationResultDto::of(Err(
            facets_runtime::RuntimeDeviceLinkFailure::Offline,
        ));
    }
    let removal = runtime.account();
    let removal = removal.remove_device(&request.device_id);
    AccountDeviceMutationResultDto::of(if tokio::runtime::Handle::try_current().is_ok() {
        removal.await
    } else {
        match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(own_runtime) => own_runtime.block_on(removal),
            Err(error) => Err(facets_runtime::RuntimeDeviceLinkFailure::Unavailable(
                facets_runtime::IoFailureSite::IpcDeviceRemovalRuntimeBuild.class(error.kind()),
            )),
        }
    })
}
