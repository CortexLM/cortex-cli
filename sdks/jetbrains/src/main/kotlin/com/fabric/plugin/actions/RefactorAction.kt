package com.fabric.plugin.actions

import com.fabric.plugin.FabricConstants
import com.fabric.plugin.services.ChatService
import com.fabric.plugin.services.CodeAction
import com.fabric.plugin.services.CodeActionType
import com.intellij.openapi.actionSystem.AnAction
import com.intellij.openapi.actionSystem.AnActionEvent
import com.intellij.openapi.actionSystem.CommonDataKeys
import com.intellij.openapi.project.DumbAware
import com.intellij.openapi.ui.Messages
import com.intellij.openapi.wm.ToolWindowManager

/**
 * Action to refactor selected code using Fabric AI.
 */
class RefactorAction : AnAction(), DumbAware {
    
    override fun actionPerformed(e: AnActionEvent) {
        val project = e.project ?: return
        val editor = e.getData(CommonDataKeys.EDITOR) ?: return
        val psiFile = e.getData(CommonDataKeys.PSI_FILE)
        
        val selectedText = editor.selectionModel.selectedText
        if (selectedText.isNullOrBlank()) {
            return
        }
        
        val language = psiFile?.language?.id?.lowercase() ?: "text"
        
        // Optionally ask for refactoring instructions
        val instructions = Messages.showInputDialog(
            project,
            "Enter specific refactoring instructions (optional):",
            "Refactor with Fabric AI",
            null,
            "",
            null
        ) ?: ""
        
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
        
        val action = CodeAction(
            type = CodeActionType.REFACTOR,
            code = selectedText,
            language = language,
            context = context,
            instructions = instructions.ifBlank { 
                "Improve code structure, readability, and maintainability while preserving functionality." 
            }
        )
        
        val chatService = ChatService.getInstance(project)
        chatService.executeCodeAction(action)
        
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

/**
 * Action to review selected code using Fabric AI.
 */
class ReviewAction : AnAction(), DumbAware {
    
    override fun actionPerformed(e: AnActionEvent) {
        val project = e.project ?: return
        val editor = e.getData(CommonDataKeys.EDITOR) ?: return
        val psiFile = e.getData(CommonDataKeys.PSI_FILE)
        
        val selectedText = editor.selectionModel.selectedText
        if (selectedText.isNullOrBlank()) {
            return
        }
        
        val language = psiFile?.language?.id?.lowercase() ?: "text"
        
        val action = CodeAction(
            type = CodeActionType.REVIEW,
            code = selectedText,
            language = language,
            instructions = "Provide a comprehensive code review covering code quality, potential bugs, performance, security, and suggestions for improvement."
        )
        
        val chatService = ChatService.getInstance(project)
        chatService.executeCodeAction(action)
        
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

/**
 * Action to generate tests for selected code using Fabric AI.
 */
class GenerateTestsAction : AnAction(), DumbAware {
    
    override fun actionPerformed(e: AnActionEvent) {
        val project = e.project ?: return
        val editor = e.getData(CommonDataKeys.EDITOR) ?: return
        val psiFile = e.getData(CommonDataKeys.PSI_FILE)
        
        val selectedText = editor.selectionModel.selectedText
        if (selectedText.isNullOrBlank()) {
            return
        }
        
        val language = psiFile?.language?.id?.lowercase() ?: "text"
        
        // Determine test framework based on language
        val testFramework = when (language) {
            "kotlin" -> "JUnit 5 with Kotlin"
            "java" -> "JUnit 5"
            "python" -> "pytest"
            "javascript", "typescript" -> "Jest"
            "rust" -> "Rust's built-in test framework"
            "go" -> "Go's testing package"
            else -> "appropriate testing framework"
        }
        
        val action = CodeAction(
            type = CodeActionType.GENERATE_TESTS,
            code = selectedText,
            language = language,
            instructions = "Generate comprehensive unit tests using $testFramework. Include tests for edge cases, error handling, and typical use cases."
        )
        
        val chatService = ChatService.getInstance(project)
        chatService.executeCodeAction(action)
        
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

/**
 * Action to open Fabric settings.
 */
class OpenSettingsAction : AnAction(), DumbAware {
    
    override fun actionPerformed(e: AnActionEvent) {
        val project = e.project ?: return
        
        com.intellij.openapi.options.ShowSettingsUtil.getInstance()
            .showSettingsDialog(project, "Fabric AI")
    }
    
    override fun update(e: AnActionEvent) {
        e.presentation.isEnabledAndVisible = true
    }
}

/**
 * Quick action popup for Fabric commands.
 */
class QuickAction : AnAction(), DumbAware {
    
    override fun actionPerformed(e: AnActionEvent) {
        val project = e.project ?: return
        val editor = e.getData(CommonDataKeys.EDITOR) ?: return
        
        val popup = com.intellij.openapi.ui.popup.JBPopupFactory.getInstance()
            .createActionGroupPopup(
                "Fabric AI",
                com.intellij.openapi.actionSystem.ActionManager.getInstance()
                    .getAction("Fabric.ActionGroup") as com.intellij.openapi.actionSystem.ActionGroup,
                e.dataContext,
                com.intellij.openapi.ui.popup.JBPopupFactory.ActionSelectionAid.SPEEDSEARCH,
                false
            )
        
        popup.showInBestPositionFor(editor)
    }
    
    override fun update(e: AnActionEvent) {
        e.presentation.isEnabledAndVisible = e.project != null && e.getData(CommonDataKeys.EDITOR) != null
    }
}
