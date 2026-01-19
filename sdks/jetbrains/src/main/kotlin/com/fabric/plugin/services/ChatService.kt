package com.fabric.plugin.services

import com.intellij.openapi.Disposable
import com.intellij.openapi.components.Service
import com.intellij.openapi.diagnostic.Logger
import com.intellij.openapi.project.Project
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.*
import java.time.Instant
import java.util.UUID
import java.util.concurrent.ConcurrentHashMap

/**
 * Project-level service for managing chat state and conversations.
 */
@Service(Service.Level.PROJECT)
class ChatService(private val project: Project) : Disposable {
    
    companion object {
        private val LOG = Logger.getInstance(ChatService::class.java)
        
        fun getInstance(project: Project): ChatService =
            project.getService(ChatService::class.java)
    }
    
    private val scope = CoroutineScope(Dispatchers.Default + SupervisorJob())
    private val fabricService = FabricService.getInstance()
    
    // State
    private val _conversations = MutableStateFlow<Map<String, Conversation>>(emptyMap())
    val conversations: StateFlow<Map<String, Conversation>> = _conversations.asStateFlow()
    
    private val _activeConversationId = MutableStateFlow<String?>(null)
    val activeConversationId: StateFlow<String?> = _activeConversationId.asStateFlow()
    
    private val _isLoading = MutableStateFlow(false)
    val isLoading: StateFlow<Boolean> = _isLoading.asStateFlow()
    
    private val _error = MutableStateFlow<String?>(null)
    val error: StateFlow<String?> = _error.asStateFlow()
    
    private val streamingJobs = ConcurrentHashMap<String, Job>()
    
    val activeConversation: Conversation?
        get() = _activeConversationId.value?.let { _conversations.value[it] }
    
    init {
        // Create a default conversation
        createConversation("Default")
    }
    
    /**
     * Create a new conversation.
     */
    fun createConversation(title: String = "New Chat"): String {
        val id = UUID.randomUUID().toString()
        val conversation = Conversation(
            id = id,
            title = title,
            messages = emptyList(),
            createdAt = Instant.now(),
            updatedAt = Instant.now()
        )
        
        _conversations.update { it + (id to conversation) }
        _activeConversationId.value = id
        
        LOG.info("Created new conversation: $id")
        return id
    }
    
    /**
     * Switch to a different conversation.
     */
    fun switchConversation(conversationId: String) {
        if (_conversations.value.containsKey(conversationId)) {
            _activeConversationId.value = conversationId
            LOG.info("Switched to conversation: $conversationId")
        }
    }
    
    /**
     * Delete a conversation.
     */
    fun deleteConversation(conversationId: String) {
        streamingJobs[conversationId]?.cancel()
        streamingJobs.remove(conversationId)
        
        _conversations.update { it - conversationId }
        
        if (_activeConversationId.value == conversationId) {
            _activeConversationId.value = _conversations.value.keys.firstOrNull()
        }
        
        LOG.info("Deleted conversation: $conversationId")
    }
    
    /**
     * Clear the active conversation.
     */
    fun clearActiveConversation() {
        val id = _activeConversationId.value ?: return
        
        streamingJobs[id]?.cancel()
        streamingJobs.remove(id)
        
        _conversations.update { conversations ->
            conversations[id]?.let { conv ->
                conversations + (id to conv.copy(
                    messages = emptyList(),
                    updatedAt = Instant.now()
                ))
            } ?: conversations
        }
        
        LOG.info("Cleared conversation: $id")
    }
    
    /**
     * Send a message in the active conversation.
     */
    fun sendMessage(content: String, streaming: Boolean = true) {
        val conversationId = _activeConversationId.value ?: return
        
        scope.launch {
            try {
                _isLoading.value = true
                _error.value = null
                
                // Add user message
                val userMessage = Message(
                    id = UUID.randomUUID().toString(),
                    role = MessageRole.USER,
                    content = content,
                    timestamp = Instant.now()
                )
                
                addMessage(conversationId, userMessage)
                
                // Get conversation history for context
                val conversation = _conversations.value[conversationId] ?: return@launch
                val chatMessages = conversation.messages.map { msg ->
                    ChatMessage(
                        role = when (msg.role) {
                            MessageRole.USER -> "user"
                            MessageRole.ASSISTANT -> "assistant"
                            MessageRole.SYSTEM -> "system"
                        },
                        content = msg.content
                    )
                }
                
                val request = ChatRequest(
                    messages = chatMessages,
                    stream = streaming
                )
                
                if (streaming) {
                    sendStreamingMessage(conversationId, request)
                } else {
                    sendNonStreamingMessage(conversationId, request)
                }
                
            } catch (e: CancellationException) {
                LOG.info("Message sending cancelled")
            } catch (e: Exception) {
                LOG.error("Failed to send message", e)
                _error.value = e.message ?: "Failed to send message"
            } finally {
                _isLoading.value = false
            }
        }
    }
    
    private suspend fun sendNonStreamingMessage(conversationId: String, request: ChatRequest) {
        val response = fabricService.chat(request).getOrThrow()
        
        val assistantMessage = Message(
            id = UUID.randomUUID().toString(),
            role = MessageRole.ASSISTANT,
            content = response.content,
            timestamp = Instant.now()
        )
        
        addMessage(conversationId, assistantMessage)
    }
    
