use laravel::prelude::*;
use serde_json::json;

pub fn routes(route: &mut Router) {
    route.prefix("/api").group(|route| {
        route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));
        route.fallback(async || laravel::abort(404));
    });

    super::wallet::routes(route);
}
