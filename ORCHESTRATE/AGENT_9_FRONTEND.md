# AGENT_9: Frontend Dashboard (cortex-app)

## Mission

Implémenter les modifications frontend nécessaires dans le repository cortex-app pour supporter les nouvelles fonctionnalités de cortex-cli.

## Contexte

**Repository cible:** https://github.com/CortexLM/cortex-app  
**Priorité:** 🟠 Important  
**Effort estimé:** 3-5 jours développeur  
**Workflow:** PR non-mergées (draft PRs)

## ⚠️ Instructions Spéciales

1. **Cloner le repo cortex-app séparément**
2. **Créer des PRs DRAFT** (non-mergées comme demandé)
3. **Coordonner avec AGENT_10_BACKEND** pour les APIs

## Fonctionnalités à Implémenter

### 1. Session Sharing View

Page pour afficher les sessions partagées publiquement.

```
Route: /share/:shareToken
```

**Composants:**

```tsx
// src/pages/share/[token].tsx

export default function SharedSessionPage({ params }: { params: { token: string } }) {
  const { data: session, isLoading, error } = useQuery(
    ['shared-session', params.token],
    () => fetchSharedSession(params.token)
  );
  
  if (isLoading) return <LoadingSpinner />;
  if (error) return <ErrorPage message="Session not found or expired" />;
  
  return (
    <div className="shared-session">
      <SharedSessionHeader 
        title={session.title}
        createdAt={session.createdAt}
        expiresAt={session.expiresAt}
      />
      <MessageList 
        messages={session.messages}
        readOnly={true}
      />
      <ShareFooter 
        sessionId={session.id}
        viewCount={session.viewCount}
      />
    </div>
  );
}
```

**Composant SharedSessionHeader:**

```tsx
// src/components/share/SharedSessionHeader.tsx

interface Props {
  title: string;
  createdAt: string;
  expiresAt?: string;
}

export function SharedSessionHeader({ title, createdAt, expiresAt }: Props) {
  return (
    <header className="flex justify-between items-center p-4 border-b">
      <div>
        <h1 className="text-xl font-semibold">{title || 'Shared Session'}</h1>
        <p className="text-sm text-gray-500">
          Shared on {formatDate(createdAt)}
          {expiresAt && ` • Expires ${formatRelative(expiresAt)}`}
        </p>
      </div>
      <div className="flex gap-2">
        <CopyLinkButton />
        <ReportButton />
      </div>
    </header>
  );
}
```

### 2. Admin Panel - Sessions Management

Dashboard admin pour gérer les sessions.

```
Route: /admin/sessions
```

**Features:**
- Liste des sessions avec filtrage
- Pagination
- Bulk actions (delete, archive)
- Export CSV

```tsx
// src/pages/admin/sessions.tsx

export default function AdminSessionsPage() {
  const [filters, setFilters] = useState<SessionFilters>({
    search: '',
    dateRange: 'all',
    status: 'all',
  });
  
  const { data, isLoading } = useQuery(
    ['admin-sessions', filters],
    () => fetchAdminSessions(filters)
  );
  
  return (
    <AdminLayout>
      <PageHeader title="Sessions Management" />
      
      <SessionFilters 
        filters={filters}
        onChange={setFilters}
      />
      
      <SessionsTable 
        sessions={data?.sessions || []}
        loading={isLoading}
        onSelect={handleSelect}
        selectedIds={selectedIds}
      />
      
      <BulkActions 
        selectedIds={selectedIds}
        onDelete={handleBulkDelete}
        onArchive={handleBulkArchive}
        onExport={handleExport}
      />
      
      <Pagination 
        total={data?.total || 0}
        page={filters.page}
        onPageChange={(page) => setFilters(f => ({ ...f, page }))}
      />
    </AdminLayout>
  );
}
```

### 3. Agent Management Dashboard

Interface pour gérer les droids/agents personnalisés.

```
Route: /dashboard/agents
```

