<script lang="ts">
  import { onMount } from 'svelte';
  import {
    api,
    formatBytes,
    type NodeAllocation,
    type ScheduleAction,
    type Server,
    type ServerBackup,
    type ServerSchedule,
    type ServerSubuser,
  } from '../api';

  interface Props {
    server: Server;
    section: 'backups' | 'schedules' | 'subusers' | 'network';
  }

  let { server, section }: Props = $props();

  const ALL_PERMS = [
    'console.read',
    'console.write',
    'power.control',
    'files.read',
    'files.write',
    'backups.manage',
    'schedules.manage',
    'allocations.manage',
    'subusers.manage',
  ];

  let backups = $state<ServerBackup[]>([]);
  let schedules = $state<ServerSchedule[]>([]);
  let subusers = $state<ServerSubuser[]>([]);
  let serverAllocs = $state<NodeAllocation[]>([]);
  let nodeAllocs = $state<NodeAllocation[]>([]);

  let notice = $state('');
  let error = $state('');

  // Form states
  let backupName = $state('');
  let schedName = $state('');
  let schedInterval = $state(60);
  let schedKind = $state<'backup' | 'restart' | 'stop'>('backup');
  let subUsername = $state('');
  let subPerms = $state<string[]>(['console.read', 'power.control']);

  async function refresh() {
    error = '';
    try {
      const [b, sc, su, sa, na] = await Promise.all([
        api.listBackups(server.id),
        api.listSchedules(server.id),
        api.listSubusers(server.id),
        api.listServerAllocations(server.id),
        api.listNodeAllocations(server.node_id),
      ]);
      backups = b;
      schedules = sc;
      subusers = su;
      serverAllocs = sa;
      nodeAllocs = na.filter((a) => !a.server_id);
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  onMount(refresh);

  async function createBackup(e: Event) {
    e.preventDefault();
    notice = '';
    error = '';
    try {
      await api.createBackup(server.id, backupName);
      backupName = '';
      notice = 'Sauvegarde créée avec succès.';
      await refresh();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  async function restoreBackup(id: string) {
    notice = '';
    error = '';
    try {
      await api.restoreBackup(server.id, id);
      notice = 'Sauvegarde restaurée sur le serveur.';
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  async function removeBackup(id: string) {
    try {
      await api.deleteBackup(server.id, id);
      await refresh();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  async function createSchedule(e: Event) {
    e.preventDefault();
    notice = '';
    error = '';
    const action: ScheduleAction =
      schedKind === 'backup'
        ? { kind: 'backup', name: schedName || null }
        : schedKind === 'restart'
          ? { kind: 'power', action: 'restart' }
          : { kind: 'power', action: 'stop' };
    try {
      await api.createSchedule(server.id, {
        name: schedName,
        interval_minutes: Number(schedInterval),
        action,
        enabled: true,
      });
      schedName = '';
      notice = 'Tâche planifiée ajoutée.';
      await refresh();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  async function runSchedule(id: string) {
    notice = '';
    error = '';
    try {
      await api.runScheduleNow(server.id, id);
      notice = 'Tâche exécutée.';
      await refresh();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  async function removeSchedule(id: string) {
    try {
      await api.deleteSchedule(server.id, id);
      await refresh();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  function togglePerm(p: string) {
    if (subPerms.includes(p)) {
      subPerms = subPerms.filter((x) => x !== p);
    } else {
      subPerms = [...subPerms, p];
    }
  }

  async function addSubuser(e: Event) {
    e.preventDefault();
    notice = '';
    error = '';
    try {
      await api.addSubuser(server.id, subUsername, subPerms);
      subUsername = '';
      notice = 'Sous-utilisateur ajouté avec ses permissions.';
      await refresh();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  async function removeSubuser(id: string) {
    try {
      await api.deleteSubuser(server.id, id);
      await refresh();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  async function assignAlloc(allocId: string) {
    try {
      await api.assignAllocation(server.id, allocId);
      await refresh();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  async function unassignAlloc(allocId: string) {
    try {
      await api.unassignAllocation(server.id, allocId);
      await refresh();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }
</script>

<div class="space-y-5">
  {#if notice}
    <div class="rounded-lg border border-emerald-500/30 bg-emerald-500/10 px-4 py-2 text-xs text-emerald-300">
      {notice}
    </div>
  {/if}
  {#if error}
    <div class="rounded-lg border border-red-500/30 bg-red-500/10 px-4 py-2 text-xs text-red-300">
      {error}
    </div>
  {/if}

  {#if section === 'backups'}
    <form onsubmit={createBackup} class="kestrel-card flex flex-wrap items-center gap-3 rounded-xl p-4">
      <input
        bind:value={backupName}
        placeholder="Nom de la sauvegarde (optionnel)"
        class="flex-1 rounded-lg border border-slate-700 bg-[#0B0F17] px-3 py-2 text-xs text-white"
      />
      <button type="submit" class="kestrel-btn-primary rounded-lg px-4 py-2 text-xs">
        + Créer une sauvegarde
      </button>
    </form>

    <div class="space-y-2.5">
      {#each backups as b (b.id)}
        <div class="kestrel-card flex flex-wrap items-center justify-between gap-4 rounded-xl p-4 text-xs">
          <div>
            <div class="font-semibold text-white">{b.name}</div>
            <div class="mt-0.5 font-mono text-[11px] text-slate-400">
              {formatBytes(b.size_bytes)} · SHA-256: {b.sha256.slice(0, 16)}…
            </div>
          </div>
          <div class="flex gap-2">
            <button
              onclick={() => restoreBackup(b.id)}
              class="rounded bg-[#06B6D4]/15 px-3 py-1.5 text-[#06B6D4] hover:bg-[#06B6D4]/25"
            >
              Restaurer
            </button>
            <button
              onclick={() => removeBackup(b.id)}
              class="rounded bg-red-500/15 px-3 py-1.5 text-red-400 hover:bg-red-500/25"
            >
              Supprimer
            </button>
          </div>
        </div>
      {:else}
        <div class="kestrel-card rounded-xl p-8 text-center text-xs text-slate-500">
          Aucune sauvegarde pour ce serveur.
        </div>
      {/each}
    </div>
  {:else if section === 'schedules'}
    <form onsubmit={createSchedule} class="kestrel-card grid grid-cols-1 gap-3 rounded-xl p-4 md:grid-cols-4">
      <input
        bind:value={schedName}
        required
        placeholder="Ex: Sauvegarde nocturne"
        class="rounded-lg border border-slate-700 bg-[#0B0F17] px-3 py-2 text-xs text-white"
      />
      <select bind:value={schedKind} class="rounded-lg border border-slate-700 bg-[#0B0F17] px-3 py-2 text-xs text-white">
        <option value="backup">Créer une sauvegarde</option>
        <option value="restart">Redémarrer le serveur</option>
        <option value="stop">Arrêter le serveur</option>
      </select>
      <input
        type="number"
        min="1"
        bind:value={schedInterval}
        placeholder="Intervalle (minutes)"
        class="rounded-lg border border-slate-700 bg-[#0B0F17] px-3 py-2 text-xs text-white"
      />
      <button type="submit" class="kestrel-btn-primary rounded-lg px-4 py-2 text-xs">
        + Planifier
      </button>
    </form>

    <div class="space-y-2.5">
      {#each schedules as sc (sc.id)}
        <div class="kestrel-card flex flex-wrap items-center justify-between gap-4 rounded-xl p-4 text-xs">
          <div>
            <div class="font-semibold text-white">{sc.name}</div>
            <div class="mt-0.5 text-slate-400">
              Toutes les <strong class="text-[#F97316]">{sc.interval_minutes} min</strong> · Action:
              <code class="text-[#06B6D4]">{sc.action.kind}</code>
            </div>
          </div>
          <div class="flex gap-2">
            <button
              onclick={() => runSchedule(sc.id)}
              class="rounded bg-[#06B6D4]/15 px-3 py-1.5 text-[#06B6D4] hover:bg-[#06B6D4]/25"
            >
              Exécuter
            </button>
            <button
              onclick={() => removeSchedule(sc.id)}
              class="rounded bg-red-500/15 px-3 py-1.5 text-red-400 hover:bg-red-500/25"
            >
              Supprimer
            </button>
          </div>
        </div>
      {:else}
        <div class="kestrel-card rounded-xl p-8 text-center text-xs text-slate-500">
          Aucune tâche planifiée.
        </div>
      {/each}
    </div>
  {:else if section === 'subusers'}
    <form onsubmit={addSubuser} class="kestrel-card space-y-4 rounded-xl p-4">
      <div class="flex flex-wrap gap-3">
        <input
          bind:value={subUsername}
          required
          placeholder="Nom d'utilisateur à inviter"
          class="flex-1 rounded-lg border border-slate-700 bg-[#0B0F17] px-3 py-2 text-xs text-white"
        />
        <button type="submit" class="kestrel-btn-primary rounded-lg px-4 py-2 text-xs">
          + Ajouter un sous-utilisateur
        </button>
      </div>
      <div class="flex flex-wrap gap-2">
        {#each ALL_PERMS as perm}
          <button
            type="button"
            onclick={() => togglePerm(perm)}
            class="rounded-md border px-2.5 py-1 font-mono text-[11px] transition {subPerms.includes(
              perm
            )
              ? 'border-[#06B6D4]/60 bg-[#06B6D4]/15 text-[#06B6D4]'
              : 'border-slate-700 bg-slate-900 text-slate-400'}"
          >
            {perm}
          </button>
        {/each}
      </div>
    </form>

    <div class="space-y-2.5">
      {#each subusers as su (su.id)}
        <div class="kestrel-card flex flex-wrap items-center justify-between gap-4 rounded-xl p-4 text-xs">
          <div>
            <div class="font-semibold text-white">{su.username} <span class="text-slate-500">({su.email})</span></div>
            <div class="mt-1 flex flex-wrap gap-1.5">
              {#each su.permissions as p}
                <span class="rounded bg-slate-800 px-2 py-0.5 font-mono text-[10px] text-cyan-300">{p}</span>
              {/each}
            </div>
          </div>
          <button
            onclick={() => removeSubuser(su.id)}
            class="rounded bg-red-500/15 px-3 py-1.5 text-red-400 hover:bg-red-500/25"
          >
            Révoquer
          </button>
        </div>
      {:else}
        <div class="kestrel-card rounded-xl p-8 text-center text-xs text-slate-500">
          Aucun sous-utilisateur assigné à ce serveur.
        </div>
      {/each}
    </div>
  {:else if section === 'network'}
    <div class="grid grid-cols-1 gap-4 md:grid-cols-2">
      <div class="kestrel-card rounded-xl p-4 space-y-3">
        <h3 class="text-xs font-semibold uppercase tracking-wider text-[#F97316]">
          Ports assignés au serveur
        </h3>
        {#each serverAllocs as a (a.id)}
          <div class="flex items-center justify-between rounded-lg bg-[#0B0F17] px-3 py-2 font-mono text-xs">
            <span class="text-white">
              {a.ip}:{a.port}
              {#if a.is_primary}
                <span class="ml-2 rounded bg-[#F97316]/20 px-1.5 py-0.5 text-[10px] text-[#F97316]">PRIMARY</span>
              {/if}
            </span>
            <button onclick={() => unassignAlloc(a.id)} class="text-red-400 hover:underline">
              Retirer
            </button>
          </div>
        {:else}
          <p class="text-xs text-slate-500">Aucune allocation réseau assignée.</p>
        {/each}
      </div>

      <div class="kestrel-card rounded-xl p-4 space-y-3">
        <h3 class="text-xs font-semibold uppercase tracking-wider text-[#06B6D4]">
          Ports disponibles sur le nœud
        </h3>
        {#each nodeAllocs as a (a.id)}
          <div class="flex items-center justify-between rounded-lg bg-[#0B0F17] px-3 py-2 font-mono text-xs">
            <span class="text-slate-300">{a.ip}:{a.port}</span>
            <button
              onclick={() => assignAlloc(a.id)}
              class="rounded bg-[#06B6D4]/15 px-2.5 py-1 text-[#06B6D4] hover:bg-[#06B6D4]/25"
            >
              Assigner
            </button>
          </div>
        {:else}
          <p class="text-xs text-slate-500">
            Aucun port libre sur ce nœud. Ajoutez des plages de ports depuis l'onglet <strong>Nœuds</strong>.
          </p>
        {/each}
      </div>
    </div>
  {/if}
</div>
