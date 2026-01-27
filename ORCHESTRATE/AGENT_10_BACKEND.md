# AGENT_10: Backend API (cortex-app)

## Mission

Implémenter les modifications backend/API nécessaires dans le repository cortex-app pour supporter les nouvelles fonctionnalités de cortex-cli.

## Contexte

**Repository cible:** https://github.com/CortexLM/cortex-app  
**Priorité:** 🟠 Important  
**Effort estimé:** 3-5 jours développeur  
**Workflow:** PR non-mergées (draft PRs)  
**Coordination:** Avec AGENT_9_FRONTEND pour les APIs

## ⚠️ Instructions Spéciales

1. **Cloner le repo cortex-app séparément**
2. **Créer des PRs DRAFT** (non-mergées comme demandé)
3. **Documenter les APIs** pour AGENT_9

## APIs à Implémenter

### 1. Session Sharing API

#### Endpoints

```
POST   /api/share              # Créer un lien de partage
GET    /api/share/:token       # Récupérer une session partagée
DELETE /api/share/:token       # Révoquer un partage
GET    /api/share/:token/stats # Statistiques du partage
```

#### Schémas

```typescript
// POST /api/share
interface CreateShareRequest {
  sessionId: string;
  expiresIn?: number; // secondes, défaut 7 jours
  allowedViews?: number; // limite de vues, optionnel
}

interface CreateShareResponse {
  token: string;
  url: string;
  expiresAt: string;
}

// GET /api/share/:token
interface SharedSession {
  id: string;
  title: string;
  createdAt: string;
  expiresAt: string;
  messages: Message[];
  viewCount: number;
}

interface Message {
  id: string;
  role: 'user' | 'assistant' | 'system';
  content: string;
  timestamp: string;
  toolCalls?: ToolCall[];
}
```

#### Implémentation (exemple Node.js/Express)

```typescript
// src/routes/share.ts

import { Router } from 'express';
import { nanoid } from 'nanoid';
import { prisma } from '../lib/prisma';

const router = Router();

// Créer un partage
router.post('/', auth, async (req, res) => {
  const { sessionId, expiresIn = 7 * 24 * 60 * 60 } = req.body;
  
  // Vérifier que la session appartient à l'utilisateur
  const session = await prisma.session.findFirst({
    where: { id: sessionId, userId: req.user.id },
  });
  
  if (!session) {
    return res.status(404).json({ error: 'Session not found' });
  }
  
  // Générer le token
  const token = nanoid(21);
  const expiresAt = new Date(Date.now() + expiresIn * 1000);
  
  // Créer le snapshot de partage
  await prisma.sharedSession.create({
    data: {
      token,
      sessionId,
      userId: req.user.id,
      expiresAt,
      messages: session.messages, // Copie des messages
    },
  });
  
  res.json({
    token,
    url: `${process.env.APP_URL}/share/${token}`,
    expiresAt: expiresAt.toISOString(),
  });
});

// Récupérer une session partagée
router.get('/:token', async (req, res) => {
  const share = await prisma.sharedSession.findUnique({
    where: { token: req.params.token },
  });
  
  if (!share) {
    return res.status(404).json({ error: 'Share not found' });
  }
  
  if (new Date() > share.expiresAt) {
    return res.status(410).json({ error: 'Share expired' });
  }
  
  // Incrémenter le compteur de vues
  await prisma.sharedSession.update({
    where: { token: req.params.token },
    data: { viewCount: { increment: 1 } },
  });
  
  res.json({
    id: share.sessionId,
    title: share.title,
    createdAt: share.createdAt,
    expiresAt: share.expiresAt,
    messages: share.messages,
    viewCount: share.viewCount + 1,
  });
});

// Révoquer un partage
router.delete('/:token', auth, async (req, res) => {
  const share = await prisma.sharedSession.findUnique({
    where: { token: req.params.token },
  });
  
  if (!share || share.userId !== req.user.id) {
    return res.status(404).json({ error: 'Share not found' });
  }
  
  await prisma.sharedSession.delete({
    where: { token: req.params.token },
  });
  
  res.status(204).end();
});

export default router;
```

### 2. Agents/Droids API

#### Endpoints