```tsx
// src/pages/dashboard/agents.tsx

export default function AgentsPage() {
  const { data: agents } = useQuery('user-agents', fetchUserAgents);
  
  return (
    <DashboardLayout>
      <PageHeader 
        title="My Agents"
        action={<CreateAgentButton />}
      />
      
      <AgentGrid agents={agents || []} />
      
      <BuiltInAgentsSection />
    </DashboardLayout>
  );
}
```

**Composant AgentCard:**

```tsx
// src/components/agents/AgentCard.tsx

interface Props {
  agent: Agent;
  onEdit: () => void;
  onDelete: () => void;
}

export function AgentCard({ agent, onEdit, onDelete }: Props) {
  return (
    <Card className="p-4">
      <div className="flex items-start justify-between">
        <div className="flex items-center gap-3">
          <AgentAvatar color={agent.color} />
          <div>
            <h3 className="font-medium">{agent.name}</h3>
            <p className="text-sm text-gray-500">{agent.description}</p>
          </div>
        </div>
        <DropdownMenu>
          <DropdownMenuItem onClick={onEdit}>Edit</DropdownMenuItem>
          <DropdownMenuItem onClick={onDelete} className="text-red-500">
            Delete
          </DropdownMenuItem>
        </DropdownMenu>
      </div>
      
      <div className="mt-4 flex gap-2">
        {agent.tools.map(tool => (
          <Badge key={tool} variant="secondary">{tool}</Badge>
        ))}
      </div>
      
      <div className="mt-3 text-xs text-gray-400">
        Model: {agent.model || 'inherit'} • 
        Reasoning: {agent.reasoningEffort || 'medium'}
      </div>
    </Card>
  );
}
```

### 4. Agent Create/Edit Form

```tsx
// src/components/agents/AgentForm.tsx

interface Props {
  agent?: Agent;
  onSubmit: (data: AgentFormData) => void;
  onCancel: () => void;
}

export function AgentForm({ agent, onSubmit, onCancel }: Props) {
  const form = useForm<AgentFormData>({
    defaultValues: agent || {
      name: '',
      description: '',
      model: 'inherit',
      reasoningEffort: 'medium',
      tools: [],
      prompt: '',
    },
  });
  
  return (
    <form onSubmit={form.handleSubmit(onSubmit)}>
      <FormField
        name="name"
        label="Agent Name"
        control={form.control}
        rules={{ required: true, pattern: /^[a-z0-9-]+$/ }}
      />
      
      <FormField
        name="description"
        label="Description"
        control={form.control}
        multiline
      />
      
      <FormField
        name="model"
        label="Model"
        control={form.control}
        type="select"
        options={[
          { value: 'inherit', label: 'Inherit from session' },
          { value: 'claude-3.5-sonnet', label: 'Claude 3.5 Sonnet' },
          { value: 'gpt-4o', label: 'GPT-4o' },
        ]}
      />
      
      <FormField
        name="reasoningEffort"
        label="Reasoning Effort"
        control={form.control}
        type="select"
        options={[
          { value: 'low', label: 'Low' },
          { value: 'medium', label: 'Medium' },
          { value: 'high', label: 'High' },
        ]}
      />
      
      <ToolsSelector 
        value={form.watch('tools')}
        onChange={(tools) => form.setValue('tools', tools)}
      />
      
      <FormField
        name="prompt"
        label="System Prompt"
        control={form.control}
        multiline
        rows={10}
        placeholder="You are a specialized agent that..."
      />
      
      <div className="flex justify-end gap-2 mt-6">
        <Button variant="ghost" onClick={onCancel}>Cancel</Button>
        <Button type="submit">Save Agent</Button>
      </div>
    </form>
  );
}
```

### 5. Real-time Task Progress

Composant pour afficher le progrès des tâches en temps réel.

