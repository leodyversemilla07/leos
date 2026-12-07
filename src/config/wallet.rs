use laravel::config::Section;

#[derive(Clone, Section)]
pub struct WalletConfig {
    #[env("LEOS_API_URL", default = "http://127.0.0.1:8080")]
    pub(crate) api_url: String,
    #[env("LEOS_DEV_MODE", default = false)]
    pub(crate) dev_mode: bool,
    #[env("LEOS_OTP_TTL_SECONDS", default = 300)]
    pub(crate) otp_ttl_seconds: u64,
    #[env("LEOS_SESSION_TTL_SECONDS", default = 900)]
    pub(crate) session_ttl_seconds: u64,
    #[env("LEOS_REFRESH_TTL_SECONDS", default = 2_592_000)]
    pub(crate) refresh_ttl_seconds: u64,
    #[env("LEOS_PARTNER_KEY")]
    pub(crate) partner_key: Option<String>,
}
