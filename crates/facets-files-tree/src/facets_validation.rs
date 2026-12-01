use crate::FacetsTreeError;

pub(crate) fn validate_metadata(
    display_name: &str,
    sibling_order_key: &str,
) -> Result<(), FacetsTreeError> {
    if display_name.trim().is_empty() {
        return Err(FacetsTreeError::EmptyDisplayName);
    }
    if display_name.contains('/') || display_name.contains('\\') {
        return Err(FacetsTreeError::DisplayNameContainsPathSeparator);
    }
    if sibling_order_key.trim().is_empty() {
        return Err(FacetsTreeError::EmptySiblingOrderKey);
    }
    Ok(())
}