```
GET    /api/agents           # Liste des agents de l'utilisateur
POST   /api/agents           # Créer un agent
GET    /api/agents/:id       # Récupérer un agent
PUT    /api/agents/:id       # Mettre à jour un agent
DELETE /api/agents/:id       # Supprimer un agent
GET    /api/agents/builtin   # Liste des agents built-in
POST   /api/agents/import    # Importer depuis fichier
```

#### Schémas

```typescript
interface Agent {
  id: string;
  name: string;
  description: string;
  model: string;
  reasoningEffort: 'low' | 'medium' | 'high';
  tools: string[];
  prompt: string;
  color: string;
  isBuiltin: boolean;
  createdAt: string;
  updatedAt: string;
}

interface CreateAgentRequest {
  name: string;
  description?: string;
  model?: string;
  reasoningEffort?: 'low' | 'medium' | 'high';
  tools?: string[];
  prompt: string;
  color?: string;
}

interface ImportAgentRequest {
  content: string;  // Contenu du fichier .md
  format: 'cortex' | 'claude' | 'auto';
}
```

#### Implémentation

```typescript
// src/routes/agents.ts

import { Router } from 'express';
import { prisma } from '../lib/prisma';
import { validateAgentName, parseAgentMarkdown } from '../lib/agents';

const router = Router();

// Liste des agents
router.get('/', auth, async (req, res) => {
  const agents = await prisma.agent.findMany({
    where: { userId: req.user.id },
    orderBy: { name: 'asc' },
  });
  
  res.json(agents);
});

// Agents built-in
router.get('/builtin', async (req, res) => {
  const builtinAgents = [
    {
      id: 'general',
      name: 'general',
      description: 'General purpose agent',
      isBuiltin: true,
      tools: ['*'],
    },
    {
      id: 'explore',
      name: 'explore',
      description: 'Fast exploration agent',
      isBuiltin: true,
      tools: ['Read', 'Grep', 'Glob', 'LS'],
    },
    {
      id: 'research',
      name: 'research',
      description: 'Research and analysis agent',
      isBuiltin: true,
      tools: ['Read', 'WebSearch', 'FetchUrl'],
    },
  ];
  
  res.json(builtinAgents);
});

// Créer un agent
router.post('/', auth, async (req, res) => {
  const { name, description, model, reasoningEffort, tools, prompt, color } = req.body;
  
  // Validation du nom
  const nameError = validateAgentName(name);
  if (nameError) {
    return res.status(400).json({ error: nameError });
  }
  
  // Vérifier l'unicité
  const existing = await prisma.agent.findFirst({
    where: { userId: req.user.id, name },
  });
  if (existing) {
    return res.status(409).json({ error: 'Agent with this name already exists' });
  }
  
  const agent = await prisma.agent.create({
    data: {
      userId: req.user.id,
      name,
      description: description || '',
      model: model || 'inherit',
      reasoningEffort: reasoningEffort || 'medium',
      tools: tools || [],
      prompt,
      color: color || generateColor(),
    },
  });
  
  res.status(201).json(agent);
});

// Mettre à jour un agent
router.put('/:id', auth, async (req, res) => {
  const agent = await prisma.agent.findFirst({
    where: { id: req.params.id, userId: req.user.id },
  });
  
  if (!agent) {
    return res.status(404).json({ error: 'Agent not found' });
  }
  
  const updated = await prisma.agent.update({
    where: { id: req.params.id },
    data: {
      ...req.body,
      updatedAt: new Date(),
    },
  });
  
  res.json(updated);
});

// Supprimer un agent
router.delete('/:id', auth, async (req, res) => {
  const agent = await prisma.agent.findFirst({
    where: { id: req.params.id, userId: req.user.id },
  });
  
  if (!agent) {
    return res.status(404).json({ error: 'Agent not found' });
  }
  
  await prisma.agent.delete({
    where: { id: req.params.id },
  });
  
  res.status(204).end();
});

// Importer un agent depuis fichier
router.post('/import', auth, async (req, res) => {
  const { content, format } = req.body;
  
  try {
    const parsed = parseAgentMarkdown(content, format);
    
    // Créer l'agent
    const agent = await prisma.agent.create({
      data: {
        userId: req.user.id,
        ...parsed,
      },
    });
    
    res.status(201).json(agent);
  } catch (error) {
    res.status(400).json({ error: 'Failed to parse agent file' });
  }
});

export default router;
```

