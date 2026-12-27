use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

// No `Debug` on these two - they carry a plaintext password, and an
// accidental `{:?}` in a log line would leak it.
#[derive(Deserialize, TS)]
#[ts(export)]
pub struct SignupRequest {
    pub email: String,
    pub password: String,
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

// No `Debug` either - both fields are plaintext passwords.
#[derive(Deserialize, TS)]
#[ts(export)]
pub struct ChangePasswordRequest {
    pub current_password: String,
    pub new_password: String,
}

// No `Debug` either - plaintext password.
#[derive(Deserialize, TS)]
#[ts(export)]
pub struct DeleteAccountRequest {
    pub current_password: String,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct AuthUserView {
    pub id: Uuid,
    pub email: String,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct AuthResponse {
    pub access_token: String,
    pub user: AuthUserView,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct RefreshResponse {
    pub access_token: String,
}