```tsx
// src/components/tasks/TaskProgress.tsx

interface Props {
  sessionId: string;
}

export function TaskProgress({ sessionId }: Props) {
  const { tasks, isLoading } = useTaskSubscription(sessionId);
  
  if (isLoading || !tasks.length) return null;
  
  return (
    <div className="task-progress border-t p-3">
      <h4 className="text-sm font-medium mb-2">Tasks</h4>
      <div className="space-y-2">
        {tasks.map(task => (
          <TaskItem 
            key={task.id}
            task={task}
          />
        ))}
      </div>
    </div>
  );
}

function TaskItem({ task }: { task: Task }) {
  const statusIcon = {
    pending: '○',
    in_progress: '◐',
    completed: '●',
    failed: '✗',
  }[task.status];
  
  const statusColor = {
    pending: 'text-gray-400',
    in_progress: 'text-blue-500',
    completed: 'text-green-500',
    failed: 'text-red-500',
  }[task.status];
  
  return (
    <div className="flex items-center gap-2 text-sm">
      <span className={statusColor}>{statusIcon}</span>
      <span className={task.status === 'completed' ? 'line-through text-gray-400' : ''}>
        {task.description}
      </span>
    </div>
  );
}
```

### 6. Mode Indicator Component

```tsx
// src/components/session/ModeIndicator.tsx

type Mode = 'build' | 'plan' | 'spec';

interface Props {
  mode: Mode;
  onChange: (mode: Mode) => void;
}

export function ModeIndicator({ mode, onChange }: Props) {
  const modes: { value: Mode; label: string; icon: string; color: string }[] = [
    { value: 'build', label: 'Build', icon: '🔨', color: 'bg-green-100 text-green-700' },
    { value: 'plan', label: 'Plan', icon: '📋', color: 'bg-yellow-100 text-yellow-700' },
    { value: 'spec', label: 'Spec', icon: '📝', color: 'bg-purple-100 text-purple-700' },
  ];
  
  const current = modes.find(m => m.value === mode)!;
  
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button variant="ghost" className={`${current.color} gap-2`}>
          <span>{current.icon}</span>
          <span>{current.label}</span>
          <ChevronDown className="h-4 w-4" />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent>
        {modes.map(m => (
          <DropdownMenuItem 
            key={m.value}
            onClick={() => onChange(m.value)}
            className={mode === m.value ? 'bg-accent' : ''}
          >
            <span className="mr-2">{m.icon}</span>
            {m.label}
          </DropdownMenuItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
```

### 7. Spec Plan Review Dialog

```tsx
// src/components/session/SpecPlanDialog.tsx

interface Props {
  plan: SpecPlan;
  isOpen: boolean;
  onApprove: () => void;
  onReject: () => void;
}

export function SpecPlanDialog({ plan, isOpen, onApprove, onReject }: Props) {
  return (
    <Dialog open={isOpen}>
      <DialogContent className="max-w-2xl max-h-[80vh] overflow-y-auto">
        <DialogHeader>
          <DialogTitle>Review Implementation Plan</DialogTitle>
        </DialogHeader>
        
        <div className="prose prose-sm dark:prose-invert">
          <h3>{plan.title}</h3>
          <p>{plan.summary}</p>
          
          <h4>Steps</h4>
          <ol>
            {plan.steps.map((step, i) => (
              <li key={i}>
                {step.description}
                {step.fileChanges.length > 0 && (
                  <ul className="mt-1">
                    {step.fileChanges.map((change, j) => (
                      <li key={j} className="text-sm text-gray-500">
                        {change.changeType} <code>{change.path}</code>
                      </li>
                    ))}
                  </ul>
                )}
              </li>
            ))}
          </ol>
          
          <div className="text-sm text-gray-500 mt-4">
            <strong>Files affected:</strong> {plan.filesAffected.length}
          </div>
        </div>
        
        <DialogFooter>
          <Button variant="ghost" onClick={onReject}>
            Reject
          </Button>
          <Button onClick={onApprove}>
            Approve & Build
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
```

## Structure des Fichiers à Créer

