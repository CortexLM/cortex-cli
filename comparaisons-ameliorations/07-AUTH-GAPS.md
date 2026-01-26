# Authentification: Fonctionnalites Manquantes

## Comparaison des Systemes

| Fonctionnalite | Cortex | Codex |
|---------------|--------|-------|
| **API Key** | ✅ | ✅ |
| **Device Code OAuth** | ✅ | ✅ |
| **PKCE OAuth** | ✅ | ✅ |
| **ChatGPT OAuth Complet** | ⚠️ Partiel | ✅ |
| **Token Auto-Refresh** | ❌ | ✅ |
| **AuthManager Centralise** | ❌ | ✅ |
| **Auto Storage Mode** | ❌ | ✅ |
| **Encrypted File Storage** | ✅ | ❌ |
| **SecretString/Zeroize** | ✅ | ❌ |

## Fonctionnalites Manquantes

### 1. Token Auto-Refresh ❌ CRITIQUE

**Codex implementation**:
```rust
// auth.rs:510-532
async fn refresh_if_stale(&self, auth: &CodexAuth) -> Result<bool, RefreshTokenError> {
    let last_refresh = self.last_refresh.load(Ordering::SeqCst);
    if last_refresh >= Utc::now() - Duration::days(TOKEN_REFRESH_INTERVAL) {
        return Ok(false);  // Pas besoin de refresh
    }
    
    self.refresh_tokens(auth, tokens.refresh_token).await?;
    self.reload();
    Ok(true)
}
```

**Implementation requise pour Cortex**:
```rust
// cortex-login/src/refresh.rs
const TOKEN_REFRESH_INTERVAL_DAYS: i64 = 8;

pub struct TokenRefresher {
    last_refresh: AtomicI64,
}

impl TokenRefresher {
    pub async fn refresh_if_needed(&self, auth: &AuthData) -> Result<Option<AuthData>> {
        let last = self.last_refresh.load(Ordering::SeqCst);
        let last_time = DateTime::from_timestamp(last, 0).unwrap();
        
        if Utc::now() - last_time < Duration::days(TOKEN_REFRESH_INTERVAL_DAYS) {
            return Ok(None);  // Token still fresh
        }
        
        let new_tokens = self.do_refresh(&auth.refresh_token).await?;
        self.last_refresh.store(Utc::now().timestamp(), Ordering::SeqCst);
        Ok(Some(new_tokens))
    }
    
    async fn do_refresh(&self, refresh_token: &str) -> Result<AuthData> {
        let client = reqwest::Client::new();
        let resp = client.post("https://auth.openai.com/oauth/token")
            .form(&[
                ("grant_type", "refresh_token"),
                ("refresh_token", refresh_token),
                ("client_id", CLIENT_ID),
            ])
            .send()
            .await?;
        
        let tokens: TokenResponse = resp.json().await?;
        Ok(AuthData::from_tokens(tokens))
    }
}
```

### 2. AuthManager Centralise ❌

**Codex implementation**:
```rust
pub struct AuthManager {
    cache: RwLock<CachedAuth>,
    storage: Box<dyn AuthStorage>,
    refresher: TokenRefresher,
}

impl AuthManager {
    pub async fn get_auth(&self) -> Result<AuthData> {
        // 1. Check cache
        if let Some(auth) = self.cache.read().await.get() {
            return Ok(auth);
        }
        
        // 2. Reload from storage
        let auth = self.storage.load().await?;
        
        // 3. Refresh if stale
        if let Some(new_auth) = self.refresher.refresh_if_needed(&auth).await? {
            self.storage.save(&new_auth).await?;
            self.cache.write().await.set(new_auth.clone());
            return Ok(new_auth);
        }
        
        self.cache.write().await.set(auth.clone());
        Ok(auth)
    }
    
    pub async fn handle_unauthorized(&self) -> Result<()> {
        // 1. Reload from disk (maybe another process refreshed)
        self.reload().await?;
        
        // 2. Try refresh
        if self.refresher.refresh_if_needed(&self.cache.read().await.get().unwrap()).await?.is_some() {
            return Ok(());
        }
        
        // 3. Fail
        Err(AuthError::TokenExpired)
    }
}
```

