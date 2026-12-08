use std::{collections::HashMap, fmt, str::FromStr, sync::Arc};

use bitflags::bitflags;
use sha2::{Digest, Sha256};

use crate::config::Config;

bitflags! {
    /// Represents the permissions that a credential can have for a repository.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct Permission: u8 {
        /// Represents the read permission for a repository.
        const READ = 0b00000001;
        /// Represents the write permission for a repository.
        const WRITE = 0b00000010;
    }
}

impl FromStr for Permission {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "r" | "read" => Ok(Permission::READ),
            "w" | "write" => Ok(Permission::WRITE),
            "rw" | "readwrite" => Ok(Permission::READ | Permission::WRITE),
            _ => Err(()),
        }
    }
}

/// Error type for credential parsing and validation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Represents a duplicate credential found at the specified index with the given token.
    DuplicateCredential(usize, String),
    /// Represents an empty credential found at the specified index.
    EmptyCredential(usize),
    /// Represents an invalid repository format found at the specified credential and repository indices with the given value.
    InvalidRepository {
        /// The index of the credential in the configuration.
        credential_index: usize,
        /// The index of the repository in the credential's repository list.
        repository_index: usize,
        /// The invalid repository value that caused the error.
        value: String,
    },
    /// Represents a wrong permission format found at the specified credential and repository indices with the given permission and repository name.
    WrongPermissionFormat {
        /// The index of the credential in the configuration.
        credential_index: usize,
        /// The index of the repository in the credential's repository list.
        repository_index: usize,
        /// The invalid permission value that caused the error.
        permission: String,
        /// The name of the repository associated with the invalid permission.
        repository_name: String,
    },
    /// Represents a repository not found error at the specified credential and repository indices with the given repository name.
    RepositoryNotFound {
        /// The index of the credential in the configuration.
        credential_index: usize,
        /// The index of the repository in the credential's repository list.
        repository_index: usize,
        /// The name of the repository that was not found.
        repository_name: String,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::DuplicateCredential(index, token) => {
                write!(f, "Duplicate credential at index {index}: {token}")
            }
            Error::EmptyCredential(index) => {
                write!(f, "Empty credential at index {index}")
            }
            Error::InvalidRepository {
                credential_index,
                repository_index,
                value,
            } => {
                write!(
                    f,
                    "Invalid repository format at credential index {credential_index}, repository index {repository_index}: '{value}'"
                )
            }
            Error::WrongPermissionFormat {
                credential_index,
                repository_index,
                permission,
                repository_name,
            } => {
                write!(
                    f,
                    "Wrong permission format at credential index {credential_index}, repository index {repository_index} for repository '{repository_name}': '{permission}'"
                )
            }
            Error::RepositoryNotFound {
                credential_index,
                repository_index,
                repository_name,
            } => {
                write!(
                    f,
                    "Repository not found at credential index {credential_index}, repository index {repository_index}: '{repository_name}'"
                )
            }
        }
    }
}

impl std::error::Error for Error {}

/// Represents the credentials used for authorization, mapping tokens to their associated permissions for repositories.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Credentials {
    /// A mapping of SHA-256 hashed tokens to their associated permissions for repositories.
    pub credentials: HashMap<[u8; 32], Arc<HashMap<String, Permission>>>,
}

impl Credentials {
    /// Authenticates a request using the provided token and returns the associated permissions if the token is valid.
    pub fn authenticate(&self, token: &str) -> Option<Arc<HashMap<String, Permission>>> {
        let token: [u8; 32] = Sha256::digest(token).into();
        self.credentials.get(&token).cloned()
    }
}

impl TryFrom<&Config> for Credentials {
    type Error = Error;

    fn try_from(config: &Config) -> Result<Self, Self::Error> {
        let mut credentials = HashMap::new();

        for (ci, raw_credential) in config.credential.iter().enumerate() {
            let (token, raw_value) = raw_credential
                .credential()
                .ok_or(Error::EmptyCredential(ci))?;

            let mut repositories = HashMap::new();

            for (ri, raw_repo) in raw_credential.repositories.iter().enumerate() {
                let mut components = raw_repo.splitn(2, ':');

                let repository_name = components.next().ok_or(Error::InvalidRepository {
                    credential_index: ci,
                    repository_index: ri,
                    value: raw_repo.clone(),
                })?;

                let permission =
                    components
                        .next()
                        .map_or(Ok(Permission::READ | Permission::WRITE), |perm| {
                            perm.parse::<Permission>()
                                .map_err(|_| Error::WrongPermissionFormat {
                                    credential_index: ci,
                                    repository_index: ri,
                                    permission: perm.to_string(),
                                    repository_name: repository_name.to_owned(),
                                })
                        })?;

                if !config.repository.iter().any(|r| r.name == repository_name) {
                    return Err(Error::RepositoryNotFound {
                        credential_index: ci,
                        repository_index: ri,
                        repository_name: repository_name.to_owned(),
                    });
                }

                repositories.insert(repository_name.to_owned(), permission);
            }

            if credentials.insert(token, Arc::new(repositories)).is_some() {
                return Err(Error::DuplicateCredential(ci, raw_value));
            }
        }

        Ok(Credentials { credentials })
    }
}
