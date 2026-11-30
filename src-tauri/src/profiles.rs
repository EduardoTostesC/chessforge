use rusqlite::{params, OptionalExtension, Transaction, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::path::Path;

use crate::{
    online::{validate_username, Platform},
    persistence::{connect, db_error},
    AppResult,
};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerAccount {
    pub id: i64,
    pub profile_id: i64,
    pub platform: String,
    pub username: String,
    pub display_username: String,
    pub auto_sync: bool,
    pub last_synced_at_ms: Option<i64>,
    pub last_reconciled_at_ms: Option<i64>,
    pub game_count: usize,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerProfile {
    pub id: i64,
    pub display_name: String,
    pub is_primary: bool,
    pub accounts: Vec<PlayerAccount>,
    pub personal_game_count: usize,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileInput {
    pub id: Option<i64>,
    pub display_name: String,
    #[serde(default)]
    pub is_primary: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountInput {
    pub id: Option<i64>,
    pub profile_id: i64,
    pub platform: Platform,
    pub username: String,
    #[serde(default = "default_true")]
    pub auto_sync: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum GameOwnership {
    Personal,
    Reference,
    Opponent,
}

impl GameOwnership {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Personal => "personal",
            Self::Reference => "reference",
            Self::Opponent => "opponent",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PlayerColor {
    White,
    Black,
}

impl PlayerColor {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::White => "white",
            Self::Black => "black",
        }
    }
}

pub fn detect_player_color(white: &str, black: &str, username: &str) -> Option<PlayerColor> {
    let target = username.trim();
    if target.is_empty() {
        return None;
    }
    if white.trim().eq_ignore_ascii_case(target) {
        Some(PlayerColor::White)
    } else if black.trim().eq_ignore_ascii_case(target) {
        Some(PlayerColor::Black)
    } else {
        None
    }
}

#[derive(Clone, Debug)]
pub(crate) struct LinkedAccountMatch {
    pub account_id: i64,
    pub profile_id: i64,
}

pub(crate) fn find_account_by_platform_username(
    tx: &Transaction<'_>,
    platform: &str,
    username: &str,
) -> AppResult<Option<LinkedAccountMatch>> {
    let normalized = username.trim().to_ascii_lowercase();
    tx.query_row(
        "SELECT id, profile_id FROM player_accounts WHERE platform = ?1 AND username = ?2",
        params![platform, normalized],
        |row| {
            Ok(LinkedAccountMatch {
                account_id: row.get(0)?,
                profile_id: row.get(1)?,
            })
        },
    )
    .optional()
    .map_err(db_error)
}

pub(crate) fn match_local_pgn_owner(
    tx: &Transaction<'_>,
    white: &str,
    black: &str,
) -> AppResult<Option<(i64, PlayerColor)>> {
    let mut stmt = tx
        .prepare(
            "SELECT pa.profile_id, pa.username
             FROM player_accounts pa
             JOIN player_profiles pp ON pp.id = pa.profile_id
             ORDER BY pp.is_primary DESC, pa.id ASC",
        )
        .map_err(db_error)?;
    let rows = stmt
        .query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(db_error)?;
    for row in rows {
        let (profile_id, uname) = row.map_err(db_error)?;
        if let Some(color) = detect_player_color(white, black, &uname) {
            return Ok(Some((profile_id, color)));
        }
    }
    Ok(None)
}

/// Reconcilia propriedade (`personal` / `reference` / `opponent`), `profile_id`, `account_id`
/// e `player_color` nas partidas existentes sempre que contas vinculadas são criadas, editadas ou removidas.
pub(crate) fn reconcile_account_ownership(tx: &Transaction<'_>) -> AppResult<()> {
    // 1. Carrega todas as contas vinculadas (priorizando perfil principal).
    let accounts: Vec<(i64, i64, String, String)> = {
        let mut stmt = tx
            .prepare(
                "SELECT pa.id, pa.profile_id, pa.platform, pa.username
                 FROM player_accounts pa
                 JOIN player_profiles pp ON pp.id = pa.profile_id
                 ORDER BY pp.is_primary DESC, pa.id ASC",
            )
            .map_err(db_error)?;
        let iter = stmt
            .query_map([], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
            })
            .map_err(db_error)?;
        iter.collect::<Result<Vec<_>, _>>().map_err(db_error)?
    };

    // 2. Atualiza game_sources.account_id e player_color conforme contas vinculadas.
    let sources: Vec<(String, String, i64, String, String)> = {
        let mut stmt = tx
            .prepare(
                "SELECT gs.platform, gs.external_id, gs.game_id, g.white, g.black
                 FROM game_sources gs
                 JOIN games g ON g.id = gs.game_id",
            )
            .map_err(db_error)?;
        let iter = stmt
            .query_map([], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            })
            .map_err(db_error)?;
        iter.collect::<Result<Vec<_>, _>>().map_err(db_error)?
    };

    let mut update_source = tx
        .prepare(
            "UPDATE game_sources SET account_id = ?1, player_color = ?2
             WHERE platform = ?3 AND external_id = ?4",
        )
        .map_err(db_error)?;
    let mut update_game = tx
        .prepare(
            "UPDATE games SET ownership = ?1, profile_id = ?2, player_color = ?3
             WHERE id = ?4",
        )
        .map_err(db_error)?;

    let mut matched_games = std::collections::HashSet::new();
    for (platform, external_id, game_id, white, black) in sources {
        let found = accounts.iter().find_map(|(acc_id, prof_id, plat, uname)| {
            if plat != &platform {
                return None;
            }
            detect_player_color(&white, &black, uname).map(|color| (*acc_id, *prof_id, color))
        });
        if let Some((acc_id, prof_id, color)) = found {
            update_source
                .execute(params![acc_id, color.as_str(), platform, external_id])
                .map_err(db_error)?;
            update_game
                .execute(params!["personal", prof_id, color.as_str(), game_id])
                .map_err(db_error)?;
            matched_games.insert(game_id);
        } else {
            update_source
                .execute(params![
                    Option::<i64>::None,
                    Option::<&str>::None,
                    platform,
                    external_id
                ])
                .map_err(db_error)?;
        }
    }

    // 3. Reavalia partidas marcadas como `personal` cujo vínculo deixou de existir.
    let personal_games: Vec<(i64, String, String, bool)> = {
        let mut stmt = tx
            .prepare(
                "SELECT g.id, g.white, g.black,
                 EXISTS (SELECT 1 FROM game_sources gs WHERE gs.game_id = g.id)
                 FROM games g",
            )
            .map_err(db_error)?;
        let iter = stmt
            .query_map([], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
            })
            .map_err(db_error)?;
        iter.collect::<Result<Vec<_>, _>>().map_err(db_error)?
    };

    for (game_id, white, black, has_remote_source) in personal_games {
        if matched_games.contains(&game_id) {
            continue;
        }
        if !has_remote_source {
            // Para PGN local sem vínculo remoto, tenta casar com contas vinculadas se ainda não for pessoal.
            if let Some((prof_id, color)) = accounts.iter().find_map(|(_, prof_id, _, uname)| {
                detect_player_color(&white, &black, uname).map(|c| (*prof_id, c))
            }) {
                update_game
                    .execute(params!["personal", prof_id, color.as_str(), game_id])
                    .map_err(db_error)?;
            }
        } else {
            // Partida remota cujo jogador não corresponde a nenhuma conta vinculada vira 'opponent' se era 'personal'.
            tx.execute(
                "UPDATE games
                 SET ownership = 'opponent', profile_id = NULL, player_color = NULL
                 WHERE id = ?1 AND ownership = 'personal'",
                [game_id],
            )
            .map_err(db_error)?;
        }
    }

    Ok(())
}

pub fn list_profiles(path: &Path) -> AppResult<Vec<PlayerProfile>> {
    let mut db = connect(path)?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Deferred)
        .map_err(db_error)?;
    let mut profiles: Vec<PlayerProfile> = {
        let mut stmt = tx
            .prepare(
                "SELECT p.id, p.display_name, p.is_primary,
                 (SELECT count(*) FROM games g WHERE g.profile_id = p.id AND g.ownership = 'personal')
                 FROM player_profiles p
                 ORDER BY p.is_primary DESC, p.id ASC",
            )
            .map_err(db_error)?;
        let rows = stmt
            .query_map([], |row| {
                Ok(PlayerProfile {
                    id: row.get(0)?,
                    display_name: row.get(1)?,
                    is_primary: row.get::<_, i64>(2)? != 0,
                    accounts: Vec::new(),
                    personal_game_count: row.get::<_, i64>(3)?.max(0) as usize,
                })
            })
            .map_err(db_error)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(db_error)?
    };

    let accounts: Vec<PlayerAccount> = {
        let mut stmt = tx
            .prepare(
                "SELECT a.id, a.profile_id, a.platform, a.username, a.display_username,
                 a.auto_sync, a.last_synced_at_ms, a.last_reconciled_at_ms,
                 (SELECT count(DISTINCT gs.game_id) FROM game_sources gs WHERE gs.account_id = a.id)
                 FROM player_accounts a
                 ORDER BY a.platform ASC, a.username ASC",
            )
            .map_err(db_error)?;
        let rows = stmt
            .query_map([], |row| {
                Ok(PlayerAccount {
                    id: row.get(0)?,
                    profile_id: row.get(1)?,
                    platform: row.get(2)?,
                    username: row.get(3)?,
                    display_username: row.get(4)?,
                    auto_sync: row.get::<_, i64>(5)? != 0,
                    last_synced_at_ms: row.get(6)?,
                    last_reconciled_at_ms: row.get(7)?,
                    game_count: row.get::<_, i64>(8)?.max(0) as usize,
                })
            })
            .map_err(db_error)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(db_error)?
    };

    for account in accounts {
        if let Some(profile) = profiles.iter_mut().find(|p| p.id == account.profile_id) {
            profile.accounts.push(account);
        }
    }
    Ok(profiles)
}