    private fun sendStreamingMessage(conversationId: String, request: ChatRequest) {
        // Cancel any existing streaming job for this conversation
        streamingJobs[conversationId]?.cancel()
        
        val messageId = UUID.randomUUID().toString()
        val contentBuilder = StringBuilder()
        
        // Create placeholder message
        val placeholderMessage = Message(
            id = messageId,
            role = MessageRole.ASSISTANT,
            content = "",
            timestamp = Instant.now(),
            isStreaming = true
        )
        
        addMessage(conversationId, placeholderMessage)
        
        val job = scope.launch {
            try {
                fabricService.chatStream(request)
                    .catch { e ->
                        LOG.error("Streaming error", e)
                        _error.value = e.message ?: "Streaming error"
                    }
                    .collect { chunk ->
                        contentBuilder.append(chunk.content)
                        
                        updateMessage(conversationId, messageId) { msg ->
                            msg.copy(
                                content = contentBuilder.toString(),
                                isStreaming = !chunk.done
                            )
                        }
                    }
            } finally {
                // Ensure streaming flag is cleared
                updateMessage(conversationId, messageId) { msg ->
                    msg.copy(isStreaming = false)
                }
                streamingJobs.remove(conversationId)
            }
        }
        
        streamingJobs[conversationId] = job
    }
    
    /**
     * Stop the current streaming response.
     */
    fun stopStreaming() {
        val conversationId = _activeConversationId.value ?: return
        
        streamingJobs[conversationId]?.cancel()
        streamingJobs.remove(conversationId)
        
        // Update any streaming messages
        _conversations.update { conversations ->
            conversations[conversationId]?.let { conv ->
                val updatedMessages = conv.messages.map { msg ->
                    if (msg.isStreaming) msg.copy(isStreaming = false) else msg
                }
                conversations + (conversationId to conv.copy(
                    messages = updatedMessages,
                    updatedAt = Instant.now()
                ))
            } ?: conversations
        }
        
        _isLoading.value = false
        LOG.info("Stopped streaming for conversation: $conversationId")
    }
    
    /**
     * Execute a code action and add result to chat.
     */
    fun executeCodeAction(action: CodeAction, streaming: Boolean = true) {
        val conversationId = _activeConversationId.value ?: createConversation("Code ${action.type.name.lowercase()}")
        
        scope.launch {
            try {
                _isLoading.value = true
                _error.value = null
                
                // Add user message with code context
                val userMessage = Message(
                    id = UUID.randomUUID().toString(),
                    role = MessageRole.USER,
                    content = "${action.type.name.lowercase()} this code:\n```${action.language}\n${action.code}\n```",
                    timestamp = Instant.now()
                )
                
                addMessage(conversationId, userMessage)
                
                if (streaming) {
                    val messageId = UUID.randomUUID().toString()
                    val contentBuilder = StringBuilder()
                    
                    val placeholderMessage = Message(
                        id = messageId,
                        role = MessageRole.ASSISTANT,
                        content = "",
                        timestamp = Instant.now(),
                        isStreaming = true
                    )
                    
                    addMessage(conversationId, placeholderMessage)
                    
                    fabricService.executeActionStream(action)
                        .catch { e ->
                            LOG.error("Action streaming error", e)
                            _error.value = e.message ?: "Action failed"
                        }
                        .collect { chunk ->
                            contentBuilder.append(chunk.content)
                            
                            updateMessage(conversationId, messageId) { msg ->
                                msg.copy(
                                    content = contentBuilder.toString(),
                                    isStreaming = !chunk.done
                                )
                            }
                        }
                } else {
                    val response = fabricService.executeAction(action).getOrThrow()
                    
                    val assistantMessage = Message(
                        id = UUID.randomUUID().toString(),
                        role = MessageRole.ASSISTANT,
                        content = response.content,
                        timestamp = Instant.now(),
                        codeBlocks = response.suggestedCode
                    )
                    
                    addMessage(conversationId, assistantMessage)
                }
                
            } catch (e: CancellationException) {
                LOG.info("Code action cancelled")
            } catch (e: Exception) {
                LOG.error("Failed to execute code action", e)
                _error.value = e.message ?: "Failed to execute action"
            } finally {
                _isLoading.value = false
            }
        }
    }
    
    private fun addMessage(conversationId: String, message: Message) {
        _conversations.update { conversations ->
            conversations[conversationId]?.let { conv ->
                conversations + (conversationId to conv.copy(
                    messages = conv.messages + message,
                    updatedAt = Instant.now()
                ))
            } ?: conversations
        }
    }
    
    private fun updateMessage(
        conversationId: String,
        messageId: String,
        transform: (Message) -> Message
    ) {
        _conversations.update { conversations ->
            conversations[conversationId]?.let { conv ->
                val updatedMessages = conv.messages.map { msg ->
                    if (msg.id == messageId) transform(msg) else msg
                }
                conversations + (conversationId to conv.copy(
                    messages = updatedMessages,
                    updatedAt = Instant.now()
                ))
            } ?: conversations
        }
    }
    
    override fun dispose() {
        streamingJobs.values.forEach { it.cancel() }
        streamingJobs.clear()
        scope.cancel()
    }
}

// Data models

data class Conversation(
    val id: String,
    val title: String,
    val messages: List<Message>,
    val createdAt: Instant,
    val updatedAt: Instant
)

data class Message(
    val id: String,
    val role: MessageRole,
    val content: String,
    val timestamp: Instant,
    val isStreaming: Boolean = false,
    val codeBlocks: List<String> = emptyList()
)

enum class MessageRole {
    USER, ASSISTANT, SYSTEM
}
