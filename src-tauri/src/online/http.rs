use std::time::{Duration, SystemTime, UNIX_EPOCH};

use reqwest::{
    header::RETRY_AFTER, redirect::Policy, Client, RequestBuilder, Response, StatusCode,
};

use crate::AppResult;

use super::{storage, Job};

pub(super) fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

pub(super) struct Transport {
    pub client: Client,
}

impl Transport {
    pub fn new() -> AppResult<Self> {
        let builder = Client::builder().https_only(true);
        #[cfg(target_os = "android")]
        let builder = builder.tls_backend_rustls();
        #[cfg(not(target_os = "android"))]
        let builder = builder.tls_backend_native();
        let client = builder
            .redirect(Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .read_timeout(Duration::from_secs(25))
            .user_agent(concat!(
                "ChessForge/",
                env!("CARGO_PKG_VERSION"),
                " (+https://github.com/EduardoTostesC/chessforge)"
            ))
            .build()
            .map_err(|_| "Não foi possível iniciar o cliente HTTPS.")?;
        Ok(Self { client })
    }

    pub async fn get(&self, job: &mut Job, request: RequestBuilder) -> AppResult<Response> {
        let platform = job.platform.key();
        for attempt in 0..3 {
            let blocked_until = job
                .local(move |path| storage::cooldown(&path, platform))
                .await?;
            if let Some(until) = blocked_until.filter(|until| *until > now_ms()) {
                let wait = Duration::from_millis(until.saturating_sub(now_ms()).max(0) as u64);
                let seconds = wait
                    .as_secs()
                    .saturating_add(u64::from(wait.subsec_nanos() > 0))
                    .max(1);
                job.status(format!(
                    "{} limitou as requisições. Aguarde {} s.",
                    job.platform.name(),
                    seconds
                ))?;
                if wait > Duration::from_secs(120) {
                    return Err(format!("A plataforma solicitou uma pausa prolongada. Tente novamente após {seconds} s."));
                }
                job.interrupt(tokio::time::sleep(wait)).await?;
            }
            let outgoing = request
                .try_clone()
                .ok_or("Não foi possível preparar a requisição.")?;
            match job.interrupt(outgoing.send()).await? {
                Ok(response) => match response.status() {
                    StatusCode::OK | StatusCode::NOT_MODIFIED => return Ok(response),
                    StatusCode::TOO_MANY_REQUESTS => {
                        let seconds = retry_seconds(
                            response
                                .headers()
                                .get(RETRY_AFTER)
                                .and_then(|value| value.to_str().ok()),
                            SystemTime::now(),
                        );
                        let delay_ms = seconds.saturating_mul(1_000).min(i64::MAX as u64) as i64;
                        let until = now_ms().saturating_add(delay_ms);
                        drop(response);
                        job.local(move |path| storage::block_until(&path, platform, until))
                            .await?;
                        if attempt >= 1 {
                            return Err(format!(
                                "{} limitou as requisições. Tente novamente após {seconds} s.",
                                job.platform.name()
                            ));
                        }
                        continue;
                    }
                    StatusCode::NOT_FOUND => {
                        return Err(format!(
                            "Usuário ou arquivo público indisponível em {}.",
                            job.platform.name()
                        ))
                    }
                    status if status.is_server_error() && attempt < 2 => {}
                    status => {
                        return Err(format!(
                            "{} respondeu com HTTP {}.",
                            job.platform.name(),
                            status.as_u16()
                        ))
                    }
                },
                Err(error) if attempt < 2 && (error.is_timeout() || error.is_connect()) => {}
                Err(error) => {
                    let detail = if error.is_timeout() {
                        "Tempo limite esgotado."
                    } else if error.is_connect() {
                        "Falha de conexão ou certificado TLS."
                    } else {
                        "Verifique a conexão e tente novamente."
                    };
                    return Err(format!(
                        "Não foi possível conectar a {}. {detail}",
                        job.platform.name()
                    ));
                }
            }
            let seconds = 1 << attempt;
            job.status(format!(
                "Conexão instável com {}. Nova tentativa em {seconds} s.",
                job.platform.name()
            ))?;
            job.interrupt(tokio::time::sleep(Duration::from_secs(seconds)))
                .await?;
        }
        unreachable!("as últimas respostas são tratadas sem retentativa")
    }
}

fn retry_seconds(value: Option<&str>, now: SystemTime) -> u64 {
    value
        .and_then(|value| {
            value.trim().parse::<u64>().ok().or_else(|| {
                httpdate::parse_http_date(value)
                    .ok()
                    .and_then(|date| date.duration_since(now).ok())
                    .map(|duration| {
                        duration
                            .as_secs()
                            .saturating_add(u64::from(duration.subsec_nanos() != 0))
                    })
            })
        })
        .unwrap_or(0)
        .max(60)
}

pub(super) async fn json<T: serde::de::DeserializeOwned + Send + 'static>(
    job: &mut Job,
    mut response: Response,
    limit: usize,
) -> AppResult<T> {
    if response.status() != StatusCode::OK {
        return Err("Resposta inesperada ao consultar o arquivo público.".into());
    }
    let mut body = Vec::new();
    while let Some(chunk) = job
        .interrupt(response.chunk())
        .await?
        .map_err(|_| "A resposta da plataforma foi interrompida.")?
    {
        if body.len() + chunk.len() > limit {
            return Err("A resposta excede o limite de processamento deste arquivo.".into());
        }
        body.extend_from_slice(&chunk);
    }
    crate::background(move || {
        serde_json::from_slice(&body)
            .map_err(|_| "A plataforma retornou um JSON incompatível.".into())
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_minimum_and_honors_both_retry_after_formats() {
        let now = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        assert_eq!(retry_seconds(None, now), 60);
        assert_eq!(retry_seconds(Some("10"), now), 60);
        assert_eq!(retry_seconds(Some("100"), now), 100);
        let date = httpdate::fmt_http_date(now + Duration::from_secs(91));
        assert_eq!(retry_seconds(Some(&date), now), 91);
        assert_eq!(retry_seconds(Some("yesterday"), now), 60);
    }
}