### 3. Sessions Admin API

#### Endpoints

```
GET    /api/admin/sessions          # Liste avec filtrage
GET    /api/admin/sessions/:id      # Détail d'une session
DELETE /api/admin/sessions/:id      # Supprimer une session
POST   /api/admin/sessions/bulk     # Actions groupées
GET    /api/admin/sessions/export   # Export CSV
GET    /api/admin/stats             # Statistiques globales
```

#### Schémas

```typescript
interface SessionsQuery {
  search?: string;
  userId?: string;
  from?: string;
  to?: string;
  status?: 'active' | 'archived' | 'all';
  page?: number;
  limit?: number;
  sort?: 'created' | 'updated' | 'messages';
  order?: 'asc' | 'desc';
}

interface AdminSessionsResponse {
  sessions: SessionSummary[];
  total: number;
  page: number;
  totalPages: number;
}

interface SessionSummary {
  id: string;
  userId: string;
  userEmail: string;
  title: string;
  messageCount: number;
  model: string;
  createdAt: string;
  updatedAt: string;
  status: 'active' | 'archived';
}

interface BulkActionRequest {
  sessionIds: string[];
  action: 'delete' | 'archive' | 'unarchive';
}
```

#### Implémentation

```typescript
// src/routes/admin/sessions.ts

import { Router } from 'express';
import { prisma } from '../../lib/prisma';
import { adminAuth } from '../../middleware/admin';
import { Parser } from 'json2csv';

const router = Router();

// Middleware admin
router.use(adminAuth);

// Liste des sessions
router.get('/', async (req, res) => {
  const {
    search,
    userId,
    from,
    to,
    status = 'all',
    page = 1,
    limit = 50,
    sort = 'updated',
    order = 'desc',
  } = req.query;
  
  const where: any = {};
  
  if (search) {
    where.OR = [
      { title: { contains: search, mode: 'insensitive' } },
      { id: { contains: search } },
    ];
  }
  
  if (userId) {
    where.userId = userId;
  }
  
  if (from || to) {
    where.updatedAt = {};
    if (from) where.updatedAt.gte = new Date(from);
    if (to) where.updatedAt.lte = new Date(to);
  }
  
  if (status !== 'all') {
    where.status = status;
  }
  
  const [sessions, total] = await Promise.all([
    prisma.session.findMany({
      where,
      include: {
        user: { select: { email: true } },
        _count: { select: { messages: true } },
      },
      orderBy: { [sort]: order },
      skip: (page - 1) * limit,
      take: limit,
    }),
    prisma.session.count({ where }),
  ]);
  
  res.json({
    sessions: sessions.map(s => ({
      id: s.id,
      userId: s.userId,
      userEmail: s.user.email,
      title: s.title,
      messageCount: s._count.messages,
      model: s.model,
      createdAt: s.createdAt,
      updatedAt: s.updatedAt,
      status: s.status,
    })),
    total,
    page,
    totalPages: Math.ceil(total / limit),
  });
});

// Actions groupées
router.post('/bulk', async (req, res) => {
  const { sessionIds, action } = req.body;
  
  if (!sessionIds || !sessionIds.length) {
    return res.status(400).json({ error: 'No sessions specified' });
  }
  
  switch (action) {
    case 'delete':
      await prisma.session.deleteMany({
        where: { id: { in: sessionIds } },
      });
      break;
    
    case 'archive':
      await prisma.session.updateMany({
        where: { id: { in: sessionIds } },
        data: { status: 'archived' },
      });
      break;
    
    case 'unarchive':
      await prisma.session.updateMany({
        where: { id: { in: sessionIds } },
        data: { status: 'active' },
      });
      break;
    
    default:
      return res.status(400).json({ error: 'Invalid action' });
  }
  
  res.json({ success: true, affected: sessionIds.length });
});

// Export CSV
router.get('/export', async (req, res) => {
  const sessions = await prisma.session.findMany({
    include: {
      user: { select: { email: true } },
      _count: { select: { messages: true } },
    },
    orderBy: { createdAt: 'desc' },
  });
  
  const data = sessions.map(s => ({
    id: s.id,
    user_email: s.user.email,
    title: s.title || '(untitled)',
    message_count: s._count.messages,
    model: s.model,
    created_at: s.createdAt.toISOString(),
    updated_at: s.updatedAt.toISOString(),
    status: s.status,
  }));
  
  const parser = new Parser();
  const csv = parser.parse(data);
  
  res.setHeader('Content-Type', 'text/csv');
  res.setHeader('Content-Disposition', 'attachment; filename=sessions.csv');
  res.send(csv);
});

// Statistiques
router.get('/stats', async (req, res) => {
  const [
    totalSessions,
    activeSessions,
    totalMessages,
    sessionsToday,
    topUsers,
  ] = await Promise.all([
    prisma.session.count(),
    prisma.session.count({ where: { status: 'active' } }),
    prisma.message.count(),
    prisma.session.count({
      where: {
        createdAt: { gte: new Date(new Date().setHours(0, 0, 0, 0)) },
      },
    }),
    prisma.session.groupBy({
      by: ['userId'],
      _count: true,
      orderBy: { _count: { userId: 'desc' } },
      take: 10,
    }),
  ]);
  
  res.json({
    totalSessions,
    activeSessions,
    totalMessages,
    sessionsToday,
    topUsers,
  });
});

export default router;
```

