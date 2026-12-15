use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("Le store a déjà été initialisé")]
    AlreadyInitialized,

    #[error("Compte introuvable : {0}")]
    AccountNotFound(String),

    // #[from] permet d'utiliser `?` directement sur les opérations fichiers
    #[error("Erreur fichier : {0}")]
    Io(#[from] std::io::Error),

    // #[from] permet d'utiliser `?` directement sur serde_json
    #[error("Erreur JSON : {0}")]
    Json(#[from] serde_json::Error),
    // Tu pourras ajouter tes autres crates ici au fur et à mesure :
    // #[error("Erreur keyring : {0}")]
    // Keyring(#[from] keyring::Error),
}
