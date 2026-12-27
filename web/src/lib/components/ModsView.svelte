<script lang="ts">
  import { onMount } from 'svelte';
  import { api, type ModrinthHit } from '../api';

  interface Props {
    serverId: string;
  }

  let { serverId }: Props = $props();

  let query = $state('');
  let projectType = $state<'plugin' | 'mod'>('plugin');
  let hits = $state<ModrinthHit[]>([]);
  let loading = $state(false);
  let installingId = $state<string | null>(null);
  let notice = $state('');
  let error = $state('');

  async function search(e?: Event) {
    e?.preventDefault();
    loading = true;
    error = '';
    try {
      const res = await api.searchModrinth(query, projectType);
      hits = res.hits ?? [];
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    search();
  });

  async function install(hit: ModrinthHit) {
    installingId = hit.project_id;
    notice = '';
    error = '';
    const targetDir = projectType === 'plugin' ? 'plugins' : 'mods';
    try {
      const res = await api.installModrinthMod(serverId, hit.project_id, targetDir);
      notice = `« ${hit.title} » installé dans ${res.path} !`;
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      installingId = null;
    }
  }
</script>

<div class="space-y-5">
  <form onsubmit={search} class="kestrel-card flex flex-wrap items-center gap-3 rounded-xl p-4">
    <input
      bind:value={query}
      placeholder="Rechercher sur Modrinth (ex: EssentialsX, LuckPerms, Lithium)..."
      class="flex-1 rounded-lg border border-slate-700 bg-[#0B0F17] px-3.5 py-2 text-xs text-white focus:border-[#06B6D4] focus:outline-none"
    />
    <select
      bind:value={projectType}
      onchange={() => search()}
      class="rounded-lg border border-slate-700 bg-[#0B0F17] px-3 py-2 text-xs text-white"
    >
      <option value="plugin">Plugins (/plugins)</option>
      <option value="mod">Mods (/mods)</option>
    </select>
    <button type="submit" class="kestrel-btn-cyan rounded-lg px-4 py-2 text-xs">
      Rechercher
    </button>
  </form>

  {#if notice}
    <div class="rounded-xl border border-[#06B6D4]/40 bg-[#06B6D4]/15 px-4 py-2.5 text-xs text-cyan-200">
      {notice}
    </div>
  {/if}
  {#if error}
    <div class="rounded-xl border border-[#F97316]/40 bg-[#F97316]/15 px-4 py-2.5 text-xs text-orange-200">
      {error}
    </div>
  {/if}

  {#if loading}
    <div class="py-10 text-center text-xs text-slate-400">Recherche sur Modrinth...</div>
  {:else}
    <div class="grid grid-cols-1 gap-4 md:grid-cols-2">
      {#each hits as hit (hit.project_id)}
        <div class="kestrel-card flex items-start justify-between gap-4 rounded-xl p-4">
          <div class="flex items-start gap-3">
            {#if hit.icon_url}
              <img src={hit.icon_url} alt={hit.title} class="h-11 w-11 rounded-lg object-cover bg-slate-900" />
            {/if}
            <div>
              <h4 class="text-sm font-bold text-white">{hit.title}</h4>
              <p class="mt-0.5 line-clamp-2 text-xs text-slate-400">{hit.description}</p>
              <div class="mt-1.5 font-mono text-[10px] text-slate-500">
                par {hit.author} · {hit.downloads.toLocaleString()} téléchargements
              </div>
            </div>
          </div>
          <button
            onclick={() => install(hit)}
            disabled={installingId === hit.project_id}
            class="kestrel-btn-primary shrink-0 rounded-lg px-3 py-1.5 text-xs disabled:opacity-50"
          >
            {installingId === hit.project_id ? '...' : 'Installer'}
          </button>
        </div>
      {/each}
    </div>
  {/if}
</div>