### 4. Task/Progress API (WebSocket)

```typescript
// src/websocket/tasks.ts

import { WebSocketServer, WebSocket } from 'ws';
import { prisma } from '../lib/prisma';

export function setupTasksWebSocket(server: any) {
  const wss = new WebSocketServer({ server, path: '/ws/tasks' });
  
  // Map sessionId -> Set<WebSocket>
  const subscriptions = new Map<string, Set<WebSocket>>();
  
  wss.on('connection', (ws, req) => {
    ws.on('message', async (message) => {
      try {
        const data = JSON.parse(message.toString());
        
        switch (data.type) {
          case 'subscribe':
            // S'abonner aux updates d'une session
            const sessionId = data.sessionId;
            if (!subscriptions.has(sessionId)) {
              subscriptions.set(sessionId, new Set());
            }
            subscriptions.get(sessionId)!.add(ws);
            
            // Envoyer les tâches actuelles
            const tasks = await prisma.task.findMany({
              where: { sessionId },
              orderBy: { createdAt: 'asc' },
            });
            ws.send(JSON.stringify({ type: 'tasks', tasks }));
            break;
          
          case 'unsubscribe':
            subscriptions.get(data.sessionId)?.delete(ws);
            break;
        }
      } catch (error) {
        console.error('WebSocket message error:', error);
      }
    });
    
    ws.on('close', () => {
      // Nettoyer les subscriptions
      for (const [, clients] of subscriptions) {
        clients.delete(ws);
      }
    });
  });
  
  // Fonction pour broadcaster les updates
  return {
    broadcastTaskUpdate(sessionId: string, task: any) {
      const clients = subscriptions.get(sessionId);
      if (clients) {
        const message = JSON.stringify({ type: 'task_update', task });
        for (const client of clients) {
          if (client.readyState === WebSocket.OPEN) {
            client.send(message);
          }
        }
      }
    },
  };
}
```

### 5. Database Schema (Prisma)

```prisma
// prisma/schema.prisma

model SharedSession {
  id         String   @id @default(cuid())
  token      String   @unique
  sessionId  String
  userId     String
  title      String?
  messages   Json
  expiresAt  DateTime
  viewCount  Int      @default(0)
  maxViews   Int?
  createdAt  DateTime @default(now())
  
  user       User     @relation(fields: [userId], references: [id])
  session    Session  @relation(fields: [sessionId], references: [id])
  
  @@index([token])
  @@index([expiresAt])
}

model Agent {
  id              String   @id @default(cuid())
  userId          String
  name            String
  description     String   @default("")
  model           String   @default("inherit")
  reasoningEffort String   @default("medium")
  tools           Json     @default("[]")
  prompt          String
  color           String
  createdAt       DateTime @default(now())
  updatedAt       DateTime @updatedAt
  
  user            User     @relation(fields: [userId], references: [id])
  
  @@unique([userId, name])
  @@index([userId])
}

model Task {
  id          String   @id @default(cuid())
  sessionId   String
  description String
  status      String   @default("pending")
  order       Int
  createdAt   DateTime @default(now())
  updatedAt   DateTime @updatedAt
  
  session     Session  @relation(fields: [sessionId], references: [id])
  
  @@index([sessionId])
}
```

