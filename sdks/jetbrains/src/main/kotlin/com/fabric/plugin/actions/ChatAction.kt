package com.fabric.plugin.actions

import com.fabric.plugin.FabricConstants
import com.intellij.openapi.actionSystem.AnAction
import com.intellij.openapi.actionSystem.AnActionEvent
import com.intellij.openapi.project.DumbAware
import com.intellij.openapi.wm.ToolWindowManager

/**
 * Action to open the Fabric chat tool window.
 */
class ChatAction : AnAction(), DumbAware {
    
    override fun actionPerformed(e: AnActionEvent) {
        val project = e.project ?: return
        
        val toolWindowManager = ToolWindowManager.getInstance(project)
        val toolWindow = toolWindowManager.getToolWindow(FabricConstants.TOOL_WINDOW_ID)
        
        toolWindow?.let { window ->
            if (!window.isVisible) {
                window.show()
            }
            window.activate(null)
        }
    }
    
    override fun update(e: AnActionEvent) {
        e.presentation.isEnabledAndVisible = e.project != null
    }
}
