//! Configuration module for the Kitty Media Server application.

use std::{
    fmt, fs, io,
    net::{SocketAddr, ToSocketAddrs},
    path::{Path, PathBuf},
    vec::IntoIter,
};

use serde::Deserialize;
use url::Url;

/// Represents the type of configuration being read, either a repository or credentials.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigCategory {
    /// Represents the overall configuration.
    Config,
    /// Represents the server/host configuration.
    Server,
    /// Represents a repository configuration.
    Repository,
    /// Represents a credentials configuration.
    Credentials,
}

impl fmt::Display for ConfigCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Config => write!(f, "config"),
            Self::Repository => write!(f, "repository"),
            Self::Credentials => write!(f, "credentials"),
            Self::Server => write!(f, "server"),
        }
    }
}

/// Represents an error that occurs when reading a configuration file.
#[derive(Debug)]
pub struct ProcessError {
    /// The underlying I/O error that occurred while reading the file.
    pub io: std::io::Error,
    /// The path to the configuration file that caused the error.
    pub file_path: PathBuf,
    /// Cofiguration category that caused the error, either repository or credentials.
    pub category: ConfigCategory,
}

impl fmt::Display for ProcessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Failed to read {} configuration file at {}: {}",
            self.category,
            self.file_path.display(),
            self.io
        )
    }
}

impl std::error::Error for ProcessError {}

/// Represents a validation error that occurs when validating a configuration.
#[derive(Debug, Clone)]
pub struct ValidationError {
    /// The error message describing the validation failure.
    pub message: String,
    /// The category of the configuration that caused the validation error, either repository or credentials.
    pub category: ConfigCategory,
    /// The name of the field in the configuration that caused the validation error.
    pub field_name: String,
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Validation error in {} configuration for field '{}': {}",
            self.category, self.field_name, self.message
        )
    }
}

impl std::error::Error for ValidationError {}

/// Represents an error that occurs when reading a configuration file, either an I/O error or a parsing error.
#[derive(Debug)]
pub enum ReadError {
    /// Represents an I/O error that occurred while reading the configuration file.
    Io(std::io::Error),
    /// Represents a parsing error that occurred while parsing the configuration file.
    Parse(toml::de::Error),
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "I/O error while reading configuration file: {}", e),
            Self::Parse(e) => write!(f, "Parsing error while reading configuration file: {}", e),
        }
    }
}

impl std::error::Error for ReadError {}

impl From<std::io::Error> for ReadError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<toml::de::Error> for ReadError {
    fn from(e: toml::de::Error) -> Self {
        Self::Parse(e)
    }
}

/// Represents a repository configuration, including its URL, name, and optional access keys.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Repository {
    /// The URL of the repository.
    pub url: Url,
    /// The name of the repository.
    pub name: String,
    /// Access key ID for the repository, if applicable.
    pub access_key_id: Option<String>,
    /// Secret access key for the repository, if applicable.
    pub secret_access_key: Option<String>,
    /// Path to a file containing the access key ID, if applicable.
    pub access_key_id_file: Option<PathBuf>,
    /// Path to a file containing the secret access key, if applicable.
    pub secret_access_key_file: Option<PathBuf>,
}

impl Repository {
    /// Processes the access key ID and secret access key files, if they are specified, and reads their contents into the corresponding fields.
    pub fn process_files(&mut self) -> Result<(), ProcessError> {
        if self.access_key_id.is_none()
            && let Some(file_path) = self.access_key_id_file.take()
        {
            match fs::read_to_string(&file_path) {
                Ok(content) => {
                    self.access_key_id = Some(content.trim().to_string());
                }
                Err(e) => {
                    return Err(ProcessError {
                        file_path,
                        io: e,
                        category: ConfigCategory::Repository,
                    });
                }
            };
        }

        if self.secret_access_key.is_none()
            && let Some(file_path) = self.secret_access_key_file.take()
        {
            match fs::read_to_string(&file_path) {
                Ok(content) => {
                    self.secret_access_key = Some(content.trim().to_string());
                }
                Err(e) => {
                    return Err(ProcessError {
                        file_path,
                        io: e,
                        category: ConfigCategory::Repository,
                    });
                }
            };
        }

        Ok(())
    }

