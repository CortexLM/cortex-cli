package com.fabric.plugin.intentions

import com.fabric.plugin.FabricConstants
import com.fabric.plugin.services.ChatService
import com.fabric.plugin.services.CodeAction
import com.fabric.plugin.services.CodeActionType
import com.intellij.codeInsight.intention.IntentionAction
import com.intellij.codeInsight.intention.PsiElementBaseIntentionAction
import com.intellij.openapi.editor.Editor
import com.intellij.openapi.project.Project
import com.intellij.openapi.wm.ToolWindowManager
import com.intellij.psi.PsiElement
import com.intellij.psi.PsiFile

/**
 * Base class for Fabric AI intentions.
 */
abstract class FabricBaseIntention : PsiElementBaseIntentionAction(), IntentionAction {
    
    abstract val actionType: CodeActionType
    abstract override fun getText(): String
    abstract override fun getFamilyName(): String
    
    override fun isAvailable(project: Project, editor: Editor?, element: PsiElement): Boolean {
        // Available when there's a selection or cursor is inside a meaningful element
        if (editor == null) return false
        
        if (editor.selectionModel.hasSelection()) {
            return true
        }
        
        // Check if cursor is in a function, class, or other meaningful structure
        return findContainingStructure(element) != null
    }
    
    override fun invoke(project: Project, editor: Editor?, element: PsiElement) {
        if (editor == null) return
        
        val code: String
        val language = element.containingFile?.language?.id?.lowercase() ?: "text"
        
        // Get selected text or containing structure
        if (editor.selectionModel.hasSelection()) {
            code = editor.selectionModel.selectedText ?: return
        } else {
            val structure = findContainingStructure(element) ?: return
            code = structure.text
        }
        
        // Get context
        val document = editor.document
        val context = getContext(element, document)
        
        // Execute action
        val action = CodeAction(
            type = actionType,
            code = code,
            language = language,
            context = context
        )
        
        val chatService = ChatService.getInstance(project)
        chatService.executeCodeAction(action)
        
        // Open tool window
        val toolWindow = ToolWindowManager.getInstance(project)
            .getToolWindow(FabricConstants.TOOL_WINDOW_ID)
        toolWindow?.show()
    }
    
    private fun findContainingStructure(element: PsiElement): PsiElement? {
        var current: PsiElement? = element
        
        while (current != null) {
            val typeName = current.javaClass.simpleName.lowercase()
            
            // Check for common structure types
            if (typeName.contains("function") ||
                typeName.contains("method") ||
                typeName.contains("class") ||
                typeName.contains("fun") ||
                typeName.contains("def")) {
                return current
            }
            
            current = current.parent
        }
        
        return null
    }
    
    private fun getContext(element: PsiElement, document: com.intellij.openapi.editor.Document): String {
        val file = element.containingFile ?: return ""
        val offset = element.textOffset
        val line = document.getLineNumber(offset)
        
        val startLine = maxOf(0, line - 10)
        val endLine = minOf(document.lineCount - 1, line + 10)
        
        if (startLine == line && endLine == line) return ""
        
        val startOffset = document.getLineStartOffset(startLine)
        val endOffset = document.getLineEndOffset(endLine)
        
        return document.getText(com.intellij.openapi.util.TextRange(startOffset, endOffset))
    }
    
    override fun startInWriteAction(): Boolean = false
}

/**
 * Intention to explain code with Fabric AI.
 */
class FabricExplainIntention : FabricBaseIntention() {
    override val actionType: CodeActionType = CodeActionType.EXPLAIN
    override fun getText(): String = "Explain with Fabric AI"
    override fun getFamilyName(): String = "Fabric AI Explanations"
}

/**
 * Intention to fix code with Fabric AI.
 */
class FabricFixIntention : FabricBaseIntention() {
    override val actionType: CodeActionType = CodeActionType.FIX
    override fun getText(): String = "Fix with Fabric AI"
    override fun getFamilyName(): String = "Fabric AI Fixes"
}

/**
 * Intention to refactor code with Fabric AI.
 */
class FabricRefactorIntention : FabricBaseIntention() {
    override val actionType: CodeActionType = CodeActionType.REFACTOR
    override fun getText(): String = "Refactor with Fabric AI"
    override fun getFamilyName(): String = "Fabric AI Refactoring"
}

/**
 * Intention to review code with Fabric AI.
 */
class FabricReviewIntention : FabricBaseIntention() {
    override val actionType: CodeActionType = CodeActionType.REVIEW
    override fun getText(): String = "Review with Fabric AI"
    override fun getFamilyName(): String = "Fabric AI Reviews"
}

/**
 * Intention to generate tests with Fabric AI.
 */
class FabricGenerateTestsIntention : FabricBaseIntention() {
    override val actionType: CodeActionType = CodeActionType.GENERATE_TESTS
    override fun getText(): String = "Generate Tests with Fabric AI"
    override fun getFamilyName(): String = "Fabric AI Test Generation"
}
