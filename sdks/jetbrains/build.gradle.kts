plugins {
    id("java")
    id("org.jetbrains.kotlin.jvm") version "1.9.21"
    id("org.jetbrains.intellij") version "1.16.1"
    id("org.jetbrains.kotlin.plugin.serialization") version "1.9.21"
}

group = "com.fabric"
version = "1.0.0"

repositories {
    mavenCentral()
}

dependencies {
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-core:1.7.3")
    implementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.6.2")
    implementation("io.ktor:ktor-client-core:2.3.7")
    implementation("io.ktor:ktor-client-cio:2.3.7")
    implementation("io.ktor:ktor-client-content-negotiation:2.3.7")
    implementation("io.ktor:ktor-client-websockets:2.3.7")
    implementation("io.ktor:ktor-serialization-kotlinx-json:2.3.7")
    
    testImplementation("org.jetbrains.kotlin:kotlin-test")
    testImplementation("org.jetbrains.kotlinx:kotlinx-coroutines-test:1.7.3")
}

intellij {
    version.set("2023.1")
    type.set("IC") // IntelliJ Community
    
    plugins.set(listOf(
        "com.intellij.java",
        "org.jetbrains.kotlin"
    ))
}

tasks {
    withType<JavaCompile> {
        sourceCompatibility = "17"
        targetCompatibility = "17"
    }
    
    withType<org.jetbrains.kotlin.gradle.tasks.KotlinCompile> {
        kotlinOptions.jvmTarget = "17"
        kotlinOptions.freeCompilerArgs = listOf("-Xjvm-default=all")
    }
    
    patchPluginXml {
        sinceBuild.set("231")
        untilBuild.set("241.*")
        
        pluginDescription.set("""
            <h2>Fabric CLI Integration</h2>
            <p>Integrate Fabric AI assistant directly into your JetBrains IDE.</p>
            
            <h3>Features:</h3>
            <ul>
                <li>AI-powered chat interface</li>
                <li>Code explanation and analysis</li>
                <li>Intelligent code fixes</li>
                <li>Code refactoring suggestions</li>
                <li>Code review assistance</li>
                <li>Test generation</li>
            </ul>
            
            <h3>Usage:</h3>
            <ul>
                <li>Open chat: <code>Ctrl+Shift+F</code></li>
                <li>Access actions via Editor context menu</li>
                <li>Use intentions via <code>Alt+Enter</code></li>
            </ul>
        """.trimIndent())
        
        changeNotes.set("""
            <h3>1.0.0</h3>
            <ul>
                <li>Initial release</li>
                <li>Chat interface with streaming responses</li>
                <li>Code actions: Explain, Fix, Refactor, Review, Generate Tests</li>
                <li>Editor intentions</li>
                <li>Settings panel</li>
            </ul>
        """.trimIndent())
    }
    
    signPlugin {
        certificateChain.set(System.getenv("CERTIFICATE_CHAIN"))
        privateKey.set(System.getenv("PRIVATE_KEY"))
        password.set(System.getenv("PRIVATE_KEY_PASSWORD"))
    }
    
    publishPlugin {
        token.set(System.getenv("PUBLISH_TOKEN"))
    }
    
    buildSearchableOptions {
        enabled = false
    }
}
