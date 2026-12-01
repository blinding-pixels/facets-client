use crate::validation::required_text_is_invalid;
use crate::{validate_space_id, StoreError};

pub(crate) fn ensure_space_scope(
    expected_space_id: Option<&facets_sync::SpaceId>,
    actual_space_id: &facets_sync::SpaceId,
    invalid_error: StoreError,
) -> Result<(), StoreError> {
    if required_text_is_invalid(actual_space_id) {
        return Err(invalid_error);
    }
    if let Some(space_id) = expected_space_id {
        validate_space_id(space_id)?;
        if actual_space_id != space_id {
            return Err(invalid_error);
        }
    }

    Ok(())
}

pub(crate) fn select_single_space_scoped_match<T, F>(
    matches: Vec<T>,
    expected_space_id: Option<&facets_sync::SpaceId>,
    invalid_error: StoreError,
    space_id_of: F,
) -> Result<Option<T>, StoreError>
where
    F: Fn(&T) -> &str,
{
    if let Some(space_id) = expected_space_id {
        validate_space_id(space_id)?;
    }

    let mut matches = matches.into_iter();
    let Some(first_match) = matches.next() else {
        return Ok(None);
    };
    if matches.next().is_some() {
        return Err(invalid_error);
    }

    ensure_space_scope(
        expected_space_id,
        &facets_sync::SpaceId::from(space_id_of(&first_match)),
        invalid_error.clone(),
    )?;
    Ok(Some(first_match))
}