pub fn save_profile(path: &Path, input: ProfileInput) -> AppResult<PlayerProfile> {
    let display_name = input.display_name.trim();
    if display_name.is_empty()
        || display_name.len() > 80
        || display_name.chars().any(char::is_control)
    {
        return Err("Informe um nome válido para o perfil (1 a 80 caracteres).".into());
    }
    let mut db = connect(path)?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;

    let existing_count: i64 = tx
        .query_row("SELECT count(*) FROM player_profiles", [], |row| row.get(0))
        .map_err(db_error)?;
    let make_primary = input.is_primary || existing_count == 0;
    if make_primary {
        tx.execute("UPDATE player_profiles SET is_primary = 0", [])
            .map_err(db_error)?;
    }

    let id = if let Some(id) = input.id {
        let updated = tx
            .execute(
                "UPDATE player_profiles
                 SET display_name = ?1, is_primary = ?2, updated_at = CURRENT_TIMESTAMP
                 WHERE id = ?3",
                params![display_name, i64::from(make_primary), id],
            )
            .map_err(db_error)?;
        if updated == 0 {
            return Err("Perfil de jogador não encontrado.".into());
        }
        id
    } else {
        tx.execute(
            "INSERT INTO player_profiles (display_name, is_primary) VALUES (?1, ?2)",
            params![display_name, i64::from(make_primary)],
        )
        .map_err(db_error)?;
        tx.last_insert_rowid()
    };

    tx.commit().map_err(db_error)?;
    list_profiles(path)?
        .into_iter()
        .find(|profile| profile.id == id)
        .ok_or_else(|| "Falha ao recarregar o perfil salvo.".into())
}