    /// Validates the repository configuration, ensuring that required fields are present and that the URL has a valid scheme.
    pub fn validate(&self) -> Result<(), ValidationError> {
        match self.url.scheme() {
            "s3" => {
                if self.access_key_id.is_none() && self.secret_access_key.is_none() {
                    return Err(ValidationError {
                        message: "S3 repository requires access_key_id and secret_access_key"
                            .to_string(),
                        category: ConfigCategory::Repository,
                        field_name: "access_key_id, secret_access_key".to_string(),
                    });
                } else if self.access_key_id.is_none() {
                    return Err(ValidationError {
                        message: "S3 repository requires access_key_id".to_string(),
                        category: ConfigCategory::Repository,
                        field_name: "access_key_id".to_string(),
                    });
                } else if self.secret_access_key.is_none() {
                    return Err(ValidationError {
                        message: "S3 repository requires secret_access_key".to_string(),
                        category: ConfigCategory::Repository,
                        field_name: "secret_access_key".to_string(),
                    });
                }

                if self.url.has_host() {
                    return Err(ValidationError {
                        message: "S3 repository URL must not contain a host".to_string(),
                        category: ConfigCategory::Repository,
                        field_name: "url".to_string(),
                    });
                }
            }
            "file" => {
                let path = self.url.path();

                if path.trim().is_empty() {
                    return Err(ValidationError {
                        message: "File repository URL must contain a path".to_string(),
                        category: ConfigCategory::Repository,
                        field_name: "url".to_string(),
                    });
                }

                match fs::metadata(self.url.path()) {
                    Ok(v) => {
                        if !v.is_dir() {
                            return Err(ValidationError {
                                message: "File repository URL must point to a directory"
                                    .to_string(),
                                category: ConfigCategory::Repository,
                                field_name: "url".to_string(),
                            });
                        }
                    }
                    Err(e) => {
                        if e.kind() != std::io::ErrorKind::NotFound {
                            return Err(ValidationError {
                                message: format!("Failed to access file repository path: {}", e),
                                category: ConfigCategory::Repository,
                                field_name: "url".to_string(),
                            });
                        }
                    }
                };
            }
            _ => {
                return Err(ValidationError {
                    message: "Repository URL must have a scheme of 's3' or 'file'".to_string(),
                    category: ConfigCategory::Repository,
                    field_name: "url".to_string(),
                });
            }
        };

        Ok(())
    }
}

/// Represents the host configuration for the server, which can be either a single host or multiple hosts.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum HostConfig {
    /// Represents a single host configuration.
    Single(String),
    /// Represents multiple host configurations.
    Multiple(Vec<String>),
}

impl ToSocketAddrs for HostConfig {
    type Iter = IntoIter<SocketAddr>;

    fn to_socket_addrs(&self) -> io::Result<Self::Iter> {
        match self {
            HostConfig::Single(host) => host.to_socket_addrs(),
            HostConfig::Multiple(hosts) => {
                let mut addrs = Vec::new();

                for host in hosts {
                    addrs.extend(host.to_socket_addrs()?);
                }

                Ok(addrs.into_iter())
            }
        }
    }
}

impl fmt::Display for HostConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HostConfig::Single(host) => write!(f, "{}", host),
            HostConfig::Multiple(hosts) => write!(f, "{}", hosts.join(", ")),
        }
    }
}

/// Represents the server configuration, including the host configuration.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ServerConfig {
    /// The host configuration for the server, which can be either a single host or multiple hosts.
    pub host: HostConfig,
    /// The optional instance ID for the server, which can be used to differentiate between multiple instances of the server.
    pub instance_id: Option<u16>,
    /// The optional maximum number of attempts for the server to retry failed tasks.
    pub max_attempts: Option<i8>,
    /// The optional database URL for the server, which can be used to specify the database connection string.
    pub database_url: Option<String>,
    /// The optional path to a file containing the database URL for the server, which can be used to specify the database connection string.
    pub database_url_file: Option<PathBuf>,
}

