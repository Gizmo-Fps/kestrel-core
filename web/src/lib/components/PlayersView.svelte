<script lang="ts">
  import { onMount } from 'svelte';
  import { api, type Server } from '../api';

  interface Props {
    server: Server;
    onCloned: () => void;
  }

  let { server, onCloned }: Props = $props();

  let playerName = $state('');
  let reason = $state('');
  let broadcastMsg = $state('');

  let subdomainInput = $state('');
  let subdomainPort = $state(25565);
  let activeSubdomain = $state<{ fqdn: string; target_port: number } | null>(null);

  let cloneName = $state('');
  let cloning = $state(false);
  let notice = $state('');
  let error = $state('');

  onMount(async () => {
    try {
      activeSubdomain = await api.getSubdomain(server.id);
    } catch {
      // ignore
    }
  });

  async function runPlayerAction(action: 'kick' | 'ban' | 'whitelist_add' | 'whitelist_remove') {
    if (!playerName.trim()) return;
    notice = '';
    error = '';
    try {
      const res = await api.playerAction(server.id, action, playerName.trim(), reason.trim());
      notice = `Commande envoyée : ${res.command}`;
      playerName = '';
      reason = '';
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  async function sendBroadcast(e: Event) {
    e.preventDefault();
    if (!broadcastMsg.trim()) return;
    notice = '';
    error = '';
    try {
      await api.playerAction(server.id, 'say', broadcastMsg.trim());
      notice = 'Annonce diffusée aux joueurs.';
      broadcastMsg = '';
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  async function saveSubdomain(e: Event) {
    e.preventDefault();
    notice = '';
    error = '';
    try {
      activeSubdomain = await api.createSubdomain(
        server.id,
        subdomainInput.trim(),
        Number(subdomainPort)
      );
      notice = `Sous-domaine ${activeSubdomain.fqdn} configuré !`;
      subdomainInput = '';
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  async function handleClone(e: Event) {
    e.preventDefault();
    cloning = true;
    notice = '';
    error = '';
    try {
      const created = await api.cloneServer(server.id, cloneName.trim() || undefined);
      notice = `Serveur Staging « ${created.name} » créé en 1 clic !`;
      cloneName = '';
      onCloned();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      cloning = false;
    }
  }
</script>

<div class="space-y-6">
  {#if notice}
    <div class="rounded-xl border border-[#06B6D4]/40 bg-[#06B6D4]/15 px-4 py-2.5 text-xs text-cyan-200">{notice}</div>
  {/if}
  {#if error}
    <div class="rounded-xl border border-[#F97316]/40 bg-[#F97316]/15 px-4 py-2.5 text-xs text-orange-200">{error}</div>
  {/if}

  <!-- Live Player Moderation -->
  <div class="kestrel-card rounded-2xl p-5 space-y-4">
    <div>
      <h3 class="text-sm font-bold text-[#F97316]">Modération Joueurs & Annonces en direct</h3>
      <p class="text-xs text-slate-400">
        Expulsez, bannissez, gérez la whitelist ou diffusez un message en jeu sans quitter le tableau de bord.
      </p>
    </div>

    <div class="grid grid-cols-1 gap-3 md:grid-cols-2">
      <input
        bind:value={playerName}
        placeholder="Pseudo du joueur (ex: Steve)"
        class="rounded-xl border border-slate-700 bg-[#0B0F17] px-3.5 py-2 text-xs text-white"
      />
      <input
        bind:value={reason}
        placeholder="Raison (optionnel)"
        class="rounded-xl border border-slate-700 bg-[#0B0F17] px-3.5 py-2 text-xs text-white"
      />
    </div>

    <div class="flex flex-wrap gap-2">
      <button onclick={() => runPlayerAction('whitelist_add')} class="kestrel-btn-cyan rounded-lg px-3.5 py-1.5 text-xs">
        + Whitelist
      </button>
      <button onclick={() => runPlayerAction('whitelist_remove')} class="rounded-lg border border-slate-700 bg-slate-900 px-3.5 py-1.5 text-xs text-slate-300 hover:text-white">
        − Retirer Whitelist
      </button>
      <button onclick={() => runPlayerAction('kick')} class="rounded-lg border border-[#F97316]/40 bg-[#F97316]/15 px-3.5 py-1.5 text-xs text-[#F97316]">
        Kick
      </button>
      <button onclick={() => runPlayerAction('ban')} class="kestrel-btn-primary rounded-lg px-3.5 py-1.5 text-xs">
        Ban
      </button>
    </div>

    <form onsubmit={sendBroadcast} class="flex gap-2 border-t border-slate-800 pt-4">
      <input
        bind:value={broadcastMsg}
        placeholder="Diffuser une annonce à tous les joueurs connectés..."
        class="flex-1 rounded-xl border border-slate-700 bg-[#0B0F17] px-3.5 py-2 text-xs text-white"
      />
      <button type="submit" class="kestrel-btn-cyan rounded-xl px-4 py-2 text-xs">Annoncer</button>
    </form>
  </div>

  <!-- Cloudflare SRV Automatic Subdomain -->
  <div class="kestrel-card rounded-2xl p-5 space-y-4">
    <div class="flex flex-wrap items-center justify-between gap-2">
      <div>
        <h3 class="text-sm font-bold text-[#06B6D4]">Sous-domaine automatique (Cloudflare SRV)</h3>
        <p class="text-xs text-slate-400">
          Offrez une adresse propre à vos joueurs sans exposer l'IP ni le port.
        </p>
      </div>
      {#if activeSubdomain}
        <span class="rounded-full border border-[#06B6D4]/40 bg-[#06B6D4]/15 px-3 py-1 font-mono text-xs font-bold text-[#06B6D4]">
          {activeSubdomain.fqdn}
        </span>
      {/if}
    </div>

    <form onsubmit={saveSubdomain} class="flex flex-wrap gap-2">
      <input
        bind:value={subdomainInput}
        required
        placeholder="ex: survie"
        class="flex-1 rounded-xl border border-slate-700 bg-[#0B0F17] px-3.5 py-2 text-xs text-white"
      />
      <input
        type="number"
        bind:value={subdomainPort}
        class="w-28 rounded-xl border border-slate-700 bg-[#0B0F17] px-3 py-2 font-mono text-xs text-white"
      />
      <button type="submit" class="kestrel-btn-cyan rounded-xl px-4 py-2 text-xs">
        Attribuer le sous-domaine
      </button>
    </form>
  </div>

  <!-- 1-Click Clone / Staging -->
  <form onsubmit={handleClone} class="kestrel-card-dual rounded-2xl p-5 space-y-3">
    <div>
      <h3 class="text-sm font-bold text-white">Mode Clone / Staging en 1 clic</h3>
      <p class="text-xs text-slate-300">
        Duplique ce serveur dans un conteneur bac à sable isolé pour tester un plugin ou une mise à jour sans risque.
      </p>
    </div>
    <div class="flex flex-wrap gap-2">
      <input
        bind:value={cloneName}
        placeholder="{server.name} [Staging]"
        class="flex-1 rounded-xl border border-slate-700 bg-[#0B0F17] px-3.5 py-2 text-xs text-white"
      />
      <button type="submit" disabled={cloning} class="kestrel-btn-primary rounded-xl px-5 py-2 text-xs disabled:opacity-50">
        {cloning ? 'Clonage...' : 'Cloner en Staging'}
      </button>
    </div>
  </form>
</div>