pub fn delete_profile(path: &Path, id: i64) -> AppResult<()> {
    let mut db = connect(path)?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    let deleted = tx
        .execute("DELETE FROM player_profiles WHERE id = ?1", [id])
        .map_err(db_error)?;
    if deleted == 0 {
        return Err("Perfil de jogador não encontrado.".into());
    }
    // Se removeu o principal, promove o próximo perfil existente.
    let has_primary: i64 = tx
        .query_row(
            "SELECT count(*) FROM player_profiles WHERE is_primary = 1",
            [],
            |row| row.get(0),
        )
        .map_err(db_error)?;
    if has_primary == 0 {
        tx.execute(
            "UPDATE player_profiles SET is_primary = 1
             WHERE id = (SELECT id FROM player_profiles ORDER BY id ASC LIMIT 1)",
            [],
        )
        .map_err(db_error)?;
    }
    reconcile_account_ownership(&tx)?;
    tx.commit().map_err(db_error)
}

pub fn upsert_account(path: &Path, input: AccountInput) -> AppResult<PlayerAccount> {
    let normalized_user = validate_username(&input.username)?;
    let display_user = input.username.trim().to_owned();
    let platform = input.platform.key();

    let mut db = connect(path)?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;

    let profile_exists = tx
        .query_row(
            "SELECT 1 FROM player_profiles WHERE id = ?1",
            [input.profile_id],
            |_| Ok(()),
        )
        .optional()
        .map_err(db_error)?
        .is_some();
    if !profile_exists {
        return Err("Perfil de jogador não encontrado.".into());
    }

    let id = if let Some(id) = input.id {
        let updated = tx
            .execute(
                "UPDATE player_accounts
                 SET profile_id = ?1, platform = ?2, username = ?3, display_username = ?4, auto_sync = ?5
                 WHERE id = ?6",
                params![
                    input.profile_id,
                    platform,
                    normalized_user,
                    display_user,
                    i64::from(input.auto_sync),
                    id
                ],
            )
            .map_err(|err| {
                if matches!(err, rusqlite::Error::SqliteFailure(_, _)) {
                    "Esta conta já está vinculada em outro registro.".into()
                } else {
                    db_error(err)
                }
            })?;
        if updated == 0 {
            return Err("Conta vinculada não encontrada.".into());
        }
        id
    } else {
        tx.execute(
            "INSERT INTO player_accounts (profile_id, platform, username, display_username, auto_sync)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(platform, username) DO UPDATE SET
                 profile_id = excluded.profile_id,
                 display_username = excluded.display_username,
                 auto_sync = excluded.auto_sync",
            params![
                input.profile_id,
                platform,
                normalized_user,
                display_user,
                i64::from(input.auto_sync),
            ],
        )
        .map_err(db_error)?;
        tx.query_row(
            "SELECT id FROM player_accounts WHERE platform = ?1 AND username = ?2",
            params![platform, normalized_user],
            |row| row.get(0),
        )
        .map_err(db_error)?
    };

    reconcile_account_ownership(&tx)?;
    tx.commit().map_err(db_error)?;

    list_profiles(path)?
        .into_iter()
        .flat_map(|profile| profile.accounts)
        .find(|account| account.id == id)
        .ok_or_else(|| "Falha ao recarregar a conta vinculada.".into())
}

