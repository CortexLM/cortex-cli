package com.fabric.plugin.services

import com.fabric.plugin.FabricConstants
import com.fabric.plugin.settings.FabricSettings
import com.intellij.openapi.Disposable
import com.intellij.openapi.application.ApplicationManager
import com.intellij.openapi.components.Service
import com.intellij.openapi.diagnostic.Logger
import io.ktor.client.*
import io.ktor.client.call.*
import io.ktor.client.engine.cio.*
import io.ktor.client.plugins.*
import io.ktor.client.plugins.contentnegotiation.*
import io.ktor.client.plugins.websocket.*
import io.ktor.client.request.*
import io.ktor.client.statement.*
import io.ktor.http.*
import io.ktor.serialization.kotlinx.json.*
import io.ktor.utils.io.*
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.*
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/**
 * Application-level service for Fabric API communication.
 * Handles HTTP requests, WebSocket connections, and streaming responses.
 */
@Service(Service.Level.APP)
class FabricService : Disposable {
    
    companion object {
        private val LOG = Logger.getInstance(FabricService::class.java)
        
        fun getInstance(): FabricService = 
            ApplicationManager.getApplication().getService(FabricService::class.java)
    }
    
    private val scope = CoroutineScope(Dispatchers.IO + SupervisorJob())
    
    private val json = Json {
        ignoreUnknownKeys = true
        isLenient = true
        encodeDefaults = true
        prettyPrint = false
    }
    
    private val client = HttpClient(CIO) {
        install(ContentNegotiation) {
            json(json)
        }
        
        install(WebSockets) {
            pingInterval = 30_000
        }
        
        install(HttpTimeout) {
            requestTimeoutMillis = FabricConstants.DEFAULT_TIMEOUT_MS
            connectTimeoutMillis = 10_000
            socketTimeoutMillis = FabricConstants.DEFAULT_TIMEOUT_MS
        }
        
        defaultRequest {
            contentType(ContentType.Application.Json)
        }
    }
    
    private val settings: FabricSettings
        get() = FabricSettings.getInstance()
    
    private val baseUrl: String
        get() = settings.state.apiEndpoint.ifBlank { FabricConstants.DEFAULT_API_ENDPOINT }
    
    /**
     * Check if the Fabric API is accessible.
     */
    suspend fun checkHealth(): Result<HealthResponse> = runCatching {
        val response = client.get("$baseUrl${FabricConstants.API_HEALTH}") {
            applyAuth()
        }
        
        if (response.status.isSuccess()) {
            response.body<HealthResponse>()
        } else {
            throw FabricApiException("Health check failed: ${response.status}")
        }
    }
    
    /**
     * Get available models from the API.
     */
    suspend fun getModels(): Result<List<ModelInfo>> = runCatching {
        val response = client.get("$baseUrl${FabricConstants.API_MODELS}") {
            applyAuth()
        }
        
        if (response.status.isSuccess()) {
            response.body<ModelsResponse>().models
        } else {
            throw FabricApiException("Failed to fetch models: ${response.status}")
        }
    }
    
    /**
     * Send a chat message and receive a complete response.
     */
    suspend fun chat(request: ChatRequest): Result<ChatResponse> = runCatching {
        val response = client.post("$baseUrl${FabricConstants.API_CHAT}") {
            applyAuth()
            setBody(request)
        }
        
        if (response.status.isSuccess()) {
            response.body<ChatResponse>()
        } else {
            val error = response.bodyAsText()
            throw FabricApiException("Chat request failed: ${response.status} - $error")
        }
    }
    
    /**
     * Send a chat message and receive a streaming response.
     * Returns a Flow of response chunks.
     */
    fun chatStream(request: ChatRequest): Flow<StreamChunk> = flow {
        val response = client.preparePost("$baseUrl${FabricConstants.API_CHAT_STREAM}") {
            applyAuth()
            setBody(request)
        }.execute { httpResponse ->
            if (!httpResponse.status.isSuccess()) {
                val error = httpResponse.bodyAsText()
                throw FabricApiException("Stream request failed: ${httpResponse.status} - $error")
            }
            
            val channel: ByteReadChannel = httpResponse.body()
            val buffer = StringBuilder()
            
            while (!channel.isClosedForRead) {
                val chunk = channel.readUTF8Line() ?: continue
                
                if (chunk.startsWith("data: ")) {
                    val data = chunk.removePrefix("data: ")
                    if (data == "[DONE]") {
                        emit(StreamChunk(content = "", done = true))
                        break
                    }
                    
                    try {
                        val streamResponse = json.decodeFromString<StreamResponse>(data)
                        emit(StreamChunk(
                            content = streamResponse.content,
                            done = streamResponse.done
                        ))
                        
                        if (streamResponse.done) break
                    } catch (e: Exception) {
                        LOG.debug("Failed to parse stream chunk: $data", e)
                    }
                }
            }
        }
    }.flowOn(Dispatchers.IO)
    