impl ServerConfig {
    /// Processes the database URL file, if it is specified, and reads its contents into the corresponding field.
    pub fn process_files(&mut self) -> Result<(), ProcessError> {
        if self.database_url.is_none()
            && let Some(file_path) = self.database_url_file.take()
        {
            match fs::read_to_string(&file_path) {
                Ok(content) => {
                    self.database_url = Some(content.trim().to_owned());
                }
                Err(e) => {
                    return Err(ProcessError {
                        file_path,
                        io: e,
                        category: ConfigCategory::Server,
                    });
                }
            };
        }

        Ok(())
    }

    /// Validates the server configuration, ensuring that the host configuration is valid and that the instance ID and max attempts are within acceptable ranges.
    pub fn validate(&self) -> Result<(), ValidationError> {
        let hosts = self.host.to_socket_addrs().map_err(|e| ValidationError {
            message: format!("Invalid host configuration: {e}"),
            category: ConfigCategory::Server,
            field_name: "host".to_string(),
        })?;

        if hosts.count() == 0 {
            return Err(ValidationError {
                message: "Host configuration must resolve to at least one valid socket address"
                    .to_owned(),
                category: ConfigCategory::Server,
                field_name: "host".to_owned(),
            });
        }

        if let Some(max_attempts) = self.max_attempts {
            if max_attempts <= 0 {
                return Err(ValidationError {
                    message: "Max attempts must be greater than 0".to_owned(),
                    category: ConfigCategory::Server,
                    field_name: "max_attempts".to_owned(),
                });
            }
        }

        Ok(())
    }
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: HostConfig::Multiple(vec!["0.0.0.0:3000".to_owned(), "[::]:3000".to_owned()]),
            instance_id: None,
            max_attempts: None,
            database_url: None,
            database_url_file: None,
        }
    }
}

/// Represents a credentials configuration, including the repositories it's allowed to access and the credential itself or a file containing the credential.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Credentials {
    /// The list of repositories that this credential is allowed to access.
    pub repositories: Vec<String>,
    /// The credential itself, if specified directly.
    pub credential: Option<String>,
    /// Path to a file containing the credential, if specified.
    pub credential_file: Option<PathBuf>,
}

impl Credentials {
    /// Processes the credential file, if it is specified, and reads its contents into the corresponding field.
    pub fn process_files(&mut self) -> Result<(), ProcessError> {
        if self.credential.is_none()
            && let Some(file_path) = self.credential_file.take()
        {
            match fs::read_to_string(&file_path) {
                Ok(content) => {
                    self.credential = Some(content.trim().to_string());
                }
                Err(e) => {
                    return Err(ProcessError {
                        file_path,
                        io: e,
                        category: ConfigCategory::Credentials,
                    });
                }
            };
        }

        Ok(())
    }

