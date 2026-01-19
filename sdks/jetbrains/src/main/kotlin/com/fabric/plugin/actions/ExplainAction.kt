package com.fabric.plugin.actions

import com.fabric.plugin.FabricConstants
import com.fabric.plugin.services.ChatService
import com.fabric.plugin.services.CodeAction
import com.fabric.plugin.services.CodeActionType
import com.intellij.openapi.actionSystem.AnAction
import com.intellij.openapi.actionSystem.AnActionEvent
import com.intellij.openapi.actionSystem.CommonDataKeys
import com.intellij.openapi.project.DumbAware
import com.intellij.openapi.wm.ToolWindowManager

/**
 * Action to explain selected code using Fabric AI.
 */
class ExplainAction : AnAction(), DumbAware {
    
    override fun actionPerformed(e: AnActionEvent) {
        val project = e.project ?: return
        val editor = e.getData(CommonDataKeys.EDITOR) ?: return
        val psiFile = e.getData(CommonDataKeys.PSI_FILE)
        
        val selectedText = editor.selectionModel.selectedText
        if (selectedText.isNullOrBlank()) {
            return
        }
        
        // Determine language from file
        val language = psiFile?.language?.id?.lowercase() ?: "text"
        
        // Get surrounding context
        val document = editor.document
        val selectionStart = editor.selectionModel.selectionStart
        val selectionEnd = editor.selectionModel.selectionEnd
        val startLine = document.getLineNumber(selectionStart)
        val endLine = document.getLineNumber(selectionEnd)
        
        val contextStart = maxOf(0, startLine - 10)
        val contextEnd = minOf(document.lineCount - 1, endLine + 10)
        val context = if (contextStart < startLine || contextEnd > endLine) {
            val startOffset = document.getLineStartOffset(contextStart)
            val endOffset = document.getLineEndOffset(contextEnd)
            document.getText(com.intellij.openapi.util.TextRange(startOffset, endOffset))
        } else {
            ""
        }
        
        // Create code action
        val action = CodeAction(
            type = CodeActionType.EXPLAIN,
            code = selectedText,
            language = language,
            context = context
        )
        
        // Execute action
        val chatService = ChatService.getInstance(project)
        chatService.executeCodeAction(action)
        
        // Open tool window
        val toolWindow = ToolWindowManager.getInstance(project)
            .getToolWindow(FabricConstants.TOOL_WINDOW_ID)
        toolWindow?.show()
    }
    
    override fun update(e: AnActionEvent) {
        val editor = e.getData(CommonDataKeys.EDITOR)
        val hasSelection = editor?.selectionModel?.hasSelection() == true
        e.presentation.isEnabledAndVisible = e.project != null && hasSelection
    }
}
