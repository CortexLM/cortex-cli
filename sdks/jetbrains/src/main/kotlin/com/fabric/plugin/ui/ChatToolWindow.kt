package com.fabric.plugin.ui

import com.fabric.plugin.FabricConstants
import com.fabric.plugin.services.ChatService
import com.intellij.openapi.project.DumbAware
import com.intellij.openapi.project.Project
import com.intellij.openapi.wm.ToolWindow
import com.intellij.openapi.wm.ToolWindowFactory
import com.intellij.ui.content.ContentFactory

/**
 * Factory for creating the Fabric chat tool window.
 */
class ChatToolWindowFactory : ToolWindowFactory, DumbAware {
    
    override fun createToolWindowContent(project: Project, toolWindow: ToolWindow) {
        val chatService = ChatService.getInstance(project)
        val chatPanel = ChatPanel(project, chatService)
        
        val contentFactory = ContentFactory.getInstance()
        val content = contentFactory.createContent(chatPanel, "Chat", false)
        
        toolWindow.contentManager.addContent(content)
        
        // Set tool window properties
        toolWindow.setToHideOnEmptyContent(false)
        toolWindow.stripeTitle = FabricConstants.TOOL_WINDOW_ID
    }
    
    override fun shouldBeAvailable(project: Project): Boolean = true
    
    override fun isDoNotActivateOnStart(): Boolean = true
}
