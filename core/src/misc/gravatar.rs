use crate::LOG_TARGET;
use md5::Digest;

const API_BASE_URL: &str = "https://www.gravatar.com/avatar/";

/// Get the Gravatar URL of an email address. Gravatar hashes are always
/// computed from the lower-case address.
///
/// See <https://docs.gravatar.com/rest/hash/>.
fn gravatar_url(to_email: &str) -> String {
	let mail_hash: Digest = md5::compute(to_email.to_lowercase());

	format!("{API_BASE_URL}{mail_hash:x}")
}

pub async fn check_gravatar(to_email: &str) -> Option<String> {
	let client = reqwest::Client::new();

	let url = gravatar_url(to_email);

	tracing::debug!(
		target: LOG_TARGET,
		email=to_email,
		url=url,
		"Request Gravatar API"
	);

	let response = client
		.get(&url)
		// This option is necessary to return a NotFound exception instead of the default gravatar
		// image if none for the given email is found.
		.query(&[("d", "404")])
		.send()
		.await;

	tracing::debug!(
		target: LOG_TARGET,
		"[email={}] Gravatar response: {:?}",
		to_email,
		response
	);

	let response = match response {
		Ok(response) => response,
		Err(_) => return None,
	};

	match response.status() {
		reqwest::StatusCode::OK => Some(url),
		_ => None,
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn gravatar_url_ignores_case() {
		let expected = "https://www.gravatar.com/avatar/0bc83cb571cd1c50ba6f3e8a78ef1346";

		assert_eq!(gravatar_url("myemailaddress@example.com"), expected);
		assert_eq!(gravatar_url("MyEmailAddress@example.com"), expected);
		assert_eq!(gravatar_url("MyEmailAddress@Example.COM"), expected);
	}
}
