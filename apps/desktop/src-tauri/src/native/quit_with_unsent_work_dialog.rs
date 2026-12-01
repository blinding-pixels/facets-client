pub(crate) async fn confirm_quit_with_unsent_work() -> bool {
    const QUIT: &str = "Quit";
    rfd::AsyncMessageDialog::new()
        .set_level(rfd::MessageLevel::Warning)
        .set_title("You have changes that haven't been sent yet.")
        .set_description("They'll send next time you open Facets.")
        .set_buttons(rfd::MessageButtons::OkCancelCustom(
            QUIT.to_string(),
            "Stay".to_string(),
        ))
        .show()
        .await
        == rfd::MessageDialogResult::Custom(QUIT.to_string())
}
