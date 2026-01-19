package com.fabric.plugin.ui

import com.fabric.plugin.FabricConstants
import com.fabric.plugin.services.FabricService
import com.fabric.plugin.settings.FabricSettings
import com.intellij.openapi.project.Project
import com.intellij.openapi.wm.StatusBar
import com.intellij.openapi.wm.StatusBarWidget
import com.intellij.openapi.wm.StatusBarWidgetFactory
import com.intellij.openapi.wm.ToolWindowManager
import com.intellij.openapi.wm.impl.status.EditorBasedWidget
import com.intellij.util.Consumer
import kotlinx.coroutines.*
import java.awt.Component
import java.awt.event.MouseEvent
import javax.swing.Icon

/**
 * Factory for Fabric status bar widget.
 */
class FabricStatusBarWidgetFactory : StatusBarWidgetFactory {
    
    override fun getId(): String = "FabricStatusBar"
    
    override fun getDisplayName(): String = "Fabric AI"
    
    override fun isAvailable(project: Project): Boolean {
        return FabricSettings.getInstance().state.showStatusBar
    }
    
    override fun createWidget(project: Project): StatusBarWidget {
        return FabricStatusBarWidget(project)
    }
    
    override fun disposeWidget(widget: StatusBarWidget) {
        // Widget handles its own disposal
    }
    
    override fun canBeEnabledOn(statusBar: StatusBar): Boolean = true
}

/**
 * Status bar widget showing Fabric connection status.
 */
class FabricStatusBarWidget(project: Project) : EditorBasedWidget(project), StatusBarWidget.MultipleTextValuesPresentation {
    
    companion object {
        const val ID = "FabricStatusBar"
    }
    
    private val scope = CoroutineScope(Dispatchers.Main + SupervisorJob())
    private var connectionStatus = ConnectionStatus.UNKNOWN
    
    enum class ConnectionStatus {
        CONNECTED, DISCONNECTED, CONNECTING, UNKNOWN
    }
    
    init {
        checkConnection()
    }
    
    override fun ID(): String = ID
    
    override fun getPresentation(): StatusBarWidget.WidgetPresentation = this
    
    override fun getTooltipText(): String {
        return when (connectionStatus) {
            ConnectionStatus.CONNECTED -> "Fabric AI - Connected. Click to open chat."
            ConnectionStatus.DISCONNECTED -> "Fabric AI - Disconnected. Click to configure."
            ConnectionStatus.CONNECTING -> "Fabric AI - Connecting..."
            ConnectionStatus.UNKNOWN -> "Fabric AI - Status unknown"
        }
    }
    
    override fun getClickConsumer(): Consumer<MouseEvent>? {
        return Consumer { event ->
            if (event.button == MouseEvent.BUTTON1) {
                // Left click - open chat
                val toolWindow = ToolWindowManager.getInstance(project)
                    .getToolWindow(FabricConstants.TOOL_WINDOW_ID)
                toolWindow?.show()
            } else if (event.button == MouseEvent.BUTTON3) {
                // Right click - open settings
                com.intellij.openapi.options.ShowSettingsUtil.getInstance()
                    .showSettingsDialog(project, "Fabric AI")
            }
        }
    }
    
    override fun getSelectedValue(): String {
        val icon = when (connectionStatus) {
            ConnectionStatus.CONNECTED -> "F"
            ConnectionStatus.DISCONNECTED -> "F!"
            ConnectionStatus.CONNECTING -> "F..."
            ConnectionStatus.UNKNOWN -> "F?"
        }
        return icon
    }
    
    override fun getIcon(): Icon? = null
    
    override fun getPopupStep(): com.intellij.openapi.ui.popup.ListPopupStep<*>? = null
    
    private fun checkConnection() {
        scope.launch {
            connectionStatus = ConnectionStatus.CONNECTING
            updateWidget()
            
            try {
                val result = withTimeout(5000) {
                    FabricService.getInstance().checkHealth()
                }
                
                connectionStatus = if (result.isSuccess) {
                    ConnectionStatus.CONNECTED
                } else {
                    ConnectionStatus.DISCONNECTED
                }
            } catch (e: Exception) {
                connectionStatus = ConnectionStatus.DISCONNECTED
            }
            
            updateWidget()
            
            // Schedule periodic checks
            while (isActive) {
                delay(60000) // Check every minute
                try {
                    val result = FabricService.getInstance().checkHealth()
                    connectionStatus = if (result.isSuccess) {
                        ConnectionStatus.CONNECTED
                    } else {
                        ConnectionStatus.DISCONNECTED
                    }
                    updateWidget()
                } catch (e: Exception) {
                    connectionStatus = ConnectionStatus.DISCONNECTED
                    updateWidget()
                }
            }
        }
    }
    
    private fun updateWidget() {
        myStatusBar?.updateWidget(ID())
    }
    
    override fun dispose() {
        scope.cancel()
        super.dispose()
    }
}
