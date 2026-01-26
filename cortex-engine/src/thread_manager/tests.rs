//! Integration tests for the ThreadManager system.

#[cfg(test)]
mod integration_tests {
    use std::path::PathBuf;
    use tempfile::TempDir;

    use crate::config::Config;
    use crate::thread_manager::{
        ThreadManager, ThreadEvent, ThreadId,
        init_thread_manager, try_get_thread_manager, is_thread_manager_initialized,
    };

    fn test_config() -> Config {
        Config {
            cwd: PathBuf::from("."),
            cortex_home: PathBuf::from(".cortex"),
            model: "gpt-4".to_string(),
            model_provider_id: "openai".to_string(),
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn test_thread_manager_creation() {
        let config = test_config();
        let manager = ThreadManager::new(config);
        
        assert_eq!(manager.thread_count().await, 0);
        assert!(manager.active_thread().await.is_none());
    }

    #[tokio::test]
    async fn test_thread_manager_list_empty() {
        let config = test_config();
        let manager = ThreadManager::new(config);
        
        let threads = manager.list_threads().await;
        assert!(threads.is_empty());
    }

    #[tokio::test]
    async fn test_thread_manager_switch_nonexistent() {
        let config = test_config();
        let manager = ThreadManager::new(config);
        
        let fake_id = ThreadId::new();
        let result = manager.switch_to(fake_id).await;
        
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_thread_manager_close_nonexistent() {
        let config = test_config();
        let manager = ThreadManager::new(config);
        
        let fake_id = ThreadId::new();
        let result = manager.close_thread(fake_id).await;
        
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_thread_manager_event_subscription() {
        let config = test_config();
        let manager = ThreadManager::new(config);
        
        // Subscribe to events
        let mut rx = manager.subscribe();
        
        // Subscription should work
        assert!(rx.try_recv().is_err()); // No events yet
    }

    #[tokio::test]
    async fn test_thread_manager_config_update() {
        let mut config = test_config();
        config.model = "gpt-3.5-turbo".to_string();
        
        let manager = ThreadManager::new(config.clone());
        
        let current = manager.config().await;
        assert_eq!(current.model, "gpt-3.5-turbo");
        
        // Update config
        let mut new_config = config;
        new_config.model = "claude-3".to_string();
        manager.update_config(new_config).await;
        
        let updated = manager.config().await;
        assert_eq!(updated.model, "claude-3");
    }

    #[test]
    fn test_thread_id_uniqueness() {
        let id1 = ThreadId::new();
        let id2 = ThreadId::new();
        
        assert_ne!(id1, id2);
    }

    #[test]
    fn test_thread_id_display() {
        let id = ThreadId::new();
        let display = format!("{}", id);
        
        // Should be a valid UUID string
        assert!(!display.is_empty());
        assert!(display.contains('-')); // UUID format
    }
}
