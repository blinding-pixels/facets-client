#[derive(Debug, Clone, Default)]
pub struct MemberPresentation {
    pub name: Option<String>,
    pub email: Option<String>,
    pub picture_jpeg: Option<Vec<u8>>,
}

impl MemberPresentation {
    pub fn display_name(&self) -> String {
        self.name
            .clone()
            .unwrap_or_else(|| "Space member".to_string())
    }
}
