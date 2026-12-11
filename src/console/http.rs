//! Small, bounded HTTPS exchanges for Console. No helper ever logs a URL,
//! header, request body, or response body.

use std::time::Duration;

pub(crate) struct Response {
    pub(crate) status: u16,
    pub(crate) body: Vec<u8>,
}

pub(crate) fn get(
    url: &str,
    headers: &[(&str, &str)],
    timeout: Duration,
    max_response: usize,
) -> Result<Response, String> {
    let agent = agent(url, timeout);
    let mut request = agent
        .get(url)
        .header("Accept", "application/json")
        .header("User-Agent", user_agent());
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    finish(url, request.call(), max_response)
}

pub(crate) fn post_json(
    url: &str,
    body: &[u8],
    headers: &[(&str, &str)],
    timeout: Duration,
    max_response: usize,
) -> Result<Response, String> {
    let agent = agent(url, timeout);
    let mut request = agent
        .post(url)
        .header("Accept", "application/json")
        .header("Content-Type", "application/json")
        .header("User-Agent", user_agent());
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    finish(url, request.send(body), max_response)
}

fn agent(url: &str, timeout: Duration) -> ureq::Agent {
    crate::net::agent(url, |config| {
        config
            .https_only(true)
            // In particular, device and token POSTs must never replay their
            // payload at a redirect target. Authenticated requests also keep
            // their bearer token on this one origin.
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_global(Some(timeout))
    })
}

fn finish(
    url: &str,
    response: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
    max_response: usize,
) -> Result<Response, String> {
    let mut response = response.map_err(|error| crate::net::unreachable(url, &error))?;
    let status = response.status().as_u16();
    let body = response
        .body_mut()
        .with_config()
        .limit(max_response as u64)
        .read_to_vec()
        .map_err(|error| match error {
            ureq::Error::BodyExceedsLimit(_) => {
                format!(
                    "{} sent a response that is too large",
                    crate::net::host(url)
                )
            }
            error => crate::net::unreachable(url, &error),
        })?;
    Ok(Response { status, body })
}

fn user_agent() -> String {
    format!("hex/{}", crate::VERSION)
}