pub fn delete_account(path: &Path, id: i64) -> AppResult<()> {
    let mut db = connect(path)?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    let deleted = tx
        .execute("DELETE FROM player_accounts WHERE id = ?1", [id])
        .map_err(db_error)?;
    if deleted == 0 {
        return Err("Conta vinculada não encontrada.".into());
    }
    reconcile_account_ownership(&tx)?;
    tx.commit().map_err(db_error)
}

pub fn set_game_ownership(
    path: &Path,
    game_id: i64,
    ownership: GameOwnership,
    profile_id: Option<i64>,
    player_color: Option<PlayerColor>,
) -> AppResult<()> {
    let mut db = connect(path)?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    let (eff_profile, eff_color) = match ownership {
        GameOwnership::Personal => (profile_id, player_color.map(PlayerColor::as_str)),
        GameOwnership::Reference | GameOwnership::Opponent => (None, None),
    };
    let updated = tx
        .execute(
            "UPDATE games SET ownership = ?1, profile_id = ?2, player_color = ?3 WHERE id = ?4",
            params![ownership.as_str(), eff_profile, eff_color, game_id],
        )
        .map_err(db_error)?;
    if updated == 0 {
        return Err("Partida não encontrada no catálogo.".into());
    }
    tx.commit().map_err(db_error)
}

pub(crate) fn mark_account_synced(
    path: &Path,
    account_id: i64,
    timestamp_ms: i64,
    reconciled: bool,
) -> AppResult<()> {
    let sql = if reconciled {
        "UPDATE player_accounts SET last_synced_at_ms = ?1, last_reconciled_at_ms = ?1 WHERE id = ?2"
    } else {
        "UPDATE player_accounts SET last_synced_at_ms = ?1 WHERE id = ?2"
    };
    connect(path)?
        .execute(sql, params![timestamp_ms, account_id])
        .map_err(db_error)?;
    Ok(())
}
