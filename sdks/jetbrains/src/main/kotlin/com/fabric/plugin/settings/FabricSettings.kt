package com.fabric.plugin.settings

import com.fabric.plugin.FabricConstants
import com.intellij.credentialStore.CredentialAttributes
import com.intellij.credentialStore.Credentials
import com.intellij.credentialStore.generateServiceName
import com.intellij.ide.passwordSafe.PasswordSafe
import com.intellij.openapi.application.ApplicationManager
import com.intellij.openapi.components.*
import com.intellij.openapi.options.BoundConfigurable
import com.intellij.openapi.options.Configurable
import com.intellij.openapi.ui.DialogPanel
import com.intellij.ui.components.JBCheckBox
import com.intellij.ui.components.JBPasswordField
import com.intellij.ui.components.JBTextField
import com.intellij.ui.dsl.builder.*
import javax.swing.JComponent

/**
 * Persistent settings for Fabric plugin.
 */
@State(
    name = "com.fabric.plugin.settings.FabricSettings",
    storages = [Storage("fabric.xml")]
)
@Service(Service.Level.APP)
class FabricSettings : PersistentStateComponent<FabricSettingsState> {
    
    companion object {
        private const val CREDENTIAL_SERVICE = "Fabric AI Plugin"
        private const val CREDENTIAL_KEY = "auth_token"
        
        fun getInstance(): FabricSettings =
            ApplicationManager.getApplication().getService(FabricSettings::class.java)
    }
    
    private var myState = FabricSettingsState()
    
    override fun getState(): FabricSettingsState = myState
    
    override fun loadState(state: FabricSettingsState) {
        myState = state
    }
    
    /**
     * Get auth token from secure storage.
     */
    fun getAuthToken(): String {
        val credentialAttributes = createCredentialAttributes()
        val credentials = PasswordSafe.instance.get(credentialAttributes)
        return credentials?.getPasswordAsString() ?: ""
    }
    
    /**
     * Store auth token securely.
     */
    fun setAuthToken(token: String) {
        val credentialAttributes = createCredentialAttributes()
        val credentials = Credentials(CREDENTIAL_KEY, token)
        PasswordSafe.instance.set(credentialAttributes, credentials)
    }
    
    private fun createCredentialAttributes(): CredentialAttributes {
        return CredentialAttributes(
            generateServiceName(CREDENTIAL_SERVICE, CREDENTIAL_KEY)
        )
    }
}

/**
 * Settings state data class.
 */
data class FabricSettingsState(
    var apiEndpoint: String = FabricConstants.DEFAULT_API_ENDPOINT,
    var authToken: String = "", // Legacy - now stored in PasswordSafe
    var defaultModel: String = FabricConstants.DEFAULT_MODEL,
    var enableStreaming: Boolean = true,
    var showStatusBar: Boolean = true,
    var enableGutterIcons: Boolean = true,
    var maxContextLines: Int = 50,
    var temperature: Double = 0.7
)

/**
 * Settings configurable panel.
 */
class FabricConfigurable : BoundConfigurable("Fabric AI"), Configurable {
    
    private val settings = FabricSettings.getInstance()
    
    private var apiEndpointField: JBTextField? = null
    private var authTokenField: JBPasswordField? = null
    private var defaultModelField: JBTextField? = null
    private var enableStreamingCheckbox: JBCheckBox? = null
    private var showStatusBarCheckbox: JBCheckBox? = null
    private var enableGutterIconsCheckbox: JBCheckBox? = null
    private var maxContextLinesField: JBTextField? = null
    private var temperatureField: JBTextField? = null
    
