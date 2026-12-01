pub fn email_claim_handle_for_address(email: &str) -> String {
    format!("email:{}", email.trim().to_ascii_lowercase())
}