**Implementation requise pour Cortex**:
```rust
// cortex-engine/src/auth_manager.rs
pub struct AuthManager {
    cache: RwLock<Option<SecureAuthData>>,
    store: Box<dyn CredentialStore>,
    refresher: TokenRefresher,
}

impl AuthManager {
    pub async fn auth(&self) -> Result<SecureAuthData> {
        // Thread-safe avec refresh automatique
    }
}
```

### 3. ChatGPT Token Exchange ❌

**Codex implementation**:
```rust
pub async fn obtain_api_key(issuer: &str, client_id: &str, id_token: &str) -> Result<String> {
    let client = reqwest::Client::new();
    let resp = client.post(format!("{issuer}/oauth/token"))
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(format!(
            "grant_type={}&subject_token={}&subject_token_type={}",
            "urn:ietf:params:oauth:grant-type:token-exchange",
            id_token,
            "urn:ietf:params:oauth:token-type:id_token"
        ))
        .send()
        .await?;
    
    let token: TokenExchangeResponse = resp.json().await?;
    Ok(token.access_token)
}
```

### 4. Auto Storage Mode ❌

**Codex implementation**:
```rust
pub enum AuthCredentialsStoreMode {
    Auto,    // Keyring first, fallback to file
    File,
    Keyring,
}

impl AuthCredentialsStoreMode {
    pub fn get_store(&self) -> Box<dyn AuthStorage> {
        match self {
            Self::Auto => {
                if let Ok(store) = KeyringStore::new() {
                    return Box::new(store);
                }
                Box::new(FileStore::new())
            }
            Self::File => Box::new(FileStore::new()),
            Self::Keyring => Box::new(KeyringStore::new().expect("Keyring required")),
        }
    }
}
```

## Points Forts Cortex (A Conserver)

### 1. Encrypted File Storage
```rust
// cortex-keyring-store/src/encrypted.rs
pub struct EncryptedFileStore {
    key: SecretKey,  // Derivee du keyring
}

impl EncryptedFileStore {
    pub fn save(&self, data: &AuthData) -> Result<()> {
        let plaintext = serde_json::to_vec(data)?;
        let nonce = generate_nonce();
        let ciphertext = aes_gcm_encrypt(&self.key, &nonce, &plaintext)?;
        fs::write(path, [nonce, ciphertext].concat())?;
    }
}
```

### 2. SecretString/Zeroize
```rust
use secrecy::{Secret, ExposeSecret};
use zeroize::Zeroize;

pub struct SecureApiKey(Secret<String>);

impl Drop for SecureApiKey {
    fn drop(&mut self) {
        self.0.expose_secret().clone().zeroize();
    }
}
```

### 3. Multi-Provider Support
```rust
// Cortex supporte plusieurs providers
env::var("CORTEX_API_KEY")
env::var("OPENAI_API_KEY")
env::var("ANTHROPIC_API_KEY")
env::var("OPENROUTER_API_KEY")
```

## Priorite d'Implementation

| Tache | Priorite | Effort |
|-------|----------|--------|
| Token Auto-Refresh | **CRITIQUE** | Moyen |
| AuthManager | **HAUTE** | Moyen |
| Auto Storage Mode | Moyenne | Faible |
| ChatGPT Token Exchange | Moyenne | Faible |

## Recommandation

Combiner les forces des deux systemes:
1. **Garder** encrypted storage et SecretString de Cortex
2. **Ajouter** AuthManager centralise de Codex
3. **Ajouter** token auto-refresh de Codex
4. **Ajouter** Auto storage mode de Codex
