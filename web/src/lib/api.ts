export interface UserPublic {
  id: string;
  username: string;
  email: string;
  role: string;
  totp_enabled: boolean;
  avatar_url?: string | null;
}

export interface Node {
  id: string;
  name: string;
  fqdn: string;
  scheme: string;
  daemon_port: number;
  memory_mb: number;
  disk_mb: number;
  status: 'online' | 'offline' | 'degraded';
  last_seen_at: string | null;
  created_at: string;
}

export interface NodeEnrollmentResponse {
  node: Node;
  daemon_secret: string;
  sample_daemon_config: string;
}

export interface ResourceLimits {
  memory_mb: number;
  swap_mb: number;
  cpu_percent: number;
  cpu_pinning?: string | null;
  disk_mb: number;
  pids_limit: number;
  io_weight: number;
  readonly_rootfs: boolean;
}

export interface Server {
  id: string;
  node_id: string;
  name: string;
  image: string;
  startup_command: string[];
  env: Record<string, string>;
  limits: ResourceLimits;
  ports: { host_ip: string; host_port: number; container_port: number; protocol: string }[];
  state: 'installing' | 'offline' | 'starting' | 'running' | 'stopping' | 'crashed';
  created_at: string;
}

export interface ServerStats {
  cpu_percent: number;
  memory_bytes: number;
  memory_limit_bytes: number;
  network_rx_bytes: number;
  network_tx_bytes: number;
  disk_bytes: number;
  uptime_secs: number;
  state: Server['state'];
}

export interface ConsoleTokenResponse {
  token: string;
  ws_url: string;
  expires_in_secs: number;
}

export interface TotpSetupResponse {
  secret_base32: string;
  otpauth_url: string;
}

export interface FileEntry {
  name: string;
  path: string;
  is_dir: boolean;
  size: number;
  modified_at: string | null;
}

export interface SftpDetails {
  host: string;
  port: number;
  username: string;
  sftp_url: string;
}

export interface EggVariable {
  name: string;
  description: string;
  env_variable: string;
  default_value: string;
  user_viewable: boolean;
  user_editable: boolean;
  rules: string;
}

export interface EggTemplate {
  id: string;
  name: string;
  author: string;
  description: string;
  docker_image: string;
  startup_command: string;
  stop_command: string;
  variables: EggVariable[];
  created_at: string;
}

export interface ServerSubuser {
  id: string;
  server_id: string;
  user_id: string;
  username: string;
  email: string;
  permissions: string[];
  created_at: string;
}

export interface ServerBackup {
  id: string;
  server_id: string;
  name: string;
  size_bytes: number;
  sha256: string;
  created_at: string;
}

export type ScheduleAction =
  | { kind: 'power'; action: 'start' | 'stop' | 'restart' | 'kill' }
  | { kind: 'command'; command: string }
  | { kind: 'backup'; name?: string | null };

export interface ServerSchedule {
  id: string;
  server_id: string;
  name: string;
  interval_minutes: number;
  action: ScheduleAction;
  enabled: boolean;
  last_run_at: string | null;
  created_at: string;
}

export interface NodeAllocation {
  id: string;
  node_id: string;
  server_id: string | null;
  ip: string;
  port: number;
  is_primary: boolean;
  notes: string;
}

export interface AdminOverview {
  users_total: number;
  nodes_total: number;
  nodes_online: number;
  servers_total: number;
  servers_running: number;
  eggs_total: number;
  total_memory_mb: number;
  allocated_memory_mb: number;
  total_disk_mb: number;
  allocated_disk_mb: number;
}

export interface ModrinthHit {
  project_id: string;
  slug: string;
  title: string;
  description: string;
  author: string;
  downloads: number;
  icon_url?: string;
}

export interface CatalogEggItem {
  slug: string;
  name: string;
  category: string;
  description: string;
  docker_image: string;
}

export interface WebhookConfig {
  id: string;
  name: string;
  kind: 'discord' | 'telegram' | 'generic';
  url: string;
  events: string[];
  enabled: boolean;
}

export interface ApiKeyPublic {
  id: string;
  name: string;
  prefix: string;
  created_at: string;
}

export interface AuditLogEntry {
  id: string;
  actor_username: string;
  action: string;
  target: string;
  details: string;
  created_at: string;
}

export interface GuestLink {
  id: string;
  server_id: string;
  token: string;
  label: string;
  created_by: string;
  expires_at: string;
  created_at: string;
}

