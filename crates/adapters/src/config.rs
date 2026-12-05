//! Server configuration, read only from environment variables (spec rule 2.4.3).

use std::fmt;
use std::path::PathBuf;

use application::admin_emails::AdminEmails;

const PORT: &str = "PORT";
const SPA_DIR: &str = "SPA_DIR";
const DATABASE_URL: &str = "DATABASE_URL";
const OTLP_ENDPOINT: &str = "OTEL_EXPORTER_OTLP_ENDPOINT";
const TELEMETRY_FLUSH_EACH_REQUEST: &str = "TELEMETRY_FLUSH_EACH_REQUEST";
const ADMIN_EMAILS: &str = "ADMIN_EMAILS";
const CANONICAL_ORIGIN: &str = "CANONICAL_ORIGIN";
const GOOGLE_CLIENT_ID: &str = "GOOGLE_CLIENT_ID";
const GOOGLE_CLIENT_SECRET: &str = "GOOGLE_CLIENT_SECRET";
/// Cloud Run sets this on every revision; where it is set, the configuration is production's (spec rule 3.4.2).
#[cfg(feature = "fake-identity")]
const CLOUD_RUN_SERVICE: &str = "K_SERVICE";

/// A Postgres connection string. It holds the password, so its `Debug` output hides the value.
#[derive(Clone, PartialEq, Eq)]
pub struct DatabaseUrl(String);

impl DatabaseUrl {
    /// The connection string itself. Pass it only to the database driver; never log it.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for DatabaseUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DatabaseUrl(<redacted>)")
    }
}

/// The one origin the app is served from, spelled as a browser writes it in `Origin`:
/// scheme, host and any port that is not the scheme's default, in lowercase. A mutation that a page of any
/// other origin sends is refused (spec rule 3.2.6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonicalOrigin(String);

