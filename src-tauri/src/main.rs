#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod catalog;
mod engine;
mod persistence;

use std::path::PathBuf;
use tauri::{AppHandle, Manager, State};

type AppResult<T> = Result<T, String>;

async fn background<T, F>(work: F) -> AppResult<T>
where
    T: Send + 'static,
    F: FnOnce() -> AppResult<T> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|_| "Não foi possível concluir a operação local.".to_string())?
}

fn database(app: &AppHandle) -> AppResult<PathBuf> {
    let folder = app
        .path()
        .app_local_data_dir()
        .map_err(|error| format!("Pasta de dados indisponível: {error}"))?;
    Ok(folder.join("chessforge.sqlite3"))
}

#[tauri::command]
async fn load_local(app: AppHandle) -> AppResult<persistence::LocalData> {
    let path = database(&app)?;
    background(move || persistence::load(&path)).await
}

#[tauri::command]
async fn save_workspace(app: AppHandle, workspace: persistence::Workspace) -> AppResult<()> {
    let path = database(&app)?;
    background(move || persistence::save_workspace(&path, &workspace)).await
}

#[tauri::command]
async fn import_catalog_games(
    app: AppHandle,
    games: Vec<catalog::GameInput>,
) -> AppResult<catalog::ImportCounts> {
    let path = database(&app)?;
    background(move || catalog::import(&path, games)).await
}

#[tauri::command]
async fn list_catalog_games(
    app: AppHandle,
    query: catalog::GameQuery,
) -> AppResult<catalog::GamePage> {
    let path = database(&app)?;
    background(move || catalog::list(&path, query)).await
}

#[tauri::command]
async fn load_catalog_game(app: AppHandle, id: i64) -> AppResult<String> {
    let path = database(&app)?;
    background(move || catalog::game_pgn(&path, id)).await
}

#[tauri::command]
async fn save_settings(app: AppHandle, settings: persistence::Settings) -> AppResult<()> {
    let path = database(&app)?;
    background(move || {
        if let Some(engine_path) = &settings.engine_path {
            engine::check_executable(engine_path)?;
        }
        persistence::save_settings(&path, &settings)
    })
    .await
}

#[tauri::command]
async fn analyze_position(
    app: AppHandle,
    state: State<'_, engine::EngineSlot>,
    fen: String,
    options: engine::Options,
) -> AppResult<engine::Analysis> {
    let path = database(&app)?;
    let lease = state.reserve()?;
    background(move || {
        let executable = persistence::settings(&path)?
            .engine_path
            .ok_or("Selecione o executável do Stockfish em Configurações.")?;
        engine::analyze(&executable, &fen, options, lease.cancel_flag())
    })
    .await
}

#[tauri::command]
fn cancel_analysis(state: State<'_, engine::EngineSlot>) {
    state.cancel();
}

fn main() {
    tauri::Builder::default()
        .manage(engine::EngineSlot::default())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            load_local,
            save_workspace,
            import_catalog_games,
            list_catalog_games,
            load_catalog_game,
            save_settings,
            analyze_position,
            cancel_analysis
        ])
        .build(tauri::generate_context!())
        .expect("Falha ao iniciar ChessForge")
        .run(|app, event| {
            if matches!(
                event,
                tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit
            ) {
                app.state::<engine::EngineSlot>().shutdown();
            }
        });
}