    /// Validates the credentials configuration, ensuring that required fields are present and that the repository names are valid.
    pub fn validate(&self) -> Result<(), ValidationError> {
        for repo in &self.repositories {
            let repo_trimmed = repo.trim();

            if repo_trimmed.is_empty() {
                return Err(ValidationError {
                    message: "Repository name cannot be empty".to_string(),
                    category: ConfigCategory::Credentials,
                    field_name: "repositories".to_string(),
                });
            }

            let mut components = repo_trimmed.split(':');
            let repo_name = components.next().unwrap_or("").trim();
            if repo_name.is_empty() {
                return Err(ValidationError {
                    message: "Repository name cannot be empty".to_string(),
                    category: ConfigCategory::Credentials,
                    field_name: "repositories".to_string(),
                });
            }

            for char in repo_name.chars() {
                if !char.is_ascii_alphabetic() && !char.is_lowercase() {
                    return Err(ValidationError {
                        message: format!(
                            "Repository name '{}' contains invalid character '{}'",
                            repo_name, char
                        ),
                        category: ConfigCategory::Credentials,
                        field_name: "repositories".to_string(),
                    });
                }
            }

            if let Some(permissions) = components.next() {
                let permissions_trimmed = permissions.trim();
                if permissions_trimmed.is_empty() {
                    return Err(ValidationError {
                        message: "Repository permissions cannot be empty".to_string(),
                        category: ConfigCategory::Credentials,
                        field_name: "repositories".to_string(),
                    });
                }

                match permissions_trimmed {
                    "r" | "w" | "rw" => {}
                    _ => {
                        return Err(ValidationError {
                            message: format!(
                                "Repository permissions '{}' are invalid. Must be 'r', 'w', or 'rw'",
                                permissions_trimmed
                            ),
                            category: ConfigCategory::Credentials,
                            field_name: "repositories".to_string(),
                        });
                    }
                }
            }

            if components.next().is_some() {
                return Err(ValidationError {
                    message: "Repository entry must be in the format 'name[:permissions]'"
                        .to_string(),
                    category: ConfigCategory::Credentials,
                    field_name: "repositories".to_string(),
                });
            }
        }

        let Some(credential) = &self.credential else {
            return Err(ValidationError {
                message: "Credential must be specified either directly or via a file".to_string(),
                category: ConfigCategory::Credentials,
                field_name: "credential".to_string(),
            });
        };

        let credential_trimmed = credential.trim();
        if credential_trimmed.is_empty() {
            return Err(ValidationError {
                message: "Credential cannot be empty".to_string(),
                category: ConfigCategory::Credentials,
                field_name: "credential".to_string(),
            });
        }

        let mut components = credential_trimmed.split(':');
        let scheme = components.next().unwrap_or("").trim();
        let value = components.next().map(|v| v.trim());
        if let Some(inner_value) = value {
            match scheme {
                "sha256" => {
                    if inner_value.len() != 64
                        || !inner_value.chars().all(|c| c.is_ascii_hexdigit())
                    {
                        return Err(ValidationError {
                            message: "SHA256 credential must be a 64-character hexadecimal string"
                                .to_string(),
                            category: ConfigCategory::Credentials,
                            field_name: "credential".to_string(),
                        });
                    }
                }
                "text" => {
                    if inner_value.is_empty() {
                        return Err(ValidationError {
                            message: "Text credential cannot be empty".to_string(),
                            category: ConfigCategory::Credentials,
                            field_name: "credential".to_string(),
                        });
                    }
                }
                _ => {
                    return Err(ValidationError {
                        message: format!(
                            "Credential scheme '{}' is invalid. Must be 'sha256', 'text', or empty",
                            scheme
                        ),
                        category: ConfigCategory::Credentials,
                        field_name: "credential".to_string(),
                    });
                }
            };
        }

        if components.next().is_some() {
            return Err(ValidationError {
                message: "Credential must be in the format 'scheme:value' or just 'value'"
                    .to_string(),
                category: ConfigCategory::Credentials,
                field_name: "credential".to_string(),
            });
        }

        Ok(())
    }
}

/// Represents the overall configuration, including repositories and credentials.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Config {
    /// The list of repository configurations.
    pub repository: Vec<Repository>,
    /// The list of credentials configurations.
    pub credential: Vec<Credentials>,
    /// The server configuration.
    pub server: Option<ServerConfig>,
}

impl Config {
    /// Reads the configuration from a TOML file at the specified path and returns a [`Config`] instance.
    pub fn read<P: AsRef<Path>>(path: P) -> Result<Self, ReadError> {
        let path_ref = path.as_ref();
        let content = fs::read(path_ref)?;

        toml::from_slice(&content).map_err(ReadError::Parse)
    }

    /// Processes the configuration files for both repositories and credentials, reading their contents into the corresponding fields.
    pub fn process_files(&mut self) -> Result<(), ProcessError> {
        for repo in &mut self.repository {
            repo.process_files()?;
        }

        for cred in &mut self.credential {
            cred.process_files()?;
        }

        Ok(())
    }

    /// Validates the overall configuration, ensuring that at least one repository and one credential are specified, and that each repository and credential is valid.
    pub fn validate(&self) -> Result<(), ValidationError> {
        if let Some(server_config) = &self.server {
            server_config.validate()?;
        }

        if self.repository.is_empty() {
            return Err(ValidationError {
                message: "At least one repository must be specified".to_string(),
                category: ConfigCategory::Config,
                field_name: "repository".to_string(),
            });
        }

        if self.credential.is_empty() {
            return Err(ValidationError {
                message: "At least one credential must be specified".to_string(),
                category: ConfigCategory::Config,
                field_name: "credential".to_string(),
            });
        }

        for repo in &self.repository {
            repo.validate()?;
        }

        for cred in &self.credential {
            cred.validate()?;
        }

        Ok(())
    }
}
