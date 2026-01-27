# AGENT 9 - Analyse des Composants AI et Chat

## Mission
Analyser tous les composants liés à l'IA et au chat pour détecter les erreurs TypeScript, problèmes de streaming, et gestion des messages.

## Fichiers à Analyser (11 fichiers)

### 1. `src/components/FeedbackDialog.tsx`
- **Erreurs identifiées**:
  - TS6133: `FiPaperclip`, `encodeSystemInfoForUrl` non utilisés
- **Focus**:
  - Feedback form
  - System info collection
  - File attachments

### 2. `src/components/FormatterSelector.tsx`
- **Erreurs identifiées**:
  - TS6133: Multiple non utilisés:
    - `createEffect`, `LSPFormatterProvider`, `LanguageFormatters`
    - `useEditor`
- **Focus**:
  - Formatter selection
  - LSP integration
  - Format on save

### 3. `src/components/notebook/NotebookDiff.tsx`
- **Erreur identifiée**: TS6133 - `index` non utilisé
- **Focus**:
  - Cell diff display
  - Output diff
  - Metadata diff

### 4. `src/components/notebook/NotebookEditor.tsx`
- **Erreur identifiée**: TS6133 - `position` non utilisé
- **Focus**:
  - Cell execution
  - Kernel communication
  - Cell state management

### 5. `src/components/Notification.tsx`
- **Erreur identifiée**: TS6133 - `index` non utilisé
- **Focus**:
  - Notification display
  - Actions handling
  - Auto-dismiss

### 6. `src/components/onboarding/AIOnboarding.tsx`
- **Erreurs identifiées**:
  - TS6133: `stepLabels`, `step` non utilisés
- **Focus**:
  - Onboarding flow
  - Step navigation
  - Completion tracking

### 7. `src/components/PanelGroup.tsx`
- **Erreur identifiée**: TS6133 - `toggleCollapse` non utilisé
- **Focus**:
  - Panel organization
  - Collapse/expand
  - Resize handling

### 8. `src/components/ai/AgentPanel.tsx`
- **Tâche**: Analyser le panel agent
- **Focus**:
  - Agent status display
  - Tool execution
  - Message streaming

### 9. `src/components/ai/MessageList.tsx`
- **Tâche**: Analyser la liste de messages
- **Focus**:
  - Virtual scrolling
  - Message rendering
  - Streaming updates

### 10. `src/components/ai/ChatEditingMode.tsx`
- **Tâche**: Analyser le mode édition
- **Focus**:
  - Inline editing
  - File modifications
  - Diff preview

### 11. `src/context/AIContext.tsx`
- **Tâche**: Analyser le contexte AI
- **Focus**:
  - Model management
  - Conversation state
  - API integration

## Pattern: Streaming Messages

```typescript
// VÉRIFIER: Mise à jour de message pendant streaming
function updateStreamingMessage(id: string, chunk: string) {
  setMessages(produce((msgs) => {
    const msg = msgs.find(m => m.id === id)
    if (msg) {
      msg.content += chunk // Mutation directe avec produce
    }
  }))
}

// ATTENTION: Sans produce, cela ne déclenchera pas de re-render
// setMessages(msgs => {
//   msgs[0].content += chunk // NE PAS FAIRE
//   return msgs
// })
```

## Pattern: Index Non Utilisé dans Iteration

```typescript
// PROBLÈME fréquent dans les composants de liste
<For each={notifications()}>{(notification, index) =>
  <NotificationItem notification={notification} />
}</For>
// index non utilisé

// SOLUTION: Supprimer index si pas besoin
<For each={notifications()}>{(notification) =>
  <NotificationItem notification={notification} />
}</For>
```

## Pattern: Variables de Step Non Utilisées

```typescript
// PROBLÈME
const stepLabels = ['Welcome', 'Setup', 'Complete']
const [step, setStep] = createSignal(0)
// Si step() n'est jamais appelé

// SOLUTION 1: Utiliser step
<div class="step-{step()}">{stepLabels[step()]}</div>

// SOLUTION 2: Supprimer si vraiment non nécessaire
```

## Message Types Safety

```typescript
// VÉRIFIER: Discrimination de types de messages
interface UserMessage {
  type: 'user'
  content: string
}

interface AssistantMessage {
  type: 'assistant'
  content: string
  toolCalls?: ToolCall[]
}

type Message = UserMessage | AssistantMessage

// Accès sécurisé
function renderMessage(msg: Message) {
  if (msg.type === 'assistant') {
    // msg.toolCalls est accessible ici
  }
}
```

## AI Response Handling

```typescript
// VÉRIFIER: Error handling pour les réponses AI
try {
  const response = await streamChat(messages)
  for await (const chunk of response) {
    updateStreamingMessage(chunk)
  }
} catch (error) {
  if (error.name === 'AbortError') {
    // User cancelled
  } else {
    // Real error
    showError(error)
  }
}
```

## Checklist d'Analyse

- [ ] Vérifier les index non utilisés dans les iterations
- [ ] Vérifier les variables de step/wizard non utilisées
- [ ] Vérifier le streaming message updates
- [ ] Vérifier la discrimination de types de messages
- [ ] Vérifier l'error handling pour les API calls
- [ ] Vérifier les abort signals
- [ ] Vérifier les cleanup des subscriptions
- [ ] Vérifier les états de chargement

## Rapport Attendu

Pour chaque fichier, documenter:
1. **Variables non utilisées** à nettoyer
2. **Patterns de streaming** à améliorer
3. **Type safety** manquante
4. **Error handling** à ajouter
