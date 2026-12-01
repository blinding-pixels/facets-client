use facets_runtime::FacetsRuntime;

use crate::{error_from_runtime_store, OpaqueStoreErrorDto};

use super::dto::*;

pub fn query_home_read_model(
    runtime: &FacetsRuntime,
    _request: QueryHomeReadModelRequestDto,
) -> Result<QueryHomeReadModelResponseDto, OpaqueStoreErrorDto> {
    let home = runtime
        .load_home_read()
        .map_err(|error| error_from_runtime_store(runtime, error))?;
    super::conversions::query_home_read_model_response(home)
}
