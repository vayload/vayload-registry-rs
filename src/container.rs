pub struct Container {}

impl Container {
    pub fn new() -> Self {
        Container {}
    }
}

impl Default for Container {
    fn default() -> Self {
        Self::new()
    }
}