export interface DoctorFinding {
  code: string;
  title: string;
  explanation: string;
  fix_action?: string | null;
  fix_label?: string | null;
}

export interface PublicStatusResponse {
  brand: string;
  nodes_total: number;
  nodes_online: number;
  servers_total: number;
  servers_online: number;
  nodes: { id: string; name: string; status: string; last_seen_at: string | null }[];
  servers: {
    id: string;
    name: string;
    node_name: string;
    state: string;
    memory_mb: number;
    cpu_percent: number;
  }[];
  updated_at: string;
}

const TOKEN_KEY = 'kestrel_token';

export function getStoredToken(): string | null {
  return localStorage.getItem(TOKEN_KEY);
}

export function setStoredToken(token: string | null) {
  if (token) {
    localStorage.setItem(TOKEN_KEY, token);
  } else {
    localStorage.removeItem(TOKEN_KEY);
  }
}

async function request<T>(path: string, init: RequestInit = {}): Promise<T> {
  const token = getStoredToken();
  const headers: Record<string, string> = {
    'Content-Type': 'application/json',
    ...(init.headers as Record<string, string> | undefined),
  };
  if (token) {
    headers['Authorization'] = `Bearer ${token}`;
  }

  const res = await fetch(path, { ...init, headers });
  if (res.status === 204) {
    return undefined as T;
  }

  const data = await res.json().catch(() => ({}));
  if (!res.ok) {
    throw new Error(data.error || `HTTP ${res.status}`);
  }
  return data as T;
}