impl CanonicalOrigin {
    /// The origin, if `value` is spelled as a browser would send it. The check compares bytes, so a value
    /// spelled any other way could never match.
    pub fn parse(value: &str) -> Option<Self> {
        let host_and_port = value
            .strip_prefix("https://")
            .or_else(|| value.strip_prefix("http://"))?;
        let browser_spelling = !host_and_port.is_empty()
            && host_and_port
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || b".-:".contains(&byte));
        browser_spelling.then(|| Self(value.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The OAuth client Google issued for this app (spec rule 3.1.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoogleCredentials {
    /// Public: it travels in the browser's redirect to Google.
    pub client_id: String,
    pub client_secret: GoogleClientSecret,
}

/// The OAuth client's secret. Its `Debug` output hides the value.
#[derive(Clone, PartialEq, Eq)]
pub struct GoogleClientSecret(String);

impl GoogleClientSecret {
    pub fn new(secret: impl Into<String>) -> Self {
        Self(secret.into())
    }

    /// The secret itself. Send it only to Google's token endpoint; never log it.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for GoogleClientSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("GoogleClientSecret(<redacted>)")
    }
}

/// How telemetry leaves the process.
#[derive(Debug, PartialEq, Eq)]
pub struct TelemetryConfig {
    /// Export over OTLP. On when `OTEL_EXPORTER_OTLP_ENDPOINT` is set; the exporter reads that variable itself.
    pub export: bool,
    /// Export before each response, not in the background. A switch for debugging on Cloud Run,
    /// where background work pauses between requests (spec rule 2.7.5).
    pub flush_each_request: bool,
}

/// What the HTTP server needs to start.
#[derive(Debug, PartialEq, Eq)]
pub struct ServerConfig {
    /// TCP port to listen on. Cloud Run supplies it as `PORT`.
    pub port: u16,
    /// Directory holding the built SPA. Unset in development, where the Vite dev server serves the frontend.
    pub spa_dir: Option<PathBuf>,
    /// Where Postgres is. In production it comes from the platform's secret store.
    pub database_url: DatabaseUrl,
    pub telemetry: TelemetryConfig,
    /// Who is an admin (spec rule 1.6.3). Unset, nobody is.
    pub admin_emails: AdminEmails,
    /// Where the browser loads the app from: the deployed URL, or the Vite dev server in development.
    pub canonical_origin: CanonicalOrigin,
    /// Unset until the OAuth client exists (plan item P3.10); sign-in with Google is then unavailable.
    pub google: Option<GoogleCredentials>,
}

/// A configuration variable that is missing or malformed. Its message names the variable.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ConfigError {
    #[error("environment variable {variable} is not set")]
    Missing { variable: &'static str },
    #[error("environment variable {variable} is invalid: {reason}")]
    Invalid { variable: &'static str, reason: String },
    #[cfg(feature = "fake-identity")]
    #[error(
        "this binary was built with fake identity and refuses to run on Cloud Run, where {CLOUD_RUN_SERVICE} is set"
    )]
    FakeIdentityInProduction,
}

impl DatabaseUrl {
    /// Reads `DATABASE_URL` alone, for a command that needs the database and nothing else of the server's.
    pub fn from_env() -> Result<Self, ConfigError> {
        std::env::var(DATABASE_URL)
            .ok()
            .map(Self)
            .ok_or(ConfigError::Missing { variable: DATABASE_URL })
    }
}

impl ServerConfig {
    /// Reads the configuration from the process environment.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|variable| std::env::var(variable).ok())
    }

    /// Reads the configuration through `lookup`, which returns a variable's value if it is set.
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        #[cfg(feature = "fake-identity")]
        if lookup(CLOUD_RUN_SERVICE).is_some() {
            return Err(ConfigError::FakeIdentityInProduction);
        }
        let port = lookup(PORT)
            .ok_or(ConfigError::Missing { variable: PORT })?
            .parse()
            .map_err(|error: std::num::ParseIntError| ConfigError::Invalid {
                variable: PORT,
                reason: error.to_string(),
            })?;
        let spa_dir = lookup(SPA_DIR).map(PathBuf::from);
        let database_url = lookup(DATABASE_URL)
            .map(DatabaseUrl)
            .ok_or(ConfigError::Missing { variable: DATABASE_URL })?;
        let canonical_origin = lookup(CANONICAL_ORIGIN).ok_or(ConfigError::Missing {
            variable: CANONICAL_ORIGIN,
        })?;
        let canonical_origin = CanonicalOrigin::parse(&canonical_origin).ok_or(ConfigError::Invalid {
            variable: CANONICAL_ORIGIN,
            reason: "expected the scheme, host and port only, in lowercase, such as `https://example.com`".into(),
        })?;
        let flush_each_request = match lookup(TELEMETRY_FLUSH_EACH_REQUEST).as_deref() {
            None | Some("false") => false,
            Some("true") => true,
            Some(other) => {
                return Err(ConfigError::Invalid {
                    variable: TELEMETRY_FLUSH_EACH_REQUEST,
                    reason: format!("expected `true` or `false`, found `{other}`"),
                });
            }
        };
        let telemetry = TelemetryConfig {
            export: lookup(OTLP_ENDPOINT).is_some_and(|endpoint| !endpoint.is_empty()),
            flush_each_request,
        };
        // Empty is unset. Surrounding whitespace, as `echo` leaves a newline, would fail every code exchange.
        let credential = |variable| match lookup(variable).filter(|value: &String| !value.is_empty()) {
            Some(value) if value.trim() != value => Err(ConfigError::Invalid {
                variable,
                reason: "has leading or trailing whitespace".into(),
            }),
            value => Ok(value),
        };
        let google = match (credential(GOOGLE_CLIENT_ID)?, credential(GOOGLE_CLIENT_SECRET)?) {
            (None, None) => None,
            (Some(client_id), Some(client_secret)) => Some(GoogleCredentials {
                client_id,
                client_secret: GoogleClientSecret(client_secret),
            }),
            (Some(_), None) => {
                return Err(ConfigError::Missing {
                    variable: GOOGLE_CLIENT_SECRET,
                });
            }
            (None, Some(_)) => {
                return Err(ConfigError::Missing {
                    variable: GOOGLE_CLIENT_ID,
                });
            }
        };
        let admin_emails = lookup(ADMIN_EMAILS).map_or_else(|| Ok(AdminEmails::none()), |list| admin_emails(&list))?;
        Ok(Self {
            port,
            spa_dir,
            database_url,
            telemetry,
            admin_emails,
            canonical_origin,
            google,
        })
    }
}

