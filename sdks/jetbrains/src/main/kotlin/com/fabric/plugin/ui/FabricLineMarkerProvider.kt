package com.fabric.plugin.ui

import com.fabric.plugin.FabricConstants
import com.fabric.plugin.services.ChatService
import com.fabric.plugin.services.CodeAction
import com.fabric.plugin.services.CodeActionType
import com.fabric.plugin.settings.FabricSettings
import com.intellij.codeInsight.daemon.GutterIconNavigationHandler
import com.intellij.codeInsight.daemon.LineMarkerInfo
import com.intellij.codeInsight.daemon.LineMarkerProvider
import com.intellij.icons.AllIcons
import com.intellij.openapi.actionSystem.ActionGroup
import com.intellij.openapi.actionSystem.ActionManager
import com.intellij.openapi.actionSystem.AnAction
import com.intellij.openapi.actionSystem.AnActionEvent
import com.intellij.openapi.actionSystem.DefaultActionGroup
import com.intellij.openapi.editor.markup.GutterIconRenderer
import com.intellij.openapi.ui.popup.JBPopupFactory
import com.intellij.openapi.wm.ToolWindowManager
import com.intellij.psi.PsiElement
import com.intellij.psi.PsiFile
import com.intellij.psi.util.elementType
import java.awt.event.MouseEvent
import javax.swing.Icon

/**
 * Line marker provider for showing Fabric AI gutter icons.
 * Shows icons on function/method declarations for quick AI actions.
 */
class FabricLineMarkerProvider : LineMarkerProvider {
    
    override fun getLineMarkerInfo(element: PsiElement): LineMarkerInfo<*>? {
        // Only show if enabled in settings
        if (!FabricSettings.getInstance().state.enableGutterIcons) {
            return null
        }
        
        // Check if element is a function/method declaration
        if (!isNavigableElement(element)) {
            return null
        }
        
        return LineMarkerInfo(
            element,
            element.textRange,
            AllIcons.Actions.IntentionBulb,
            { "Fabric AI Actions" },
            FabricGutterNavigationHandler(),
            GutterIconRenderer.Alignment.RIGHT,
            { "Fabric AI" }
        )
    }
    
    private fun isNavigableElement(element: PsiElement): Boolean {
        val elementTypeName = element.elementType?.toString()?.lowercase() ?: return false
        
        // Check for function/method declarations across different languages
        val functionTypes = listOf(
            "fun", "function", "method", "def", "fn",
            "fun_keyword", "function_keyword", "def_keyword",
            "method_declaration", "function_declaration"
        )
        
        return functionTypes.any { elementTypeName.contains(it) }
    }
}

/**
 * Handler for gutter icon clicks.
 */
class FabricGutterNavigationHandler : GutterIconNavigationHandler<PsiElement> {
    
    override fun navigate(e: MouseEvent, element: PsiElement) {
        val project = element.project
        
        // Get the full text of the element (function body)
        val text = element.text
        val language = element.containingFile?.language?.id?.lowercase() ?: "text"
        
        // Create action group
        val actionGroup = DefaultActionGroup().apply {
            add(createAction("Explain", CodeActionType.EXPLAIN, text, language, project))
            add(createAction("Fix", CodeActionType.FIX, text, language, project))
            add(createAction("Refactor", CodeActionType.REFACTOR, text, language, project))
            add(createAction("Review", CodeActionType.REVIEW, text, language, project))
            add(createAction("Generate Tests", CodeActionType.GENERATE_TESTS, text, language, project))
        }
        
        // Show popup
        val popup = JBPopupFactory.getInstance()
            .createActionGroupPopup(
                "Fabric AI",
                actionGroup,
                com.intellij.openapi.actionSystem.impl.SimpleDataContext.getProjectContext(project),
                JBPopupFactory.ActionSelectionAid.SPEEDSEARCH,
                false
            )
        
        popup.showInScreenCoordinates(e.component, e.locationOnScreen)
    }
    
    private fun createAction(
        name: String,
        actionType: CodeActionType,
        code: String,
        language: String,
        project: com.intellij.openapi.project.Project
    ): AnAction {
        return object : AnAction(name) {
            override fun actionPerformed(e: AnActionEvent) {
                val action = CodeAction(
                    type = actionType,
                    code = code,
                    language = language
                )
                
                val chatService = ChatService.getInstance(project)
                chatService.executeCodeAction(action)
                
                // Open tool window
                val toolWindow = ToolWindowManager.getInstance(project)
                    .getToolWindow(FabricConstants.TOOL_WINDOW_ID)
                toolWindow?.show()
            }
        }
    }
}
