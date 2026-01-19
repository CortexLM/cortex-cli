package com.fabric.plugin

import com.intellij.openapi.application.ApplicationManager
import com.intellij.openapi.diagnostic.Logger
import com.intellij.openapi.project.Project
import com.intellij.openapi.startup.StartupActivity

/**
 * Fabric Plugin entry point.
 * Initializes plugin services on IDE startup.
 */
class FabricPlugin : StartupActivity.DumbAware {
    
    companion object {
        private val LOG = Logger.getInstance(FabricPlugin::class.java)
        const val PLUGIN_ID = "com.fabric.plugin"
        const val PLUGIN_NAME = "Fabric AI"
        const val VERSION = "1.0.0"
    }
    
    override fun runActivity(project: Project) {
        LOG.info("$PLUGIN_NAME v$VERSION starting up for project: ${project.name}")
        
        // Initialize services
        ApplicationManager.getApplication().invokeLater {
            initializeServices(project)
        }
    }
    
    private fun initializeServices(project: Project) {
        try {
            // Services are lazily initialized via service() calls
            // This just logs the initialization
            LOG.info("Fabric plugin initialized for project: ${project.name}")
        } catch (e: Exception) {
            LOG.error("Failed to initialize Fabric plugin", e)
        }
    }
}

/**
 * Plugin constants and utilities.
 */
object FabricConstants {
    const val TOOL_WINDOW_ID = "Fabric"
    const val NOTIFICATION_GROUP_ID = "Fabric Notifications"
    
    // Default settings
    const val DEFAULT_API_ENDPOINT = "http://localhost:8080"
    const val DEFAULT_MODEL = "gpt-4"
    const val DEFAULT_TIMEOUT_MS = 30000L
    
    // API paths
    const val API_CHAT = "/api/chat"
    const val API_CHAT_STREAM = "/api/chat/stream"
    const val API_MODELS = "/api/models"
    const val API_HEALTH = "/api/health"
    
    // WebSocket paths
    const val WS_CHAT = "/ws/chat"
}
