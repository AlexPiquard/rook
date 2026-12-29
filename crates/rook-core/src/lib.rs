pub mod clients;
pub mod errors;
pub mod filter;
pub mod has_id;
pub mod mail;
pub mod secrets;
pub mod session;
pub mod thread;

// #[cfg(test)]
// pub mod test_keyring {
//     /// Point the keyring at its mock backend so tests never touch real
//     /// secrets. Each test's `CredentialStore` keeps its own entries, so the
//     /// global builder is safe to (re)set per test.
//     pub fn use_mock() {
//         keyring::set_default_credential_builder(keyring::mock::default_credential_builder());
//     }
// }

pub fn add(left: u64, right: u64) -> u64 {
    left + right
}

// #[cfg(test)]
// mod tests {
//     use super::*;
//
//     #[test]
//     fn it_works() {
//         let result = add(2, 2);
//         assert_eq!(result, 4);
//     }
//
//     #[tokio::test]
//     async fn auth() {
//         microsoft_auth().await;
//     }
// }
