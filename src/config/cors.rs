use laravel::config;
use laravel::config::cors::{Allowed, Cors};
use laravel::time::ToSpan;

#[config::section]
fn cors(env: &config::Env) -> Cors {
    let mut paths = vec!["api/*".to_owned()];
    if env.get("LEOS_ALLOW_ANY_ORIGIN").unwrap_or(true) {
        paths.extend(["health".to_owned(), "v1/*".to_owned()]);
    }

    Cors {
        paths,
        methods: Allowed::Any,
        origins: Allowed::Any,
        origin_patterns: Vec::new(),
        headers: Allowed::Any,
        exposed_headers: Vec::new(),
        max_age: Some(0.seconds().into()),
        credentials: false,
    }
}