## Fichiers à Créer

```
cortex-app/
├── src/
│   ├── routes/
│   │   ├── share.ts
│   │   ├── agents.ts
│   │   └── admin/
│   │       └── sessions.ts
│   ├── websocket/
│   │   └── tasks.ts
│   └── lib/
│       └── agents.ts
├── prisma/
│   └── migrations/
│       └── xxx_add_sharing_and_agents/
│           └── migration.sql
```

## Tests

```typescript
// __tests__/routes/share.test.ts

describe('Share API', () => {
  it('creates a share link', async () => {
    const response = await request(app)
      .post('/api/share')
      .set('Authorization', `Bearer ${token}`)
      .send({ sessionId: 'test-session' });
    
    expect(response.status).toBe(200);
    expect(response.body.token).toBeDefined();
    expect(response.body.url).toContain('/share/');
  });
  
  it('retrieves a shared session', async () => {
    // Create share first
    const share = await createShare('test-session');
    
    const response = await request(app)
      .get(`/api/share/${share.token}`);
    
    expect(response.status).toBe(200);
    expect(response.body.messages).toBeDefined();
  });
  
  it('returns 410 for expired share', async () => {
    const share = await createExpiredShare();
    
    const response = await request(app)
      .get(`/api/share/${share.token}`);
    
    expect(response.status).toBe(410);
  });
});
```

## Sécurité

1. **Authentication** - Tous les endpoints sensibles protégés
2. **Rate Limiting** - Limiter les créations de partage
3. **Input Validation** - Valider tous les inputs
4. **SQL Injection** - Utiliser Prisma (ORM)
5. **Admin Routes** - Vérification role admin

### Rate Limiting

```typescript
import rateLimit from 'express-rate-limit';

// Limite pour la création de partages
export const shareLimiter = rateLimit({
  windowMs: 60 * 60 * 1000, // 1 heure
  max: 10, // 10 partages par heure
  message: { error: 'Too many share requests' },
});

// Limite pour les vues de partages
export const viewLimiter = rateLimit({
  windowMs: 60 * 1000, // 1 minute
  max: 30, // 30 vues par minute
});
```

## Ce Qu'il Ne Faut PAS Faire

1. ❌ Merger les PRs (garder en draft)
2. ❌ Exposer des données sensibles dans les partages
3. ❌ Permettre l'accès admin sans vérification
4. ❌ Oublier les migrations de base de données
5. ❌ Ignorer la validation des inputs

## Critères de Succès

- [ ] API Share fonctionnelle
- [ ] API Agents CRUD complète
- [ ] API Admin Sessions
- [ ] WebSocket Tasks
- [ ] Migrations Prisma
- [ ] Tests passent
- [ ] Documentation API
- [ ] PR draft créée

## Estimation

| Tâche | Durée |
|-------|-------|
| Share API | 0.5 jour |
| Agents API | 1 jour |
| Admin Sessions API | 1 jour |
| WebSocket Tasks | 0.5 jour |
| Database schema | 0.5 jour |
| Tests | 0.5 jour |
| Documentation | 0.5 jour |
| **Total** | **4.5 jours** |

## Workflow PR

```bash
# Clone cortex-app
git clone https://github.com/CortexLM/cortex-app
cd cortex-app

# Créer la branche
git checkout -b feature/cortex-cli-backend-api

# Développer...

# Générer la migration
npx prisma migrate dev --name add_sharing_and_agents

# Créer PR DRAFT
gh pr create --draft \
  --title "feat: Backend API for cortex-cli features" \
  --body "This PR adds backend support for:
- Session sharing API
- Agents/Droids CRUD API
- Admin sessions management API
- WebSocket for task progress
- Database schema updates

**Note: This is a draft PR, do not merge**"
```

---

*Agent autonome - Créer PR draft sur cortex-app*
