package com.fabric.plugin.ui

import com.fabric.plugin.services.ChatService
import com.fabric.plugin.services.Conversation
import com.fabric.plugin.services.Message
import com.fabric.plugin.services.MessageRole
import com.intellij.icons.AllIcons
import com.intellij.openapi.Disposable
import com.intellij.openapi.application.ApplicationManager
import com.intellij.openapi.editor.colors.EditorColorsManager
import com.intellij.openapi.fileEditor.FileEditorManager
import com.intellij.openapi.project.Project
import com.intellij.openapi.util.Disposer
import com.intellij.ui.JBColor
import com.intellij.ui.components.JBLabel
import com.intellij.ui.components.JBScrollPane
import com.intellij.ui.components.JBTextArea
import com.intellij.util.ui.JBUI
import com.intellij.util.ui.UIUtil
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.collectLatest
import java.awt.*
import java.awt.event.KeyAdapter
import java.awt.event.KeyEvent
import javax.swing.*
import javax.swing.border.EmptyBorder

/**
 * Main chat panel UI component.
 */
class ChatPanel(
    private val project: Project,
    private val chatService: ChatService
) : JPanel(BorderLayout()), Disposable {
    
    private val scope = CoroutineScope(Dispatchers.Main + SupervisorJob())
    
    private val messagesPanel = JPanel()
    private val messagesScrollPane: JBScrollPane
    private val inputArea: JBTextArea
    private val sendButton: JButton
    private val stopButton: JButton
    private val clearButton: JButton
    private val statusLabel: JBLabel
    
    init {
        border = JBUI.Borders.empty()
        background = UIUtil.getPanelBackground()
        
        // Messages panel
        messagesPanel.layout = BoxLayout(messagesPanel, BoxLayout.Y_AXIS)
        messagesPanel.background = UIUtil.getPanelBackground()
        messagesPanel.border = JBUI.Borders.empty(8)
        
        messagesScrollPane = JBScrollPane(messagesPanel).apply {
            border = JBUI.Borders.empty()
            verticalScrollBarPolicy = ScrollPaneConstants.VERTICAL_SCROLLBAR_AS_NEEDED
            horizontalScrollBarPolicy = ScrollPaneConstants.HORIZONTAL_SCROLLBAR_NEVER
        }
        
        // Input area
        inputArea = JBTextArea(3, 40).apply {
            lineWrap = true
            wrapStyleWord = true
            border = JBUI.Borders.empty(8)
            font = EditorColorsManager.getInstance().globalScheme.getFont(null)
        }
        
        inputArea.addKeyListener(object : KeyAdapter() {
            override fun keyPressed(e: KeyEvent) {
                if (e.keyCode == KeyEvent.VK_ENTER && !e.isShiftDown) {
                    e.consume()
                    sendMessage()
                }
            }
        })
        
        // Buttons
        sendButton = JButton("Send", AllIcons.Actions.Execute).apply {
            addActionListener { sendMessage() }
        }
        
        stopButton = JButton("Stop", AllIcons.Actions.Suspend).apply {
            isEnabled = false
            addActionListener { chatService.stopStreaming() }
        }
        
        clearButton = JButton(AllIcons.Actions.GC).apply {
            toolTipText = "Clear conversation"
            addActionListener { chatService.clearActiveConversation() }
        }
        
        // Status label
        statusLabel = JBLabel("Ready").apply {
            foreground = JBColor.GRAY
            font = font.deriveFont(Font.ITALIC, 11f)
        }
        
        // Layout
        val inputPanel = JPanel(BorderLayout()).apply {
            border = JBUI.Borders.customLine(JBColor.border(), 1, 0, 0, 0)
            
            add(JBScrollPane(inputArea).apply {
                border = JBUI.Borders.empty()
                preferredSize = Dimension(0, 80)
            }, BorderLayout.CENTER)
            
            val buttonPanel = JPanel(FlowLayout(FlowLayout.RIGHT, 4, 4)).apply {
                add(clearButton)
                add(stopButton)
                add(sendButton)
            }
            add(buttonPanel, BorderLayout.SOUTH)
        }
        
        val topPanel = createToolbar()
        
        add(topPanel, BorderLayout.NORTH)
        add(messagesScrollPane, BorderLayout.CENTER)
        add(inputPanel, BorderLayout.SOUTH)
        
        // Subscribe to state changes
        observeState()
        
        // Show empty state
        showEmptyState()
        
        Disposer.register(project, this)
    }
    
    private fun createToolbar(): JPanel {
        return JPanel(BorderLayout()).apply {
            border = JBUI.Borders.customLine(JBColor.border(), 0, 0, 1, 0)
            background = UIUtil.getPanelBackground()
            
            val titleLabel = JBLabel("Fabric AI Chat").apply {
                font = font.deriveFont(Font.BOLD)
                border = JBUI.Borders.empty(8)
            }
            
            val rightPanel = JPanel(FlowLayout(FlowLayout.RIGHT, 4, 4)).apply {
                add(JButton(AllIcons.General.Add).apply {
                    toolTipText = "New conversation"
                    addActionListener { chatService.createConversation() }
                })
                add(JButton(AllIcons.General.Settings).apply {
                    toolTipText = "Settings"
                    addActionListener {
                        com.intellij.openapi.options.ShowSettingsUtil.getInstance()
                            .showSettingsDialog(project, "Fabric AI")
                    }
                })
            }
            
            add(titleLabel, BorderLayout.WEST)
            add(statusLabel, BorderLayout.CENTER)
            add(rightPanel, BorderLayout.EAST)
        }
    }
    
    private fun observeState() {
        // Observe conversations
        scope.launch {
            chatService.conversations.collectLatest { conversations ->
                val activeId = chatService.activeConversationId.value
                activeId?.let { id ->
                    conversations[id]?.let { conversation ->
                        ApplicationManager.getApplication().invokeLater {
                            updateMessages(conversation)
                        }
                    }
                }
            }
        }
        
        // Observe loading state
        scope.launch {
            chatService.isLoading.collectLatest { isLoading ->
                ApplicationManager.getApplication().invokeLater {
                    sendButton.isEnabled = !isLoading
                    stopButton.isEnabled = isLoading
                    inputArea.isEnabled = !isLoading
                    statusLabel.text = if (isLoading) "Generating..." else "Ready"
                }
            }
        }
        
        // Observe errors
        scope.launch {
            chatService.error.collectLatest { error ->
                error?.let {
                    ApplicationManager.getApplication().invokeLater {
                        showError(it)
                    }
                }
            }
        }
    }
    
    private fun updateMessages(conversation: Conversation) {
        messagesPanel.removeAll()
        
        if (conversation.messages.isEmpty()) {
            showEmptyState()
        } else {
            for (message in conversation.messages) {
                messagesPanel.add(createMessageBubble(message))
                messagesPanel.add(Box.createVerticalStrut(8))
            }
        }
        
        messagesPanel.revalidate()
        messagesPanel.repaint()
        
        // Scroll to bottom
        SwingUtilities.invokeLater {
            val scrollBar = messagesScrollPane.verticalScrollBar
            scrollBar.value = scrollBar.maximum
        }
    }
    
    private fun showEmptyState() {
        messagesPanel.removeAll()
        
        val emptyPanel = JPanel(GridBagLayout()).apply {
            background = UIUtil.getPanelBackground()
            
            val label = JBLabel("Start a conversation by typing a message below").apply {
                foreground = JBColor.GRAY
                font = font.deriveFont(Font.ITALIC)
            }
            add(label)
        }
        
        messagesPanel.add(emptyPanel)
        messagesPanel.revalidate()
        messagesPanel.repaint()
    }
    
    private fun createMessageBubble(message: Message): JPanel {
        val isUser = message.role == MessageRole.USER
        
        return JPanel(BorderLayout()).apply {
            background = UIUtil.getPanelBackground()
            border = JBUI.Borders.empty(4)
            alignmentX = Component.LEFT_ALIGNMENT
            maximumSize = Dimension(Int.MAX_VALUE, Int.MAX_VALUE)
            
            // Header with role
            val headerPanel = JPanel(FlowLayout(FlowLayout.LEFT, 4, 0)).apply {
                background = UIUtil.getPanelBackground()
                
                val roleLabel = JBLabel(if (isUser) "You" else "Fabric").apply {
                    font = font.deriveFont(Font.BOLD, 12f)
                    foreground = if (isUser) JBColor.BLUE else JBColor(
                        Color(0, 128, 0),
                        Color(100, 200, 100)
                    )
                }
                add(roleLabel)
                
                if (message.isStreaming) {
                    add(JBLabel(AllIcons.Process.Step_1).apply {
                        toolTipText = "Streaming..."
                    })
                }
            }
            
            // Message content
            val contentArea = JTextPane().apply {
                contentType = "text/html"
                text = formatMessageContent(message.content)
                isEditable = false
                isOpaque = false
                border = JBUI.Borders.empty(4, 8)
                background = if (isUser) {
                    JBColor(Color(230, 240, 255), Color(40, 50, 70))
                } else {
                    JBColor(Color(240, 240, 240), Color(50, 50, 55))
                }
            }
            
            val contentPanel = JPanel(BorderLayout()).apply {
                background = contentArea.background
                border = BorderFactory.createCompoundBorder(
                    BorderFactory.createLineBorder(JBColor.border(), 1),
                    JBUI.Borders.empty()
                )
                add(contentArea, BorderLayout.CENTER)
            }
            
            // Action buttons for assistant messages
            if (!isUser && !message.isStreaming) {
                val actionsPanel = JPanel(FlowLayout(FlowLayout.RIGHT, 4, 0)).apply {
                    background = UIUtil.getPanelBackground()
                    
                    add(JButton(AllIcons.Actions.Copy).apply {
                        toolTipText = "Copy to clipboard"
                        preferredSize = Dimension(24, 24)
                        addActionListener {
                            val clipboard = Toolkit.getDefaultToolkit().systemClipboard
                            clipboard.setContents(
                                java.awt.datatransfer.StringSelection(message.content),
                                null
                            )
                        }
                    })
                    
                    if (message.codeBlocks.isNotEmpty()) {
                        add(JButton(AllIcons.Actions.MenuPaste).apply {
                            toolTipText = "Insert code to editor"
                            preferredSize = Dimension(24, 24)
                            addActionListener {
                                insertCodeToEditor(message.codeBlocks.first())
                            }
                        })
                    }
                }
                
                add(actionsPanel, BorderLayout.SOUTH)
            }
            
            add(headerPanel, BorderLayout.NORTH)
            add(contentPanel, BorderLayout.CENTER)
        }
    }
    
    private fun formatMessageContent(content: String): String {
        // Simple markdown to HTML conversion
        val escaped = content
            .replace("&", "&amp;")
            .replace("<", "&lt;")
            .replace(">", "&gt;")
        
        // Convert code blocks
        val withCodeBlocks = escaped.replace(
            Regex("```(\\w+)?\\n([\\s\\S]*?)```")
        ) { match ->
            val lang = match.groupValues[1]
            val code = match.groupValues[2]
            "<pre style='background-color: #2b2b2b; color: #a9b7c6; padding: 8px; border-radius: 4px;'><code>$code</code></pre>"
        }
        
        // Convert inline code
        val withInlineCode = withCodeBlocks.replace(
            Regex("`([^`]+)`")
        ) { match ->
            "<code style='background-color: #e0e0e0; padding: 2px 4px; border-radius: 2px;'>${match.groupValues[1]}</code>"
        }
        
        // Convert bold
        val withBold = withInlineCode.replace(
            Regex("\\*\\*([^*]+)\\*\\*")
        ) { match ->
            "<b>${match.groupValues[1]}</b>"
        }
        
        // Convert line breaks
        val withLineBreaks = withBold.replace("\n", "<br>")
        
        return "<html><body style='font-family: sans-serif; font-size: 12px;'>$withLineBreaks</body></html>"
    }
    
    private fun sendMessage() {
        val text = inputArea.text.trim()
        if (text.isBlank()) return
        
        inputArea.text = ""
        chatService.sendMessage(text)
    }
    
    private fun insertCodeToEditor(code: String) {
        val editor = FileEditorManager.getInstance(project).selectedTextEditor ?: return
        
        ApplicationManager.getApplication().runWriteAction {
            val document = editor.document
            val offset = editor.caretModel.offset
            document.insertString(offset, code)
        }
    }
    
    private fun showError(error: String) {
        val errorPanel = JPanel(BorderLayout()).apply {
            background = JBColor(Color(255, 200, 200), Color(100, 50, 50))
            border = JBUI.Borders.empty(8)
            
            add(JBLabel("Error: $error").apply {
                foreground = JBColor.RED
            }, BorderLayout.CENTER)
        }
        
        messagesPanel.add(errorPanel)
        messagesPanel.add(Box.createVerticalStrut(8))
        messagesPanel.revalidate()
        messagesPanel.repaint()
    }
    
    override fun dispose() {
        scope.cancel()
    }
}
