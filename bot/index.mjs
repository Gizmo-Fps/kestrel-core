/**
 * Kestrel Core — Lightweight Companion Discord Bot (Zero External Dependencies)
 * Connects directly to your Kestrel Core Panel using a personal `kc_...` API Key.
 *
 * Env vars:
 *   KESTREL_URL     (e.g. http://127.0.0.1:3000)
 *   KESTREL_API_KEY (e.g. kc_xxxxxxxx...)
 */

const KESTREL_URL = (process.env.KESTREL_URL || 'http://127.0.0.1:3000').replace(/\/$/, '');
const KESTREL_API_KEY = process.env.KESTREL_API_KEY || '';

if (!KESTREL_API_KEY.startsWith('kc_')) {
  console.error('[Kestrel Bot] Set KESTREL_API_KEY=kc_... from your Kestrel Core Profile.');
  process.exit(1);
}

async function kestrelApi(path, init = {}) {
  const res = await fetch(`${KESTREL_URL}${path}`, {
    ...init,
    headers: {
      Authorization: `Bearer ${KESTREL_API_KEY}`,
      'Content-Type': 'application/json',
      ...(init.headers || {}),
    },
  });
  if (!res.ok) {
    throw new Error(`Kestrel API HTTP ${res.status}: ${await res.text()}`);
  }
  return res.status === 204 ? null : res.json();
}

export async function handleCommand(args) {
  const [sub, id, arg] = args;
  if (sub === 'list') {
    const servers = await kestrelApi('/api/servers');
    return servers.map((s) => `• ${s.name} [${s.state}] (${s.id.slice(0, 8)})`).join('\n') || 'Aucun serveur.';
  }
  if (sub === 'power' && id && arg) {
    await kestrelApi(`/api/servers/${id}/power`, {
      method: 'POST',
      body: JSON.stringify({ action: arg }),
    });
    return `Action '${arg}' envoyée au serveur ${id}.`;
  }
  if (sub === 'backup' && id) {
    const b = await kestrelApi(`/api/servers/${id}/backups`, {
      method: 'POST',
      body: JSON.stringify({ name: `Discord-${new Date().toISOString().slice(0, 16)}` }),
    });
    return `Sauvegarde créée : ${b.name} (${b.size_bytes} octets).`;
  }
  return 'Commandes : list | power <server_id> <start|stop|restart> | backup <server_id>';
}

if (import.meta.url === `file://${process.argv[1]}` || process.argv[2]) {
  const out = await handleCommand(process.argv.slice(2));
  console.log(out);
}