```
cortex-app/
├── src/
│   ├── pages/
│   │   ├── share/
│   │   │   └── [token].tsx
│   │   ├── admin/
│   │   │   └── sessions.tsx
│   │   └── dashboard/
│   │       └── agents.tsx
│   ├── components/
│   │   ├── share/
│   │   │   ├── SharedSessionHeader.tsx
│   │   │   └── ShareFooter.tsx
│   │   ├── agents/
│   │   │   ├── AgentCard.tsx
│   │   │   ├── AgentForm.tsx
│   │   │   ├── AgentGrid.tsx
│   │   │   └── ToolsSelector.tsx
│   │   ├── tasks/
│   │   │   ├── TaskProgress.tsx
│   │   │   └── TaskItem.tsx
│   │   └── session/
│   │       ├── ModeIndicator.tsx
│   │       └── SpecPlanDialog.tsx
│   ├── hooks/
│   │   ├── useTaskSubscription.ts
│   │   └── useAgents.ts
│   └── api/
│       ├── share.ts
│       ├── agents.ts
│       └── admin.ts
```

## APIs à Consommer (voir AGENT_10)

```typescript
// src/api/share.ts
export async function fetchSharedSession(token: string): Promise<SharedSession> {
  return fetch(`/api/share/${token}`).then(r => r.json());
}

// src/api/agents.ts
export async function fetchUserAgents(): Promise<Agent[]> {
  return fetch('/api/agents').then(r => r.json());
}

export async function createAgent(data: AgentFormData): Promise<Agent> {
  return fetch('/api/agents', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(data),
  }).then(r => r.json());
}

export async function updateAgent(id: string, data: AgentFormData): Promise<Agent> {
  return fetch(`/api/agents/${id}`, {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(data),
  }).then(r => r.json());
}

export async function deleteAgent(id: string): Promise<void> {
  return fetch(`/api/agents/${id}`, { method: 'DELETE' });
}
```

## Tests

```tsx
// __tests__/components/agents/AgentCard.test.tsx

describe('AgentCard', () => {
  it('renders agent information', () => {
    const agent = {
      id: '1',
      name: 'code-reviewer',
      description: 'Reviews code',
      color: '#ff0000',
      tools: ['Read', 'Grep'],
      model: 'claude-3.5',
    };
    
    render(<AgentCard agent={agent} onEdit={jest.fn()} onDelete={jest.fn()} />);
    
    expect(screen.getByText('code-reviewer')).toBeInTheDocument();
    expect(screen.getByText('Reviews code')).toBeInTheDocument();
    expect(screen.getByText('Read')).toBeInTheDocument();
  });
});
```

## Sécurité

1. **Validation des tokens** - Ne pas exposer de sessions non-partagées
2. **Rate limiting** - Limiter les vues de sessions partagées
3. **CSP** - Configurer Content Security Policy
4. **XSS** - Sanitizer le contenu des messages

## Ce Qu'il Ne Faut PAS Faire

1. ❌ Merger les PRs (garder en draft)
2. ❌ Exposer des données sensibles dans les sessions partagées
3. ❌ Permettre l'édition de sessions partagées
4. ❌ Ignorer l'authentification pour les routes admin
5. ❌ Oublier le responsive design

## Critères de Succès

- [ ] Page de session partagée fonctionnelle
- [ ] Admin dashboard sessions complet
- [ ] Agent management dashboard
- [ ] Mode indicator visible
- [ ] Spec plan dialog
- [ ] Task progress en temps réel
- [ ] Tests passent
- [ ] PR draft créée

## Estimation

| Tâche | Durée |
|-------|-------|
| Session sharing page | 0.5 jour |
| Admin sessions | 1 jour |
| Agent management | 1.5 jours |
| Mode indicator & spec dialog | 0.5 jour |
| Task progress | 0.5 jour |
| Tests | 0.5 jour |
| **Total** | **4.5 jours** |

## Workflow PR

```bash
# Clone cortex-app
git clone https://github.com/CortexLM/cortex-app
cd cortex-app

# Créer la branche
git checkout -b feature/cortex-cli-frontend-improvements

# Développer...

# Créer PR DRAFT
gh pr create --draft \
  --title "feat: Frontend improvements for cortex-cli features" \
  --body "This PR adds frontend support for:
- Session sharing view
- Admin sessions management
- Agent management dashboard
- Mode indicator
- Spec plan review dialog
- Real-time task progress

**Note: This is a draft PR, do not merge**"
```

---

*Agent autonome - Créer PR draft sur cortex-app*