    override fun createPanel(): DialogPanel = panel {
        group("Connection") {
            row("API Endpoint:") {
                textField()
                    .bindText(settings.state::apiEndpoint)
                    .columns(COLUMNS_LARGE)
                    .comment("Fabric API server URL (e.g., http://localhost:8080)")
                    .also { apiEndpointField = it.component as? JBTextField }
            }
            
            row("Authentication Token:") {
                cell(JBPasswordField())
                    .columns(COLUMNS_LARGE)
                    .comment("Your Fabric authentication token (stored securely)")
                    .also { authTokenField = it.component }
            }
        }
        
        group("Model Settings") {
            row("Default Model:") {
                textField()
                    .bindText(settings.state::defaultModel)
                    .columns(COLUMNS_MEDIUM)
                    .comment("Default AI model to use (e.g., gpt-4, claude-3)")
                    .also { defaultModelField = it.component as? JBTextField }
            }
            
            row("Temperature:") {
                textField()
                    .columns(COLUMNS_SHORT)
                    .comment("Response creativity (0.0-2.0, default: 0.7)")
                    .also { temperatureField = it.component as? JBTextField }
            }
            
            row("Max Context Lines:") {
                textField()
                    .columns(COLUMNS_SHORT)
                    .comment("Maximum lines of surrounding context to include")
                    .also { maxContextLinesField = it.component as? JBTextField }
            }
        }
        
        group("Features") {
            row {
                checkBox("Enable streaming responses")
                    .bindSelected(settings.state::enableStreaming)
                    .comment("Stream responses in real-time")
                    .also { enableStreamingCheckbox = it.component }
            }
            
            row {
                checkBox("Show status bar widget")
                    .bindSelected(settings.state::showStatusBar)
                    .comment("Display Fabric status in the status bar")
                    .also { showStatusBarCheckbox = it.component }
            }
            
            row {
                checkBox("Enable gutter icons")
                    .bindSelected(settings.state::enableGutterIcons)
                    .comment("Show Fabric icons in editor gutter")
                    .also { enableGutterIconsCheckbox = it.component }
            }
        }
        
        group("Actions") {
            row {
                button("Test Connection") { testConnection() }
                button("Clear Token") { clearAuthToken() }
            }
        }
    }
    
    override fun isModified(): Boolean {
        // Check if auth token has changed
        val currentToken = String(authTokenField?.password ?: charArrayOf())
        val storedToken = settings.getAuthToken()
        if (currentToken != storedToken) return true
        
        // Check temperature
        val currentTemp = temperatureField?.text?.toDoubleOrNull()
        if (currentTemp != null && currentTemp != settings.state.temperature) return true
        
        // Check max context lines
        val currentLines = maxContextLinesField?.text?.toIntOrNull()
        if (currentLines != null && currentLines != settings.state.maxContextLines) return true
        
        return super.isModified()
    }
    
    override fun apply() {
        super.apply()
        
        // Save auth token securely
        val token = String(authTokenField?.password ?: charArrayOf())
        settings.setAuthToken(token)
        
        // Save temperature
        temperatureField?.text?.toDoubleOrNull()?.let { temp ->
            if (temp in 0.0..2.0) {
                settings.state.temperature = temp
            }
        }
        
        // Save max context lines
        maxContextLinesField?.text?.toIntOrNull()?.let { lines ->
            if (lines > 0) {
                settings.state.maxContextLines = lines
            }
        }
    }
    
    override fun reset() {
        super.reset()
        
        // Load auth token from secure storage
        authTokenField?.text = settings.getAuthToken()
        
        // Load other values
        temperatureField?.text = settings.state.temperature.toString()
        maxContextLinesField?.text = settings.state.maxContextLines.toString()
    }
    
    private fun testConnection() {
        // TODO: Implement connection test with notification
        com.intellij.openapi.ui.Messages.showInfoMessage(
            "Connection test would run here.\nEndpoint: ${apiEndpointField?.text}",
            "Test Connection"
        )
    }
    
    private fun clearAuthToken() {
        authTokenField?.text = ""
        settings.setAuthToken("")
        com.intellij.openapi.ui.Messages.showInfoMessage(
            "Authentication token has been cleared.",
            "Token Cleared"
        )
    }
    
    override fun getDisplayName(): String = "Fabric AI"
    
    override fun createComponent(): JComponent? = createPanel()
}
