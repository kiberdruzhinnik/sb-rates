pub mod calculator;
pub mod commands;
pub mod errors;
pub mod models;
pub mod rates;

pub fn run() {
    let http_client = rates::build_http_client()
        .expect("could not configure the StatusBank exchange rate client");
    tauri::Builder::default()
        .manage(commands::AppState::new(http_client))
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(
            tauri_plugin_opener::Builder::new()
                .open_js_links_on_click(false)
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            commands::fetch_exchange_rates,
            commands::calculate_topup,
            commands::load_saved_state,
            commands::save_state,
            commands::open_official_rates_page
        ])
        .run(tauri::generate_context!())
        .expect("error while running StatusBank Top-Up Calculator");
}
