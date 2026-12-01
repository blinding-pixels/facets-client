pub(crate) trait RuntimeIdentityAssertionAccess {
    fn countersigned_identity_assertion_bytes_for_runtime(
        &self,
        account_subject: &str,
    ) -> Result<
        Vec<u8>,
        crate::RuntimeIdentityAssertionPublicationError<facets_sync::RelayClientError>,
    >;
    fn fetch_published_countersigned_identity_assertion_with_transport<T>(
        &self,
        transport: &mut T,
        account_subject: &str,
    ) -> Result<Vec<u8>, crate::RuntimeIdentityAssertionPublicationError<T::Error>>
    where
        T: crate::IdentityAssertionPublicationTransport + ?Sized;
}
