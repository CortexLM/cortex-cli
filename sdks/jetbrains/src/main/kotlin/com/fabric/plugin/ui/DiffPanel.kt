package com.fabric.plugin.ui

import com.intellij.diff.DiffContentFactory
import com.intellij.diff.DiffManager
import com.intellij.diff.DiffRequestPanel
import com.intellij.diff.requests.SimpleDiffRequest
import com.intellij.icons.AllIcons
import com.intellij.openapi.Disposable
import com.intellij.openapi.application.ApplicationManager
import com.intellij.openapi.editor.Document
import com.intellij.openapi.editor.Editor
import com.intellij.openapi.fileEditor.FileEditorManager
import com.intellij.openapi.project.Project
import com.intellij.openapi.util.Disposer
import com.intellij.openapi.util.TextRange
import com.intellij.ui.JBColor
import com.intellij.ui.components.JBLabel
import com.intellij.util.ui.JBUI
import com.intellij.util.ui.UIUtil
import java.awt.BorderLayout
import java.awt.FlowLayout
import javax.swing.JButton
import javax.swing.JPanel

/**
 * Panel for showing code diff and applying changes.
 */
class DiffPanel(
    private val project: Project,
    private val originalCode: String,
    private val suggestedCode: String,
    private val language: String = "text",
    private val onApply: ((String) -> Unit)? = null,
    private val onReject: (() -> Unit)? = null
) : JPanel(BorderLayout()), Disposable {
    
    private val diffPanel: DiffRequestPanel
    
    init {
        border = JBUI.Borders.customLine(JBColor.border())
        background = UIUtil.getPanelBackground()
        
        // Header
        val headerPanel = JPanel(BorderLayout()).apply {
            border = JBUI.Borders.empty(8)
            background = JBColor(java.awt.Color(240, 240, 240), java.awt.Color(60, 60, 60))
            
            add(JBLabel("Suggested Changes").apply {
                font = font.deriveFont(java.awt.Font.BOLD)
            }, BorderLayout.WEST)
            
            val buttonPanel = JPanel(FlowLayout(FlowLayout.RIGHT, 4, 0)).apply {
                isOpaque = false
                
                add(JButton("Apply", AllIcons.Actions.Commit).apply {
                    addActionListener { applyChanges() }
                })
                
                add(JButton("Reject", AllIcons.Actions.Cancel).apply {
                    addActionListener { rejectChanges() }
                })
            }
            add(buttonPanel, BorderLayout.EAST)
        }
        
        // Diff view
        val diffContentFactory = DiffContentFactory.getInstance()
        val originalContent = diffContentFactory.create(project, originalCode)
        val suggestedContent = diffContentFactory.create(project, suggestedCode)
        
        val diffRequest = SimpleDiffRequest(
            "Suggested Changes",
            originalContent,
            suggestedContent,
            "Original",
            "Suggested"
        )
        
        diffPanel = DiffManager.getInstance().createRequestPanel(project, this, null)
        diffPanel.setRequest(diffRequest)
        
        add(headerPanel, BorderLayout.NORTH)
        add(diffPanel.component, BorderLayout.CENTER)
        
        Disposer.register(project, this)
    }
    
    private fun applyChanges() {
        onApply?.invoke(suggestedCode)
        
        // Try to apply to current editor
        val editor = FileEditorManager.getInstance(project).selectedTextEditor
        if (editor != null && editor.selectionModel.hasSelection()) {
            ApplicationManager.getApplication().runWriteAction {
                val document = editor.document
                val start = editor.selectionModel.selectionStart
                val end = editor.selectionModel.selectionEnd
                document.replaceString(start, end, suggestedCode)
            }
        }
    }
    
    private fun rejectChanges() {
        onReject?.invoke()
    }
    
    override fun dispose() {
        // Cleanup handled by Disposer
    }
    
    companion object {
        /**
         * Show diff dialog for code changes.
         */
        fun showDiff(
            project: Project,
            originalCode: String,
            suggestedCode: String,
            title: String = "Suggested Changes",
            language: String = "text",
            onApply: ((String) -> Unit)? = null
        ) {
            val diffContentFactory = DiffContentFactory.getInstance()
            val originalContent = diffContentFactory.create(project, originalCode)
            val suggestedContent = diffContentFactory.create(project, suggestedCode)
            
            val diffRequest = SimpleDiffRequest(
                title,
                originalContent,
                suggestedContent,
                "Original",
                "Suggested"
            )
            
            DiffManager.getInstance().showDiff(project, diffRequest)
        }
        
        /**
         * Apply code change to editor at selection.
         */
        fun applyToEditor(
            editor: Editor,
            newCode: String,
            range: TextRange? = null
        ) {
            val document = editor.document
            
            ApplicationManager.getApplication().runWriteAction {
                if (range != null) {
                    document.replaceString(range.startOffset, range.endOffset, newCode)
                } else if (editor.selectionModel.hasSelection()) {
                    val start = editor.selectionModel.selectionStart
                    val end = editor.selectionModel.selectionEnd
                    document.replaceString(start, end, newCode)
                } else {
                    // Insert at caret
                    val offset = editor.caretModel.offset
                    document.insertString(offset, newCode)
                }
            }
        }
    }
}

/**
 * Utility for managing inline diff in editor.
 */
class InlineDiffHelper(
    private val project: Project,
    private val editor: Editor
) {
    private val document: Document = editor.document
    private var originalContent: String? = null
    private var originalRange: TextRange? = null
    
    /**
     * Preview changes inline in the editor.
     */
    fun previewChanges(range: TextRange, newCode: String) {
        originalContent = document.getText(range)
        originalRange = range
        
        ApplicationManager.getApplication().runWriteAction {
            document.replaceString(range.startOffset, range.endOffset, newCode)
        }
        
        // Highlight the changed region
        val newRange = TextRange(range.startOffset, range.startOffset + newCode.length)
        highlightRange(newRange)
    }
    
    /**
     * Accept the previewed changes.
     */
    fun acceptChanges() {
        originalContent = null
        originalRange = null
        clearHighlights()
    }
    
    /**
     * Revert to original content.
     */
    fun revertChanges() {
        val content = originalContent ?: return
        val range = originalRange ?: return
        
        ApplicationManager.getApplication().runWriteAction {
            // Calculate current range based on potential changes
            val currentEnd = range.startOffset + (document.textLength - 
                (originalRange?.let { document.textLength } ?: 0) + 
                content.length)
            
            if (currentEnd <= document.textLength) {
                document.replaceString(range.startOffset, currentEnd, content)
            }
        }
        
        originalContent = null
        originalRange = null
        clearHighlights()
    }
    
    private fun highlightRange(range: TextRange) {
        // Add visual highlighting for the changed range
        val markupModel = editor.markupModel
        val textAttributes = com.intellij.openapi.editor.markup.TextAttributes().apply {
            backgroundColor = JBColor(
                java.awt.Color(220, 255, 220),
                java.awt.Color(40, 60, 40)
            )
        }
        
        markupModel.addRangeHighlighter(
            range.startOffset,
            range.endOffset,
            com.intellij.openapi.editor.markup.HighlighterLayer.SELECTION,
            textAttributes,
            com.intellij.openapi.editor.markup.HighlighterTargetArea.EXACT_RANGE
        )
    }
    
    private fun clearHighlights() {
        editor.markupModel.removeAllHighlighters()
    }
}
