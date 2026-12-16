//! Application entry point. The iced UI arrives once the app-shell UX proposal is decided.

use yunzii_device::SUPPORTED_DEVICE_NAME;

fn banner() -> String {
    format!(
        "Yunzii configurator {} for {SUPPORTED_DEVICE_NAME} (unofficial)",
        env!("CARGO_PKG_VERSION")
    )
}

fn main() {
    println!("{}", banner());
}

#[cfg(test)]
mod tests {
    use super::banner;

    #[test]
    fn banner_names_the_device_and_version() {
        let text = banner();
        assert!(text.contains("Yunzii B75 Pro"));
        assert!(text.contains(env!("CARGO_PKG_VERSION")));
    }
}
