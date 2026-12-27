<script lang="ts">
  import { onMount } from 'svelte';
  import { api, type AuditLogEntry, type WebhookConfig } from '../api';

  let sub = $state<'webhooks' | 's3' | 'oauth' | 'audit'>('webhooks');
  let webhooks = $state<WebhookConfig[]>([]);
  let logs = $state<AuditLogEntry[]>([]);

  let whName = $state('');
  let whKind = $state<'discord' | 'telegram' | 'generic'>('discord');
  let whUrl = $state('');

  let s3 = $state<Record<string, any>>({
    enabled: false,
    endpoint: '',
    region: 'auto',
    bucket: '',
    access_key: '',
    retention_days: 14,
  });

  let oauth = $state<Record<string, any>>({
    discord_enabled: false,
    discord_client_id: '',
    github_enabled: false,
    github_client_id: '',
  });

  let notice = $state('');
  let error = $state('');

  async function refresh() {
    try {
      const [w, s, o, l] = await Promise.all([
        api.listWebhooks(),
        api.getS3Config(),
        api.getOauthConfig(),
        api.listAuditLogs(),
      ]);
      webhooks = w;
      s3 = s;
      oauth = o;
      logs = l;
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  onMount(refresh);

  async function addWebhook(e: Event) {
    e.preventDefault();
    notice = '';
    error = '';
    try {
      await api.createWebhook({ name: whName, kind: whKind, url: whUrl });
      whName = '';
      whUrl = '';
      notice = 'Webhook ajouté.';
      await refresh();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  async function testHook(id: string) {
    notice = '';
    error = '';
    try {
      await api.testWebhook(id);
      notice = 'Notification de test envoyée !';
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  async function removeHook(id: string) {
    await api.deleteWebhook(id);
    await refresh();
  }

  async function saveS3(e: Event) {
    e.preventDefault();
    notice = '';
    await api.saveS3Config(s3);
    notice = 'Configuration S3 enregistrée.';
  }

  async function saveOauth(e: Event) {
    e.preventDefault();
    notice = '';
    await api.saveOauthConfig(oauth);
    notice = 'Fournisseurs OAuth2 mis à jour.';
  }
</script>

<div class="space-y-6">
  <div class="kestrel-hero rounded-2xl p-6">
    <h2 class="text-2xl font-extrabold text-white">Cloud, Alertes & Sécurité</h2>
    <p class="mt-1 text-xs text-slate-300">
      Configurez les webhooks Discord/Telegram, le stockage externe S3 (R2 / B2 / MinIO), OAuth2 et consultez les journaux d'audit.
    </p>
    <div class="kestrel-gradient-bar mt-4 h-1 w-full rounded-full opacity-80"></div>
  </div>

  <div class="flex flex-wrap gap-2">
    {#each [
      ['webhooks', 'Webhooks & Alertes'],
      ['s3', 'Stockage S3 Cloud'],
      ['oauth', 'OAuth2 (Discord / GitHub)'],
      ['audit', 'Journaux d\'audit'],
    ] as [id, label]}
      <button
        onclick={() => (sub = id as any)}
        class="rounded-xl px-4 py-2 text-xs font-bold transition {sub === id
          ? 'bg-[#F97316]/20 text-[#F97316] border border-[#F97316]/45'
          : 'kestrel-card text-slate-400 hover:text-white'}"
      >
        {label}
      </button>
    {/each}
  </div>

  {#if notice}
    <div class="rounded-xl border border-[#06B6D4]/40 bg-[#06B6D4]/15 px-4 py-2.5 text-xs text-cyan-200">{notice}</div>
  {/if}
  {#if error}
    <div class="rounded-xl border border-[#F97316]/40 bg-[#F97316]/15 px-4 py-2.5 text-xs text-orange-200">{error}</div>
  {/if}

  {#if sub === 'webhooks'}
    <form onsubmit={addWebhook} class="kestrel-card grid grid-cols-1 gap-3 rounded-2xl p-5 md:grid-cols-4">
      <input bind:value={whName} required placeholder="Ex: Alertes Discord" class="rounded-lg border border-slate-700 bg-[#0B0F17] px-3 py-2 text-xs text-white" />
      <select bind:value={whKind} class="rounded-lg border border-slate-700 bg-[#0B0F17] px-3 py-2 text-xs text-white">
        <option value="discord">Discord</option>
        <option value="telegram">Telegram</option>
        <option value="generic">Webhook JSON</option>
      </select>
      <input bind:value={whUrl} required placeholder="https://discord.com/api/webhooks/..." class="rounded-lg border border-slate-700 bg-[#0B0F17] px-3 py-2 text-xs text-white" />
      <button type="submit" class="kestrel-btn-primary rounded-lg py-2 text-xs">+ Ajouter</button>
    </form>

    <div class="space-y-2.5">
      {#each webhooks as h (h.id)}
        <div class="kestrel-card flex flex-wrap items-center justify-between gap-3 rounded-xl p-4 text-xs">
          <div>
            <div class="font-bold text-white">{h.name} <span class="ml-2 rounded bg-[#06B6D4]/15 px-2 py-0.5 text-[10px] uppercase text-[#06B6D4]">{h.kind}</span></div>
            <div class="mt-0.5 font-mono text-[11px] text-slate-400 truncate max-w-xl">{h.url}</div>
          </div>
          <div class="flex gap-2">
            <button onclick={() => testHook(h.id)} class="rounded-lg bg-[#06B6D4]/15 px-3 py-1.5 text-[#06B6D4] hover:bg-[#06B6D4]/25">Tester</button>
            <button onclick={() => removeHook(h.id)} class="rounded-lg bg-slate-800 px-3 py-1.5 text-slate-300 hover:text-white">Supprimer</button>
          </div>
        </div>
      {:else}
        <div class="kestrel-card rounded-xl p-8 text-center text-xs text-slate-500">Aucun webhook configuré.</div>
      {/each}
    </div>
  {:else if sub === 's3'}
    <form onsubmit={saveS3} class="kestrel-card grid grid-cols-1 gap-4 rounded-2xl p-6 md:grid-cols-2">
      <label class="flex items-center gap-2 text-xs text-slate-200 md:col-span-2">
        <input type="checkbox" bind:checked={s3.enabled} /> Activer les sauvegardes externes S3 (Cloudflare R2, Backblaze B2, MinIO, AWS)
      </label>
      <input bind:value={s3.endpoint} placeholder="Endpoint S3 (https://...)" class="rounded-lg border border-slate-700 bg-[#0B0F17] px-3 py-2 text-xs text-white" />
      <input bind:value={s3.bucket} placeholder="Nom du Bucket" class="rounded-lg border border-slate-700 bg-[#0B0F17] px-3 py-2 text-xs text-white" />
      <input bind:value={s3.region} placeholder="Région (auto / eu-west-3)" class="rounded-lg border border-slate-700 bg-[#0B0F17] px-3 py-2 text-xs text-white" />
      <input bind:value={s3.access_key} placeholder="Access Key ID" class="rounded-lg border border-slate-700 bg-[#0B0F17] px-3 py-2 text-xs text-white" />
      <div class="md:col-span-2 flex justify-end">
        <button type="submit" class="kestrel-btn-primary rounded-xl px-5 py-2 text-xs">Enregistrer S3</button>
      </div>
    </form>
  {:else if sub === 'oauth'}
    <form onsubmit={saveOauth} class="kestrel-card grid grid-cols-1 gap-4 rounded-2xl p-6 md:grid-cols-2">
      <div class="space-y-2">
        <label class="flex items-center gap-2 text-xs font-bold text-[#06B6D4]">
          <input type="checkbox" bind:checked={oauth.discord_enabled} /> Connexion Discord OAuth2
        </label>
        <input bind:value={oauth.discord_client_id} placeholder="Discord Client ID" class="w-full rounded-lg border border-slate-700 bg-[#0B0F17] px-3 py-2 text-xs text-white" />
      </div>
      <div class="space-y-2">
        <label class="flex items-center gap-2 text-xs font-bold text-[#F97316]">
          <input type="checkbox" bind:checked={oauth.github_enabled} /> Connexion GitHub OAuth2
        </label>
        <input bind:value={oauth.github_client_id} placeholder="GitHub Client ID" class="w-full rounded-lg border border-slate-700 bg-[#0B0F17] px-3 py-2 text-xs text-white" />
      </div>
      <div class="md:col-span-2 flex justify-end">
        <button type="submit" class="kestrel-btn-cyan rounded-xl px-5 py-2 text-xs">Enregistrer OAuth2</button>
      </div>
    </form>
  {:else}
    <div class="kestrel-card divide-y divide-slate-800/80 overflow-hidden rounded-2xl">
      {#each logs as entry (entry.id)}
        <div class="flex flex-wrap items-center justify-between gap-2 px-5 py-3 text-xs">
          <div>
            <span class="font-bold text-[#F97316]">{entry.actor_username}</span>
            <span class="mx-2 rounded bg-[#06B6D4]/15 px-2 py-0.5 font-mono text-[10px] text-[#06B6D4]">{entry.action}</span>
            <span class="text-white">{entry.target}</span>
            <span class="ml-2 text-slate-400">{entry.details}</span>
          </div>
          <span class="font-mono text-[11px] text-slate-500">{new Date(entry.created_at).toLocaleString()}</span>
        </div>
      {:else}
        <div class="p-8 text-center text-xs text-slate-500">Aucun événement enregistré pour le moment.</div>
      {/each}
    </div>
  {/if}
</div>