    /**
     * Execute a code action (explain, fix, refactor, etc.).
     */
    suspend fun executeAction(action: CodeAction): Result<CodeActionResponse> = runCatching {
        val request = ChatRequest(
            messages = listOf(
                ChatMessage(role = "system", content = action.systemPrompt),
                ChatMessage(role = "user", content = action.buildPrompt())
            ),
            model = settings.state.defaultModel.ifBlank { FabricConstants.DEFAULT_MODEL },
            stream = false
        )
        
        val response = chat(request).getOrThrow()
        
        CodeActionResponse(
            action = action.type,
            content = response.content,
            suggestedCode = extractCodeBlocks(response.content)
        )
    }
    
    /**
     * Execute a code action with streaming response.
     */
    fun executeActionStream(action: CodeAction): Flow<StreamChunk> {
        val request = ChatRequest(
            messages = listOf(
                ChatMessage(role = "system", content = action.systemPrompt),
                ChatMessage(role = "user", content = action.buildPrompt())
            ),
            model = settings.state.defaultModel.ifBlank { FabricConstants.DEFAULT_MODEL },
            stream = true
        )
        
        return chatStream(request)
    }
    
    /**
     * Extract code blocks from markdown response.
     */
    private fun extractCodeBlocks(content: String): List<String> {
        val codeBlockRegex = Regex("```(?:\\w+)?\\n([\\s\\S]*?)```")
        return codeBlockRegex.findAll(content)
            .map { it.groupValues[1].trim() }
            .toList()
    }
    
    private fun HttpRequestBuilder.applyAuth() {
        val token = settings.state.authToken
        if (token.isNotBlank()) {
            header(HttpHeaders.Authorization, "Bearer $token")
        }
    }
    
    override fun dispose() {
        scope.cancel()
        client.close()
    }
}

// Data classes for API communication

@Serializable
data class ChatRequest(
    val messages: List<ChatMessage>,
    val model: String = FabricConstants.DEFAULT_MODEL,
    val stream: Boolean = false,
    val temperature: Double = 0.7,
    val maxTokens: Int? = null
)

@Serializable
data class ChatMessage(
    val role: String,
    val content: String
)

@Serializable
data class ChatResponse(
    val id: String = "",
    val content: String,
    val model: String = "",
    val usage: UsageInfo? = null,
    val finishReason: String? = null
)

@Serializable
data class UsageInfo(
    val promptTokens: Int = 0,
    val completionTokens: Int = 0,
    val totalTokens: Int = 0
)

@Serializable
data class StreamResponse(
    val content: String = "",
    val done: Boolean = false
)

data class StreamChunk(
    val content: String,
    val done: Boolean = false
)

@Serializable
data class HealthResponse(
    val status: String,
    val version: String = "",
    val uptime: Long = 0
)

@Serializable
data class ModelsResponse(
    val models: List<ModelInfo>
)

@Serializable
data class ModelInfo(
    val id: String,
    val name: String,
    val provider: String = "",
    val contextLength: Int = 0
)

// Code Actions

enum class CodeActionType {
    EXPLAIN, FIX, REFACTOR, REVIEW, GENERATE_TESTS
}

data class CodeAction(
    val type: CodeActionType,
    val code: String,
    val language: String,
    val context: String = "",
    val instructions: String = ""
) {
    val systemPrompt: String
        get() = when (type) {
            CodeActionType.EXPLAIN -> """
                You are an expert code explainer. Provide clear, detailed explanations of the code.
                Focus on:
                - What the code does
                - How it works
                - Key concepts and patterns used
                - Potential issues or improvements
            """.trimIndent()
            
            CodeActionType.FIX -> """
                You are an expert code debugger. Analyze the code and suggest fixes.
                Focus on:
                - Identifying bugs and issues
                - Providing corrected code
                - Explaining what was wrong
                - Suggesting best practices
            """.trimIndent()
            
            CodeActionType.REFACTOR -> """
                You are an expert code refactorer. Suggest improvements to the code structure.
                Focus on:
                - Improving readability
                - Reducing complexity
                - Following best practices
                - Maintaining functionality
            """.trimIndent()
            
            CodeActionType.REVIEW -> """
                You are an expert code reviewer. Provide a thorough code review.
                Focus on:
                - Code quality
                - Potential bugs
                - Performance issues
                - Security concerns
                - Suggestions for improvement
            """.trimIndent()
            
            CodeActionType.GENERATE_TESTS -> """
                You are an expert test writer. Generate comprehensive tests for the code.
                Focus on:
                - Unit tests for individual functions
                - Edge cases and boundary conditions
                - Error handling scenarios
                - Clear test descriptions
            """.trimIndent()
        }
    
    fun buildPrompt(): String = buildString {
        append("Language: $language\n\n")
        
        if (context.isNotBlank()) {
            append("Context:\n$context\n\n")
        }
        
        append("Code:\n```$language\n$code\n```\n")
        
        if (instructions.isNotBlank()) {
            append("\nAdditional Instructions: $instructions")
        }
    }
}

data class CodeActionResponse(
    val action: CodeActionType,
    val content: String,
    val suggestedCode: List<String>
)

class FabricApiException(message: String, cause: Throwable? = null) : Exception(message, cause)
