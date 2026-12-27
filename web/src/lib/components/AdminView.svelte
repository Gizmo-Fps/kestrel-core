<script lang="ts">
  import { onMount } from 'svelte';
  import { api, type AdminOverview, type UserPublic } from '../api';

  interface Props {
    currentUser: UserPublic;
    onNavigate: (tab: 'servers' | 'nodes' | 'eggs' | 'admin') => void;
  }

  let { currentUser, onNavigate }: Props = $props();

  let overview = $state<AdminOverview | null>(null);
  let users = $state<UserPublic[]>([]);
  let error = $state('');
  let notice = $state('');

  async function refresh() {
    error = '';
    try {
      const [ov, us] = await Promise.all([api.adminOverview(), api.adminListUsers()]);
      overview = ov;
      users = us;
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  onMount(refresh);

  async function toggleRole(u: UserPublic) {
    notice = '';
    error = '';
    const nextRole = u.role === 'admin' ? 'user' : 'admin';
    try {
      await api.adminUpdateUserRole(u.id, nextRole);
      notice = `Rôle de « ${u.username} » mis à jour en ${nextRole.toUpperCase()}.`;
      await refresh();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  async function removeUser(u: UserPublic) {
    notice = '';
    error = '';
    try {
      await api.adminDeleteUser(u.id);
      notice = `Utilisateur « ${u.username} » supprimé.`;
      await refresh();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  const ramPercent = $derived(
    overview && overview.total_memory_mb > 0
      ? Math.min(100, Math.round((overview.allocated_memory_mb / overview.total_memory_mb) * 100))
      : 0
  );
  const diskPercent = $derived(
    overview && overview.total_disk_mb > 0
      ? Math.min(100, Math.round((overview.allocated_disk_mb / overview.total_disk_mb) * 100))
      : 0
  );
</script>

<div class="space-y-6">
  <!-- Admin Hero -->
  <div class="kestrel-hero rounded-2xl p-6">
    <div class="flex flex-wrap items-center justify-between gap-4">
      <div>
        <div class="inline-flex items-center gap-2 rounded-full border border-[#F97316]/40 bg-[#F97316]/15 px-3 py-1 text-[11px] font-bold uppercase tracking-wider text-[#F97316]">
          <span class="h-2 w-2 rounded-full bg-[#F97316] animate-pulse"></span>
          Centre d'Administration Kestrel Core
        </div>
        <h2 class="mt-3 text-2xl font-extrabold tracking-tight text-white">
          Pilotage global du cluster
        </h2>
        <p class="mt-1 text-xs text-slate-300">
          Supervisez vos nœuds VPS, vos comptes utilisateurs, vos modèles d'Eggs et l'allocation globale des ressources.
        </p>
      </div>
      <div class="flex flex-wrap gap-2">
        <button onclick={() => onNavigate('nodes')} class="kestrel-btn-cyan rounded-xl px-4 py-2.5 text-xs">
          Gérer les Nœuds
        </button>
        <button onclick={() => onNavigate('eggs')} class="kestrel-btn-primary rounded-xl px-4 py-2.5 text-xs">
          Modèles / Eggs
        </button>
      </div>
    </div>
    <div class="kestrel-gradient-bar mt-5 h-1 w-full rounded-full opacity-80"></div>
  </div>

  {#if notice}
    <div class="rounded-xl border border-emerald-500/40 bg-emerald-500/15 px-4 py-2.5 text-xs text-emerald-200">
      {notice}
    </div>
  {/if}
  {#if error}
    <div class="rounded-xl border border-red-500/40 bg-red-500/15 px-4 py-2.5 text-xs text-red-200">
      {error}
    </div>
  {/if}

  {#if overview}
    <!-- Vibrant KPI Cards -->
    <div class="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-4">
      <div class="kestrel-card-orange rounded-2xl p-5">
        <div class="text-xs font-semibold uppercase tracking-wider text-orange-300">Serveurs</div>
        <div class="mt-2 flex items-baseline gap-2">
          <span class="text-3xl font-black text-white">{overview.servers_total}</span>
          <span class="text-xs font-medium text-emerald-400">{overview.servers_running} en ligne</span>
        </div>
      </div>

      <div class="kestrel-card-cyan rounded-2xl p-5">
        <div class="text-xs font-semibold uppercase tracking-wider text-cyan-300">Nœuds VPS</div>
        <div class="mt-2 flex items-baseline gap-2">
          <span class="text-3xl font-black text-white">{overview.nodes_total}</span>
          <span class="text-xs font-medium text-cyan-300">{overview.nodes_online} connectés</span>
        </div>
      </div>

      <div class="kestrel-card-violet rounded-2xl p-5">
        <div class="text-xs font-semibold uppercase tracking-wider text-violet-300">Modèles / Eggs</div>
        <div class="mt-2 flex items-baseline gap-2">
          <span class="text-3xl font-black text-white">{overview.eggs_total}</span>
          <span class="text-xs font-medium text-slate-400">prêts au déploiement</span>
        </div>
      </div>

      <div class="kestrel-card-emerald rounded-2xl p-5">
        <div class="text-xs font-semibold uppercase tracking-wider text-emerald-300">Utilisateurs</div>
        <div class="mt-2 flex items-baseline gap-2">
          <span class="text-3xl font-black text-white">{overview.users_total}</span>
          <span class="text-xs font-medium text-emerald-300">comptes actifs</span>
        </div>
      </div>
    </div>

    <!-- Global Resource Allocation Bars -->
    <div class="grid grid-cols-1 gap-4 md:grid-cols-2">
      <div class="kestrel-card rounded-2xl p-5">
        <div class="flex items-center justify-between text-xs">
          <span class="font-semibold text-slate-200">Allocation Mémoire RAM du cluster</span>
          <span class="font-mono text-[#06B6D4]">
            {overview.allocated_memory_mb} / {overview.total_memory_mb} MiB ({ramPercent}%)
          </span>
        </div>
        <div class="mt-3 h-2.5 w-full overflow-hidden rounded-full bg-slate-900">
          <div
            class="h-full rounded-full bg-gradient-to-r from-[#06B6D4] to-[#38BDF8] transition-all"
            style="width: {ramPercent}%"
          ></div>
        </div>
      </div>

      <div class="kestrel-card rounded-2xl p-5">
        <div class="flex items-center justify-between text-xs">
          <span class="font-semibold text-slate-200">Allocation Stockage Disque du cluster</span>
          <span class="font-mono text-[#F97316]">
            {overview.allocated_disk_mb} / {overview.total_disk_mb} MiB ({diskPercent}%)
          </span>
        </div>
        <div class="mt-3 h-2.5 w-full overflow-hidden rounded-full bg-slate-900">
          <div
            class="h-full rounded-full bg-gradient-to-r from-[#F97316] to-[#EF4444] transition-all"
            style="width: {diskPercent}%"
          ></div>
        </div>
      </div>
    </div>
  {/if}

  <!-- Users Management Table -->
  <div class="kestrel-card overflow-hidden rounded-2xl">
    <div class="flex items-center justify-between border-b border-slate-800/90 px-5 py-4">
      <div>
        <h3 class="text-sm font-bold text-white">Comptes utilisateurs & Rôles</h3>
        <p class="text-xs text-slate-400">Promouvez des administrateurs et vérifiez l'état de la double authentification.</p>
      </div>
      <span class="rounded-full bg-[#F97316]/15 px-3 py-1 font-mono text-xs font-semibold text-[#F97316]">
        {users.length} compte{users.length > 1 ? 's' : ''}
      </span>
    </div>

    <div class="divide-y divide-slate-800/70">
      {#each users as u (u.id)}
        <div class="flex flex-wrap items-center justify-between gap-4 px-5 py-3.5 text-xs hover:bg-slate-800/25">
          <div class="flex items-center gap-3">
            <div
              class="flex h-9 w-9 items-center justify-center rounded-xl font-bold uppercase text-white {u.role ===
              'admin'
                ? 'bg-gradient-to-br from-[#F97316] to-[#EF4444]'
                : 'bg-gradient-to-br from-[#06B6D4] to-[#0284C7]'}"
            >
              {u.username.slice(0, 2)}
            </div>
            <div>
              <div class="flex items-center gap-2 font-semibold text-white">
                <span>{u.username}</span>
                <span
                  class="rounded-full px-2 py-0.5 text-[10px] font-bold uppercase {u.role === 'admin'
                    ? 'bg-[#F97316]/20 text-[#F97316] border border-[#F97316]/40'
                    : 'bg-cyan-500/15 text-cyan-300 border border-cyan-500/30'}"
                >
                  {u.role}
                </span>
                {#if u.totp_enabled}
                  <span class="rounded-full bg-emerald-500/15 px-2 py-0.5 text-[10px] text-emerald-300">
                    2FA ON
                  </span>
                {/if}
              </div>
              <div class="text-slate-400">{u.email}</div>
            </div>
          </div>

          <div class="flex items-center gap-2">
            {#if u.id !== currentUser.id}
              <button
                onclick={() => toggleRole(u)}
                class="rounded-lg border border-cyan-500/40 bg-cyan-500/15 px-3 py-1.5 text-cyan-300 hover:bg-cyan-500/25"
              >
                {u.role === 'admin' ? 'Rétrograder User' : 'Passer Admin'}
              </button>
              <button
                onclick={() => removeUser(u)}
                class="rounded-lg border border-red-500/40 bg-red-500/15 px-3 py-1.5 text-red-400 hover:bg-red-500/25"
              >
                Supprimer
              </button>
            {:else}
              <span class="rounded-lg bg-slate-800/80 px-3 py-1.5 text-slate-400">Vous (session active)</span>
            {/if}
          </div>
        </div>
      {/each}
    </div>
  </div>
</div>
