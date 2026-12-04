use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryProvenance {
    pub origin: String,
    pub author: String,
    pub edition: String,
    pub license: String,
    pub imported_at_ms: i64,
    pub distribution_permission: String,
    pub jurisdiction_note: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryCollectionView {
    pub id: String,
    pub slug: String,
    pub title: String,
    pub kind: String,
    pub description: String,
    pub target_games_goal: i64,
    pub actual_games_count: usize,
    pub player_slug: Option<String>,
    pub themes: Vec<String>,
    pub provenance: LibraryProvenance,
    pub is_favorite: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryAuthorView {
    pub slug: String,
    pub name: String,
    pub role: String,
    pub bio: String,
    pub provenance: LibraryProvenance,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryPlayerView {
    pub slug: String,
    pub full_name: String,
    pub era: String,
    pub nationality: String,
    pub peak_title: String,
    pub world_champion_years: String,
    pub style_summary: String,
    pub target_games_goal: i64,
    pub available_games_count: usize,
    pub priority_rank: i64,
    pub provenance: LibraryProvenance,
    pub is_favorite: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryTournamentView {
    pub slug: String,
    pub name: String,
    pub location: String,
    pub year: String,
    pub format: String,
    pub historical_context: String,
    pub games_count: usize,
    pub provenance: LibraryProvenance,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryReferenceBookView {
    pub slug: String,
    pub title: String,
    pub author_name: String,
    pub translator_or_editor: String,
    pub first_published_year: String,
    pub edition: String,
    pub isbn_or_ref: String,
    pub open_source_url: String,
    pub copyright_status: String,
    pub themes: Vec<String>,
    pub pedagogical_summary: String,
    pub cross_academy_domains: Vec<String>,
    pub provenance: LibraryProvenance,
    pub is_favorite: bool,
    pub progress_status: String,
    pub personal_notes: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryGameCriticalMoment {
    pub ply: usize,
    pub move_san: String,
    pub move_uci: String,
    pub fen_before: String,
    pub title: String,
    pub explanation_original: String,
    pub acceptable_moves_uci: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryGameVariation {
    pub at_ply: usize,
    pub label: String,
    pub moves_san: String,
    pub note_original: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryCommentView {
    pub id: i64,
    pub item_kind: String,
    pub item_id: String,
    pub ply: i64,
    pub author_label: String,
    pub is_user_comment: bool,
    pub body: String,
    pub variation_san: String,
    pub created_at_ms: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryCrossRefView {
    pub from_kind: String,
    pub from_id: String,
    pub to_kind: String,
    pub to_id: String,
    pub relation_label: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryStudyProgressView {
    pub item_kind: String,
    pub item_id: String,
    pub status: String,
    pub progress_pct: f64,
    pub last_ply: i64,
    pub last_page: i64,
    pub guess_attempts: i64,
    pub guess_hits: i64,
    pub personal_notes: String,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryGameSummary {
    pub id: String,
    pub collection_id: String,
    pub title: String,
    pub white: String,
    pub black: String,
    pub white_slug: Option<String>,
    pub black_slug: Option<String>,
    pub tournament_slug: Option<String>,
    pub event: String,
    pub site: String,
    pub date_str: String,
    pub round: String,
    pub result: String,
    pub eco: String,
    pub opening_name: String,
    pub ply_count: i64,
    pub commentary_author: String,
    pub themes: Vec<String>,
    pub provenance: LibraryProvenance,
    pub editorial_status: String,
    pub is_favorite: bool,
    pub progress_pct: f64,
    pub progress_status: String,
    pub can_export_pgn: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryExerciseView {
    pub id: String,
    pub source_kind: String,
    pub source_id: String,
    pub title: String,
    pub fen: String,
    pub side_to_move: String,
    pub prompt: String,
    pub best_move_uci: String,
    pub best_move_san: String,
    pub acceptable_moves_uci: Vec<String>,
    pub explanation_original: String,
    pub themes: Vec<String>,
    pub provenance: LibraryProvenance,
    pub is_favorite: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryDiagramView {
    pub id: String,
    pub source_kind: String,
    pub source_id: String,
    pub title: String,
    pub fen: String,
    pub caption: String,
    pub themes: Vec<String>,
    pub provenance: LibraryProvenance,
    pub is_favorite: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryStudyView {
    pub id: String,
    pub collection_id: String,
    pub title: String,
    pub composer: String,
    pub year: String,
    pub publication: String,
    pub fen: String,
    pub goal: String,
    pub solution_uci: Vec<String>,
    pub solution_san: Vec<String>,
    pub commentary_original: String,
    pub themes: Vec<String>,
    pub provenance: LibraryProvenance,
    pub is_favorite: bool,
    pub progress_status: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryGameDetail {
    pub summary: LibraryGameSummary,
    pub pgn: String,
    pub initial_fen: String,
    pub moves_uci: Vec<String>,
    pub moves_san: Vec<String>,
    pub fens_by_ply: Vec<String>,
    pub historical_context: String,
    pub plans: Vec<String>,
    pub critical_moments: Vec<LibraryGameCriticalMoment>,
    pub variations: Vec<LibraryGameVariation>,
    pub comments: Vec<LibraryCommentView>,
    pub derived_exercises: Vec<LibraryExerciseView>,
    pub cross_refs: Vec<LibraryCrossRefView>,
    pub progress: LibraryStudyProgressView,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibrarySearchRequest {
    #[serde(default)]
    pub query: String,
    #[serde(default)]
    pub kind_filter: String, // "all" | "games" | "books" | "studies" | "exercises" | "diagrams" | "players" | "tournaments"
    #[serde(default)]
    pub player_slug: String,
    #[serde(default)]
    pub theme: String,
    #[serde(default)]
    pub only_favorites: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryOverview {
    pub editorial_goal_games: i64,
    pub published_historical_games: usize,
    pub collections_count: usize,
    pub players_count: usize,
    pub authors_count: usize,
    pub tournaments_count: usize,
    pub reference_books_count: usize,
    pub studies_count: usize,
    pub exercises_count: usize,
    pub diagrams_count: usize,
    pub private_pdfs_count: usize,
    pub favorites_count: usize,
    pub collections: Vec<LibraryCollectionView>,
    pub players: Vec<LibraryPlayerView>,
    pub authors: Vec<LibraryAuthorView>,
    pub tournaments: Vec<LibraryTournamentView>,
    pub reference_books: Vec<LibraryReferenceBookView>,
    pub games: Vec<LibraryGameSummary>,
    pub studies: Vec<LibraryStudyView>,
    pub exercises: Vec<LibraryExerciseView>,
    pub diagrams: Vec<LibraryDiagramView>,
    pub open_sources_policy_note: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryGuessMoveRequest {
    pub game_id: String,
    pub critical_ply: usize,
    pub played_move: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryGuessMoveResult {
    pub played_move_uci: String,
    pub played_move_san: String,
    pub verdict: String, // "master_played" | "acceptable_alternative" | "inaccurate_or_other"
    pub verdict_label: String,
    pub matched_master: bool,
    pub master_move_san: String,
    pub explanation_original: String,
    pub progress: LibraryStudyProgressView,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddLibraryCommentRequest {
    pub item_kind: String,
    pub item_id: String,
    pub ply: i64,
    pub body: String,
    #[serde(default)]
    pub variation_san: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateLibraryProgressRequest {
    pub item_kind: String,
    pub item_id: String,
    pub status: String,
    pub progress_pct: f64,
    #[serde(default)]
    pub last_ply: i64,
    #[serde(default)]
    pub last_page: i64,
    #[serde(default)]
    pub personal_notes: Option<String>,
}

// --- Biblioteca Privada de PDFs ---

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrivatePdfBookmark {
    pub page: i64,
    pub label: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrivatePdfLinkView {
    pub id: i64,
    pub pdf_id: String,
    pub page_number: i64,
    pub link_kind: String,
    pub title: String,
    pub content: String,
    pub validated: bool,
    pub created_at_ms: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrivatePdfView {
    pub id: String,
    pub title: String,
    pub author_label: String,
    pub edition: String,
    pub file_name: String,
    pub local_storage_path: String,
    pub sha256: String,
    pub size_bytes: i64,
    pub page_count: Option<i64>,
    pub is_private: bool,
    pub distribution_permission: String,
    pub current_page: i64,
    pub bookmarks: Vec<PrivatePdfBookmark>,
    pub personal_notes: String,
    pub links: Vec<PrivatePdfLinkView>,
    pub imported_at_ms: i64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPrivatePdfRequest {
    pub title: String,
    #[serde(default)]
    pub author_label: String,
    #[serde(default)]
    pub edition: String,
    pub file_name: String,
    /// Caminho local do arquivo (desktop/Android) OU bytes em base64 (drag-drop/seletor WebView)
    #[serde(default)]
    pub source_path: Option<String>,
    #[serde(default)]
    pub content_base64: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddPrivatePdfLinkRequest {
    pub pdf_id: String,
    pub page_number: i64,
    pub link_kind: String, // "pgn" | "fen" | "exercise" | "note"
    pub title: String,
    pub content: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdatePrivatePdfStateRequest {
    pub pdf_id: String,
    pub current_page: i64,
    pub bookmarks: Vec<PrivatePdfBookmark>,
    pub personal_notes: String,
}

// --- Conversor de Notação Enxadrística com Revisão Humana ---

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertChessNotationRequest {
    pub raw_input: String,
    /// "algebraic_pgn" | "descriptive_english" | "descriptive_portuguese" | "mixed_text_extract"
    pub source_notation_kind: String,
    #[serde(default)]
    pub start_fen: Option<String>,
    #[serde(default)]
    pub pdf_id: Option<String>,
    #[serde(default)]
    pub page_number: Option<i64>,
    #[serde(default)]
    pub persist: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotationConversionView {
    pub id: Option<i64>,
    pub pdf_id: Option<String>,
    pub page_number: Option<i64>,
    pub source_notation_kind: String,
    pub raw_input: String,
    pub converted_pgn: String,
    pub moves_san: Vec<String>,
    pub moves_uci: Vec<String>,
    pub resulting_fen: String,
    pub extracted_fens: Vec<String>,
    pub warnings: Vec<String>,
    pub requires_human_review: bool,
    pub human_reviewed: bool,
    pub reviewer_notes: String,
    pub pgn_preference_notice: String,
}

// --- Pipeline Editorial & Manifestos (pronto para ingestão de arquivos externos autorizados) ---

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorialManifestInput {
    pub package_id: String,
    pub title: String,
    pub version: String,
    pub origin: String,
    pub author: String,
    #[serde(default)]
    pub edition: String,
    pub license: String,
    #[serde(default)]
    pub jurisdiction_note: String,
    pub distribution_permission: String,
    /// Coleção alvo (ex.: "col-fischer" ou nova coleção)
    pub target_collection_id: String,
    #[serde(default)]
    pub commentary_author: String,
    /// Um ou vários jogos em texto PGN autorizado (ou vazio para manifesto-only)
    #[serde(default)]
    pub pgn_batch: String,
    /// Marca explícita de que os comentários NÃO são atribuídos falsamente a jogadores históricos
    #[serde(default)]
    pub contains_private_pdf: bool,
    #[serde(default)]
    pub contains_protected_book_text: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorialPackageView {
    pub package_id: String,
    pub title: String,
    pub version: String,
    pub origin: String,
    pub author: String,
    pub edition: String,
    pub license: String,
    pub jurisdiction_note: String,
    pub distribution_permission: String,
    pub content_sha256: String,
    pub items_count: i64,
    pub status: String,
    pub blocker_reason: String,
    pub manifest_json: String,
    pub created_at_ms: i64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorialBatchImportReport {
    pub package: EditorialPackageView,
    pub games_parsed: usize,
    pub games_validated: usize,
    pub games_imported: usize,
    pub games_rejected: usize,
    pub validation_messages: Vec<String>,
}