/// Reads the admins' addresses from a comma-separated list. Blank entries are ignored.
///
/// The error names an entry by its position, never by its text, which is someone's address.
fn admin_emails(list: &str) -> Result<AdminEmails, ConfigError> {
    let mut emails = Vec::new();
    for (index, entry) in list.split(',').enumerate() {
        let entry = entry.trim();
        if entry.is_empty() {
            continue;
        }
        if !is_one_email_address(entry) {
            return Err(ConfigError::Invalid {
                variable: ADMIN_EMAILS,
                reason: format!("entry {} is not one email address", index + 1),
            });
        }
        emails.push(entry);
    }
    Ok(AdminEmails::new(emails))
}

/// Whether `entry` has the outline of one address: text, one `@`, text, and no whitespace.
/// It catches a list written with the wrong separator; it does not check that the address exists.
fn is_one_email_address(entry: &str) -> bool {
    let mut parts = entry.split('@');
    let outline = (parts.next(), parts.next(), parts.next());
    matches!(outline, (Some(local), Some(domain), None) if !local.is_empty() && !domain.is_empty())
        && !entry.contains(char::is_whitespace)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOCAL_DATABASE: &str = "postgres://user:secret@localhost/gold_ballot";
    const APP_ORIGIN: &str = "https://gold-ballot.example";
    const ENV_EXAMPLE: &str = include_str!("../../../.env.example");
    const JUSTFILE: &str = include_str!("../../../justfile");

    /// Whether `.env.example` has a line for `variable`, set or commented out.
    fn env_example_names(variable: &str) -> bool {
        ENV_EXAMPLE.lines().any(|line| {
            line.trim_start_matches("# ")
                .split_once('=')
                .is_some_and(|(name, _)| name == variable)
        })
    }

    fn environment(variables: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
        move |name| {
            variables
                .iter()
                .find(|(variable, _)| *variable == name)
                .map(|(_, value)| value.to_string())
        }
    }

    #[test]
    fn rule_2_4_3_a_missing_port_is_named() {
        let error = ServerConfig::from_lookup(environment(&[
            ("DATABASE_URL", LOCAL_DATABASE),
            ("CANONICAL_ORIGIN", APP_ORIGIN),
        ]))
        .unwrap_err();

        assert_eq!(error, ConfigError::Missing { variable: "PORT" });
        assert!(error.to_string().contains("PORT"));
    }

    #[test]
    fn rule_2_4_3_a_malformed_port_is_named() {
        let error = ServerConfig::from_lookup(environment(&[
            ("PORT", "eighty"),
            ("DATABASE_URL", LOCAL_DATABASE),
            ("CANONICAL_ORIGIN", APP_ORIGIN),
        ]))
        .unwrap_err();

        assert!(matches!(error, ConfigError::Invalid { variable: "PORT", .. }));
    }

    #[test]
    fn rule_2_4_3_a_missing_database_url_is_named() {
        let error = ServerConfig::from_lookup(environment(&[("PORT", "8080")])).unwrap_err();

        assert_eq!(
            error,
            ConfigError::Missing {
                variable: "DATABASE_URL"
            }
        );
        assert!(error.to_string().contains("DATABASE_URL"));
    }

    #[test]
    fn rule_2_4_3_each_configuration_error_names_its_variable_and_cause() {
        let missing = ConfigError::Missing { variable: "PORT" };
        let invalid = ConfigError::Invalid {
            variable: "PORT",
            reason: "invalid digit found in string".into(),
        };

        assert_eq!(missing.to_string(), "environment variable PORT is not set");
        assert_eq!(
            invalid.to_string(),
            "environment variable PORT is invalid: invalid digit found in string"
        );
    }

    #[test]
    fn the_spa_directory_is_optional() {
        let config = ServerConfig::from_lookup(environment(&[
            ("PORT", "8080"),
            ("DATABASE_URL", LOCAL_DATABASE),
            ("CANONICAL_ORIGIN", APP_ORIGIN),
        ]));

        assert_eq!(
            config,
            Ok(ServerConfig {
                port: 8080,
                spa_dir: None,
                database_url: DatabaseUrl(LOCAL_DATABASE.into()),
                telemetry: TelemetryConfig {
                    export: false,
                    flush_each_request: false,
                },
                admin_emails: AdminEmails::none(),
                canonical_origin: CanonicalOrigin::parse(APP_ORIGIN).unwrap(),
                google: None,
            })
        );
    }

    #[test]
    fn telemetry_is_exported_when_an_otlp_endpoint_is_set() {
        let config = ServerConfig::from_lookup(environment(&[
            ("PORT", "8080"),
            ("DATABASE_URL", LOCAL_DATABASE),
            ("CANONICAL_ORIGIN", APP_ORIGIN),
            ("OTEL_EXPORTER_OTLP_ENDPOINT", "http://localhost:4318"),
            ("TELEMETRY_FLUSH_EACH_REQUEST", "true"),
        ]))
        .unwrap();

        assert_eq!(
            config.telemetry,
            TelemetryConfig {
                export: true,
                flush_each_request: true,
            }
        );
    }

    #[test]
    fn rule_2_4_3_a_malformed_flush_switch_is_named() {
        let error = ServerConfig::from_lookup(environment(&[
            ("PORT", "8080"),
            ("DATABASE_URL", LOCAL_DATABASE),
            ("CANONICAL_ORIGIN", APP_ORIGIN),
            ("TELEMETRY_FLUSH_EACH_REQUEST", "yes"),
        ]))
        .unwrap_err();

        assert!(error.to_string().contains("TELEMETRY_FLUSH_EACH_REQUEST"));
    }

    #[test]
    fn rule_2_4_3_a_missing_canonical_origin_is_named() {
        let error =
            ServerConfig::from_lookup(environment(&[("PORT", "8080"), ("DATABASE_URL", LOCAL_DATABASE)])).unwrap_err();

        assert_eq!(
            error,
            ConfigError::Missing {
                variable: "CANONICAL_ORIGIN"
            }
        );
    }

    /// A browser writes `Origin` as scheme, host and port only, in lowercase, and the check compares bytes:
    /// any other spelling would refuse every mutation, so it fails the start instead (spec rule 3.2.6).
    #[test]
    fn rule_2_4_3_a_canonical_origin_a_browser_would_never_send_fails_the_start() {
        for origin in [
            "gold-ballot.example",
            "ftp://gold-ballot.example",
            "https://",
            "https://gold-ballot.example/",
            "https://gold-ballot.example/app",
            "https://Gold-Ballot.example",
            "https://gold ballot.example",
        ] {
            let error = ServerConfig::from_lookup(|variable| match variable {
                "PORT" => Some("8080".into()),
                "DATABASE_URL" => Some(LOCAL_DATABASE.into()),
                "CANONICAL_ORIGIN" => Some(origin.into()),
                _ => None,
            })
            .unwrap_err();

            assert!(
                matches!(
                    error,
                    ConfigError::Invalid {
                        variable: "CANONICAL_ORIGIN",
                        ..
                    }
                ),
                "for `{origin}`: {error}"
            );
        }
    }

    #[test]
    fn the_canonical_origin_may_name_a_port() {
        for origin in ["http://localhost:5173", "https://gold-ballot.example"] {
            assert_eq!(
                CanonicalOrigin::parse(origin).map(|parsed| parsed.as_str().to_owned()),
                Some(origin.to_owned())
            );
        }
    }

    #[test]
    fn without_google_credentials_sign_in_with_google_is_off() {
        let config = ServerConfig::from_lookup(environment(&[
            ("PORT", "8080"),
            ("DATABASE_URL", LOCAL_DATABASE),
            ("CANONICAL_ORIGIN", APP_ORIGIN),
        ]))
        .unwrap();

        assert_eq!(config.google, None);
    }

    /// A value pasted with a newline, as `echo` adds one, would fail every code exchange with `invalid_client`.
    #[test]
    fn a_google_credential_with_surrounding_whitespace_fails_the_start() {
        let config = ServerConfig::from_lookup(environment(&[
            ("PORT", "8080"),
            ("DATABASE_URL", LOCAL_DATABASE),
            ("CANONICAL_ORIGIN", APP_ORIGIN),
            ("GOOGLE_CLIENT_ID", "client.apps.googleusercontent.com"),
            ("GOOGLE_CLIENT_SECRET", "secret-of-the-client\n"),
        ]));

        assert!(matches!(
            config,
            Err(ConfigError::Invalid {
                variable: "GOOGLE_CLIENT_SECRET",
                ..
            })
        ));
    }

    /// An empty variable is unset, as the OTLP endpoint's is: `.env.example` lists both with empty values.
    #[test]
    fn empty_google_credentials_leave_sign_in_with_google_off() {
        let config = ServerConfig::from_lookup(environment(&[
            ("PORT", "8080"),
            ("DATABASE_URL", LOCAL_DATABASE),
            ("CANONICAL_ORIGIN", APP_ORIGIN),
            ("GOOGLE_CLIENT_ID", ""),
            ("GOOGLE_CLIENT_SECRET", ""),
        ]))
        .unwrap();

        assert_eq!(config.google, None);
    }

    #[test]
    fn google_credentials_are_the_client_id_and_secret() {
        let config = ServerConfig::from_lookup(environment(&[
            ("PORT", "8080"),
            ("DATABASE_URL", LOCAL_DATABASE),
            ("CANONICAL_ORIGIN", APP_ORIGIN),
            ("GOOGLE_CLIENT_ID", "client.apps.googleusercontent.com"),
            ("GOOGLE_CLIENT_SECRET", "secret-of-the-client"),
        ]))
        .unwrap();

        let google = config.google.unwrap();
        assert_eq!(google.client_id, "client.apps.googleusercontent.com");
        assert_eq!(google.client_secret.expose(), "secret-of-the-client");
    }

    /// Half a pair would leave sign-in failing on every attempt, so it fails the start instead.
    #[test]
    fn one_google_credential_without_the_other_fails_the_start() {
        let without_secret = ServerConfig::from_lookup(environment(&[
            ("PORT", "8080"),
            ("DATABASE_URL", LOCAL_DATABASE),
            ("CANONICAL_ORIGIN", APP_ORIGIN),
            ("GOOGLE_CLIENT_ID", "client.apps.googleusercontent.com"),
        ]));
        let without_id = ServerConfig::from_lookup(environment(&[
            ("PORT", "8080"),
            ("DATABASE_URL", LOCAL_DATABASE),
            ("CANONICAL_ORIGIN", APP_ORIGIN),
            ("GOOGLE_CLIENT_SECRET", "secret-of-the-client"),
        ]));

        assert_eq!(
            without_secret,
            Err(ConfigError::Missing {
                variable: "GOOGLE_CLIENT_SECRET"
            })
        );
        assert_eq!(
            without_id,
            Err(ConfigError::Missing {
                variable: "GOOGLE_CLIENT_ID"
            })
        );
    }

    #[test]
    fn debug_output_hides_the_google_client_secret() {
        let config = ServerConfig::from_lookup(environment(&[
            ("PORT", "8080"),
            ("DATABASE_URL", LOCAL_DATABASE),
            ("CANONICAL_ORIGIN", APP_ORIGIN),
            ("GOOGLE_CLIENT_ID", "client.apps.googleusercontent.com"),
            ("GOOGLE_CLIENT_SECRET", "secret-of-the-client"),
        ]));

        assert!(!format!("{config:?}").contains("secret-of-the-client"));
    }

    #[test]
    fn the_admins_are_the_emails_the_configuration_lists() {
        let config = ServerConfig::from_lookup(environment(&[
            ("PORT", "8080"),
            ("DATABASE_URL", LOCAL_DATABASE),
            ("CANONICAL_ORIGIN", APP_ORIGIN),
            ("ADMIN_EMAILS", "tommy@example.com, second@example.com"),
        ]))
        .unwrap();

        assert!(config.admin_emails.contains("second@example.com"));
        assert!(!config.admin_emails.contains("player@example.com"));
    }

    #[test]
    fn blank_entries_in_the_admin_list_are_ignored() {
        let config = ServerConfig::from_lookup(environment(&[
            ("PORT", "8080"),
            ("DATABASE_URL", LOCAL_DATABASE),
            ("CANONICAL_ORIGIN", APP_ORIGIN),
            ("ADMIN_EMAILS", " tommy@example.com ,, "),
        ]))
        .unwrap();

        assert_eq!(config.admin_emails, AdminEmails::new(["tommy@example.com"]));
    }

    /// A list that is silently misread would leave the game without an admin, or with a wrong one.
    #[test]
    fn rule_2_4_3_an_admin_entry_that_is_not_one_address_fails_the_start() {
        for list in [
            "tommy@example.com;second@example.com",
            "tommy@example.com, second.example.com",
            "tommy@example.com, sec ond@example.com",
            "tommy@example.com, @example.com",
        ] {
            let error = ServerConfig::from_lookup(|variable| match variable {
                "PORT" => Some("8080".into()),
                "DATABASE_URL" => Some(LOCAL_DATABASE.into()),
                "CANONICAL_ORIGIN" => Some(APP_ORIGIN.into()),
                "ADMIN_EMAILS" => Some(list.into()),
                _ => None,
            })
            .unwrap_err();

            assert!(error.to_string().contains("ADMIN_EMAILS"), "for `{list}`: {error}");
            // The message names the entry by its position: its text is someone's address (spec rule 2.7.6).
            assert!(!error.to_string().contains("example.com"), "for `{list}`: {error}");
        }
    }

    #[test]
    fn without_a_list_nobody_is_an_admin() {
        let config = ServerConfig::from_lookup(environment(&[
            ("PORT", "8080"),
            ("DATABASE_URL", LOCAL_DATABASE),
            ("CANONICAL_ORIGIN", APP_ORIGIN),
        ]))
        .unwrap();

        assert_eq!(config.admin_emails, AdminEmails::none());
    }

    #[cfg(feature = "fake-identity")]
    #[test]
    fn rule_3_4_2_a_fake_identity_build_refuses_production_configuration() {
        let on_cloud_run = ServerConfig::from_lookup(environment(&[
            ("PORT", "8080"),
            ("DATABASE_URL", LOCAL_DATABASE),
            ("CANONICAL_ORIGIN", APP_ORIGIN),
            ("K_SERVICE", "gold-ballot"),
        ]));

        assert_eq!(on_cloud_run, Err(ConfigError::FakeIdentityInProduction));
        assert!(ConfigError::FakeIdentityInProduction.to_string().contains("K_SERVICE"));
    }

    #[test]
    fn rule_2_1_4_env_example_names_every_variable_the_configuration_reads() {
        let read = std::cell::RefCell::new(Vec::new());
        // The required variables get valid values, so no early error hides a later read.
        ServerConfig::from_lookup(|variable| {
            read.borrow_mut().push(variable.to_owned());
            match variable {
                PORT => Some("8080".into()),
                DATABASE_URL => Some(LOCAL_DATABASE.into()),
                CANONICAL_ORIGIN => Some(APP_ORIGIN.into()),
                _ => None,
            }
        })
        .expect("give every newly required variable a valid value in this test");

        let unnamed: Vec<String> = read
            .into_inner()
            .into_iter()
            .filter(|variable| !env_example_names(variable))
            .collect();
        assert!(unnamed.is_empty(), ".env.example does not name {unnamed:?}");
    }

    /// The part of spec rule 2.2.3 a recipe's text can show: `just dev` builds the backend with fake identity.
    #[test]
    fn rule_2_2_3_just_dev_builds_the_backend_with_fake_identity() {
        let recipe_command = JUSTFILE
            .lines()
            .skip_while(|line| !line.starts_with("dev-backend:"))
            .nth(1)
            .expect("the dev-backend recipe has a command");

        assert!(recipe_command.contains("--features fake-identity"), "{recipe_command}");
    }

    /// The deploy sets secrets with `--set-secrets` and plain values with `--update-env-vars`.
    #[test]
    fn rule_2_1_4_env_example_names_every_variable_the_deploy_sets() {
        let assignments = |flag: &str| -> Vec<&str> {
            JUSTFILE
                .lines()
                .find_map(|line| line.trim().strip_prefix(flag))
                .unwrap_or_else(|| panic!("the deploy recipe passes {flag}"))
                .trim_end_matches('\\')
                .trim()
                .split(',')
                .collect()
        };
        let set_by_the_deploy = [assignments("--set-secrets="), assignments("--update-env-vars=")].concat();

        let unnamed: Vec<&str> = set_by_the_deploy
            .into_iter()
            .map(|assignment| assignment.split_once('=').expect("NAME=value").0)
            .filter(|variable| !env_example_names(variable))
            .collect();
        assert!(unnamed.is_empty(), ".env.example does not name {unnamed:?}");
    }

    #[test]
    fn rule_6_5_6_debug_output_hides_the_database_password() {
        let config = ServerConfig::from_lookup(environment(&[
            ("PORT", "8080"),
            ("DATABASE_URL", LOCAL_DATABASE),
            ("CANONICAL_ORIGIN", APP_ORIGIN),
        ]));

        assert!(!format!("{config:?}").contains("secret"));
    }
}