export const api = {
  setupStatus: () => request<{ needs_setup: boolean }>('/api/auth/setup-status'),
  register: (body: { username: string; email: string; password: string }) =>
    request<{ token: string; user: UserPublic }>('/api/auth/register', {
      method: 'POST',
      body: JSON.stringify(body),
    }),
  login: (body: { username: string; password: string; totp_code?: string }) =>
    request<{ token: string; user: UserPublic }>('/api/auth/login', {
      method: 'POST',
      body: JSON.stringify(body),
    }),
  me: () => request<UserPublic>('/api/auth/me'),
  updateProfile: (body: { username?: string; avatar_url?: string }) =>
    request<UserPublic>('/api/auth/profile', {
      method: 'PATCH',
      body: JSON.stringify(body),
    }),
  changePassword: (body: { current_password: string; new_password: string }) =>
    request<void>('/api/auth/password', {
      method: 'PATCH',
      body: JSON.stringify(body),
    }),
  setup2fa: () => request<TotpSetupResponse>('/api/auth/2fa/setup', { method: 'POST' }),
  enable2fa: (code: string) =>
    request<{ totp_enabled: boolean }>('/api/auth/2fa/enable', {
      method: 'POST',
      body: JSON.stringify({ code }),
    }),
  disable2fa: (code: string) =>
    request<{ totp_enabled: boolean }>('/api/auth/2fa/disable', {
      method: 'POST',
      body: JSON.stringify({ code }),
    }),

  listNodes: () => request<Node[]>('/api/nodes'),
  createNode: (body: {
    name: string;
    fqdn: string;
    scheme: string;
    daemon_port: number;
    memory_mb: number;
    disk_mb: number;
  }) =>
    request<NodeEnrollmentResponse>('/api/nodes', {
      method: 'POST',
      body: JSON.stringify(body),
    }),
  checkNodeSystem: (id: string) => request<unknown>(`/api/nodes/${id}/system`),
  deleteNode: (id: string) => request<void>(`/api/nodes/${id}`, { method: 'DELETE' }),

  listServers: () => request<Server[]>('/api/servers'),
  createServer: (body: {
    node_id: string;
    name: string;
    image: string;
    startup_command: string[];
    env: Record<string, string>;
    limits: ResourceLimits;
    ports: { host_ip: string; host_port: number; container_port: number; protocol: string }[];
  }) =>
    request<Server>('/api/servers', {
      method: 'POST',
      body: JSON.stringify(body),
    }),
  powerServer: (id: string, action: 'start' | 'stop' | 'restart' | 'kill') =>
    request<{ server_id: string; state: Server['state'] }>(`/api/servers/${id}/power`, {
      method: 'POST',
      body: JSON.stringify({ action }),
    }),
  deleteServer: (id: string) => request<void>(`/api/servers/${id}`, { method: 'DELETE' }),
  consoleToken: (id: string) =>
    request<ConsoleTokenResponse>(`/api/servers/${id}/console-token`, { method: 'POST' }),

  // Files & SFTP
  listFiles: (serverId: string, path = '') =>
    request<FileEntry[]>(`/api/servers/${serverId}/files?path=${encodeURIComponent(path)}`),
  readFile: (serverId: string, path: string) =>
    request<{ content: string }>(
      `/api/servers/${serverId}/files/content?path=${encodeURIComponent(path)}`
    ),
  writeFile: (serverId: string, path: string, content: string) =>
    request<void>(`/api/servers/${serverId}/files/content`, {
      method: 'PUT',
      body: JSON.stringify({ path, content }),
    }),
  mkdirFile: (serverId: string, path: string) =>
    request<void>(`/api/servers/${serverId}/files/mkdir`, {
      method: 'POST',
      body: JSON.stringify({ path }),
    }),
  renameFile: (serverId: string, from: string, to: string) =>
    request<void>(`/api/servers/${serverId}/files/rename`, {
      method: 'POST',
      body: JSON.stringify({ from, to }),
    }),
  deleteFile: (serverId: string, path: string) =>
    request<void>(`/api/servers/${serverId}/files?path=${encodeURIComponent(path)}`, {
      method: 'DELETE',
    }),
  compressFiles: (serverId: string, root: string, files: string[]) =>
    request<{ archive: string }>(`/api/servers/${serverId}/files/compress`, {
      method: 'POST',
      body: JSON.stringify({ root, files }),
    }),
  decompressFile: (serverId: string, file: string) =>
    request<void>(`/api/servers/${serverId}/files/decompress`, {
      method: 'POST',
      body: JSON.stringify({ file }),
    }),
  sftpDetails: (serverId: string) => request<SftpDetails>(`/api/servers/${serverId}/sftp`),

  // Eggs / Templates
  listEggs: () => request<EggTemplate[]>('/api/eggs'),
  createEgg: (body: {
    name: string;
    author: string;
    description: string;
    docker_image: string;
    startup_command: string;
    stop_command: string;
  }) =>
    request<EggTemplate>('/api/eggs', {
      method: 'POST',
      body: JSON.stringify(body),
    }),
  importEggJson: (jsonObj: unknown) =>
    request<EggTemplate>('/api/eggs/import', {
      method: 'POST',
      body: JSON.stringify(jsonObj),
    }),
  deleteEgg: (id: string) => request<void>(`/api/eggs/${id}`, { method: 'DELETE' }),

  // Subusers
  listSubusers: (serverId: string) => request<ServerSubuser[]>(`/api/servers/${serverId}/subusers`),
  addSubuser: (serverId: string, username: string, permissions: string[]) =>
    request<ServerSubuser[]>(`/api/servers/${serverId}/subusers`, {
      method: 'POST',
      body: JSON.stringify({ username, permissions }),
    }),
  deleteSubuser: (serverId: string, subuserId: string) =>
    request<void>(`/api/servers/${serverId}/subusers/${subuserId}`, { method: 'DELETE' }),

  // Backups
  listBackups: (serverId: string) => request<ServerBackup[]>(`/api/servers/${serverId}/backups`),
  createBackup: (serverId: string, name?: string) =>
    request<ServerBackup>(`/api/servers/${serverId}/backups`, {
      method: 'POST',
      body: JSON.stringify({ name: name || null }),
    }),
  restoreBackup: (serverId: string, backupId: string) =>
    request<void>(`/api/servers/${serverId}/backups/${backupId}/restore`, { method: 'POST' }),
  deleteBackup: (serverId: string, backupId: string) =>
    request<void>(`/api/servers/${serverId}/backups/${backupId}`, { method: 'DELETE' }),

  // Schedules
  listSchedules: (serverId: string) =>
    request<ServerSchedule[]>(`/api/servers/${serverId}/schedules`),
  createSchedule: (
    serverId: string,
    body: { name: string; interval_minutes: number; action: ScheduleAction; enabled: boolean }
  ) =>
    request<ServerSchedule>(`/api/servers/${serverId}/schedules`, {
      method: 'POST',
      body: JSON.stringify(body),
    }),
  runScheduleNow: (serverId: string, scheduleId: string) =>
    request<void>(`/api/servers/${serverId}/schedules/${scheduleId}/run`, { method: 'POST' }),
  deleteSchedule: (serverId: string, scheduleId: string) =>
    request<void>(`/api/servers/${serverId}/schedules/${scheduleId}`, { method: 'DELETE' }),

  // Allocations
  listNodeAllocations: (nodeId: string) =>
    request<NodeAllocation[]>(`/api/nodes/${nodeId}/allocations`),
  createNodeAllocations: (
    nodeId: string,
    body: { ip: string; start_port: number; end_port?: number; notes?: string }
  ) =>
    request<NodeAllocation[]>(`/api/nodes/${nodeId}/allocations`, {
      method: 'POST',
      body: JSON.stringify(body),
    }),
  deleteNodeAllocation: (nodeId: string, allocId: string) =>
    request<void>(`/api/nodes/${nodeId}/allocations/${allocId}`, { method: 'DELETE' }),
  listServerAllocations: (serverId: string) =>
    request<NodeAllocation[]>(`/api/servers/${serverId}/allocations`),
  assignAllocation: (serverId: string, allocId: string) =>
    request<void>(`/api/servers/${serverId}/allocations/${allocId}/assign`, { method: 'POST' }),
  unassignAllocation: (serverId: string, allocId: string) =>
    request<void>(`/api/servers/${serverId}/allocations/${allocId}/unassign`, { method: 'POST' }),

  // Global Admin
  adminOverview: () => request<AdminOverview>('/api/admin/overview'),
  adminListUsers: () => request<UserPublic[]>('/api/admin/users'),
  adminUpdateUserRole: (id: string, role: 'admin' | 'user') =>
    request<void>(`/api/admin/users/${id}/role`, {
      method: 'PATCH',
      body: JSON.stringify({ role }),
    }),
  adminUpdateUserEmail: (id: string, email: string) =>
    request<void>(`/api/admin/users/${id}/email`, {
      method: 'PATCH',
      body: JSON.stringify({ email }),
    }),
  adminDeleteUser: (id: string) => request<void>(`/api/admin/users/${id}`, { method: 'DELETE' }),

  // Binary Upload
  uploadBinaryFile: async (serverId: string, path: string, file: File) => {
    const token = getStoredToken();
    const res = await fetch(
      `/api/servers/${serverId}/files/upload?path=${encodeURIComponent(path)}`,
      {
        method: 'POST',
        headers: token ? { Authorization: `Bearer ${token}` } : {},
        body: file,
      }
    );
    if (!res.ok) {
      const data = await res.json().catch(() => ({}));
      throw new Error(data.error || `HTTP ${res.status}`);
    }
  },

  // Phase 6: Modrinth & Egg Catalog
  searchModrinth: (q: string, projectType = 'plugin') =>
    request<{ hits: ModrinthHit[] }>(
      `/api/mods/search?q=${encodeURIComponent(q)}&project_type=${encodeURIComponent(projectType)}`
    ),
  installModrinthMod: (serverId: string, projectId: string, targetDir: string) =>
    request<{ path: string; size_bytes: number }>(`/api/servers/${serverId}/mods/install`, {
      method: 'POST',
      body: JSON.stringify({ project_id: projectId, target_dir: targetDir }),
    }),
  eggCatalog: () => request<CatalogEggItem[]>('/api/eggs/catalog'),
  installCatalogEgg: (slug: string) =>
    request<EggTemplate>('/api/eggs/catalog/install', {
      method: 'POST',
      body: JSON.stringify({ slug }),
    }),

  // Phase 7: Webhooks, S3 & Migration
  listWebhooks: () => request<WebhookConfig[]>('/api/admin/webhooks'),
  createWebhook: (body: { name: string; kind: string; url: string }) =>
    request<WebhookConfig>('/api/admin/webhooks', { method: 'POST', body: JSON.stringify(body) }),
  deleteWebhook: (id: string) => request<void>(`/api/admin/webhooks/${id}`, { method: 'DELETE' }),
  testWebhook: (id: string) => request<void>(`/api/admin/webhooks/${id}/test`, { method: 'POST' }),
  getS3Config: () => request<Record<string, unknown>>('/api/admin/s3'),
  saveS3Config: (body: Record<string, unknown>) =>
    request<Record<string, unknown>>('/api/admin/s3', { method: 'PUT', body: JSON.stringify(body) }),
  migrateServer: (serverId: string, targetNodeId: string) =>
    request<unknown>(`/api/admin/servers/${serverId}/migrate`, {
      method: 'POST',
      body: JSON.stringify({ target_node_id: targetNodeId }),
    }),

  // Phase 8: API Keys, Audit Logs & OAuth2
  listApiKeys: () => request<ApiKeyPublic[]>('/api/auth/api-keys'),
  createApiKey: (name: string) =>
    request<{ id: string; name: string; prefix: string; secret_key: string }>('/api/auth/api-keys', {
      method: 'POST',
      body: JSON.stringify({ name }),
    }),
  deleteApiKey: (id: string) => request<void>(`/api/auth/api-keys/${id}`, { method: 'DELETE' }),
  listAuditLogs: () => request<AuditLogEntry[]>('/api/admin/audit-logs'),
  getOauthConfig: () => request<Record<string, unknown>>('/api/admin/oauth'),
  saveOauthConfig: (body: Record<string, unknown>) =>
    request<Record<string, unknown>>('/api/admin/oauth', {
      method: 'PUT',
      body: JSON.stringify(body),
    }),

  // Phase 9: Innovations (Public Status, Guest Links, Doctor, Auto-Sleep)
  publicStatus: () => request<PublicStatusResponse>('/api/public/status'),
  listGuestLinks: (serverId: string) =>
    request<GuestLink[]>(`/api/servers/${serverId}/guest-links`),
  createGuestLink: (serverId: string, label: string, minutes: number) =>
    request<GuestLink>(`/api/servers/${serverId}/guest-links`, {
      method: 'POST',
      body: JSON.stringify({ label, minutes }),
    }),
  deleteGuestLink: (serverId: string, linkId: string) =>
    request<void>(`/api/servers/${serverId}/guest-links/${linkId}`, { method: 'DELETE' }),
  resolveGuestLink: (token: string) =>
    request<{
      label: string;
      expires_at: string;
      server: { id: string; name: string; image: string; state: string };
      console: { token: string; ws_url: string };
    }>(`/api/public/guest/${encodeURIComponent(token)}`),
  doctorAnalyze: (serverId: string, logSample: string) =>
    request<{ healthy: boolean; findings: DoctorFinding[] }>(
      `/api/servers/${serverId}/doctor/analyze`,
      {
        method: 'POST',
        body: JSON.stringify({ log_sample: logSample }),
      }
    ),
  doctorFix: (serverId: string, action: string) =>
    request<{ fixed: boolean; action: string }>(`/api/servers/${serverId}/doctor/fix`, {
      method: 'POST',
      body: JSON.stringify({ action }),
    }),
  getAutosleep: (serverId: string) =>
    request<{ enabled: boolean; idle_minutes: number; wake_on_join: boolean }>(
      `/api/servers/${serverId}/autosleep`
    ),
  saveAutosleep: (
    serverId: string,
    body: { enabled: boolean; idle_minutes: number; wake_on_join: boolean }
  ) =>
    request<{ enabled: boolean; idle_minutes: number; wake_on_join: boolean }>(
      `/api/servers/${serverId}/autosleep`,
      {
        method: 'PUT',
        body: JSON.stringify(body),
      }
    ),

  // Phase 10: Staging Clone, Cloudflare DNS/SRV & Live Players
  cloneServer: (serverId: string, name?: string) =>
    request<Server>(`/api/servers/${serverId}/clone`, {
      method: 'POST',
      body: JSON.stringify({ name: name || null }),
    }),
  getCloudflareConfig: () => request<Record<string, unknown>>('/api/admin/cloudflare'),
  saveCloudflareConfig: (body: Record<string, unknown>) =>
    request<Record<string, unknown>>('/api/admin/cloudflare', {
      method: 'PUT',
      body: JSON.stringify(body),
    }),
  getSubdomain: (serverId: string) =>
    request<{ fqdn: string; subdomain: string; domain: string; target_port: number } | null>(
      `/api/servers/${serverId}/subdomain`
    ),
  createSubdomain: (serverId: string, subdomain: string, port: number) =>
    request<{ fqdn: string; subdomain: string; domain: string; target_port: number }>(
      `/api/servers/${serverId}/subdomain`,
      {
        method: 'POST',
        body: JSON.stringify({ subdomain, port }),
      }
    ),
  playerAction: (
    serverId: string,
    action: 'kick' | 'ban' | 'whitelist_add' | 'whitelist_remove' | 'say',
    target: string,
    reason?: string
  ) =>
    request<{ dispatched: boolean; command: string }>(`/api/servers/${serverId}/players/action`, {
      method: 'POST',
      body: JSON.stringify({ action, target, reason: reason || null }),
    }),
};

export function formatBytes(bytes: number): string {
  if (!bytes || bytes <= 0) return '0 B';
  const units = ['B', 'KiB', 'MiB', 'GiB', 'TiB'];
  const i = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1);
  return `${(bytes / Math.pow(1024, i)).toFixed(i === 0 ? 0 : 1)} ${units[i]}`;
}
